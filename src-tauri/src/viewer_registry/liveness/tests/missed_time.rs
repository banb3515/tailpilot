//! 기계가 잠들었거나 앱이 멈춰 있던 시간은 창의 탓으로 세지 않는다.

use super::*;

/// 뚜껑을 덮어 둔 밤.
const A_NIGHT: Duration = Duration::from_secs(8 * 60 * 60);

#[test]
fn hidden_window_is_not_given_up_by_the_tick_that_comes_after_a_sleep() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    silent_ticks(&mut registry, watch, REVEAL_DEADLINE_PROBES - 1);

    // 기한의 물음 앞에서 기계가 잠들었다가 깼다.
    let verdict = tick_after(&mut registry, watch, A_NIGHT);

    assert_eq!(verdict, ProbeVerdict::Probe);
    // 잠든 시간만 빼고 센다. 깨어 있던 시간이 기한을 채우면 그때 포기한다.
    assert_eq!(tick(&mut registry, watch), ProbeVerdict::GiveUp);
}

#[test]
fn shown_window_gets_the_whole_wait_again_after_a_sleep() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES);

    // 잠들기 전의 물음에 답이 없던 것은 페이지가 죽어서인지 알 수 없다. 처음부터 다시 센다.
    let verdict = tick_after(&mut registry, watch, A_NIGHT);

    assert_eq!(verdict, ProbeVerdict::Probe);
    for _ in 1..MAX_UNANSWERED_PROBES {
        assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
    }
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
    // 깨어난 뒤에도 끝내 답이 없으면 죽은 페이지다.
    assert!(matches!(
        tick(&mut registry, watch),
        ProbeVerdict::Unresponsive { .. }
    ));
}

#[test]
fn machine_that_keeps_waking_and_sleeping_never_ends_a_window_by_itself() {
    for reveal in [false, true] {
        let mut registry = ViewerRegistry::default();
        let watch = if reveal {
            shown(&mut registry, WINDOW)
        } else {
            hidden(&mut registry, WINDOW)
        };

        for _ in 0..(REVEAL_DEADLINE_PROBES * 10) {
            let verdict = tick_after(&mut registry, watch, A_NIGHT);
            assert_eq!(verdict, ProbeVerdict::Probe, "보인 창: {reveal}");
        }
    }
}

#[test]
fn tick_that_is_only_a_little_late_is_counted() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    let a_little_late = PROBE_INTERVAL + Duration::from_secs(1);

    // 바쁜 기계에서 물음이 조금씩 늦는다고 기한이 끝없이 밀리면 그 줄이 「연결 중」에 멈춘다.
    for _ in 1..REVEAL_DEADLINE_PROBES {
        assert_eq!(
            tick_after(&mut registry, watch, a_little_late),
            ProbeVerdict::Probe
        );
    }

    assert_eq!(
        tick_after(&mut registry, watch, a_little_late),
        ProbeVerdict::GiveUp
    );
}

#[test]
fn tick_that_missed_a_whole_turn_is_not_counted() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    silent_ticks(&mut registry, watch, REVEAL_DEADLINE_PROBES - 1);

    assert_eq!(
        tick_after(&mut registry, watch, MISSED_TURN),
        ProbeVerdict::Probe
    );
    assert_eq!(
        tick_after(&mut registry, watch, MISSED_TURN - Duration::from_millis(1)),
        ProbeVerdict::GiveUp
    );
}

#[test]
fn window_is_not_blamed_while_the_ui_thread_has_not_taken_the_question() {
    for reveal in [false, true] {
        let mut registry = ViewerRegistry::default();
        let watch = if reveal {
            shown(&mut registry, WINDOW)
        } else {
            hidden(&mut registry, WINDOW)
        };
        silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES - 1);
        assert_eq!(
            registry.probe_tick(WINDOW, watch, PROBE_INTERVAL),
            ProbeVerdict::Probe
        );

        // 화면(UI) 스레드가 멈춰서 물음이 창에 가지 못했다. 페이지의 보고도 그 스레드로 오므로 같이 막혀 있다.
        for _ in 0..(REVEAL_DEADLINE_PROBES * 3) {
            assert_eq!(
                registry.probe_tick(WINDOW, watch, PROBE_INTERVAL),
                ProbeVerdict::Wait,
                "보인 창: {reveal}"
            );
        }

        // 스레드가 풀려 물음이 닿았다. 바로 다음 차례에 판정하지 않는다. 숨은 창은 멈추기 전까지 센 것을 잇는다.
        registry.probe_delivered(WINDOW, watch);
        let expected = if reveal {
            ProbeVerdict::Probe
        } else {
            ProbeVerdict::GiveUp
        };
        assert_eq!(tick(&mut registry, watch), expected, "보인 창: {reveal}");
    }
}

#[test]
fn window_that_is_already_shown_as_failed_stays_so_over_a_sleep() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let_it_die(&mut registry, watch);

    // 잠들었다 깬 것은 페이지가 답했다는 뜻이 아니다. 답이 와야 되돌아온다.
    assert_eq!(
        tick_after(&mut registry, watch, A_NIGHT),
        ProbeVerdict::Probe
    );

    assert_eq!(phase_of(&registry), ViewerPhase::Failed);
    assert!(registry.probe_answered(WINDOW, watch).is_some());
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
}
