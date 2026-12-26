//! 숨긴 채로 만든 창을 화면에 보이는 판단과, 창의 열기를 실패로 끝내는 판단을 확인한다.

use super::super::hidden_window::FailurePlan;
use super::*;

const LAN: &str = "http://192.168.0.10:7444";
const LAN_WINDOW: &str = "viewer-b";

/// 첫 화면에 나갈 목록에서 장치, 단계, 까닭만 본다.
fn listed(registry: &ViewerRegistry) -> Vec<(String, ViewerPhase, Option<FailureReason>)> {
    registry
        .list()
        .into_iter()
        .map(|state| (state.id, state.phase, state.reason))
        .collect()
}

/// 다른 장치(LAN)의 창 하나를 화면에 보인 채로 등록한다.
fn show_lan_window(registry: &mut ViewerRegistry) {
    registry.insert_watched(LAN_WINDOW, LAN, None);
    registry.apply_report(LAN_WINDOW, report(ViewerPhase::Connected));
    registry.reveal(LAN_WINDOW).expect("처음 보이는 창");
}

/// `label` 창의 열기를 실패로 끝낸다. 까닭은 늘 「페이지를 불러오지 못함」이고 장치 이름은 「책상」이다.
fn fail(
    registry: &mut ViewerRegistry,
    label: &str,
    watch: u64,
    fault: WindowFault,
) -> Option<FailedWindow> {
    registry.fail_window(
        label,
        watch,
        fault,
        FailureReason::PageFailed,
        Some("책상".into()),
    )
}

#[test]
fn window_starts_out_hidden_and_is_shown_once_by_its_first_report() {
    let mut registry = ViewerRegistry::default();
    hidden(&mut registry, WINDOW);
    assert!(!registry.is_revealed(WINDOW));
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));

    let first = registry.reveal(WINDOW);

    assert_eq!(first, Some(ViewerPhase::Connecting));
    assert!(registry.is_revealed(WINDOW));
    // 같은 창을 두 번 보이지 않는다. 뒤에 뜬 문서의 보고는 창을 다시 앞으로 가져오지 않는다.
    assert_eq!(registry.reveal(WINDOW), None);
    assert!(registry.is_revealed(WINDOW));
}

#[test]
fn showing_a_window_tells_what_its_page_reported() {
    let mut registry = ViewerRegistry::default();
    hidden(&mut registry, WINDOW);
    // 호스트의 페이지가 자기 안내(권한 없음 등)를 실패로 띄우며 떴다. 그것도 호스트의 문서라 보인다.
    registry.apply_report(WINDOW, report(ViewerPhase::Failed));

    assert_eq!(registry.reveal(WINDOW), Some(ViewerPhase::Failed));
}

#[test]
fn window_the_registry_does_not_know_is_not_shown() {
    let mut registry = ViewerRegistry::default();

    assert_eq!(registry.reveal(WINDOW), None);
    assert!(!registry.is_revealed(WINDOW));
}

#[test]
fn showing_a_window_clears_the_failure_left_for_its_device() {
    let mut registry = ViewerRegistry::default();
    registry.record_failure(DESK, FailureReason::PageFailed, Some("책상".into()));
    registry.record_failure(LAN, FailureReason::NoAnswer, None);
    hidden(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));

    registry.reveal(WINDOW);

    // 다른 장치의 실패 기록은 그대로다. 실패 기록은 목록의 맨 뒤에 온다.
    assert_eq!(
        listed(&registry),
        [
            (DESK.to_string(), ViewerPhase::Connecting, None),
            (
                LAN.to_string(),
                ViewerPhase::Failed,
                Some(FailureReason::NoAnswer)
            ),
        ]
    );
    // 그 창을 닫으면 앞선 실패가 되살아나지 않는다.
    assert_eq!(registry.remove(WINDOW), Some(ViewerState::closed(DESK)));
}

