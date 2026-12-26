//! 페이지 감시의 판단을 확인한다: 숨긴 창의 기한, 답이 없는 창, 전체 화면에서 꺼내기.
//! 창을 화면에 보이는 판단과 창의 열기를 실패로 끝내는 판단은 `tests/hidden_window.rs` 에, 지나가 버린 시간을
//! 세지 않는 규칙은 `tests/missed_time.rs` 에, 「0」 답을 세는 규칙은 `tests/shimless.rs` 에 있다.

use super::super::{FailureReason, ViewerReport};
use super::*;

mod hidden_window;
mod missed_time;
mod shimless;

const WINDOW: &str = "viewer-a";
const EXTRA: &str = "viewer-a-1";
const DESK: &str = "https://desk.tail1234.ts.net:7443";
// 페이지를 늦게 주는 호스트도 실패로 보이면 안 된다. 기다리는 시간을 줄이다가 이 선을 넘으면 컴파일되지 않는다.
const SLOW_HOST: Duration = Duration::from_secs(15);
const _: () =
    assert!(PROBE_INTERVAL.as_secs() * (MAX_UNANSWERED_PROBES as u64 + 1) > SLOW_HOST.as_secs());
// 숨긴 창이 첫 보고를 기다리는 시간도 같은 선을 넘는다.
const _: () =
    assert!(PROBE_INTERVAL.as_secs() * REVEAL_DEADLINE_PROBES as u64 > SLOW_HOST.as_secs());

fn report(phase: ViewerPhase) -> ViewerReport {
    ViewerReport {
        phase,
        title: None,
        codec: None,
        width: None,
        height: None,
        fps: None,
    }
}

/// 숨긴 채로 만든 창 하나를 등록한다. 그 페이지는 아직 보고하지 않았다.
fn hidden(registry: &mut ViewerRegistry, label: &str) -> u64 {
    registry.insert_watched(label, DESK, Some("책상".into()))
}

/// 페이지가 「연결 중」을 보고해서 화면에 보인 창 하나를 등록한다.
fn shown(registry: &mut ViewerRegistry, label: &str) -> u64 {
    let watch = hidden(registry, label);
    registry.apply_report(label, report(ViewerPhase::Connecting));
    registry.reveal(label).expect("처음 보이는 창");
    watch
}

/// 제때 온 감시의 한 차례. 물음은 바로 화면(UI) 스레드에 닿고, 답은 아직 없다.
fn tick(registry: &mut ViewerRegistry, watch: u64) -> ProbeVerdict {
    tick_after(registry, watch, PROBE_INTERVAL)
}

/// 앞선 차례에서 `waited` 만에 온 감시의 한 차례.
fn tick_after(registry: &mut ViewerRegistry, watch: u64, waited: Duration) -> ProbeVerdict {
    let verdict = registry.probe_tick(WINDOW, watch, waited);
    registry.probe_delivered(WINDOW, watch);
    verdict
}

/// 답 없이 물음만 `times` 번 지나가게 하고 마지막 판정을 돌려준다.
fn silent_ticks(registry: &mut ViewerRegistry, watch: u64, times: u32) -> ProbeVerdict {
    let mut last = ProbeVerdict::Stop;
    for _ in 0..times {
        last = tick(registry, watch);
    }
    last
}

/// 답이 없는 창으로 판정될 때까지 물음을 흘려보내고 그 판정을 돌려준다.
fn let_it_die(registry: &mut ViewerRegistry, watch: u64) -> ProbeVerdict {
    silent_ticks(registry, watch, MAX_UNANSWERED_PROBES + 1)
}

fn phase_of(registry: &ViewerRegistry) -> ViewerPhase {
    registry.aggregate(DESK).expect("열린 창").phase
}

#[test]
fn hidden_window_whose_page_never_reports_is_given_up_at_the_fourth_probe() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);

    // 기한 전에는 묻기만 한다. 그동안 장치의 줄은 여는 중이다.
    for _ in 1..REVEAL_DEADLINE_PROBES {
        assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
    }
    assert_eq!(phase_of(&registry), ViewerPhase::Opening);

    let verdict = tick(&mut registry, watch);

    assert_eq!(verdict, ProbeVerdict::GiveUp);
    assert_eq!(REVEAL_DEADLINE_PROBES, 4);
    // 판정만으로는 기록이 바뀌지 않는다. 창을 없애는 쪽이 실패 기록으로 바꾼다.
    assert_eq!(phase_of(&registry), ViewerPhase::Opening);
}

