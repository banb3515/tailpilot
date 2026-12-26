//! 데스크톱: 호스트의 문서가 뜨지 못한 Viewer 창을 없애고 목록 화면이 알리게 한다(`docs/ARCHITECTURE.md` 7절).
//!
//! 그 창에 떠 있는 것은 빈 화면이거나 웹 엔진이 스스로 그린 화면이다. 사용자에게 보일 것이 없으므로 창을
//! 없애고, 그 장치에 창 없는 실패 기록을 남긴다. 목록 화면이 그 기록을 읽어 까닭과 할 일을 자기 문구로 알린다.
//! 무엇을 남기고 무엇을 건드리지 않는지는 `viewer_registry/liveness/hidden_window.rs` 가 정한다.

use super::*;
use crate::hosts;
use crate::viewer_registry::{FailedWindow, FailureReason, WindowFault};

/// 실패한 창을 없애기 전에 목록 창에 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ListWindowStep {
    /// 그대로 둔다. 목록 창이 화면에 나와 있고, 실패한 창은 보인 적이 없다. 알림은 그 목록 화면에 뜬다.
    Leave,
    /// 화면에 나오게 한다(없으면 만든다). 다른 앱에서 포커스를 가져오지는 않는다.
    Show,
    /// 화면에 나오게 하고 앞으로 가져온다. 사용자가 보던 창이 사라진 자리를 목록 창이 잇는다.
    ShowAndFocus,
}

/// 실패한 창을 없애기 전에 목록 창에 할 일을 고른다.
///
/// 포커스는 실패한 창이 화면에 보인 적이 있을 때만 가져온다. 숨은 창은 길게는 20초 뒤에 실패하는데, 그때
/// 사용자는 다른 일을 하고 있을 수 있다.
pub(super) fn list_window_step(
    list_is_on_screen: bool,
    failed_was_visible: bool,
) -> ListWindowStep {
    match (failed_was_visible, list_is_on_screen) {
        (true, _) => ListWindowStep::ShowAndFocus,
        (false, true) => ListWindowStep::Leave,
        (false, false) => ListWindowStep::Show,
    }
}

/// `watch` 번 감시가 맡은 창의 열기를 실패로 끝낸다. 창을 끝냈으면 `true`.
///
/// 끝낼 것이 없으면(이미 닫혔다, 그사이 페이지가 보고해서 화면에 보였다, 다시 답했다) 아무것도 하지 않고
/// `false` 다.
/// 그 장치에 화면에 보인 다른 창이 있으면 이 창만 닫는다. 실패 기록을 남기지 않고 목록 창도 건드리지 않는다.
///
/// 목록 창을 만들 수 있으므로 화면(UI) 스레드에서 부르지 않는다. Windows 에서는 그 스레드에서 창을 만들면 멈출 수
/// 있다(`desktop_menu::open_launcher` 에 적은 까닭과 같다).
pub(super) fn fail_window(app: &AppHandle, label: &str, watch: u64, fault: WindowFault) -> bool {
    let state = app.state::<AppState>();
    // 목록 창부터 챙긴다. 이 창이 마지막 창일 수 있고, 창이 하나도 없어지면 앱이 끝나려 한다. 기록은 창을
    // 없애기 바로 앞에서 고친다. 창의 기록을 지우면 그 이름이 풀리는데, 창이 실제로 없어지기 전에 새 창이 그
    // 이름을 받으면 그 창을 만들지 못한다.
    let Some(plan) = state.viewers().plan_window_failure(label, watch, fault) else {
        return false;
    };
    if plan.records {
        prepare_list_window(app, plan.was_revealed);
    }
    let Some(failed) = record_window_failure(&state, label, watch, fault) else {
        return false;
    };
    // 미리 본 뒤에 그 장치의 다른 창이 닫혔으면 이제야 실패 기록을 남기게 된다. 그때도 목록 창부터 챙긴다.
    if failed.plan.records && !plan.records {
        prepare_list_window(app, failed.plan.was_revealed);
    }
    // 창이 닫혔다는 알림을 기다리지 않고 여기서 알린다. 창이 그 알림을 듣기 전에 실패했을 수도 있다.
    tell_state(app, &failed.state);
    log_failure(&failed, fault);
    destroy(app, label);
    true
}