#[test]
fn shown_windows_come_first_when_a_window_of_the_device_is_looked_up() {
    let mut registry = ViewerRegistry::default();
    // 이름으로는 숨은 창이 앞이다.
    hidden(&mut registry, WINDOW);
    shown(&mut registry, EXTRA);

    assert_eq!(registry.labels_shown_first(DESK), [EXTRA, WINDOW]);

    // 둘 다 보였으면 이름 순서 그대로다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.reveal(WINDOW);
    assert_eq!(registry.labels_shown_first(DESK), [WINDOW, EXTRA]);
    // 창 없는 기록과 다른 장치의 창은 넣지 않는다.
    registry.record_failure(DESK, FailureReason::NoAnswer, None);
    show_lan_window(&mut registry);
    assert_eq!(registry.labels_shown_first(DESK), [WINDOW, EXTRA]);
}

#[test]
fn failed_extra_window_records_nothing_while_another_window_of_the_device_is_shown() {
    let mut registry = ViewerRegistry::default();
    shown(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));
    // 호스트의 페이지가 연 추가 창이다. 그 페이지가 끝내 뜨지 않았다.
    let watch = hidden(&mut registry, EXTRA);

    let failed = fail(&mut registry, EXTRA, watch, WindowFault::NeverReported).expect("끝낸 창");

    assert!(!failed.plan.records);
    assert!(!failed.plan.was_revealed);
    assert_eq!(failed.plan.origin, DESK);
    // 장치의 줄은 보이는 창의 상태 그대로이고, 실패 기록은 없다.
    assert_eq!(failed.state.phase, ViewerPhase::Connected);
    assert_eq!(failed.state.reason, None);
    assert_eq!(
        listed(&registry),
        [(DESK.to_string(), ViewerPhase::Connected, None)]
    );
    assert_eq!(registry.labels_for(DESK), [WINDOW]);
    assert!(!registry.dismiss_failure(DESK));
}

#[test]
fn failed_only_window_leaves_a_failure_record_with_the_reason_and_the_device_name() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    // 엔진이 띄운 화면이 창의 제목을 바꿔 놓았다. 실패 기록에는 장치의 이름을 싣는다.
    registry.set_title(WINDOW, "desk.tail1234.ts.net");

    let failed = fail(&mut registry, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");

    assert!(failed.plan.records);
    assert!(!failed.plan.was_revealed);
    assert_eq!(failed.state.phase, ViewerPhase::Failed);
    assert_eq!(failed.state.reason, Some(FailureReason::PageFailed));
    assert_eq!(failed.state.title.as_deref(), Some("책상"));
    // 창의 기록은 여기서 지운다. 창이 닫혔다는 알림을 기다리지 않는다.
    assert_eq!(registry.origin_of(WINDOW), None);
    assert!(registry.labels_for(DESK).is_empty());
    assert_eq!(
        listed(&registry),
        [(
            DESK.to_string(),
            ViewerPhase::Failed,
            Some(FailureReason::PageFailed)
        )]
    );
}

#[test]
fn hidden_sibling_does_not_stand_in_for_a_shown_window() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    // 같은 장치의 다른 창도 아직 숨어 있다. 사용자가 보고 있는 창이 없으니 실패를 알려야 한다.
    hidden(&mut registry, EXTRA);

    let failed = fail(&mut registry, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");

    assert!(failed.plan.records);
    // 남은 창이 여는 중이라 장치의 줄은 그 창을 보인다. 실패 기록은 그 창도 끝난 뒤에 보인다.
    assert_eq!(failed.state.phase, ViewerPhase::Opening);
    assert!(registry.dismiss_failure(DESK));
}

#[test]
fn shown_window_of_another_device_does_not_make_a_window_an_extra_one() {
    let mut registry = ViewerRegistry::default();
    show_lan_window(&mut registry);
    let watch = hidden(&mut registry, WINDOW);

    let plan = registry.plan_window_failure(WINDOW, watch, WindowFault::NeverReported);

    assert_eq!(
        plan,
        Some(FailurePlan {
            origin: DESK.to_string(),
            records: true,
            was_revealed: false,
        })
    );
}

#[test]
fn window_whose_page_reported_in_the_meantime_is_not_given_up() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    // 기한의 판정과 창을 없애는 일 사이에 첫 보고가 왔고, 창은 이미 보였다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.reveal(WINDOW);

    assert_eq!(
        registry.plan_window_failure(WINDOW, watch, WindowFault::NeverReported),
        None
    );
    assert_eq!(
        fail(&mut registry, WINDOW, watch, WindowFault::NeverReported),
        None
    );

    assert_eq!(
        listed(&registry),
        [(DESK.to_string(), ViewerPhase::Connecting, None)]
    );
}