#[test]
fn hidden_window_is_given_up_even_when_its_page_answers_every_probe() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);

    // shim 이 든 문서가 떠서 물음에는 답하지만 다 읽지 못해 보고하지 못하는 페이지다.
    for _ in 1..REVEAL_DEADLINE_PROBES {
        assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
        assert_eq!(registry.probe_answered(WINDOW, watch), None);
    }

    assert_eq!(tick(&mut registry, watch), ProbeVerdict::GiveUp);
}

#[test]
fn window_that_was_shown_is_never_given_up() {
    // 물음마다 답하는 창.
    let mut answering = ViewerRegistry::default();
    let watch = shown(&mut answering, WINDOW);
    for _ in 0..(REVEAL_DEADLINE_PROBES * 3) {
        assert_eq!(tick(&mut answering, watch), ProbeVerdict::Probe);
        answering.probe_answered(WINDOW, watch);
    }

    // 답하지 않게 된 창. 보인 창은 포기하지 않고 「답이 없는 창」으로 남긴다.
    let mut silent = ViewerRegistry::default();
    let watch = shown(&mut silent, WINDOW);
    for _ in 0..(REVEAL_DEADLINE_PROBES * 3) {
        assert_ne!(tick(&mut silent, watch), ProbeVerdict::GiveUp);
    }
    assert_eq!(phase_of(&silent), ViewerPhase::Failed);
}

#[test]
fn window_shown_just_before_the_deadline_is_kept() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    silent_ticks(&mut registry, watch, REVEAL_DEADLINE_PROBES - 1);

    // 15초를 넘겨 페이지를 준 호스트다. 기한의 물음 전에 보고가 왔다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.reveal(WINDOW).expect("처음 보이는 창");

    assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
}

#[test]
fn window_shown_right_after_the_deadline_verdict_is_watched_on() {
    let mut registry = ViewerRegistry::default();
    let watch = hidden(&mut registry, WINDOW);
    assert_eq!(
        silent_ticks(&mut registry, watch, REVEAL_DEADLINE_PROBES),
        ProbeVerdict::GiveUp
    );

    // 판정과 창을 없애는 일 사이에 보고가 끼어들었다. 창은 남고, 감시는 그 창을 보통 창으로 이어서 본다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.reveal(WINDOW).expect("처음 보이는 창");

    assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
}

#[test]
fn shown_window_whose_page_never_answers_is_shown_as_failed() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    // 정해 둔 횟수만큼은 묻기만 한다. 그동안은 마지막으로 보고된 상태다.
    for _ in 0..MAX_UNANSWERED_PROBES {
        assert_eq!(tick(&mut registry, watch), ProbeVerdict::Probe);
    }
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);

    let verdict = tick(&mut registry, watch);

    let ProbeVerdict::Unresponsive { state, .. } = verdict else {
        panic!("답이 없는 창으로 판정해야 한다: {verdict:?}");
    };
    assert_eq!(state.phase, ViewerPhase::Failed);
    assert_eq!(state.id, DESK);
    assert_eq!(state.title.as_deref(), Some("책상"), "제목은 남긴다");
    // 창이 남아 있는 실패다. 까닭은 창 없는 실패 기록에만 실린다.
    assert_eq!(state.reason, None);
    assert_eq!(phase_of(&registry), ViewerPhase::Failed);
    assert_eq!(registry.list()[0].phase, ViewerPhase::Failed);
}

#[test]
fn window_that_stops_answering_in_the_middle_of_a_session_is_shown_as_failed() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let mut connected = report(ViewerPhase::Connected);
    connected.codec = Some("H264".into());
    connected.fps = Some(60);
    registry.apply_report(WINDOW, connected);

    let verdict = let_it_die(&mut registry, watch);

    let ProbeVerdict::Unresponsive { state, .. } = verdict else {
        panic!("답이 없는 창으로 판정해야 한다: {verdict:?}");
    };
    assert_eq!(state.phase, ViewerPhase::Failed);
    // 죽은 페이지의 스트림 정보는 보이지 않는다.
    assert_eq!(state.codec, None);
    assert_eq!(state.fps, None);
}