/// `watch` 번 감시가 맡은 창의 기록을 실패로 고친다. 창은 건드리지 않는다. 끝낼 것이 없으면 `None`.
///
/// 실패 기록을 남기는 판단이면 장치의 이름을 실어 남긴다. 그 열기가 토큰을 꺼내 썼고 그 장치의 페이지가 아직
/// 보고하지 않았으면, 그 토큰을 다음 연결에 쓰게 되돌린다. 「다시 시도」가 코드를 또 묻지 않게 하려는 것이다.
/// 그 장치에 다른 창이 남았으면 되돌리지 않는다. 토큰 주소를 불러오는 중인 것이 그 창일 수 있다. 그 창도 끝내
/// 보고하지 못하면 마지막 창이 끝날 때 되돌아간다.
pub(super) fn record_window_failure(
    state: &AppState,
    label: &str,
    watch: u64,
    fault: WindowFault,
) -> Option<FailedWindow> {
    let origin = state.viewers().origin_of(label)?.to_string();
    // 이름을 찾는 일은 다른 잠금을 쥔다. 기록의 잠금을 쥔 채로 하지 않는다.
    let title = device_name(state, &origin);
    let failed =
        state
            .viewers()
            .fail_window(label, watch, fault, FailureReason::PageFailed, title)?;
    if !failed.has_other_windows {
        state.restore_token(&failed.plan.origin);
    }
    Some(failed)
}

/// 실패 알림을 보일 목록 창이 화면에 있게 한다.
fn prepare_list_window(app: &AppHandle, failed_was_visible: bool) {
    let list = app.get_webview_window(MAIN_LABEL);
    let step = list_window_step(list.as_ref().is_some_and(is_on_screen), failed_was_visible);
    match step {
        ListWindowStep::Leave => {}
        ListWindowStep::Show => crate::show_main_window_unfocused(app),
        ListWindowStep::ShowAndFocus => crate::show_main_window(app),
    }
}

/// 창이 화면에 나와 있는가. 숨겼거나 최소화한 창은 아니다. 읽지 못하면 나와 있지 않은 것으로 본다.
fn is_on_screen(window: &WebviewWindow) -> bool {
    window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
}

/// 실패 기록에 실을 장치의 이름. 첫 화면이 안내에 쓴다.
///
/// 창의 제목은 쓰지 않는다. 호스트의 문서나 엔진의 화면이 바꿔 놓았을 수 있다. 첫 화면이 아는 장치면 그 이름,
/// 저장만 돼 있으면 저장된 이름이다(`commands::open_request` 와 같은 순서). 둘 다 아니면 `None` 이고 첫 화면이
/// 목록의 이름이나 주소로 부른다.
pub(super) fn device_name(state: &AppState, origin: &str) -> Option<String> {
    if let Some(device) = state.known_device(origin) {
        return Some(device.name);
    }
    let addr = HostAddress::parse_origin(origin).ok()?;
    let saved = state.store().get(origin).cloned()?;
    Some(hosts::display_name(&saved, &addr))
}

fn log_failure(failed: &FailedWindow, fault: WindowFault) {
    // 장치의 이름과 주소는 기록에 남기지 않는다.
    if failed.plan.records {
        log::warn!("Viewer 창에 호스트의 페이지가 뜨지 못해 창을 닫고 연결 실패로 알림: {fault:?}");
    } else {
        log::warn!(
            "Viewer 창에 호스트의 페이지가 뜨지 못함. 그 장치에 보이는 다른 창이 있어 이 창만 닫음: {fault:?}"
        );
    }
}

/// 창을 없앤다. 닫아도 되는지 페이지에 묻지 않는다. 그 페이지는 호스트의 것이 아니다.
fn destroy(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(err) = window.destroy() {
        log::warn!("실패한 Viewer 창을 없애지 못함: {err}");
    }
}