#[test]
fn document_without_the_shim_ends_a_shown_window_too() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));

    // 보이던 창이 새로 고침 끝에 엔진의 오류 화면이 됐다.
    let failed =
        fail(&mut registry, WINDOW, watch, WindowFault::ShimlessDocument).expect("끝낸 창");

    assert!(failed.plan.records);
    // 사용자가 보던 창이다. 목록 창이 그 자리를 이어받는다.
    assert!(failed.plan.was_revealed);
    assert_eq!(failed.state.reason, Some(FailureReason::PageFailed));
    assert_eq!(registry.origin_of(WINDOW), None);
}

#[test]
fn document_without_the_shim_ends_a_hidden_window_at_once() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);

    // 기한을 기다리지 않는다. 물음이 한 번도 돌지 않았다.
    let failed =
        fail(&mut registry, WINDOW, watch, WindowFault::ShimlessDocument).expect("끝낸 창");

    assert!(failed.plan.records);
    assert!(!failed.plan.was_revealed);
}

#[test]
fn window_whose_page_stopped_answering_can_be_ended() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let_it_die(&mut registry, watch);

    let failed = fail(&mut registry, WINDOW, watch, WindowFault::Unresponsive).expect("끝낸 창");

    // 사용자가 보던 창이 사라지고, 목록 화면이 까닭을 알린다.
    assert!(failed.plan.records);
    assert!(failed.plan.was_revealed);
    assert_eq!(failed.state.reason, Some(FailureReason::PageFailed));
}

#[test]
fn window_whose_page_answered_after_the_verdict_is_not_ended() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let_it_die(&mut registry, watch);

    // 판정과 창을 없애는 일 사이에 답이 왔다. 죽은 것이 아니라 오래 멈춰 있던 페이지다.
    registry.probe_answered(WINDOW, watch);

    assert_eq!(
        fail(&mut registry, WINDOW, watch, WindowFault::Unresponsive),
        None
    );
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
}

#[test]
fn window_that_ended_tells_whether_its_device_has_another_window() {
    let mut registry = ViewerRegistry::default();
    let first = hidden(&mut registry, WINDOW);
    let second = hidden(&mut registry, EXTRA);
    // 다른 장치의 창과 창 없는 기록은 이 장치의 창이 아니다.
    show_lan_window(&mut registry);
    registry.record_failure(DESK, FailureReason::NoAnswer, None);

    let failed = fail(&mut registry, WINDOW, first, WindowFault::NeverReported).expect("끝낸 창");
    let closed = registry.forget_closed(EXTRA, second).expect("등록된 창");

    assert!(failed.has_other_windows);
    assert!(!closed.has_other_windows);
}

#[test]
fn window_that_closed_tells_whether_its_device_has_another_window() {
    let mut registry = ViewerRegistry::default();
    let first = hidden(&mut registry, WINDOW);
    let second = shown(&mut registry, EXTRA);

    let closed = registry.forget_closed(WINDOW, first).expect("등록된 창");
    let failed =
        fail(&mut registry, EXTRA, second, WindowFault::ShimlessDocument).expect("끝낸 창");

    assert!(closed.has_other_windows);
    assert!(!failed.has_other_windows);
}

#[test]
fn early_report_shows_the_window_and_the_report_after_it_does_not_show_it_again() {
    let mut registry = ViewerRegistry::default();
    hidden(&mut registry, WINDOW);

    // shim 이 문서가 시작될 때 알린 것이다. 원본이 화면의 주사율을 재기 시작하기 전에 창이 보여야 한다.
    registry.apply_early_report(WINDOW, report(ViewerPhase::Connecting));
    assert_eq!(registry.reveal(WINDOW), Some(ViewerPhase::Connecting));

    // 문서를 다 읽은 뒤의 보고다. 실패를 알려도 창은 이미 보였다.
    registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert_eq!(registry.reveal(WINDOW), None);
    assert!(registry.is_revealed(WINDOW));
}

