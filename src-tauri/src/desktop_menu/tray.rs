//! Windows: 알림 영역(트레이) 아이콘과 그 메뉴.
//!
//! 창을 모두 닫으면 앱은 이 아이콘으로 남는다. 왼쪽 단추는 목록 창을 열고, 오른쪽 단추는 메뉴를 띄운다.
//! 메뉴에 무엇을 넣고 눌린 항목이 무슨 뜻인지는 `menu_model.rs` 가 정한다.
//!
//! 이 파일은 Windows 에서만 컴파일된다. tauri 2.13.1 의 `tray`, `menu` 모듈을 읽고 썼고,
//! Windows 에서 실행해 본 적은 없다.

use std::fmt;

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

use super::locale::MenuLocale;
use super::menu_model::{TrayAction, TrayLine, tray_action, tray_lines};

const TRAY_ID: &str = "tailpilot";
const TOOLTIP: &str = "TailPilot";
/// 「종료」로 끝낼 때의 종료 코드.
const EXIT_OK: i32 = 0;

#[derive(Debug)]
pub enum TrayError {
    /// 앱 아이콘이 없다. 아이콘 없는 트레이 항목은 보이지 않아 누를 수 없다.
    NoIcon,
    Tauri(tauri::Error),
}

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrayError::NoIcon => f.write_str("앱 아이콘이 없음"),
            TrayError::Tauri(err) => write!(f, "{err}"),
        }
    }
}

impl From<tauri::Error> for TrayError {
    fn from(err: tauri::Error) -> Self {
        TrayError::Tauri(err)
    }
}

/// 트레이 아이콘을 만든다. 앱을 켤 때 한 번 부른다.
pub fn install(app: &AppHandle) -> Result<(), TrayError> {
    let icon = app.default_window_icon().ok_or(TrayError::NoIcon)?.clone();
    let menu = build_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(TOOLTIP)
        .menu(&menu)
        // 왼쪽 단추는 목록 창을 연다. 메뉴는 오른쪽 단추로만 띄운다.
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(|tray, event| {
            if is_left_click(&event) {
                super::open_launcher(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// 지금의 바로 연결 목록으로 메뉴를 다시 만들어 단다. 어느 스레드에서나 부를 수 있고 기다리지 않는다.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        let Some(tray) = handle.tray_by_id(TRAY_ID) else {
            return;
        };
        if let Err(err) = build_menu(&handle).and_then(|menu| tray.set_menu(Some(menu))) {
            log::warn!("트레이 메뉴를 바꾸지 못함: {err}");
        }
    });
    if let Err(err) = queued {
        log::warn!("트레이 메뉴를 바꾸는 일을 맡기지 못함: {err}");
    }
}

fn is_left_click(event: &TrayIconEvent) -> bool {
    matches!(
        event,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    )
}

/// 앱의 모든 메뉴 항목이 여기로 온다. 트레이 메뉴의 항목이 아니면 아무것도 하지 않는다.
fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match tray_action(event.id().as_ref()) {
        // 이 처리기 안에서 창을 만들지 않는다(`open_launcher`).
        Some(TrayAction::OpenLauncher) => super::open_launcher(app),
        // `ExitRequested` 가 코드와 함께 오므로 막히지 않고 끝난다(`background::keeps_running`).
        Some(TrayAction::Quit) => app.exit(EXIT_OK),
        // 전체 화면인 창의 페이지가 죽어 화면에 누를 것이 없을 때 Windows 키로 닿는 길이다.
        Some(TrayAction::LeaveFullscreen) => crate::viewer::leave_fullscreen_everywhere(app),
        Some(TrayAction::Connect(id)) => super::connect(app, id),
        None => {}
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let lines = tray_lines(&super::current_entries(app), MenuLocale::detect().texts());
    let menu = Menu::new(app)?;
    for line in lines {
        match line {
            TrayLine::Item { id, text, enabled } => {
                menu.append(&MenuItem::with_id(app, id, text, enabled, None::<&str>)?)?;
            }
            TrayLine::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}
