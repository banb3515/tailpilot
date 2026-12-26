//! 창 없는 기록 둘: 확인 중인 열기와 실패 기록 (`docs/ARCHITECTURE.md` 6절의 「Viewer 상태」).
//!
//! 셸은 호스트로 이동하기 전에 그 호스트가 답하는지 먼저 확인한다(`connect.rs`). 그동안에는 창도, 호스트로 간
//! WebView 도 없다. 확인이 실패로 끝난 뒤에도 그렇다. 그래도 첫 화면은 그 장치의 줄에 「연결 중」과 연결하지 못한
//! 까닭을 보여야 하므로, 두 가지를 창이 아닌 기록으로 남긴다.
//!
//! - 확인 중인 열기: 단계는 `opening` 이다. 확인을 시작한 쪽이 번호를 받아 쥐고, 끝나면 스스로 지운다.
//!   밖에서 먼저 지울 수도 있다(`close_viewer`, 모바일에서 다른 장치의 열기에 밀려남). 그 뒤에는 번호를 쥔 쪽이
//!   무엇을 해도 기록이 바뀌지 않는다.
//! - 실패 기록: 단계는 `failed` 이고 까닭이 실린다. 그 장치를 다시 열거나 닫을 때까지 남는다. 남긴 차례가
//!   적혀 있어서, 목록으로 읽으면 나중에 남긴 것이 뒤에 온다.
//!
//! 둘 다 장치마다 하나씩이고, 창과 같은 표에 든다. 그래서 [`ViewerRegistry::aggregate`] 와
//! [`ViewerRegistry::list`] 에 그대로 나온다. 이름은 `#` 으로 시작한다. `#` 은 Tauri 의 창 이름에 쓸 수 없는
//! 글자라서 어느 WebView 의 이름과도 겹치지 않는다. 창을 세거나 찾는 함수는 이 이름을 건너뛴다.

use super::{FailureReason, ViewerEntry, ViewerPhase, ViewerRegistry, ViewerState};

/// 기록의 이름이 시작하는 글자.
const RECORD_MARK: char = '#';
/// 확인 중인 열기의 이름 앞머리. 뒤에 장치의 출처가 붙는다.
const PENDING_PREFIX: &str = "#pending:";
/// 실패 기록의 이름 앞머리. 뒤에 장치의 출처가 붙는다.
const FAILURE_PREFIX: &str = "#failed:";

/// 창이 아니라 기록의 이름인가.
pub(super) fn is_record(label: &str) -> bool {
    label.starts_with(RECORD_MARK)
}

fn pending_key(origin: &str) -> String {
    format!("{PENDING_PREFIX}{origin}")
}

fn failure_key(origin: &str) -> String {
    format!("{FAILURE_PREFIX}{origin}")
}

/// 확인 중인 열기를 몇 개까지 두는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingScope {
    /// 장치마다 하나. 장치마다 창이 따로 열리는 데스크톱이 쓴다.
    PerDevice,
    /// 통틀어 하나. 호스트의 페이지를 띄울 WebView 가 하나뿐인 모바일이 쓴다. 나중에 고른 장치가 앞선 확인을 밀어낸다.
    OneAtATime,
}

/// [`ViewerRegistry::begin_pending`] 의 답.
#[derive(Debug, Clone, PartialEq)]
pub enum PendingStart {
    /// 그 장치는 이미 확인 중이다. 새로 확인하지 않는다.
    AlreadyChecking,
    /// 확인을 시작했다.
    Begun {
        /// 이 확인의 번호. 끝낼 때 다시 낸다.
        ticket: u64,
        /// 그 장치의 지금 상태.
        state: ViewerState,
        /// 이 확인에 밀려난 장치들의 지금 상태([`PendingScope::OneAtATime`]).
        replaced: Vec<ViewerState>,
    },
}