#[test]
fn unresponsive_window_is_announced_once_and_still_probed() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let_it_die(&mut registry, watch);

    // 되살아났는지 알려면 계속 물어야 한다. 같은 판정을 되풀이해 알리지는 않는다.
    assert_eq!(silent_ticks(&mut registry, watch, 5), ProbeVerdict::Probe);
    assert_eq!(phase_of(&registry), ViewerPhase::Failed);
}

#[test]
fn answer_starts_the_count_again() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    for _ in 0..10 {
        silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES);
        assert_eq!(registry.probe_answered(WINDOW, watch), None);
    }

    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
}

#[test]
fn report_from_the_page_counts_as_an_answer() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    for _ in 0..10 {
        silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES);
        registry.apply_report(WINDOW, report(ViewerPhase::Auth));
    }

    assert_eq!(phase_of(&registry), ViewerPhase::Auth);
}

#[test]
fn page_that_answers_again_gets_its_last_reported_state_back() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let mut connected = report(ViewerPhase::Connected);
    connected.codec = Some("H264".into());
    registry.apply_report(WINDOW, connected);
    let_it_die(&mut registry, watch);

    // 죽은 것이 아니라 오래 멈춰 있던 페이지다. shim 은 같은 상태를 다시 보고하지 않으므로 기록에서 되살린다.
    let back = registry.probe_answered(WINDOW, watch).expect("되돌아옴");

    assert_eq!(back.phase, ViewerPhase::Connected);
    assert_eq!(back.codec.as_deref(), Some("H264"));
    assert_eq!(phase_of(&registry), ViewerPhase::Connected);
    // 그 뒤의 답은 알릴 것이 없다.
    assert_eq!(registry.probe_answered(WINDOW, watch), None);
}

#[test]
fn new_document_that_reports_replaces_the_failure() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    let_it_die(&mut registry, watch);

    // 오류 화면에서 새로 고쳐 호스트의 문서가 다시 떴다.
    let outcome = registry
        .apply_report(WINDOW, report(ViewerPhase::Connecting))
        .expect("등록된 창");

    assert_eq!(outcome.state.phase, ViewerPhase::Connecting);
    // 다시 죽으면 다시 알린다.
    assert!(matches!(
        let_it_die(&mut registry, watch),
        ProbeVerdict::Unresponsive { .. }
    ));
}

#[test]
fn watch_ends_with_its_window() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.remove(WINDOW);

    assert_eq!(tick(&mut registry, watch), ProbeVerdict::Stop);
    assert_eq!(registry.probe_answered(WINDOW, watch), None);
    assert_eq!(registry.watch_of(WINDOW), None);
}

#[test]
fn every_window_gets_a_watch_of_its_own() {
    let mut registry = ViewerRegistry::default();

    let first = hidden(&mut registry, WINDOW);
    let second = hidden(&mut registry, EXTRA);

    assert_ne!(first, second);
    assert_eq!(registry.watch_of(WINDOW), Some(first));
    assert_eq!(registry.watch_of(EXTRA), Some(second));
    // 등록하자마자 그 장치의 줄에 여는 중으로 나온다.
    assert_eq!(phase_of(&registry), ViewerPhase::Opening);
    assert_eq!(registry.labels_for(DESK), [WINDOW, EXTRA]);
}

#[test]
fn watch_of_a_closed_window_cannot_touch_the_window_that_reuses_its_name() {
    let mut registry = ViewerRegistry::default();
    let old = shown(&mut registry, WINDOW);
    registry.remove(WINDOW);
    // 창 이름은 닫힌 것을 다시 쓴다.
    let new = shown(&mut registry, WINDOW);
    assert_ne!(old, new);

    // 앞선 창의 감시가 아직 한 번 더 돌았다. 새 창의 횟수를 늘리면 두 감시가 같이 세어 일찍 판정한다.
    assert_eq!(tick(&mut registry, old), ProbeVerdict::Stop);
    silent_ticks(&mut registry, new, MAX_UNANSWERED_PROBES);
    assert_eq!(tick(&mut registry, old), ProbeVerdict::Stop);
    assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
    // 앞선 감시가 받은 늦은 답도 새 창의 답이 아니다.
    assert_eq!(registry.probe_answered(WINDOW, old), None);
    assert!(matches!(
        tick(&mut registry, new),
        ProbeVerdict::Unresponsive { .. }
    ));
}

