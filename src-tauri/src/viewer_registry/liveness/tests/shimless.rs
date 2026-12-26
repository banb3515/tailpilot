//! 정해 둔 간격의 물음에 「shim 이 없는 문서가 떠 있다」(0)고 두 번 잇달아 답한 창은 끝낸다.

use super::super::super::PROBE_SCRIPT;
use super::*;

/// 제때 온 한 차례를 돌리고, 그 물음의 번호를 돌려준다.
fn ask(registry: &mut ViewerRegistry, watch: u64) -> u64 {
    registry.probe_tick(WINDOW, watch, PROBE_INTERVAL);
    registry
        .probe_delivered(WINDOW, watch)
        .expect("지켜보는 창")
        .number
}

/// 한 차례를 돌리고 그 물음에 0 으로 답한다. 창을 끝낼 답이었으면 `true`.
fn ask_and_find_no_shim(registry: &mut ViewerRegistry, watch: u64) -> bool {
    let number = ask(registry, watch);
    registry.probe_found_no_shim(WINDOW, watch, number)
}

#[test]
fn window_is_ended_when_two_probes_in_a_row_find_no_shim() {
    // 숨어 있는 창도 화면에 보인 창도 같다.
    for reveal in [false, true] {
        let mut registry = ViewerRegistry::default();
        let watch = if reveal {
            shown(&mut registry, WINDOW)
        } else {
            hidden(&mut registry, WINDOW)
        };

        assert!(
            !ask_and_find_no_shim(&mut registry, watch),
            "보인 창: {reveal}"
        );
        assert!(
            ask_and_find_no_shim(&mut registry, watch),
            "보인 창: {reveal}"
        );
    }
}

#[test]
fn one_probe_that_falls_between_two_documents_does_not_end_the_window() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    // 새로 고칠 때마다 물음이 두 문서 사이에 떨어졌다. 그다음 물음에는 호스트의 문서가 답한다.
    for _ in 0..10 {
        assert!(!ask_and_find_no_shim(&mut registry, watch));
        ask(&mut registry, watch);
        registry.probe_answered(WINDOW, watch);
    }
}

#[test]
fn report_between_two_probes_that_find_no_shim_keeps_the_window() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    assert!(!ask_and_find_no_shim(&mut registry, watch));

    // 그 사이에 호스트의 새 문서가 떠서 보고했다. 앞의 0 은 지난 일이다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));

    assert!(!ask_and_find_no_shim(&mut registry, watch));
}

#[test]
fn probe_without_an_answer_breaks_the_row() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    assert!(!ask_and_find_no_shim(&mut registry, watch));

    // 문서가 아직 없거나 엔진이 답하지 못한 물음이 끼었다.
    ask(&mut registry, watch);

    assert!(!ask_and_find_no_shim(&mut registry, watch));
}

#[test]
fn answers_that_were_held_up_and_come_together_count_as_one_moment() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let first = ask(&mut registry, watch);
    let second = ask(&mut registry, watch);

    // 엔진이 밀린 물음 둘에 한꺼번에 답했다. 둘 다 같은 순간의 문서를 본 것이다.
    assert!(!registry.probe_found_no_shim(WINDOW, watch, first));
    assert!(!registry.probe_found_no_shim(WINDOW, watch, second));
}

#[test]
fn time_that_was_missed_breaks_the_row() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    assert!(!ask_and_find_no_shim(&mut registry, watch));

    // 잠들었다 깼다. 깬 뒤의 첫 물음이 다시 두 문서 사이에 떨어질 수 있다.
    registry.probe_tick(WINDOW, watch, MISSED_TURN);
    let after_waking = registry
        .probe_delivered(WINDOW, watch)
        .expect("지켜보는 창")
        .number;

    assert!(!registry.probe_found_no_shim(WINDOW, watch, after_waking));
    assert!(ask_and_find_no_shim(&mut registry, watch));
}

#[test]
fn answer_to_the_watch_of_a_closed_window_ends_nothing() {
    let mut registry = ViewerRegistry::default();
    let old = shown(&mut registry, WINDOW);
    assert!(!ask_and_find_no_shim(&mut registry, old));
    let number = ask(&mut registry, old);
    registry.remove(WINDOW);
    // 창 이름은 닫힌 것을 다시 쓴다.
    let new = shown(&mut registry, WINDOW);

    assert!(!registry.probe_found_no_shim(WINDOW, old, number));
    assert_eq!(registry.probe_delivered(WINDOW, old), None);
    assert!(!ask_and_find_no_shim(&mut registry, new));
}

#[test]
fn blank_document_a_new_window_starts_with_is_not_mistaken_for_an_error_page() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);

    // 페이지를 늦게 주는 호스트를 기다리는 동안 숨은 창에는 빈 문서가 떠 있다. 그 문서는 0 으로 답하지 않는다.
    // 0 이면 기한(20초)을 채우지 못하고 두 번째 물음에 끝난다.
    registry.probe_tick(WINDOW, watch, PROBE_INTERVAL);
    let while_hidden = registry.probe_delivered(WINDOW, watch).expect("물음");
    assert_eq!(while_hidden.script, HIDDEN_PROBE_SCRIPT);
    assert!(while_hidden.script.contains("about:blank"));

    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.reveal(WINDOW).expect("처음 보이는 창");
    registry.probe_tick(WINDOW, watch, PROBE_INTERVAL);

    // 화면에 보인 창이 빈 문서가 됐으면 호스트의 것이 아니다. 가리지 않고 묻는다.
    let question = registry.probe_delivered(WINDOW, watch).expect("물음");
    assert_eq!(question.script, PROBE_SCRIPT);
}