impl ViewerRegistry {
    /// `origin` 장치의 확인을 시작한다. 그 장치에 남아 있던 실패 기록은 지운다.
    pub fn begin_pending(
        &mut self,
        origin: &str,
        title: Option<String>,
        scope: PendingScope,
    ) -> PendingStart {
        let key = pending_key(origin);
        if self.entries.contains_key(&key) {
            return PendingStart::AlreadyChecking;
        }
        let replaced = match scope {
            PendingScope::PerDevice => Vec::new(),
            PendingScope::OneAtATime => self.end_every_pending(),
        };
        self.dismiss_failure(origin);
        let ticket = self.last_ticket.wrapping_add(1);
        self.last_ticket = ticket;
        let record = ViewerEntry {
            ticket: Some(ticket),
            ..ViewerEntry::new(origin, ViewerPhase::Opening, title)
        };
        self.entries.insert(key, record);
        PendingStart::Begun {
            ticket,
            state: self.device_state(origin),
            replaced,
        }
    }

    /// 확인 중인 열기를 모두 지우고, 그 장치들에 남은 상태를 돌려준다.
    fn end_every_pending(&mut self) -> Vec<ViewerState> {
        let ended: Vec<(String, String)> = self
            .entries
            .iter()
            .filter(|(label, _)| label.starts_with(PENDING_PREFIX))
            .map(|(label, record)| (label.clone(), record.origin.clone()))
            .collect();
        ended
            .into_iter()
            .map(|(label, origin)| {
                self.entries.remove(&label);
                self.device_state(&origin)
            })
            .collect()
    }

    /// `ticket` 번 확인이 아직 그 장치의 확인 중인 열기인가. 밖에서 끝났거나 새 확인으로 바뀌었으면 거짓이다.
    pub fn is_pending(&self, origin: &str, ticket: u64) -> bool {
        self.entries
            .get(&pending_key(origin))
            .is_some_and(|record| record.ticket == Some(ticket))
    }

    /// `ticket` 번 확인의 기록을 꺼낸다. 이미 그 확인의 것이 아니면 `None`.
    fn take_pending(&mut self, origin: &str, ticket: u64) -> Option<ViewerEntry> {
        if !self.is_pending(origin, ticket) {
            return None;
        }
        self.entries.remove(&pending_key(origin))
    }

    /// `ticket` 번 확인이 끝났다(열었다, 열지 못했다, 그만뒀다). 기록을 지운다.
    ///
    /// 지워서 그 장치의 상태가 달라졌으면 그 상태를 돌려준다. 부른 쪽이 첫 화면에 알린다. 그 장치의 창이 이미
    /// 같은 단계나 더 앞선 단계를 보이고 있었으면 달라지는 것이 없고, 그 상태는 창을 만든 쪽이 알렸다.
    /// 이미 그 확인의 기록이 아니면 아무것도 하지 않는다. 지운 쪽이 알렸다.
    pub fn end_pending(&mut self, origin: &str, ticket: u64) -> Option<ViewerState> {
        if !self.is_pending(origin, ticket) {
            return None;
        }
        let before = self.aggregate(origin);
        self.entries.remove(&pending_key(origin));
        let after = self.device_state(origin);
        (before.as_ref() != Some(&after)).then_some(after)
    }

    /// `ticket` 번 확인이 실패로 끝났다. 확인 중인 열기를 실패 기록으로 바꾸고 그 장치의 상태를 돌려준다.
    /// 이미 그 확인의 기록이 아니면(사용자가 그만뒀다) 실패 기록을 남기지 않는다.
    pub fn fail_pending(
        &mut self,
        origin: &str,
        ticket: u64,
        reason: FailureReason,
    ) -> Option<ViewerState> {
        let record = self.take_pending(origin, ticket)?;
        Some(self.record_failure(origin, reason, record.state.title))
    }

