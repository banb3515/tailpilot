//! macOS: Dock 아이콘의 메뉴와, Dock 아이콘을 눌러 앱으로 돌아오는 일.
//!
//! 메뉴에는 목록 창을 여는 항목과 바로 연결할 장치를 보인다. 아이콘을 누르면 쓰던 창으로 돌아온다([`come_back`]).
//! 원격 화면 창만 떠 있을 때는 그 메뉴의 항목이 목록 창으로 가는 길이다.
//!
//! AppKit 은 Dock 아이콘을 오른쪽 단추로 누를 때마다 앱 대리자에게 `applicationDockMenu:` 로 메뉴를 묻는다.
//! tao 0.38 의 대리자(`TaoAppDelegateParent`)에는 이 메서드가 없고, tauri 2.13 과 muda 0.22 도 Dock 메뉴를
//! 내주지 않는다. 그래서 떠 있는 대리자의 클래스에 메서드 하나를 실행 중에 더한다. 대리자를 바꿔 끼우지는
//! 않는다(tao 가 대리자를 자기 클래스로 되짚어 쓰는 곳이 있다).
//!
//! 메뉴는 물을 때마다 지금 목록으로 새로 만든다. 그 아래의 「옵션」, 「종료」 같은 줄은 macOS 가 붙인다.

use std::cell::{OnceCell, RefCell};
use std::ffi::CStr;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{NSObject, NSString};
use tauri::{AppHandle, Manager, WindowEvent};

use super::MenuState;
use super::locale::{MenuLocale, MenuTexts};
use super::reopen::{OpenWindow, ReturnTo, return_to};
use crate::background::{self, DOCK_MENU_REFRESH_AGE};
use crate::quick_connect::QuickEntry;
use crate::state::{AppState, recover};
use crate::viewer::MAIN_LABEL;

/// `- (NSMenu *)applicationDockMenu:(NSApplication *)sender` 의 형식 표기: 객체를 돌려주고, 자신·셀렉터·객체를 받는다.
const DOCK_MENU_TYPES: &CStr = c"@@:@";

/// 메뉴를 묻는 쪽(AppKit)과 항목이 눌렸을 때 쓰는 앱 핸들.
static APP: OnceLock<AppHandle> = OnceLock::new();

thread_local! {
    /// 항목이 눌렸을 때 불리는 객체. 메뉴 항목은 이 객체를 붙잡아 주지 않으므로 앱이 끝날 때까지 쥐고 있는다.
    static TARGET: OnceCell<Retained<DockTarget>> = const { OnceCell::new() };
    /// 마지막으로 내준 메뉴. 고른 항목이 돌아올 때까지 살아 있게 다음 메뉴를 만들 때까지 쥔다.
    static LAST_MENU: RefCell<Option<Retained<NSMenu>>> = const { RefCell::new(None) };
}

#[derive(Debug)]
pub enum DockMenuError {
    NotMainThread,
    NoDelegate,
    /// 대리자가 이미 이 메서드를 가지고 있다(tao 가 스스로 Dock 메뉴를 내주게 됐다).
    AlreadyProvided,
    AlreadyInstalled,
}

impl fmt::Display for DockMenuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DockMenuError::NotMainThread => "주 스레드가 아님",
            DockMenuError::NoDelegate => "앱 대리자가 없음",
            DockMenuError::AlreadyProvided => "앱 대리자가 이미 Dock 메뉴를 내줌",
            DockMenuError::AlreadyInstalled => "이미 붙였음",
        })
    }
}

