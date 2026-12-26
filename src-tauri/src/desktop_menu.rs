//! 창 없이 앱에 닿는 길 (`docs/ARCHITECTURE.md` 15절).
//!
//! - macOS: Dock 아이콘의 메뉴에 목록 창을 여는 항목과 바로 연결할 장치를 보인다. 아이콘을 누르면 쓰던 창으로
//!   돌아온다(`dock.rs`, 어느 창인지는 `reopen.rs`).
//! - Windows: 알림 영역(트레이) 아이콘과 그 메뉴(`tray.rs`), 작업 표시줄 단추의 점프 목록(`jump_list.rs`).
//!
//! 목록은 `quick_connect::on_report_stored` 가 끝난 탐색마다 넘겨준다. 고른 장치는
//! `quick_connect::open_from_outside` 로 열고, 열지 못하면 목록 창을 보인다. 장치에 닿지 못한 것이면
//! 목록 창이 그 까닭을 알린다(6절의 「Viewer 상태」).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};

use crate::commands;
use crate::connect::Opened;
use crate::error::CommandResult;
use crate::quick_connect::{self, QuickEntry, Refusal};
use crate::state::{AppState, recover};

pub mod launch_args;

#[cfg(any(target_os = "macos", windows, test))]
mod locale;

#[cfg(any(windows, test))]
mod menu_model;

#[cfg(any(target_os = "macos", test))]
mod reopen;

#[cfg(target_os = "macos")]
pub mod dock;

#[cfg(windows)]
mod jump_list;
#[cfg(windows)]
mod tray;

/// 메뉴들이 같이 보는 값.
#[derive(Default)]
pub struct MenuState {
    /// 마지막으로 끝난 탐색에서 뽑은 바로 연결 목록. 이번 실행에서 아직 끝난 탐색이 없으면 `None` 이다.
    entries: Mutex<Option<Vec<QuickEntry>>>,
    /// 창이 하나도 없을 때 앱으로 돌아올 길(Dock 아이콘, 트레이 아이콘)이 있는가.
    reachable_without_windows: AtomicBool,
    /// 어느 창을 마지막에 썼는가. Dock 아이콘을 눌렀을 때 돌아갈 창을 고르는 데 쓴다.
    #[cfg(target_os = "macos")]
    use_order: Mutex<reopen::UseOrder>,
}

impl MenuState {
    /// 목록을 바꾼다. 달라진 것이 없으면 거짓을 돌려준다.
    ///
    /// 이번 실행의 첫 목록은 비어 있어도 「달라졌다」고 답한다. Windows 의 점프 목록은 앱이 꺼진 뒤에도
    /// 남으므로, 앞선 실행이 남긴 항목을 지금 아는 것으로 한 번은 맞춰야 한다.
    fn replace_entries(&self, next: Vec<QuickEntry>) -> bool {
        let mut entries = recover(self.entries.lock());
        if entries.as_ref() == Some(&next) {
            return false;
        }
        *entries = Some(next);
        true
    }

    #[cfg(any(target_os = "macos", windows, test))]
    fn entries(&self) -> Vec<QuickEntry> {
        recover(self.entries.lock()).clone().unwrap_or_default()
    }
}

/// 메뉴를 붙인다. 앱을 켤 때 한 번 부른다. 바로 연결 목록을 보여 줄 자리가 하나라도 생겼으면 참이다.
///
/// 어느 것이 실패해도 앱은 뜬다. 실패는 기록하고, 그 메뉴 없이 간다.
pub fn install(app: &AppHandle) -> bool {
    app.manage(MenuState::default());
    let (reachable, has_surface) = install_native(app);
    app.state::<MenuState>()
        .reachable_without_windows
        .store(reachable, Ordering::SeqCst);
    has_surface
}

/// (창 없이 돌아올 길이 있는가, 바로 연결 목록을 보여 줄 자리가 있는가)
#[cfg(target_os = "macos")]
fn install_native(app: &AppHandle) -> (bool, bool) {
    let has_menu = match dock::install(app) {
        Ok(()) => true,
        Err(err) => {
            log::warn!("Dock 메뉴를 붙이지 못함: {err}");
            false
        }
    };
    // Dock 아이콘은 메뉴가 없어도 남는다. 창이 하나도 없을 때 누르면 목록 창이 다시 열린다.
    (true, has_menu)
}