    /// 그 장치에 실패 기록을 남기고(있던 것은 바꾼다) 장치의 상태를 돌려준다.
    /// `title` 은 장치의 이름이고, 첫 화면이 안내에 쓴다. 남긴 차례도 적어 둔다. 목록으로 읽을 때
    /// ([`ViewerRegistry::list`]) 가장 나중에 남긴 것이 마지막에 오게 하려는 것이다.
    pub fn record_failure(
        &mut self,
        origin: &str,
        reason: FailureReason,
        title: Option<String>,
    ) -> ViewerState {
        let turn = self.last_failure_turn.wrapping_add(1);
        self.last_failure_turn = turn;
        let mut record = ViewerEntry::new(origin, ViewerPhase::Failed, title);
        record.state.reason = Some(reason);
        record.failure_turn = Some(turn);
        self.entries.insert(failure_key(origin), record);
        self.device_state(origin)
    }

    /// `state` 가 그 장치의 실패 기록이면 그 기록을 남긴 차례. 창이나 확인 중인 열기의 상태면 `None`.
    ///
    /// 까닭은 실패 기록에만 실린다. 실패 기록이 있어도 그 장치의 창이 대표 상태로 나와 있으면 차례가 없다.
    pub(super) fn failure_turn(&self, state: &ViewerState) -> Option<u64> {
        state.reason?;
        self.entries.get(&failure_key(&state.id))?.failure_turn
    }

    /// 그 장치의 실패 기록을 지운다. 있었으면 `true`. 그 장치를 다시 열거나, 그 장치의 페이지가 떴을 때 부른다.
    pub fn dismiss_failure(&mut self, origin: &str) -> bool {
        self.entries.remove(&failure_key(origin)).is_some()
    }

    /// 그 장치의 확인 중인 열기와 실패 기록을 지운다(`close_viewer`). 지운 것이 있으면 `true`.
    pub fn end_records(&mut self, origin: &str) -> bool {
        let was_pending = self.entries.remove(&pending_key(origin)).is_some();
        let had_failure = self.dismiss_failure(origin);
        was_pending || had_failure
    }

    /// 실패 기록을 모두 지운다. 모바일에서 `main` 을 호스트로 보낼 때 쓴다([`ViewerRegistry::begin_open`]).
    #[cfg(any(mobile, test))]
    pub(super) fn clear_failures(&mut self) {
        self.entries
            .retain(|label, _| !label.starts_with(FAILURE_PREFIX));
    }

    /// 확인 중인 열기의 수.
    #[cfg(test)]
    pub fn pending_count(&self) -> usize {
        self.entries
            .keys()
            .filter(|label| label.starts_with(PENDING_PREFIX))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MAX_WINDOWS_PER_DEVICE, ViewerReport};
    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const LAN: &str = "http://192.168.0.10:7444";
    const WINDOW: &str = "viewer-a";
    /// 기록은 이름으로 찾는 표에 든다. 순서가 운에 달린 판단이 섞이지 않았는지 보려고 되풀이하는 횟수.
    const ROUNDS: usize = 32;

    /// 시작한 확인의 번호, 그때 장치의 상태, 밀려난 장치들의 상태.
    type Begun = (u64, ViewerState, Vec<ViewerState>);

    fn begin_in(registry: &mut ViewerRegistry, origin: &str, scope: PendingScope) -> Begun {
        match registry.begin_pending(origin, Some("책상".into()), scope) {
            PendingStart::Begun {
                ticket,
                state,
                replaced,
            } => (ticket, state, replaced),
            PendingStart::AlreadyChecking => panic!("새 확인이 시작돼야 한다"),
        }
    }

    fn begin(registry: &mut ViewerRegistry, origin: &str) -> u64 {
        begin_in(registry, origin, PendingScope::PerDevice).0
    }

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

    fn shown(registry: &ViewerRegistry) -> Vec<(String, ViewerPhase, Option<FailureReason>)> {
        registry
            .list()
            .into_iter()
            .map(|state| (state.id, state.phase, state.reason))
            .collect()
    }

