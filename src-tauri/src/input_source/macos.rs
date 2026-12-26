//! macOS: 조종받는 중인지 살피고, 그동안 Control+Space 를 쥐었다가 눌리면 입력 소스를 바꾼다.
//!
//! - 살피기는 비동기 작업 하나가 한다. 전원 확인이 바뀌었다는 알림은 앱에 오지 않아(재 보았다) 간격을 두고 읽는다.
//! - 입력 소스와 단축키를 다루는 일은 모두 주 스레드에서 한다. 상태도 주 스레드에만 둔다.

mod ffi;

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{UnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use tauri::{AppHandle, Manager};

use self::ffi::HotKey;
use super::{
    PowerAssertion, SourceHistory, needs_update, next_source, should_hold_key, watch_interval,
};
use crate::state::AppState;

/// 입력 소스를 고른 뒤 같은 것을 한 번 더 고르기까지의 시간.
///
/// 뒤에 있는 앱이 한 번만 고르면 앞의 WKWebView 에서 한글이 조합되지 않고 자모로 풀려 나온다. 한 번 더 고르면 조합된다.
/// 간격이 10ms 이하면 듣지 않을 때가 있고, 길면 이어서 친 글자의 조합을 끊을 수 있다. 이것으로도 가끔 남는 문제와 잰
/// 값은 `docs/ARCHITECTURE.md` 7절에 있다.
const SELECT_AGAIN_DELAY: Duration = Duration::from_millis(20);

/// `noErr`. 단축키 처리기가 돌려주는 값이다.
const HANDLED: i32 = 0;

/// C 에서 불리는 함수가 쓰는 앱 핸들.
static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Default)]
struct Switcher {
    is_controlled: bool,
    history: SourceHistory,
    /// 쥐고 있는 Control+Space. 비어 있으면 키는 원래 가던 곳으로 간다.
    hot_key: Option<HotKey>,
}

thread_local! {
    /// 주 스레드에서만 쓴다. macOS 를 부르는 동안에는 빌린 채로 두지 않는다(그 안에서 다시 불려 올 수 있다).
    static SWITCHER: RefCell<Switcher> = RefCell::default();
}

/// 살피기 시작한다. 앱을 켤 때 주 스레드에서, 앱 상태가 마련된 뒤에 한 번 부른다.
pub fn start(app: &AppHandle) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::error!("입력 소스 전환을 시작하지 못함: 주 스레드가 아님");
        return;
    };
    if APP.set(app.clone()).is_err() {
        return;
    }
    if let Err(status) = ffi::install_hot_key_handler(mtm, on_hot_key) {
        log::warn!("입력 소스 전환 키를 들을 수 없음: {status}");
        return;
    }
    remember_current(mtm);
    ffi::observe_selected_source(mtm, on_source_changed);
    tauri::async_runtime::spawn(watch(app.clone()));
}

/// 설정을 바꾼 뒤에 부른다. 조종받는 중이면 바로 키를 쥐거나 놓는다.
pub fn setting_changed(app: &AppHandle) {
    on_main_thread(app, settle);
}

fn on_main_thread(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle, MainThreadMarker) + Send + 'static,
) {
    let handle = app.clone();
    let sent = app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            work(&handle, mtm);
        }
    });
    if let Err(err) = sent {
        log::warn!("입력 소스 전환을 주 스레드에 넘기지 못함: {err}");
    }
}

/// 앱이 떠 있는 동안 조종받는 중인지 살핀다. TailRemote 가 떠 있지 않으면 떴는지만 가끔 본다.
async fn watch(app: AppHandle) {
    let mut was_controlled = false;
    let mut settled_at = Instant::now();
    loop {
        let is_host_running = ffi::is_host_running();
        let is_controlled = is_host_running
            && ffi::power_assertions()
                .iter()
                .any(PowerAssertion::means_controlled);
        if needs_update(was_controlled, is_controlled, settled_at.elapsed()) {
            on_main_thread(&app, move |app, mtm| {
                SWITCHER.with(|switcher| switcher.borrow_mut().is_controlled = is_controlled);
                settle(app, mtm);
            });
            was_controlled = is_controlled;
            settled_at = Instant::now();
        }
        tokio::time::sleep(watch_interval(is_host_running)).await;
    }
}