#[cfg(windows)]
fn install_native(app: &AppHandle) -> (bool, bool) {
    let has_tray = match tray::install(app) {
        Ok(()) => true,
        Err(err) => {
            log::warn!("트레이 아이콘을 만들지 못함: {err}");
            false
        }
    };
    // 점프 목록은 트레이 아이콘이 없어도 작업 표시줄 단추에 붙는다.
    (has_tray, true)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn install_native(_app: &AppHandle) -> (bool, bool) {
    (false, false)
}

/// 창이 하나도 없을 때 앱으로 돌아올 길이 있는가. 없으면 마지막 창과 함께 끝나야 한다.
pub fn reachable_without_windows(app: &AppHandle) -> bool {
    app.try_state::<MenuState>()
        .is_some_and(|state| state.reachable_without_windows.load(Ordering::SeqCst))
}

/// 새 바로 연결 목록을 받아 메뉴에 반영한다. 어느 스레드에서나 불린다.
pub fn refresh(app: &AppHandle, entries: Vec<QuickEntry>) {
    let Some(state) = app.try_state::<MenuState>() else {
        return;
    };
    let changed = state.replace_entries(entries);
    // 트레이 메뉴와 점프 목록은 바뀌었을 때만 다시 쓴다.
    #[cfg(windows)]
    if changed {
        tray::refresh(app);
        jump_list::refresh(app);
    }
    // macOS 의 Dock 메뉴는 열릴 때마다 지금 목록으로 새로 만든다. 따로 알릴 것이 없다.
    #[cfg(not(windows))]
    let _ = changed;
}

/// 지금의 바로 연결 목록.
#[cfg(any(target_os = "macos", windows))]
fn current_entries(app: &AppHandle) -> Vec<QuickEntry> {
    app.try_state::<MenuState>()
        .map(|state| state.entries())
        .unwrap_or_default()
}

/// 앱이 다시 실행됐을 때(이미 떠 있는 쪽에서 불린다). `--connect <id>` 가 있으면 그 장치를 열고,
/// 없으면 앱으로 돌아온다([`return_after_relaunch`]). `args` 의 첫 칸은 실행 파일 이름이다.
pub fn handle_relaunch(app: &AppHandle, args: &[String]) {
    match launch_args::connect_request(args.iter().skip(1)) {
        Some(id) => connect(app, id),
        None => return_after_relaunch(app),
    }
}

/// macOS: Dock 아이콘을 눌렀을 때와 같은 창으로 돌아온다. Finder 등에서 다시 열면 macOS 가 새로 실행하지 않고
/// `Reopen` 을 보내므로, 이리 오는 것은 `open -n` 이나 실행 파일을 직접 실행한 때다. 그때 macOS 는 떠 있는 쪽의
/// 창을 앞으로 가져오지 않는다.
#[cfg(target_os = "macos")]
fn return_after_relaunch(app: &AppHandle) {
    const OS_BRINGS_WINDOWS: bool = false;
    dock::come_back(app, OS_BRINGS_WINDOWS);
}

/// Windows, Linux: 목록 창을 연다. 원격 화면 창은 저마다 작업 표시줄 단추가 있어 그것으로 돌아간다. 앱을 다시
/// 실행하는 것은 다른 장치를 고르려는 것으로 보고, 트레이 아이콘을 누를 때와 같게 둔다.
#[cfg(not(target_os = "macos"))]
fn return_after_relaunch(app: &AppHandle) {
    open_launcher(app);
}

/// 목록 창을 앞으로 가져온다. 닫혀 있으면 다시 만든다. 부른 쪽은 기다리지 않고 바로 돌아간다.
///
/// 창은 비동기 작업에서 만든다. 부르는 곳이 단일 실행 플러그인의 알림과 트레이의 처리기인데, Windows 에서는
/// 둘 다 주 스레드의 메시지 처리 안에서 불린다(앞의 것은 새로 실행된 프로세스가 `SendMessage` 로 보낸
/// `WM_COPYDATA` 를 받는 중이고, 그 프로세스는 답을 기다리며 멈춰 있다). tauri 는 Windows 에서 그런 자리에서
/// WebView 창을 만들면 멈출 수 있다고 적고 있어(`WebviewWindowBuilder` 의 「Known issues」), Viewer 창과 같이
/// 다른 스레드에서 만든다. 창을 모두 닫아 둔 뒤에는 이 길이 목록 창으로 돌아오는 길이다.
pub fn open_launcher(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { crate::show_main_window(&app) });
}

/// 메뉴나 실행 인자가 고른 장치를 연다. 열지 못하면 기록하고 목록 창을 보인다.
///
/// 창은 첫 화면의 「연결」과 같이 비동기 작업에서 만든다. 부른 쪽(메뉴 처리기, 단일 실행 플러그인의
/// 알림)은 바로 돌아간다.
pub fn connect(app: &AppHandle, id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = open_now_or_after_discovery(&app, &id).await;
        if !falls_back_to_launcher(&outcome) {
            return;
        }
        // 장치의 이름과 주소는 기록에 남기지 않는다.
        match outcome {
            Ok(opened) => log::warn!("바로 연결한 장치에 닿지 못해 목록 창을 엽니다: {opened:?}"),
            Err(err) => log::warn!("바로 연결하지 못해 목록 창을 엽니다: {:?}", err.code),
        }
        crate::show_main_window(&app);
    });
}