    #[test]
    fn host_being_checked_shows_as_opening_under_the_device_name() {
        let mut registry = ViewerRegistry::default();

        let (_, state, replaced) = begin_in(&mut registry, DESK, PendingScope::PerDevice);

        assert_eq!(state.id, DESK);
        assert_eq!(state.phase, ViewerPhase::Opening);
        assert_eq!(state.title.as_deref(), Some("책상"));
        assert_eq!(state.reason, None);
        assert!(replaced.is_empty());
        // 목록 화면이 그 사이에 떠도 `list_viewers` 로 읽는다.
        assert_eq!(
            shown(&registry),
            [(DESK.to_string(), ViewerPhase::Opening, None)]
        );
    }

    #[test]
    fn second_request_for_a_device_being_checked_starts_no_second_check() {
        let mut registry = ViewerRegistry::default();
        let ticket = begin(&mut registry, DESK);

        let again = registry.begin_pending(DESK, Some("책상".into()), PendingScope::PerDevice);

        assert_eq!(again, PendingStart::AlreadyChecking);
        assert_eq!(registry.pending_count(), 1);
        // 먼저 시작한 확인이 그대로 주인이다.
        assert!(registry.is_pending(DESK, ticket));
    }

    #[test]
    fn new_check_clears_the_failure_left_by_the_last_one() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(DESK, FailureReason::NoAnswer, None);

        let (ticket, state, _) = begin_in(&mut registry, DESK, PendingScope::PerDevice);

        assert_eq!(state.phase, ViewerPhase::Opening);
        // 확인을 그만두면 앞선 실패가 되살아나지 않는다.
        let left = registry.end_pending(DESK, ticket).expect("달라진 상태");
        assert_eq!(left.phase, ViewerPhase::Closed);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn new_check_leaves_the_failure_of_another_device_alone() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(LAN, FailureReason::NoAnswer, None);

        begin(&mut registry, DESK);

