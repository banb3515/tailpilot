//! 데스크톱: Viewer 창의 페이지에 「shim 이 든 문서가 떠 있는가」를 묻는 일(`docs/ARCHITECTURE.md` 7절의
//! 「페이지 감시」).
//!
//! 두 자리에서 묻는다.
//! - 창마다 정해 둔 간격으로 묻는다([`watch_page`]). 숨긴 창이 기한까지 보고하지 않았는지, 보인 창의 페이지가
//!   답하지 않게 됐는지, 끝 알림 없이 다른 문서로 바뀌었는지를 이것으로 안다.
//! - 호스트의 주소로 로드가 끝났을 때 한 번 묻는다([`page_finished`]). 방금 뜬 것이 호스트의 문서가 아니면
//!   기한을 기다리지 않고 그 창을 끝낸다.
//!
//! 무엇을 어떻게 판정하는지는 `viewer_registry/liveness.rs` 가 정한다.

use std::time::SystemTime;

use super::failure::fail_window;
use super::*;
use crate::viewer_registry::{
    PROBE_INTERVAL, PROBE_SCRIPT, ProbeVerdict, ViewerState, WindowFault, is_alive_answer,
    is_shimless_answer,
};

/// 이 창에 등록된 호스트의 페이지가 다 떴다(`host_page_finished`). 화면(UI) 스레드에서 불린다.
///
/// 창에 [`PROBE_SCRIPT`] 를 묻는다. 답이 정확히 0 이면 shim 이 없는 문서(엔진의 오류 화면, HTML 이 아닌 답)가
/// 뜬 것이므로 그 창의 열기를 실패로 끝낸다. 숨긴 창이든 화면에 보인 창이든 같다. 그 밖의 답과 답이 없는 것은
/// 무시한다. 호스트의 문서가 그대로 떠 있는데 오는 끝 알림(받지 않은 드롭, 내려받기로 바뀐 이동)은 1 로 답한다.
///
/// 로드가 시작됐을 때나 문서가 바뀐 직후에는 묻지 않는다. 새 문서에 shim 이 아직 들어가지 않았을 수 있다.
pub fn page_finished(webview: &Webview) {
    let label = webview.label().to_string();
    // 답은 나중에 온다. 그사이 이 창이 닫히고 같은 이름의 새 창이 생겨도 그 창을 끝내지 않게 번호로 가린다.
    let Some(watch) = webview.state::<AppState>().viewers().watch_of(&label) else {
        return;
    };
    let app = webview.app_handle().clone();
    let asked = webview.eval_with_callback(PROBE_SCRIPT, move |answer| {
        if let Some(fault) = finished_page_fault(&answer) {
            end_window(&app, &label, watch, fault);
        }
    });
    if let Err(err) = asked {
        log::debug!("Viewer 의 페이지에 묻지 못함: {err}");
    }
}

/// 로드가 끝난 페이지에 물은 답이 그 창을 끝낼 까닭이면 그 까닭.
///
/// 정확히 0 일 때뿐이고, shim 이 없는 문서가 떠 있다는 뜻이다. 1 은 호스트의 문서가 떠 있는 것이다. 그 밖의 답과
/// 빈 답은 문서가 아직 없거나 엔진이 답하지 못한 것이라 아무것도 판단하지 않는다.
pub(super) fn finished_page_fault(answer: &str) -> Option<WindowFault> {
    is_shimless_answer(answer).then_some(WindowFault::ShimlessDocument)
}

/// 호스트의 문서가 아닌 것이 뜬 창을 끝낸다. 답은 화면(UI) 스레드로 오고, 창을 끝내는 일은 그 스레드에서 하지
/// 않는다(목록 창을 만들 수 있다).
fn end_window(app: &AppHandle, label: &str, watch: u64, fault: WindowFault) {
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        fail_window(&app, &label, watch, fault);
    });
}

/// 방금 만든 창의 페이지를 지켜본다. 창이 닫히면 스스로 끝난다.
///
/// shim 은 상태가 바뀔 때만 보고하므로, 페이지를 그리던 프로세스가 죽거나 호스트의 문서가 끝내 뜨지 않으면
/// 셸이 알 길이 없다. 그래서 [`PROBE_INTERVAL`] 마다 창에 묻는다. `watch` 는 창을 등록할 때 받은 번호다.
///
/// 한 차례가 끝난 뒤에 다음 차례를 기다리므로, 놓친 차례가 한꺼번에 몰려오지 않는다. 앞선 차례에서 얼마나
/// 지났는지는 벽시계로 잰다. 기계가 잠든 시간을 [`std::time::Instant`] 는 macOS 와 Linux 에서 빼고 Windows 에서는
/// 넣는다. 벽시계는 어디서나 넣는다.
pub(super) fn watch_page(app: &AppHandle, label: &str, watch: u64) {
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        let mut last_tick = SystemTime::now();
        loop {
            tokio::time::sleep(PROBE_INTERVAL).await;
            let now = SystemTime::now();
            let waited = time_between_ticks(last_tick, now);
            last_tick = now;
            if !probe_page(&app, &label, watch, waited) {
                return;
            }
        }
    });
}

/// 앞선 차례에서 이번 차례까지 지난 시간. 그 사이에 시계가 뒤로 갔으면 알 수 없으므로 한없이 긴 것으로 친다.
/// 그 차례는 놓친 것으로 치고 세지 않는다.
pub(super) fn time_between_ticks(last_tick: SystemTime, now: SystemTime) -> Duration {
    now.duration_since(last_tick).unwrap_or(Duration::MAX)
}