define_class!(
    // SAFETY: NSObject 는 하위 클래스에 조건을 두지 않는다. 이 클래스에는 `Drop` 이 없다.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TailPilotDockTarget"]
    struct DockTarget;

    impl DockTarget {
        /// 장치 항목이 눌렸다. 항목에 실어 둔 장치 id 를 꺼내 연다.
        #[unsafe(method(connectFromDock:))]
        fn connect_from_dock(&self, sender: Option<&NSMenuItem>) {
            let id = sender
                .and_then(NSMenuItem::representedObject)
                .and_then(|object| object.downcast::<NSString>().ok())
                .map(|id| id.to_string());
            match (APP.get(), id) {
                (Some(app), Some(id)) => super::connect(app, id),
                _ => log::warn!("Dock 메뉴 항목에 장치가 없음"),
            }
        }

        /// 「TailPilot 열기」가 눌렸다. 원격 화면 창이 떠 있어도 목록 창을 연다.
        #[unsafe(method(openLauncherFromDock:))]
        fn open_launcher_from_dock(&self, _sender: Option<&NSMenuItem>) {
            if let Some(app) = APP.get() {
                super::open_launcher(app);
            }
        }
    }
);

impl DockTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        // SAFETY: NSObject 의 `init` 은 인자가 없고 받은 객체를 그대로 돌려준다.
        unsafe { msg_send![super(this), init] }
    }
}

/// 앱 대리자에 `applicationDockMenu:` 를 더한다. 앱을 켤 때 주 스레드에서 한 번 부른다.
pub fn install(app: &AppHandle) -> Result<(), DockMenuError> {
    let mtm = MainThreadMarker::new().ok_or(DockMenuError::NotMainThread)?;
    let delegate = NSApplication::sharedApplication(mtm)
        .delegate()
        .ok_or(DockMenuError::NoDelegate)?;
    let object: &AnyObject = (*delegate).as_ref();
    let class = object.class();
    let selector = sel!(applicationDockMenu:);
    if class.responds_to(selector) {
        return Err(DockMenuError::AlreadyProvided);
    }
    APP.set(app.clone())
        .map_err(|_| DockMenuError::AlreadyInstalled)?;
    TARGET.with(|target| {
        target.get_or_init(|| DockTarget::new(mtm));
    });
    if add_dock_menu_method(class, selector) {
        Ok(())
    } else {
        Err(DockMenuError::AlreadyProvided)
    }
}

fn add_dock_menu_method(class: &AnyClass, selector: Sel) -> bool {
    type DockMenuFn = extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> *mut NSMenu;
    // SAFETY: Objective-C 런타임은 메서드 구현을 인자 없는 함수 포인터 형식(`Imp`)으로 받는다. 부를 때는
    // 아래에 같이 넘기는 형식 표기대로 (자신, 셀렉터, 보낸 객체)를 주고 객체 포인터를 받으며, `dock_menu` 의
    // 형식이 그것과 같다.
    let implementation = unsafe { std::mem::transmute::<DockMenuFn, Imp>(dock_menu) };
    // SAFETY: `class` 는 살아 있는 클래스이고(앱 대리자의 클래스), 형식 표기는 NUL 로 끝나는 고정 문자열이다.
    // 그 클래스에 같은 메서드가 이미 있으면 런타임은 아무것도 바꾸지 않고 거짓을 돌려준다.
    let added = unsafe {
        objc2::ffi::class_addMethod(
            ptr::from_ref(class).cast_mut(),
            selector,
            implementation,
            DOCK_MENU_TYPES.as_ptr(),
        )
    };
    added.as_bool()
}