#[test]
fn failure_of_a_closed_window_cannot_end_the_window_that_reuses_its_name() {
    let mut registry = ViewerRegistry::default();
    let old = hidden(&mut registry, WINDOW);
    registry.remove(WINDOW);
    // 창 이름은 닫힌 것을 다시 쓴다. 앞선 창에 물은 답이 새 창이 생긴 뒤에야 왔다.
    let new = hidden(&mut registry, WINDOW);

    assert_eq!(
        fail(&mut registry, WINDOW, old, WindowFault::ShimlessDocument),
        None
    );

    assert_eq!(registry.watch_of(WINDOW), Some(new));
    assert_eq!(
        listed(&registry),
        [(DESK.to_string(), ViewerPhase::Opening, None)]
    );
}

#[test]
fn window_is_ended_only_once_and_its_late_report_is_ignored() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    fail(&mut registry, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");

    // 같은 창을 다른 길(기한, 로드가 끝났을 때의 물음)이 또 끝내려 한다.
    assert_eq!(
        fail(&mut registry, WINDOW, watch, WindowFault::ShimlessDocument),
        None
    );
    // 없애는 중인 창의 페이지가 늦게 보고했다. 기록에 없는 창이라 받지 않고, 보이지도 않는다.
    assert_eq!(
        registry.apply_report(WINDOW, report(ViewerPhase::Connecting)),
        None
    );
    assert_eq!(registry.reveal(WINDOW), None);

    assert_eq!(
        listed(&registry),
        [(
            DESK.to_string(),
            ViewerPhase::Failed,
            Some(FailureReason::PageFailed)
        )]
    );
}

#[test]
fn planning_a_failure_changes_nothing() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    let plan = registry.plan_window_failure(WINDOW, watch, WindowFault::ShimlessDocument);

    assert_eq!(
        plan,
        Some(FailurePlan {
            origin: DESK.to_string(),
            records: true,
            was_revealed: true,
        })
    );
    assert_eq!(registry.watch_of(WINDOW), Some(watch));
    assert_eq!(
        listed(&registry),
        [(DESK.to_string(), ViewerPhase::Connecting, None)]
    );
    // 끝낼 때의 판단은 미리 본 것과 같다.
    let failed =
        fail(&mut registry, WINDOW, watch, WindowFault::ShimlessDocument).expect("끝낸 창");
    assert_eq!(Some(failed.plan), plan);
}

#[test]
fn new_failure_replaces_the_record_of_an_earlier_one() {
    let mut registry = ViewerRegistry::default();
    registry.record_failure(DESK, FailureReason::NoAnswer, Some("옛 이름".into()));
    let watch = hidden(&mut registry, WINDOW);

    let failed = fail(&mut registry, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");

    assert_eq!(failed.state.reason, Some(FailureReason::PageFailed));
    assert_eq!(failed.state.title.as_deref(), Some("책상"));
    assert_eq!(registry.list().len(), 1);
}

#[test]
fn closed_window_is_forgotten_only_by_its_own_watch() {
    let mut registry = ViewerRegistry::default();
    let old = shown(&mut registry, WINDOW);

    assert_eq!(
        registry.remove_watched(WINDOW, old),
        Some(ViewerState::closed(DESK))
    );
    // 창이 닫혔다는 알림이 두 번 와도, 실패로 끝내면서 이미 지운 뒤에 와도 할 일이 없다.
    assert_eq!(registry.remove_watched(WINDOW, old), None);

    // 그 이름을 새 창이 다시 쓴 뒤에 앞선 창이 닫혔다는 알림이 왔다. 새 창의 기록을 지우면 안 된다.
    let new = hidden(&mut registry, WINDOW);
    assert_eq!(registry.remove_watched(WINDOW, old), None);
    assert_eq!(registry.watch_of(WINDOW), Some(new));
}

#[test]
fn closing_a_window_shows_what_is_left_of_its_device() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    shown(&mut registry, EXTRA);
    registry.apply_report(EXTRA, report(ViewerPhase::Connected));

    let left = registry.remove_watched(WINDOW, watch).expect("등록된 창");

    assert_eq!(left.phase, ViewerPhase::Connected);
    assert_eq!(registry.labels_for(DESK), [EXTRA]);
}