#[test]
fn watch_of_a_closed_window_cannot_give_up_the_hidden_window_that_reuses_its_name() {
    let mut registry = ViewerRegistry::default();
    let old = hidden(&mut registry, WINDOW);
    silent_ticks(&mut registry, old, REVEAL_DEADLINE_PROBES - 1);
    registry.remove(WINDOW);
    let new = hidden(&mut registry, WINDOW);

    // 앞선 창의 감시가 기한의 물음을 돌았다. 방금 만든 새 창을 포기하면 안 된다.
    assert_eq!(tick(&mut registry, old), ProbeVerdict::Stop);

    assert_eq!(tick(&mut registry, new), ProbeVerdict::Probe);
}

#[test]
fn device_shows_its_live_window_rather_than_the_dead_one() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.insert(EXTRA, DESK, None);
    registry.apply_report(EXTRA, report(ViewerPhase::Connected));

    let verdict = let_it_die(&mut registry, watch);

    // 죽은 창은 `failed` 로 치고, 장치의 줄에는 가장 앞선 창이 보인다.
    let ProbeVerdict::Unresponsive { state, .. } = verdict else {
        panic!("답이 없는 창으로 판정해야 한다: {verdict:?}");
    };
    assert_eq!(state.phase, ViewerPhase::Connected);
}

#[test]
fn fullscreen_window_leaves_fullscreen_when_its_page_stops_answering() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));
    registry.set_fullscreen(WINDOW, true);

    let verdict = let_it_die(&mut registry, watch);

    assert!(matches!(
        verdict,
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
}

#[test]
fn fullscreen_window_leaves_fullscreen_when_its_page_reports_a_failure() {
    let mut registry = ViewerRegistry::default();
    shown(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));
    registry.set_fullscreen(WINDOW, true);

    let outcome = registry
        .apply_report(WINDOW, report(ViewerPhase::Failed))
        .expect("등록된 창");

    assert!(outcome.leave_fullscreen);
    assert_eq!(outcome.state.phase, ViewerPhase::Failed);
}

#[test]
fn window_opened_in_fullscreen_does_not_stay_there_when_it_never_showed_a_screen() {
    // 설정에 따라 전체 화면으로 보인 창이다. 원격 화면을 한 번도 보이지 못한 채 실패를 보고했다.
    let mut by_report = ViewerRegistry::default();
    shown(&mut by_report, WINDOW);
    by_report.set_fullscreen(WINDOW, true);
    let failed = by_report.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(failed.expect("등록된 창").leave_fullscreen);

    // 원격 화면을 보이기 전에 페이지가 죽었다.
    let mut by_silence = ViewerRegistry::default();
    let watch = shown(&mut by_silence, WINDOW);
    by_silence.set_fullscreen(WINDOW, true);
    assert!(matches!(
        let_it_die(&mut by_silence, watch),
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
}

#[test]
fn other_reports_leave_fullscreen_alone() {
    let mut registry = ViewerRegistry::default();
    shown(&mut registry, WINDOW);
    registry.set_fullscreen(WINDOW, true);

    for phase in [
        ViewerPhase::Connecting,
        ViewerPhase::Auth,
        ViewerPhase::Connected,
        ViewerPhase::Connecting,
    ] {
        let outcome = registry.apply_report(WINDOW, report(phase));
        assert!(!outcome.expect("등록된 창").leave_fullscreen, "{phase:?}");
    }
}

#[test]
fn window_that_is_not_in_fullscreen_is_not_asked_to_leave_it() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);

    let failed = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(!failed.expect("등록된 창").leave_fullscreen);

    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    assert!(matches!(
        let_it_die(&mut registry, watch),
        ProbeVerdict::Unresponsive {
            leave_fullscreen: false,
            ..
        }
    ));
}