/// 바로 연결이 Viewer 창으로 이어지지 않았는가. 그때는 목록 창을 보인다.
///
/// 요청이 거절됐을 때와 장치에 닿지 못했을 때다. 닿지 못한 까닭은 실패 기록에 남아 있다. 창 없이 고른
/// 연결이라 그것을 보여 줄 곳이 목록 창뿐이고, 목록 창은 뜨면서 `list_viewers` 로 읽어 알린다.
fn falls_back_to_launcher(outcome: &CommandResult<Opened>) -> bool {
    !matches!(outcome, Ok(Opened::Started))
}

/// 아직 아무 탐색도 끝나지 않았는데 모르는 장치를 열라고 하면, 탐색을 한 번 돌린 뒤에 다시 본다.
///
/// 앱이 꺼져 있을 때 점프 목록에서 고른 경우다. 저장된 장치는 탐색 없이 바로 열리지만,
/// Tailscale 로만 보이고 연결한 적 없는 장치는 탐색이 끝나야 아는 장치가 된다.
fn discovers_first(admission: Result<(), Refusal>, has_finished_discovery: bool) -> bool {
    admission == Err(Refusal::Unknown) && !has_finished_discovery
}

async fn open_now_or_after_discovery(app: &AppHandle, id: &str) -> CommandResult<Opened> {
    let state = app.state::<AppState>();
    let admission = quick_connect::admitted_origin(app, id).map(|_| ());
    if discovers_first(admission, state.complete_report().is_some()) {
        commands::run_discovery(app, &state).await?;
    }
    quick_connect::open_from_outside(app, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer_registry::FailureReason;

    fn entry(id: &str, label: &str) -> QuickEntry {
        QuickEntry {
            id: id.to_string(),
            label: label.to_string(),
            os: None,
        }
    }

    #[test]
    fn unknown_device_waits_for_the_first_discovery_of_this_run() {
        assert!(discovers_first(Err(Refusal::Unknown), false));
    }

    #[test]
    fn device_missing_from_a_finished_discovery_is_not_searched_again() {
        assert!(!discovers_first(Err(Refusal::Unknown), true));
    }

    #[test]
    fn admitted_or_refused_for_good_requests_do_not_start_a_discovery() {
        for has_finished in [false, true] {
            assert!(!discovers_first(Ok(()), has_finished));
            assert!(!discovers_first(Err(Refusal::Malformed), has_finished));
            assert!(!discovers_first(
                Err(Refusal::NeedsConfirmation),
                has_finished
            ));
        }
    }

    #[test]
    fn list_window_is_left_closed_only_when_the_viewer_is_on_its_way() {
        assert!(!falls_back_to_launcher(&Ok(Opened::Started)));
    }

    #[test]
    fn list_window_comes_up_to_tell_why_the_device_could_not_be_reached() {
        // 창 없이 고른 장치다. 까닭은 실패 기록에 남아 있고, 그것을 보여 줄 수 있는 것은 목록 창뿐이다.
        for reason in [
            FailureReason::TailscaleOff,
            FailureReason::NameNotFound,
            FailureReason::NoAnswer,
            FailureReason::NotTailRemote,
            FailureReason::PageFailed,
        ] {
            assert!(
                falls_back_to_launcher(&Ok(Opened::Failed(reason))),
                "{reason:?}"
            );
        }
    }

    #[test]
    fn list_window_comes_up_when_the_request_itself_was_refused() {
        let refused: CommandResult<Opened> = Err(Refusal::Unknown.into());
        assert!(falls_back_to_launcher(&refused));
    }

    #[test]
    fn same_entries_are_not_reported_as_a_change() {
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let state = MenuState::default();
        assert!(state.entries().is_empty());

        assert!(state.replace_entries(vec![entry(DESK, "Desk")]));
        assert!(!state.replace_entries(vec![entry(DESK, "Desk")]));
        // 이름만 바뀌어도 메뉴는 다시 만들어야 한다.
        assert!(state.replace_entries(vec![entry(DESK, "책상")]));
        assert_eq!(state.entries(), vec![entry(DESK, "책상")]);
        assert!(state.replace_entries(Vec::new()));
        assert!(!state.replace_entries(Vec::new()));
    }

    #[test]
    fn first_list_of_a_run_counts_as_a_change_even_when_empty() {
        // 앞선 실행이 점프 목록에 남긴 항목을 지우려면 빈 목록도 한 번은 반영해야 한다.
        let state = MenuState::default();
        assert!(state.replace_entries(Vec::new()));
        assert!(state.entries().is_empty());
    }
}