#[test]
fn closed_window_tells_whether_it_was_ever_shown() {
    let mut registry = ViewerRegistry::default();
    let never_shown = hidden(&mut registry, WINDOW);
    let was_shown = shown(&mut registry, EXTRA);

    let first = registry
        .forget_closed(WINDOW, never_shown)
        .expect("등록된 창");
    let second = registry.forget_closed(EXTRA, was_shown).expect("등록된 창");

    // 보인 적 없이 닫힌 창의 열기는 호스트의 문서를 보지 못하고 끝난 것이다.
    assert!(!first.was_revealed);
    assert_eq!(first.origin, DESK);
    // 남은 창이 장치의 줄을 잇는다.
    assert_eq!(first.state.phase, ViewerPhase::Connecting);
    assert!(second.was_revealed);
    assert_eq!(second.origin, DESK);
    assert_eq!(second.state, ViewerState::closed(DESK));
}

#[test]
fn closed_window_is_told_about_only_once_and_only_to_its_own_watch() {
    let mut registry = ViewerRegistry::default();
    let old = hidden(&mut registry, WINDOW);
    assert!(registry.forget_closed(WINDOW, old).is_some());

    // 실패로 끝내면서 이미 지운 뒤에 온 알림, 두 번 온 알림에는 알릴 것이 없다.
    assert_eq!(registry.forget_closed(WINDOW, old), None);
    // 그 이름을 새 창이 다시 쓴 뒤에 앞선 창이 닫혔다는 알림이 왔다.
    let new = hidden(&mut registry, WINDOW);
    assert_eq!(registry.forget_closed(WINDOW, old), None);
    assert_eq!(registry.watch_of(WINDOW), Some(new));
}

#[test]
fn close_request_marks_every_window_of_that_device_and_no_other() {
    let mut registry = ViewerRegistry::default();
    let first = shown(&mut registry, WINDOW);
    // 아직 만들고 있어서 닫을 창이 없는 것도 표시한다. 만드는 쪽이 다 만든 뒤에 보고 닫는다.
    let second = hidden(&mut registry, EXTRA);
    let other = registry.insert_watched(LAN_WINDOW, LAN, None);
    registry.record_failure(DESK, FailureReason::NoAnswer, None);
    assert!(!registry.is_closing(WINDOW, first));

    let closing = registry.begin_close(DESK);

    // 창 없는 기록은 닫을 창이 아니다.
    assert_eq!(closing, [WINDOW, EXTRA]);
    assert!(registry.is_closing(WINDOW, first));
    assert!(registry.is_closing(EXTRA, second));
    assert!(!registry.is_closing(LAN_WINDOW, other));
}

#[test]
fn window_being_closed_is_not_shown_by_a_report_that_comes_late() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    registry.begin_close(DESK);

    // 「연결 끊기」를 누른 뒤, 창이 닫히기 전에 그 페이지의 첫 보고가 도착했다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));

    assert_eq!(registry.reveal(WINDOW), None);
    assert!(!registry.is_revealed(WINDOW));
    assert!(registry.is_closing(WINDOW, watch));
}

#[test]
fn window_opened_after_the_close_request_is_not_closed_by_it() {
    let mut registry = ViewerRegistry::default();
    let old = hidden(&mut registry, WINDOW);
    registry.begin_close(DESK);
    registry.forget_closed(WINDOW, old);
    // 닫은 뒤에 다시 연결했다. 창 이름은 닫힌 것을 다시 쓴다.
    let new = hidden(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));

    assert!(!registry.is_closing(WINDOW, new));
    assert_eq!(registry.reveal(WINDOW), Some(ViewerPhase::Connecting));
    // 새 창을 닫기로 한 것은 그 창의 감시에게만 그렇게 답한다. 앞선 창을 맡았던 쪽이 늦게 물으면 아니다.
    registry.begin_close(DESK);
    assert!(registry.is_closing(WINDOW, new));
    assert!(!registry.is_closing(WINDOW, old));
}

#[test]
fn close_request_for_a_device_without_windows_marks_nothing() {
    let mut registry = ViewerRegistry::default();
    registry.record_failure(DESK, FailureReason::PageFailed, None);

    assert!(registry.begin_close(DESK).is_empty());

    // 닫기는 실패 기록을 건드리지 않는다. 그것은 길목이 지운다(`connect::close`).
    assert!(registry.dismiss_failure(DESK));
}