/// `applicationDockMenu:` 의 구현. AppKit 이 주 스레드에서 부른다. 돌려준 메뉴는 부른 쪽이 붙잡지 않아도
/// 되는(autorelease 된) 객체여야 한다. 내줄 것이 없으면 nil 이고, 그때 Dock 은 기본 메뉴만 보인다.
extern "C-unwind" fn dock_menu(
    _this: &AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> *mut NSMenu {
    // 여기서 난 패닉이 AppKit 의 호출 스택으로 번지지 않게 한다.
    match catch_unwind(AssertUnwindSafe(current_menu)) {
        Ok(Some(menu)) => Retained::autorelease_ptr(menu),
        Ok(None) => ptr::null_mut(),
        Err(_) => {
            log::error!("Dock 메뉴를 만드는 중에 문제가 생김");
            ptr::null_mut()
        }
    }
}

fn current_menu() -> Option<Retained<NSMenu>> {
    let mtm = MainThreadMarker::new()?;
    let app = APP.get()?;
    // 목록 창이 쉬고 있어 목록이 낡았으면 새로 읽기 시작한다. 이번 메뉴에는 지금 아는 목록이 나간다.
    background::refresh_if_older_than(app, DOCK_MENU_REFRESH_AGE);
    let entries = super::current_entries(app);
    let menu = TARGET.with(|target| {
        target
            .get()
            .map(|target| build_menu(mtm, &entries, MenuLocale::detect().texts(), target))
    })?;
    LAST_MENU.with(|last| last.replace(Some(menu.clone())));
    Some(menu)
}

/// Dock 메뉴의 한 줄.
#[derive(Debug, PartialEq, Eq)]
enum DockLine<'a> {
    /// 목록 창을 연다.
    OpenLauncher(&'a str),
    Separator,
    /// 그 장치를 연다.
    Device(&'a QuickEntry),
    /// 누를 수 없는 안내.
    NoDevices(&'a str),
}

/// Dock 메뉴의 줄: 「TailPilot 열기」와 장치마다 한 줄. 바로 연결할 장치가 없으면 안내 한 줄을 둔다.
///
/// 첫 줄의 글과 자리는 Windows 의 트레이 메뉴(`menu_model::tray_lines`)와 같다. 「종료」는 macOS 가 붙인다.
fn dock_lines<'a>(entries: &'a [QuickEntry], texts: &MenuTexts) -> Vec<DockLine<'a>> {
    let mut lines = vec![
        DockLine::OpenLauncher(texts.open_launcher),
        DockLine::Separator,
    ];
    if entries.is_empty() {
        lines.push(DockLine::NoDevices(texts.no_devices));
    }
    lines.extend(entries.iter().map(DockLine::Device));
    lines
}

fn build_menu(
    mtm: MainThreadMarker,
    entries: &[QuickEntry],
    texts: &MenuTexts,
    target: &DockTarget,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    // 켜고 끄기를 AppKit 의 자동 판단에 맡기지 않고 여기서 정한 대로 둔다.
    menu.setAutoenablesItems(false);
    for line in dock_lines(entries, texts) {
        let item = match line {
            DockLine::OpenLauncher(text) => {
                action_item(mtm, text, target, sel!(openLauncherFromDock:))
            }
            DockLine::Separator => NSMenuItem::separatorItem(mtm),
            DockLine::Device(entry) => device_item(mtm, entry, target),
            DockLine::NoDevices(text) => {
                let item = titled_item(mtm, text);
                item.setEnabled(false);
                item
            }
        };
        menu.addItem(&item);
    }
    menu
}

fn titled_item(mtm: MainThreadMarker, title: &str) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(title));
    item
}

/// 누르면 `target` 의 `action` 을 부르는 항목.
fn action_item(
    mtm: MainThreadMarker,
    title: &str,
    target: &DockTarget,
    action: Sel,
) -> Retained<NSMenuItem> {
    let item = titled_item(mtm, title);
    // SAFETY: `action` 은 `target` 이 가진 메서드이고(이 파일에서만 부른다) `target` 은 앱이 끝날 때까지 살아 있다.
    // 그 메서드들은 보낸 항목 하나를 받는다.
    unsafe {
        item.setTarget(Some(target));
        item.setAction(Some(action));
    }
    item
}

fn device_item(
    mtm: MainThreadMarker,
    entry: &QuickEntry,
    target: &DockTarget,
) -> Retained<NSMenuItem> {
    let item = action_item(mtm, &entry.label, target, sel!(connectFromDock:));
    let id = NSString::from_str(&entry.id);
    // SAFETY: 실어 두는 객체는 NSString 이고 꺼낼 때 같은 형식인지 확인한다.
    unsafe { item.setRepresentedObject(Some(&id)) };
    item
}