/// 지금 조건에 맞게 Control+Space 를 쥐거나 놓는다.
fn settle(app: &AppHandle, mtm: MainThreadMarker) {
    let (is_controlled, is_held) = SWITCHER.with(|switcher| {
        let switcher = switcher.borrow();
        (switcher.is_controlled, switcher.hot_key.is_some())
    });
    let is_setting_on = app.state::<AppState>().app_settings().input_source_key;
    let should_hold = should_hold_key(
        is_setting_on,
        is_controlled,
        || ffi::selectable_sources(mtm),
        || ffi::system_shortcuts(mtm),
    );
    if should_hold == is_held {
        return;
    }
    let hot_key = should_hold.then(|| HotKey::control_space(mtm)).transpose();
    match hot_key {
        Ok(hot_key) => {
            log::info!(
                "입력 소스 전환 키를 {}",
                if should_hold { "쥠" } else { "놓음" }
            );
            let released = SWITCHER
                .with(|switcher| std::mem::replace(&mut switcher.borrow_mut().hot_key, hot_key));
            drop(released);
        }
        Err(status) => log::warn!("Control+Space 를 쥐지 못함: {status}"),
    }
}

/// 다음 입력 소스를 고른다.
fn switch(app: &AppHandle, mtm: MainThreadMarker) {
    let Some(current) = ffi::current_source(mtm) else {
        return;
    };
    let history = SWITCHER.with(|switcher| switcher.borrow().history.selected(&current));
    let sources = ffi::selectable_sources(mtm);
    let Some(next) = next_source(&current, history.previous(), &sources) else {
        return;
    };
    if !ffi::select_source(mtm, &next.id) {
        log::warn!("입력 소스를 바꾸지 못함");
        return;
    }
    remember(history.selected(&next.id));
    select_again_soon(app, next.id.clone());
}

/// 같은 입력 소스를 [`SELECT_AGAIN_DELAY`] 뒤에 한 번 더 고른다. 그사이 다른 것으로 바뀌었으면 하지 않는다.
fn select_again_soon(app: &AppHandle, id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SELECT_AGAIN_DELAY).await;
        on_main_thread(&app, move |_, mtm| {
            if ffi::current_source(mtm).as_deref() == Some(id.as_str()) {
                ffi::select_source(mtm, &id);
            }
        });
    });
}

fn remember(history: SourceHistory) {
    SWITCHER.with(|switcher| switcher.borrow_mut().history = history);
}

fn remember_current(mtm: MainThreadMarker) {
    if let Some(current) = ffi::current_source(mtm) {
        remember(SWITCHER.with(|switcher| switcher.borrow().history.selected(&current)));
    }
}

/// Control+Space 가 눌렸다.
extern "C" fn on_hot_key(_next: *mut c_void, _event: *mut c_void, _data: *mut c_void) -> i32 {
    contained(|| {
        if let (Some(app), Some(mtm)) = (APP.get(), MainThreadMarker::new()) {
            switch(app, mtm);
        }
    });
    HANDLED
}

/// 누군가 입력 소스를 바꿨다(메뉴 막대, 다른 앱, 우리).
extern "C" fn on_source_changed(
    _center: *mut c_void,
    _observer: *mut c_void,
    _name: *const c_void,
    _object: *const c_void,
    _info: *const c_void,
) {
    contained(|| {
        if let Some(mtm) = MainThreadMarker::new() {
            remember_current(mtm);
        }
    });
}

/// 여기서 난 패닉이 macOS 의 호출 스택으로 번지지 않게 한다. 번지면 앱이 끝난다.
fn contained(work: impl FnOnce() + UnwindSafe) {
    if catch_unwind(work).is_err() {
        log::error!("입력 소스를 바꾸는 중에 문제가 생김");
    }
}
