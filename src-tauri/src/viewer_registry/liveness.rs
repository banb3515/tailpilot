//! 데스크톱: Viewer 창의 페이지가 살아 있는지 지켜보는 기록 (`docs/ARCHITECTURE.md` 7절의 「페이지 감시」).
//!
//! shim 은 상태가 바뀔 때만 보고한다. 그래서 페이지를 그리던 프로세스가 죽거나(Windows 의 WebView2 는 그 자리에
//! 「이 페이지에 문제가 있습니다」 화면을 띄운다) 호스트의 문서가 끝내 뜨지 않으면, 첫 화면의 줄은 마지막 보고에
//! 멈춰 있다. 셸이 창마다 정해 둔 간격으로 「shim 이 든 문서가 떠 있는가」를 묻고, 잇달아 답이 없으면 그 창을
//! `failed` 로 보인다. 답이나 보고가 다시 오면 마지막으로 보고된 상태로 돌아간다.
//!
//! 전체 화면인 창의 페이지가 실패하면(페이지가 실패를 보고했거나 답이 없어졌다) 그 창을 전체 화면에서 꺼낸다.
//! Windows 의 전체 화면 창에는 제목 막대도 닫기 단추도 없어서, 페이지가 죽으면 화면에 누를 것이 남지 않는다.
//! 보고된 실패는 연결 한 번에 한 번만 꺼내고(사용자가 다시 들어간 전체 화면을 그대로 둔다), 답이 없어진 창은
//! 전체 화면이면 언제나 꺼낸다.
//!
//! 여기에는 판단과 기록만 둔다. 시간을 재고 창에 묻고 창을 바꾸는 일은 `viewer/desktop.rs` 가 한다.

use std::time::Duration;

use super::{ViewerEntry, ViewerPhase, ViewerRegistry, ViewerState};

/// 창에 묻는 간격.
pub const PROBE_INTERVAL: Duration = Duration::from_secs(5);

/// 잇달아 이만큼 물었는데 답도 보고도 없으면 그 창의 페이지를 죽은 것으로 본다.
///
/// 간격과 곱하면 15초이고, 다음 물음 때 판정하므로 마지막 답에서 15~20초 뒤다. 창을 막 만들었을 때는
/// 첫 물음이 5초 뒤라서 20초가 된다. 모바일이 호스트의 문서를 기다리는 시간([`super::open_watch`])과 같고,
/// 페이지를 15초 늦게 주는 호스트도 실패로 보이지 않는다. 죽지 않은 페이지가 이만큼 답하지 못하는 것은
/// 스크립트가 15초 넘게 멈췄을 때뿐이고, 그때도 다음 답에 되돌아온다.
pub const MAX_UNANSWERED_PROBES: u32 = 3;

/// 창에 묻는 스크립트. 호스트의 문서에 shim 이 들어 있으면 1, 다른 문서(오류 화면 등)면 0 이다.
/// 페이지를 그리던 프로세스가 죽었으면 답이 오지 않는다.
pub const PROBE_SCRIPT: &str = "window.__tailpilot ? 1 : 0";

/// [`PROBE_SCRIPT`] 가 「shim 이 든 문서가 떠 있다」고 할 때의 답(JSON).
const ALIVE_ANSWER: &str = "1";

/// 물음의 답이 「살아 있다」인가. 빈 답, 0, 그 밖의 글은 모두 아니다.
pub fn is_alive_answer(answer: &str) -> bool {
    answer.trim() == ALIVE_ANSWER
}

/// 창 하나를 지켜보는 기록.
#[derive(Debug, Default)]
pub(super) struct Liveness {
    /// 이 창을 맡은 감시의 번호. 창 이름은 닫힌 것을 다시 쓰므로, 앞선 창의 감시가 새 창을 건드리지 않게 한다.
    watch: u64,
    /// 마지막 답이나 보고 뒤로 답 없이 지나간 물음의 수.
    unanswered: u32,
    /// 답이 없어 `failed` 로 보이는 중인가.
    unresponsive: bool,
    /// 실패했을 때 전체 화면에서 이미 한 번 꺼냈는가. 다시 `connected` 가 될 때까지는 페이지가 실패를
    /// 보고해도 또 꺼내지 않는다. 꺼낸 뒤에 사용자가 스스로 다시 전체 화면으로 들어간 것을 되돌리지 않으려는
    /// 것이다. 페이지가 답하지 않게 됐을 때는 이 값과 상관없이 꺼낸다.
    left_fullscreen: bool,
}