#[test]
fn failure_repeated_in_later_reports_asks_only_once() {
    let mut registry = ViewerRegistry::default();
    shown(&mut registry, WINDOW);
    registry.set_fullscreen(WINDOW, true);
    let first = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(first.expect("등록된 창").leave_fullscreen);
    // 셸이 창을 되돌렸다.
    registry.set_fullscreen(WINDOW, false);

    // 실패한 채로 제목만 바뀐 보고가 또 왔다.
    let mut renamed = report(ViewerPhase::Failed);
    renamed.title = Some("DESK · TailRemote".into());
    let again = registry.apply_report(WINDOW, renamed);

    assert!(!again.expect("등록된 창").leave_fullscreen);
}

#[test]
fn user_who_returns_to_fullscreen_after_a_failure_is_not_taken_out_again() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.set_fullscreen(WINDOW, true);
    let first = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(first.expect("등록된 창").leave_fullscreen);
    registry.set_fullscreen(WINDOW, false);

    // 사용자가 스스로 다시 전체 화면으로 들어갔다. 그 뒤 페이지가 다시 시도하다 또 실패했다.
    registry.set_fullscreen(WINDOW, true);
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    let second = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(!second.expect("등록된 창").leave_fullscreen);

    // 페이지가 죽으면 다르다. 살아 있는 페이지에는 전체 화면 단추와 단축키가 있지만 죽은 페이지에는 없다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    assert!(matches!(
        let_it_die(&mut registry, watch),
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
}

#[test]
fn fullscreen_window_whose_page_dies_leaves_fullscreen_even_when_it_was_already_failed() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    // 창일 때 실패를 보고했다. 꺼낼 것이 없었다.
    let failed = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(!failed.expect("등록된 창").leave_fullscreen);
    // 사용자가 실패 화면인 채로 전체 화면에 들어갔고, 그 뒤 페이지가 죽었다(새로 고침이 오류 화면이 됐다).
    registry.set_fullscreen(WINDOW, true);

    let verdict = let_it_die(&mut registry, watch);

    // Windows 의 전체 화면 창에는 제목 막대가 없다. 죽은 페이지를 전체 화면에 남기면 누를 것이 없다.
    assert!(matches!(
        verdict,
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
}

#[test]
fn page_that_died_once_does_not_use_up_the_exit_of_a_later_death() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.set_fullscreen(WINDOW, true);
    assert!(matches!(
        let_it_die(&mut registry, watch),
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
    registry.set_fullscreen(WINDOW, false);

    // 새 문서가 떠서 보고했고 사용자가 다시 전체 화면으로 들어갔다. 그 문서가 실패를 보고하는 것은
    // 같은 연결의 실패라 또 꺼내지 않지만, 페이지가 다시 죽으면 꺼낸다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
    registry.set_fullscreen(WINDOW, true);
    let reported = registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    assert!(!reported.expect("등록된 창").leave_fullscreen);
    assert!(matches!(
        let_it_die(&mut registry, watch),
        ProbeVerdict::Unresponsive {
            leave_fullscreen: true,
            ..
        }
    ));
}

#[test]
fn next_connection_lets_the_next_failure_leave_fullscreen_again() {
    let mut registry = ViewerRegistry::default();
    shown(&mut registry, WINDOW);
    registry.set_fullscreen(WINDOW, true);
    registry.apply_report(WINDOW, report(ViewerPhase::Failed));
    registry.set_fullscreen(WINDOW, false);

    // 다시 연결돼 원격 화면이 나왔고, 사용자가 전체 화면으로 보고 있다.
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));
    registry.set_fullscreen(WINDOW, true);
    let failed = registry.apply_report(WINDOW, report(ViewerPhase::Failed));

    assert!(failed.expect("등록된 창").leave_fullscreen);
}

#[test]
fn page_that_reports_failure_after_it_stopped_answering_is_one_failure() {
    let mut registry = ViewerRegistry::default();
    let watch = shown(&mut registry, WINDOW);
    registry.apply_report(WINDOW, report(ViewerPhase::Connected));
    let_it_die(&mut registry, watch);
    // 답이 없을 때는 전체 화면이 아니었다. 그 뒤 사용자가 전체 화면으로 들어갔다.
    registry.set_fullscreen(WINDOW, true);

    // 페이지가 되살아나 실패를 보고했다. 이미 `failed` 로 보이던 창이라 새로 실패한 것이 아니다.
    let outcome = registry.apply_report(WINDOW, report(ViewerPhase::Failed));

    assert!(!outcome.expect("등록된 창").leave_fullscreen);
}