/// 감시의 한 차례: 지난 물음들을 판정하고 창에 다시 묻는다. 감시를 이어 가면 `true`.
/// `waited` 는 앞선 차례에서 지난 시간이다.
fn probe_page(app: &AppHandle, label: &str, watch: u64, waited: Duration) -> bool {
    let verdict = app
        .state::<AppState>()
        .viewers()
        .probe_tick(label, watch, waited);
    match verdict {
        ProbeVerdict::Stop => return false,
        ProbeVerdict::Wait => return true,
        ProbeVerdict::Probe => {}
        ProbeVerdict::GiveUp => {
            // 판정과 창을 없애는 일 사이에 보고가 와서 창이 보였으면 끝나지 않는다. 그때는 감시를 잇는다.
            if fail_window(app, label, watch, WindowFault::NeverReported) {
                return false;
            }
        }
        ProbeVerdict::Unresponsive {
            state,
            leave_fullscreen: leaves,
        } => match unresponsive_page_fault(cfg!(windows)) {
            // 위와 같다. 그사이 페이지가 다시 답했으면 끝나지 않고, 감시를 잇는다.
            Some(fault) if fail_window(app, label, watch, fault) => return false,
            Some(_) => {}
            None => announce_unresponsive(app, label, &state, leaves),
        },
    }
    ask_page(app, label, watch)
}

/// 화면에 보인 창의 페이지가 답하지 않게 됐을 때, 그 창을 끝낼 까닭이면 그 까닭. `None` 이면 창을 그대로 두고
/// 첫 화면에 실패로만 알린다.
///
/// Windows 의 WebView2 는 페이지를 그리던 프로세스가 죽으면 그 자리에 자기 화면을 그린다. 사용자 앞에 엔진의
/// 화면을 두지 않으려고 창을 끝낸다. 스크립트가 그만큼 오래 멈춰 있는 페이지도 밖에서는 같아 보여서 같이
/// 끝난다. macOS 의 WKWebView 는 아무것도 그리지 않으므로 되돌아올 수 있게 둔다.
pub(super) fn unresponsive_page_fault(is_windows: bool) -> Option<WindowFault> {
    is_windows.then_some(WindowFault::Unresponsive)
}

/// 페이지가 답하지 않게 된 창을 첫 화면에 실패로 알리고, 전체 화면이면 꺼낸다. 창은 그대로 둔다.
fn announce_unresponsive(app: &AppHandle, label: &str, state: &ViewerState, leaves: bool) {
    // 장치의 이름과 주소는 기록에 남기지 않는다.
    log::warn!("Viewer 의 페이지가 답하지 않아 연결 실패로 표시함");
    tell_state(app, state);
    if !leaves {
        return;
    }
    if let Some(window) = app.get_webview_window(label) {
        leave_fullscreen(window.as_ref());
    }
}

/// 화면(UI) 스레드에 물음을 맡긴다. 창이 없으면 `false`.
///
/// 그 스레드가 멈춰 있으면 물음이 창에 닿지 못한다. 그동안을 답이 없던 것으로 세지 않으려고, 닿은 때를 따로
/// 적는다([`put_question`]).
fn ask_page(app: &AppHandle, label: &str, watch: u64) -> bool {
    let Some(window) = app.get_webview_window(label) else {
        // 창은 없는데 기록이 남아 있으면 닫혔다는 알림을 놓친 것이다. 그대로 두면 그 장치의 줄이 「연결 중」에
        // 멈춘다. 여기서 지운다. 알림을 이미 들었으면 아무 일도 없다.
        handle_destroyed(app, label, watch);
        return false;
    };
    let page = window.clone();
    if let Err(err) = window.run_on_main_thread(move || put_question(&page, watch)) {
        log::debug!("Viewer 의 페이지에 묻는 일을 맡기지 못함: {err}");
    }
    true
}

/// 창에 묻는다. 화면(UI) 스레드에서 돈다.
fn put_question(window: &WebviewWindow, watch: u64) {
    let app = window.app_handle().clone();
    let label = window.label().to_string();
    let question = app
        .state::<AppState>()
        .viewers()
        .probe_delivered(&label, watch);
    let Some(question) = question else {
        return;
    };
    let asked = window.eval_with_callback(question.script, move |answer| {
        hear_answer(&app, &label, watch, question.number, &answer);
    });
    if let Err(err) = asked {
        log::debug!("Viewer 의 페이지에 묻지 못함: {err}");
    }
}

/// `number` 번 물음의 답이 왔다. 1 이면 그 창이 살아 있다고 적고, 두 번 잇달아 0 이면 그 창을 끝낸다. 그 밖의
/// 답은 답이 없는 것과 같다.
fn hear_answer(app: &AppHandle, label: &str, watch: u64, number: u64, answer: &str) {
    if is_alive_answer(answer) {
        note_page_alive(app, label, watch);
        return;
    }
    if !is_shimless_answer(answer) {
        return;
    }
    let is_over = app
        .state::<AppState>()
        .viewers()
        .probe_found_no_shim(label, watch, number);
    if is_over {
        end_window(app, label, watch, WindowFault::ShimlessDocument);
    }
}

/// 창이 물음에 답했다. 답이 없는 창으로 보이던 중이었으면 첫 화면에 되돌아온 상태를 알린다.
fn note_page_alive(app: &AppHandle, label: &str, watch: u64) {
    let recovered = app
        .state::<AppState>()
        .viewers()
        .probe_answered(label, watch);
    if let Some(state) = recovered {
        tell_state(app, &state);
    }
}