/// 감시가 물을 때가 됐을 때 할 일.
#[derive(Debug, Clone, PartialEq)]
pub enum ProbeVerdict {
    /// 그 창은 닫혔거나 같은 이름의 새 창으로 바뀌었다. 감시를 끝낸다.
    Stop,
    /// 창에 묻는다.
    Probe,
    /// 방금 답이 없는 창으로 판정했다. 첫 화면에 알리고, 창에는 계속 묻는다.
    Unresponsive {
        /// 장치의 대표 상태.
        state: ViewerState,
        /// 이 창을 전체 화면에서 꺼내야 하는가.
        leave_fullscreen: bool,
    },
}

impl ViewerEntry {
    /// 답이 없어 `failed` 로 보이는 중인가.
    pub(super) fn is_unresponsive(&self) -> bool {
        self.liveness.unresponsive
    }

    /// shim 의 보고를 반영한 뒤에 부른다. 보고는 페이지가 살아 있다는 뜻이다.
    /// `was_failed` 는 보고 전에 이 창이 `failed` 로 보였는가이다. 전체 화면에서 꺼내야 하면 `true`.
    pub(super) fn settle_report(&mut self, was_failed: bool) -> bool {
        self.note_alive();
        match self.state.phase {
            ViewerPhase::Connected => {
                // 원격 화면이 다시 나왔다. 다음에 실패하면 다시 꺼낸다.
                self.liveness.left_fullscreen = false;
                false
            }
            ViewerPhase::Failed if !was_failed => self.take_fullscreen_exit(),
            _ => false,
        }
    }

    fn note_alive(&mut self) {
        self.liveness.unanswered = 0;
        self.liveness.unresponsive = false;
    }

    /// 이 창의 페이지가 방금 실패를 보고했다. 전체 화면이고 아직 꺼낸 적이 없으면 꺼내라고 답하고, 꺼냈다고 적는다.
    fn take_fullscreen_exit(&mut self) -> bool {
        if !self.fullscreen || self.liveness.left_fullscreen {
            return false;
        }
        self.liveness.left_fullscreen = true;
        true
    }

    /// 이 창의 페이지가 방금 답하지 않게 됐다. 전체 화면이면 언제나 꺼내라고 답하고, 꺼냈다고 적는다.
    ///
    /// 살아 있는 페이지에는 전체 화면 단추와 단축키가 있어서 사용자가 스스로 고른 전체 화면을 그대로 둘 수 있다.
    /// 죽은 페이지에는 둘 다 없다. 그래서 앞서 꺼낸 적이 있어도, 이미 실패로 보이던 창이어도 꺼낸다.
    /// 판정은 답이 끊길 때마다 한 번뿐이라 같은 죽음에 되풀이해 꺼내지 않는다.
    fn take_fullscreen_exit_of_dead_page(&mut self) -> bool {
        if !self.fullscreen {
            return false;
        }
        self.liveness.left_fullscreen = true;
        true
    }
}

impl ViewerRegistry {
    /// 방금 만든 창의 감시를 시작하고 그 번호를 돌려준다. 모르는 창이면 `None`.
    pub fn begin_watch(&mut self, label: &str) -> Option<u64> {
        let entry = self.entries.get_mut(label)?;
        let watch = self.last_watch.wrapping_add(1);
        self.last_watch = watch;
        entry.liveness.watch = watch;
        Some(watch)
    }

    /// `watch` 번 감시가 물을 때가 됐다. 지난 물음들에 답이 없었으면 그 창을 답이 없는 창으로 판정한다.
    pub fn probe_tick(&mut self, label: &str, watch: u64) -> ProbeVerdict {
        let Some(entry) = self.watched_entry(label, watch) else {
            return ProbeVerdict::Stop;
        };
        let silent = entry.liveness.unanswered >= MAX_UNANSWERED_PROBES;
        // 이제 보낼 물음을 센다. 답이나 보고가 오면 0 으로 돌아간다.
        entry.liveness.unanswered = entry.liveness.unanswered.saturating_add(1);
        if !silent || entry.liveness.unresponsive {
            return ProbeVerdict::Probe;
        }
        entry.liveness.unresponsive = true;
        let leave_fullscreen = entry.take_fullscreen_exit_of_dead_page();
        let origin = entry.origin.clone();
        match self.aggregate(&origin) {
            Some(state) => ProbeVerdict::Unresponsive {
                state,
                leave_fullscreen,
            },
            None => ProbeVerdict::Stop,
        }
    }