/// 창에 일어난 일을 듣고 어느 창을 마지막에 썼는지 적는다. 목록 창과 Viewer 창이 모두 여기로 온다.
pub fn note_window_event(app: &AppHandle, label: &str, event: &WindowEvent) {
    let Some(state) = app.try_state::<MenuState>() else {
        return;
    };
    match event {
        WindowEvent::Focused(true) => recover(state.use_order.lock()).note_used(label),
        WindowEvent::Destroyed => recover(state.use_order.lock()).forget(label),
        _ => {}
    }
}

/// 떠 있는 앱으로 돌아온다: Dock 아이콘을 눌렀을 때, 앱을 다시 열었을 때(Finder, Spotlight, Launchpad).
///
/// `os_brings_windows` 는 화면에 나와 있는 창을 macOS 가 앞으로 가져오는가이다. 그때는 창을 건드리지 않는다.
/// macOS 가 창들을 모두 앞으로 가져오고 마지막에 쓴 창에 포커스를 준다.
pub fn come_back(app: &AppHandle, os_brings_windows: bool) {
    let windows = open_windows(app);
    let destination = {
        // 잠금은 고르는 동안만 쥔다. 창을 앞으로 가져오면 포커스 이벤트가 와서 같은 기록을 고친다.
        let state = app.state::<MenuState>();
        let order = recover(state.use_order.lock());
        return_to(&windows, &order)
    };
    match destination {
        ReturnTo::OnScreen(_) if os_brings_windows => {}
        ReturnTo::OnScreen(label) | ReturnTo::MinimizedViewer(label) => bring_back(app, &label),
        ReturnTo::List => crate::show_main_window(app),
    }
}

fn open_windows(app: &AppHandle) -> Vec<OpenWindow> {
    let state = app.state::<AppState>();
    app.webview_windows()
        .into_iter()
        .map(|(label, window)| {
            let is_list = label == MAIN_LABEL;
            // 목록 창은 숨긴 채로 만드는 일이 없다. 기록의 잠금은 이 줄에서 놓는다. 쥔 채로 창에 묻지 않는다.
            let is_revealed = is_list || state.viewers().is_revealed(&label);
            OpenWindow {
                is_list,
                is_revealed,
                is_minimized: window.is_minimized().unwrap_or(false),
                label,
            }
        })
        .collect()
}

fn bring_back(app: &AppHandle, label: &str) {
    // 고른 뒤에 닫혔으면 할 일이 없다.
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(err) = crate::bring_forward(&window) {
        log::warn!("쓰던 창을 앞으로 가져오지 못함: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, label: &str) -> QuickEntry {
        QuickEntry {
            id: id.to_string(),
            label: label.to_string(),
            os: None,
        }
    }

    #[test]
    fn dock_menu_opens_the_list_first_and_then_names_the_devices() {
        // 원격 화면 창이 떠 있으면 Dock 아이콘을 눌러도 목록 창이 열리지 않는다. 이 줄이 그 길이다.
        let entries = [
            entry("https://desk.tail1234.ts.net:7443", "Desk"),
            entry("http://192.168.0.10:7444", "Laptop"),
        ];
        assert_eq!(
            dock_lines(&entries, MenuLocale::Ko.texts()),
            [
                DockLine::OpenLauncher("TailPilot 열기"),
                DockLine::Separator,
                DockLine::Device(&entries[0]),
                DockLine::Device(&entries[1]),
            ]
        );
    }

    #[test]
    fn dock_menu_without_devices_still_opens_the_list() {
        assert_eq!(
            dock_lines(&[], MenuLocale::En.texts()),
            [
                DockLine::OpenLauncher("Open TailPilot"),
                DockLine::Separator,
                DockLine::NoDevices("No devices to connect to"),
            ]
        );
    }
}