        assert_eq!(
            shown(&registry),
            [
                (DESK.to_string(), ViewerPhase::Opening, None),
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
            ]
        );
    }

    #[test]
    fn check_that_failed_leaves_a_failure_record_with_the_reason_and_the_name() {
        let mut registry = ViewerRegistry::default();
        let ticket = begin(&mut registry, DESK);

        let state = registry
            .fail_pending(DESK, ticket, FailureReason::TailscaleOff)
            .expect("확인 중이던 열기");

        assert_eq!(state.phase, ViewerPhase::Failed);
        assert_eq!(state.reason, Some(FailureReason::TailscaleOff));
        // 첫 화면은 이 이름으로 안내를 쓴다.
        assert_eq!(state.title.as_deref(), Some("책상"));
        assert_eq!(registry.pending_count(), 0);
        assert_eq!(
            shown(&registry),
            [(
                DESK.to_string(),
                ViewerPhase::Failed,
                Some(FailureReason::TailscaleOff)
            )]
        );
    }

    #[test]
    fn check_ended_from_outside_can_neither_fail_nor_end_afterwards() {
        let mut registry = ViewerRegistry::default();
        let ticket = begin(&mut registry, DESK);

        // 사용자가 그 장치를 닫았다(`close_viewer`).
        assert!(registry.end_records(DESK));

        assert!(!registry.is_pending(DESK, ticket));
        // 그 뒤에 확인이 실패로 끝나도 실패 기록을 남기지 않는다. 사용자가 스스로 그만둔 열기다.
        assert_eq!(
            registry.fail_pending(DESK, ticket, FailureReason::NoAnswer),
            None
        );
        assert_eq!(registry.end_pending(DESK, ticket), None);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn ending_a_check_reports_closed_when_nothing_else_is_left() {
        let mut registry = ViewerRegistry::default();
        let ticket = begin(&mut registry, DESK);

        let left = registry.end_pending(DESK, ticket).expect("달라진 상태");

        assert_eq!(left, ViewerState::closed(DESK));
        assert_eq!(registry.pending_count(), 0);
        // 두 번 끝낼 수는 없다.
        assert_eq!(registry.end_pending(DESK, ticket), None);
    }

    #[test]
    fn ending_a_check_says_nothing_when_a_window_already_shows_the_device() {
        // 확인이 통과해 창이 만들어졌다. 창의 상태는 창을 만든 쪽이 이미 알렸다.
        let mut opening = ViewerRegistry::default();
        let ticket = begin(&mut opening, DESK);
        opening.insert(WINDOW, DESK, Some("책상".into()));
        assert_eq!(opening.end_pending(DESK, ticket), None);
        assert_eq!(opening.pending_count(), 0);

        // 이미 연결된 창이 있는 장치를 토큰과 함께 다시 열었다. 장치의 줄은 내내 그 창의 상태였다.
        let mut connected = ViewerRegistry::default();
        connected.insert(WINDOW, DESK, None);
        connected.apply_report(WINDOW, report(ViewerPhase::Connected));
        let ticket = begin(&mut connected, DESK);
        assert_eq!(connected.end_pending(DESK, ticket), None);
        assert_eq!(connected.pending_count(), 0);
    }

    #[test]
    fn ticket_of_an_earlier_check_cannot_touch_a_later_one() {
        let mut registry = ViewerRegistry::default();
        let first = begin(&mut registry, DESK);
        registry.end_records(DESK);
        let second = begin(&mut registry, DESK);
        assert_ne!(first, second);

        // 앞선 확인이 늦게 끝났다. 같은 장치의 새 확인을 지우거나 실패로 바꾸면 안 된다.
        assert_eq!(registry.end_pending(DESK, first), None);
        assert_eq!(
            registry.fail_pending(DESK, first, FailureReason::NoAnswer),
            None
        );

        assert!(registry.is_pending(DESK, second));
        assert_eq!(
            shown(&registry),
            [(DESK.to_string(), ViewerPhase::Opening, None)]
        );
    }

    #[test]
    fn window_is_shown_rather_than_a_record_of_the_same_phase() {
        for _ in 0..ROUNDS {
            // 실패한 창이 아직 떠 있고 실패 기록도 있다. 창이 있는 동안은 창의 상태(까닭 없음)를 보인다.
            let mut failed = ViewerRegistry::default();
            failed.record_failure(DESK, FailureReason::NoAnswer, None);
            failed.insert(WINDOW, DESK, None);
            failed.apply_report(WINDOW, report(ViewerPhase::Failed));
            let state = failed.aggregate(DESK).expect("장치의 상태");
            assert_eq!(state.phase, ViewerPhase::Failed);
            assert_eq!(state.reason, None);

            // 여는 중인 창과 확인 중인 열기도 마찬가지다.
            let mut opening = ViewerRegistry::default();
            opening.insert(WINDOW, DESK, Some("창".into()));
            begin(&mut opening, DESK);
            let state = opening.aggregate(DESK).expect("장치의 상태");
            assert_eq!(state.phase, ViewerPhase::Opening);
            assert_eq!(state.title.as_deref(), Some("창"));
        }
    }

    #[test]
    fn record_is_shown_once_the_window_of_its_device_is_gone() {
        let mut registry = ViewerRegistry::default();
        registry.insert(WINDOW, DESK, None);
        registry.apply_report(WINDOW, report(ViewerPhase::Failed));
        registry.record_failure(DESK, FailureReason::PageFailed, Some("책상".into()));

        let left = registry.remove(WINDOW).expect("등록된 창");

        assert_eq!(left.phase, ViewerPhase::Failed);
        assert_eq!(left.reason, Some(FailureReason::PageFailed));
    }

    #[test]
    fn window_further_along_is_shown_over_any_record() {
        let mut registry = ViewerRegistry::default();
        registry.insert(WINDOW, DESK, None);
        registry.apply_report(WINDOW, report(ViewerPhase::Connected));
        begin(&mut registry, DESK);
        registry.record_failure(DESK, FailureReason::NoAnswer, None);

        let state = registry.aggregate(DESK).expect("장치의 상태");

        assert_eq!(state.phase, ViewerPhase::Connected);
        assert_eq!(state.reason, None);
        assert_eq!(registry.list().len(), 1);
    }

    #[test]
    fn records_are_not_counted_or_listed_as_windows() {
        let mut registry = ViewerRegistry::default();
        let first = registry.allocate_label(DESK);
        begin(&mut registry, DESK);
        registry.record_failure(DESK, FailureReason::NoAnswer, None);

        // 닫을 창도, 앞으로 가져올 창도 없다.
        assert!(registry.labels_for(DESK).is_empty());
        // 기록이 창의 이름을 차지하지 않는다.
        assert_eq!(registry.allocate_label(DESK), first);

        // 창을 상한보다 하나 적게 열었다. 기록 둘을 창으로 세면 마지막 창을 열 수 없게 된다.
        for serial in 1..MAX_WINDOWS_PER_DEVICE {
            registry.insert(&format!("viewer-a-{serial}"), DESK, None);
        }
        assert!(registry.has_room(DESK));
        assert_eq!(registry.labels_for(DESK).len(), MAX_WINDOWS_PER_DEVICE - 1);
    }

    #[test]
    fn devices_are_checked_side_by_side_where_each_has_a_window_of_its_own() {
        let mut registry = ViewerRegistry::default();
        let desk = begin(&mut registry, DESK);

        let (lan, _, replaced) = begin_in(&mut registry, LAN, PendingScope::PerDevice);

        assert!(replaced.is_empty());
        assert!(registry.is_pending(DESK, desk));
        assert!(registry.is_pending(LAN, lan));
        assert_eq!(registry.pending_count(), 2);
    }

    #[test]
    fn newer_check_replaces_the_older_one_where_only_one_page_can_be_shown() {
        let mut registry = ViewerRegistry::default();
        let (desk, _, _) = begin_in(&mut registry, DESK, PendingScope::OneAtATime);

        let (lan, state, replaced) = begin_in(&mut registry, LAN, PendingScope::OneAtATime);

        // 밀려난 장치는 닫힌 것으로 알린다. 그 줄이 「연결 중」에 남으면 안 된다.
        assert_eq!(replaced, [ViewerState::closed(DESK)]);
        assert!(!registry.is_pending(DESK, desk));
        assert!(registry.is_pending(LAN, lan));
        assert_eq!(state.id, LAN);
        assert_eq!(registry.pending_count(), 1);
        assert_eq!(
            shown(&registry),
            [(LAN.to_string(), ViewerPhase::Opening, None)]
        );
    }

    #[test]
    fn failure_records_of_several_devices_stay_side_by_side() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(DESK, FailureReason::TailscaleOff, None);
        registry.record_failure(LAN, FailureReason::NoAnswer, None);

        assert_eq!(
            shown(&registry),
            [
                (
                    DESK.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::TailscaleOff)
                ),
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
            ]
        );
    }

    #[test]
    fn failures_are_listed_in_the_order_they_happened_whatever_the_device_ids() {
        // 장치 id 의 순서와 실패한 차례가 같은 경우와 반대인 경우를 다 본다.
        for (earlier, later) in [(DESK, LAN), (LAN, DESK)] {
            let mut registry = ViewerRegistry::default();
            let first = begin(&mut registry, earlier);
            let second = begin(&mut registry, later);
            // 나중에 누른 장치의 확인이 먼저 실패로 끝났다.
            registry.fail_pending(later, second, FailureReason::NoAnswer);
            registry.fail_pending(earlier, first, FailureReason::NoAnswer);

            let listed: Vec<String> = registry.list().into_iter().map(|state| state.id).collect();

            // 목록 화면은 뒤에 온 것을 나중에 생긴 실패로 보고 그 안내를 띄운다(`latestConnectFailure`).
            assert_eq!(listed, [later, earlier]);
        }
    }

    #[test]
    fn device_that_failed_again_becomes_the_latest_failure() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(LAN, FailureReason::NoAnswer, None);
        registry.record_failure(DESK, FailureReason::NoAnswer, None);

        // 먼저 실패했던 장치를 다시 열었고 또 실패했다.
        registry.record_failure(LAN, FailureReason::PageFailed, None);

        assert_eq!(
            shown(&registry),
            [
                (
                    DESK.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::PageFailed)
                ),
            ]
        );
    }

    #[test]
    fn failure_hidden_behind_a_window_of_its_device_takes_its_place_once_the_window_is_gone() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(LAN, FailureReason::NoAnswer, None);
        // 나중에 실패한 장치에는 실패를 보여 주는 창이 아직 떠 있다. 목록에 나오는 것은 그 창의 상태다.
        registry.record_failure(DESK, FailureReason::PageFailed, None);
        registry.insert(WINDOW, DESK, None);
        registry.apply_report(WINDOW, report(ViewerPhase::Failed));

        // 창의 상태는 실패 기록이 아니다. 실패 기록이 아닌 것들과 함께 앞에 온다.
        assert_eq!(
            shown(&registry),
            [
                (DESK.to_string(), ViewerPhase::Failed, None),
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
            ]
        );

        // 창이 닫혀 기록이 드러나면 그 기록을 남긴 차례에 놓인다.
        registry.remove(WINDOW);
        assert_eq!(
            shown(&registry),
            [
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
                (
                    DESK.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::PageFailed)
                ),
            ]
        );
    }

    #[test]
    fn later_failure_of_a_device_replaces_its_earlier_record() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(DESK, FailureReason::NoAnswer, Some("책상".into()));

        let state = registry.record_failure(DESK, FailureReason::PageFailed, Some("책상".into()));

        assert_eq!(state.reason, Some(FailureReason::PageFailed));
        assert_eq!(registry.list().len(), 1);
    }

    #[test]
    fn dismissing_a_failure_leaves_everything_else_of_the_device_alone() {
        let mut registry = ViewerRegistry::default();
        let ticket = begin(&mut registry, DESK);
        // 확인하는 사이에 그 장치의 다른 열기가 실패했다.
        registry.record_failure(DESK, FailureReason::PageFailed, None);
        registry.record_failure(LAN, FailureReason::NoAnswer, None);

        assert!(registry.dismiss_failure(DESK));

        // 그 장치의 확인은 그대로 돈다. 다른 장치의 실패도 그대로다.
        assert!(registry.is_pending(DESK, ticket));
        assert_eq!(
            shown(&registry),
            [
                (DESK.to_string(), ViewerPhase::Opening, None),
                (
                    LAN.to_string(),
                    ViewerPhase::Failed,
                    Some(FailureReason::NoAnswer)
                ),
            ]
        );
        assert!(!registry.dismiss_failure(DESK));
    }

    #[test]
    fn closing_a_device_that_has_only_records_leaves_nothing_of_it() {
        let mut registry = ViewerRegistry::default();
        registry.record_failure(DESK, FailureReason::NoAnswer, None);
        registry.record_failure(LAN, FailureReason::NoAnswer, None);

        assert!(registry.end_records(DESK));

        // 남은 것이 없으니 부른 쪽이 닫혔다고 알린다. 다른 장치의 기록은 그대로다.
        assert_eq!(registry.aggregate(DESK), None);
        assert_eq!(
            shown(&registry),
            [(
                LAN.to_string(),
                ViewerPhase::Failed,
                Some(FailureReason::NoAnswer)
            )]
        );
        assert!(!registry.end_records(DESK));
    }
}