    /// `watch` 번 감시의 물음에 창이 「살아 있다」고 답했다.
    /// 답이 없는 창으로 보이던 중이었으면 되돌리고 장치의 대표 상태를 돌려준다.
    pub fn probe_answered(&mut self, label: &str, watch: u64) -> Option<ViewerState> {
        let entry = self.watched_entry(label, watch)?;
        let was_unresponsive = entry.liveness.unresponsive;
        entry.note_alive();
        if !was_unresponsive {
            return None;
        }
        let origin = entry.origin.clone();
        self.aggregate(&origin)
    }

    /// `watch` 번 감시가 맡은 창. 닫혔거나 같은 이름의 새 창으로 바뀌었으면 `None`.
    fn watched_entry(&mut self, label: &str, watch: u64) -> Option<&mut ViewerEntry> {
        self.entries
            .get_mut(label)
            .filter(|entry| entry.liveness.watch == watch)
    }
}

#[cfg(test)]
mod tests {
    use super::super::ViewerReport;
    use super::*;

    const WINDOW: &str = "viewer-a";
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    // 페이지를 늦게 주는 호스트도 실패로 보이면 안 된다. 기다리는 시간을 줄이다가 이 선을 넘으면 컴파일되지 않는다.
    const SLOW_HOST: Duration = Duration::from_secs(15);
    const _: () = assert!(
        PROBE_INTERVAL.as_secs() * (MAX_UNANSWERED_PROBES as u64 + 1) > SLOW_HOST.as_secs()
    );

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

    /// 창 하나를 등록하고 감시를 시작한다.
    fn watched(registry: &mut ViewerRegistry, label: &str) -> u64 {
        registry.insert(label, DESK, Some("책상".into()));
        registry.begin_watch(label).expect("등록된 창")
    }

    /// 답 없이 물음만 `times` 번 지나가게 하고 마지막 판정을 돌려준다.
    fn silent_ticks(registry: &mut ViewerRegistry, watch: u64, times: u32) -> ProbeVerdict {
        let mut last = ProbeVerdict::Stop;
        for _ in 0..times {
            last = registry.probe_tick(WINDOW, watch);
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
    fn window_whose_page_never_answers_is_shown_as_failed() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);

        // 정해 둔 횟수만큼은 묻기만 한다. 그동안은 여는 중이다.
        for _ in 0..MAX_UNANSWERED_PROBES {
            assert_eq!(registry.probe_tick(WINDOW, watch), ProbeVerdict::Probe);
        }
        assert_eq!(phase_of(&registry), ViewerPhase::Opening);

        let verdict = registry.probe_tick(WINDOW, watch);

        let ProbeVerdict::Unresponsive { state, .. } = verdict else {
            panic!("답이 없는 창으로 판정해야 한다: {verdict:?}");
        };
        assert_eq!(state.phase, ViewerPhase::Failed);
        assert_eq!(state.id, DESK);
        assert_eq!(state.title.as_deref(), Some("책상"), "제목은 남긴다");
        assert_eq!(phase_of(&registry), ViewerPhase::Failed);
        assert_eq!(registry.list()[0].phase, ViewerPhase::Failed);
    }

    #[test]
    fn window_that_stops_answering_in_the_middle_of_a_session_is_shown_as_failed() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
        let_it_die(&mut registry, watch);

        // 되살아났는지 알려면 계속 물어야 한다. 같은 판정을 되풀이해 알리지는 않는다.
        assert_eq!(silent_ticks(&mut registry, watch, 5), ProbeVerdict::Probe);
        assert_eq!(phase_of(&registry), ViewerPhase::Failed);
    }

    #[test]
    fn answer_starts_the_count_again() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);

        for _ in 0..10 {
            silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES);
            assert_eq!(registry.probe_answered(WINDOW, watch), None);
        }

        assert_eq!(phase_of(&registry), ViewerPhase::Opening);
    }

    #[test]
    fn report_from_the_page_counts_as_an_answer() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);

        for _ in 0..10 {
            silent_ticks(&mut registry, watch, MAX_UNANSWERED_PROBES);
            registry.apply_report(WINDOW, report(ViewerPhase::Connecting));
        }

        assert_eq!(phase_of(&registry), ViewerPhase::Connecting);
    }

    #[test]
    fn page_that_answers_again_gets_its_last_reported_state_back() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
        registry.remove(WINDOW);

        assert_eq!(registry.probe_tick(WINDOW, watch), ProbeVerdict::Stop);
        assert_eq!(registry.probe_answered(WINDOW, watch), None);
        assert_eq!(registry.begin_watch(WINDOW), None);
    }

    #[test]
    fn watch_of_a_closed_window_cannot_touch_the_window_that_reuses_its_name() {
        let mut registry = ViewerRegistry::default();
        let old = watched(&mut registry, WINDOW);
        registry.remove(WINDOW);
        // 창 이름은 닫힌 것을 다시 쓴다.
        let new = watched(&mut registry, WINDOW);
        assert_ne!(old, new);

        // 앞선 창의 감시가 아직 한 번 더 돌았다. 새 창의 횟수를 늘리면 두 감시가 같이 세어 일찍 판정한다.
        assert_eq!(registry.probe_tick(WINDOW, old), ProbeVerdict::Stop);
        silent_ticks(&mut registry, new, MAX_UNANSWERED_PROBES);
        assert_eq!(registry.probe_tick(WINDOW, old), ProbeVerdict::Stop);
        assert_eq!(phase_of(&registry), ViewerPhase::Opening);
        // 앞선 감시가 받은 늦은 답도 새 창의 답이 아니다.
        assert_eq!(registry.probe_answered(WINDOW, old), None);
        assert!(matches!(
            registry.probe_tick(WINDOW, new),
            ProbeVerdict::Unresponsive { .. }
        ));
    }

    #[test]
    fn device_shows_its_live_window_rather_than_the_dead_one() {
        let mut registry = ViewerRegistry::default();
        let watch = watched(&mut registry, WINDOW);
        registry.insert("viewer-a-1", DESK, None);
        registry.apply_report("viewer-a-1", report(ViewerPhase::Connected));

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
        let watch = watched(&mut registry, WINDOW);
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
        watched(&mut registry, WINDOW);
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
        // 설정에 따라 전체 화면으로 연 창이다. 원격 화면을 한 번도 보이지 못한 채 실패했다.
        let mut by_report = ViewerRegistry::default();
        watched(&mut by_report, WINDOW);
        by_report.set_fullscreen(WINDOW, true);
        by_report.apply_report(WINDOW, report(ViewerPhase::Connecting));
        let failed = by_report.apply_report(WINDOW, report(ViewerPhase::Failed));
        assert!(failed.expect("등록된 창").leave_fullscreen);

        // 호스트의 문서가 아예 뜨지 않았다.
        let mut by_silence = ViewerRegistry::default();
        let watch = watched(&mut by_silence, WINDOW);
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
        watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);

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
        watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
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
        watched(&mut registry, WINDOW);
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
        let watch = watched(&mut registry, WINDOW);
        registry.apply_report(WINDOW, report(ViewerPhase::Connected));
        let_it_die(&mut registry, watch);
        // 답이 없을 때는 전체 화면이 아니었다. 그 뒤 사용자가 전체 화면으로 들어갔다.
        registry.set_fullscreen(WINDOW, true);

        // 페이지가 되살아나 실패를 보고했다. 이미 `failed` 로 보이던 창이라 새로 실패한 것이 아니다.
        let outcome = registry.apply_report(WINDOW, report(ViewerPhase::Failed));

        assert!(!outcome.expect("등록된 창").leave_fullscreen);
    }

    #[test]
    fn only_the_shim_marker_counts_as_an_alive_answer() {
        assert!(is_alive_answer("1"));
        assert!(is_alive_answer(" 1\n"));
        // shim 이 없는 문서(오류 화면 등), 값 없는 답, 엔진이 실패를 알리며 준 빈 글.
        for dead in ["0", "", "null", "true", "\"1\"", "11"] {
            assert!(!is_alive_answer(dead), "{dead:?}");
        }
    }
}
