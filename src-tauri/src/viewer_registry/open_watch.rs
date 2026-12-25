//! 모바일: `main` WebView 를 호스트로 보낸 뒤 호스트의 문서가 뜨는지 지켜보는 기록.
//!
//! 모바일은 WebView 하나가 목록 화면과 호스트의 페이지를 오간다. 호스트로 보내는 순간부터 목록 화면에 줄
//! 답과 이벤트를 막는다(`docs/ARCHITECTURE.md` 6절). 그런데 호스트가 문서를 주지 않으면(내용 없는 답,
//! 파일을 내려받게 하는 답, 다른 출처로 넘기는 답, 답 없음) 목록 화면이 그대로 떠 있는 채로 막힌 상태가
//! 끝나지 않는다. 그래서 열기마다 번호를 매기고, 정해 둔 시간 안에 호스트의 문서가 스스로 알려 오지 않으면
//! 그 열기를 포기한다.
//!
//! 여기에는 판단과 기록만 둔다. 시간을 재고 WebView 를 움직이는 일은 `viewer/mobile.rs` 가 한다.

use std::time::Duration;

use super::{ViewerEntry, ViewerPhase, ViewerRegistry, ViewerState};

/// 호스트로 보낸 뒤 호스트의 문서가 스스로 알려 오기를 기다리는 시간.
///
/// 에뮬레이터(API 36, WebView 133)에서 가짜 호스트로 재면 페이지는 1초 안에 뜨고, shim 의 첫 보고는 문서가
/// 뜬 뒤 0.3초쯤에 온다. 실제 호스트는 더 느릴 수 있어 넉넉히 잡는다. 페이지를 7초, 15초 늦게 주는 호스트도
/// 열려야 하고, 처음에 답이 없던 호스트가 깨어나는 경우를 위해 TCP 가 연결 요청을 다시 보내는 때
/// (1·3·7·15초)의 마지막까지는 기다린다. 이보다 길게 잡으면 문서를 주지 않는 답 뒤에 목록 화면이 그만큼
/// 오래 멈춰 보인다.
pub const HOST_DOCUMENT_TIMEOUT: Duration = Duration::from_secs(20);

/// 포기한 열기를 목록 화면에 알리려고 남기는 기록의 이름. 창이 아니다.
/// `#` 은 Tauri 의 창 이름에 쓸 수 없는 글자라서 어느 WebView 의 이름과도 겹치지 않는다.
const FAILED_OPEN_RECORD: &str = "#failed-open";

/// 감시 시간이 다 됐을 때 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchVerdict {
    /// 그 열기는 이미 끝났거나(호스트의 문서가 떴다, 목록 화면으로 돌아왔다) 다른 열기로 바뀌었다.
    Leave,
    /// 호스트의 문서가 뜨지 않았다. 목록 화면으로 되돌린다.
    GiveUp,
}

/// 목록 화면이 장치를 닫으라고 했을 때(`close_viewer`) 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseVerdict {
    /// WebView 가 그 장치로 가 있거나 가는 중이다. 목록 화면으로 되돌린다.
    GoHome,
    /// 그 장치의 페이지는 없다. 화면은 그대로 두고, 그 장치가 닫혔다고만 알린다.
    AlreadyHome,
}

#[derive(Debug, Default)]
pub(super) struct OpenWatch {
    /// 지금까지 시작한 열기의 수. 열기마다 하나씩 늘어 그 열기의 번호가 된다.
    last_serial: u64,
    /// 호스트의 문서를 아직 보지 못한 열기의 번호. 지켜볼 열기가 없으면 `None`.
    waiting: Option<u64>,
    /// 목록 화면이 떠 있는 채로 그 주소를 다시 불러 놓고(포기, 닫기) 뜨기를 기다리는 중인가.
    /// 그동안에는 새 열기를 받지 않는다([`ViewerRegistry::begin_open`]).
    returning: bool,
}

impl ViewerRegistry {
    /// `label` 의 WebView 를 `origin` 으로 보내기 직전에 부른다. 그 WebView 의 앞선 기록을 지우고 새로
    /// 등록한 뒤, 이 열기의 번호를 돌려준다. 앞선 열기의 감시는 이때부터 아무것도 하지 않는다.
    ///
    /// 목록 화면으로 돌아가는 중이면 등록하지 않고 `None` 을 돌려준다. 그 사이에 등록하면 곧 뜨는 목록 화면이
    /// 그 등록을 지운다([`ViewerRegistry::end_open`]). 뒤따라 호스트의 페이지가 뜨면 등록 없이 떠서, 목록 화면에
    /// 줄 답과 이벤트가 그 페이지로 들어간다. 목록 화면이 다시 뜬 뒤에는 평소대로 열린다.
    pub fn begin_open(&mut self, label: &str, origin: &str, title: Option<String>) -> Option<u64> {
        if self.open_watch.returning {
            return None;
        }
        // 호스트의 페이지가 뜨려는 참이다. 앞서 포기한 다른 장치의 기록이 남아 있으면 안 된다.
        self.entries.remove(FAILED_OPEN_RECORD);
        self.insert(label, origin, title);
        let serial = self.open_watch.last_serial.wrapping_add(1);
        self.open_watch.last_serial = serial;
        self.open_watch.waiting = Some(serial);
        Some(serial)
    }

    /// 목록 화면을 다시 부르지 못했다. 돌아가는 중이라는 기록을 거둔다.
    /// 남겨 두면 그 화면이 뜰 일이 없으므로 새 열기가 끝내 막힌다.
    pub fn abandon_return(&mut self) {
        self.open_watch.returning = false;
    }

    /// 호스트의 문서가 떴다고 스스로 알려 왔다(shim 의 보고). 감시를 끝낸다.
    pub fn host_document_seen(&mut self) {
        self.open_watch.waiting = None;
    }

    /// 열기가 끝났다: 목록 화면이 다시 떴거나, 이동을 시작하지도 못했다.
    /// 등록을 지우고 [`ViewerRegistry::remove`] 처럼 그 장치의 남은 상태를 돌려준다.
    ///
    /// 포기한 열기였으면 그 상태는 `failed` 이고, 다음 열기나 [`ViewerRegistry::dismiss_failed_open`] 까지
    /// [`ViewerRegistry::list`] 에 남는다. 목록 화면은 다시 뜬 뒤에 그것을 읽어 실패를 알린다.
    pub fn end_open(&mut self, label: &str) -> Option<ViewerState> {
        self.open_watch.waiting = None;
        self.open_watch.returning = false;
        self.remove(label)
    }

    /// `serial` 번 열기의 감시 시간이 다 됐다. 그 열기가 아직 호스트의 문서를 기다리는 중이면 포기한다.
    ///
    /// 포기해도 `label` 의 등록은 지우지 않는다. 부른 쪽이 목록 화면으로 되돌리고, 목록 화면이 실제로
    /// 다시 뜰 때([`ViewerRegistry::end_open`])까지는 호스트의 문서가 늦게 뜰 수 있기 때문이다.
    /// 그 장치에는 「연결 실패」 기록을 남긴다. 그때부터 목록 화면이 다시 뜰 때까지는 새 열기를 받지 않는다.
    pub fn expire_open(&mut self, label: &str, serial: u64) -> WatchVerdict {
        if self.open_watch.waiting != Some(serial) {
            return WatchVerdict::Leave;
        }
        self.open_watch.waiting = None;
        let Some(origin) = self.origin_of(label).map(str::to_string) else {
            return WatchVerdict::Leave;
        };
        let record = ViewerEntry::new(&origin, ViewerPhase::Failed, None);
        self.entries.insert(FAILED_OPEN_RECORD.to_string(), record);
        self.open_watch.returning = true;
        WatchVerdict::GiveUp
    }

    /// 목록 화면이 `origin` 장치를 닫으라고 했다. 그 장치에 남은 「연결 실패」 표시를 지우고 할 일을 돌려준다.
    ///
    /// `label` 의 WebView 가 그 장치로 가 있을 때만 목록 화면으로 되돌린다. 표시만 남은 장치를 닫는 것은
    /// 표시를 지우는 일이라 화면을 다시 부를 까닭이 없고, 다른 장치를 여는 중이면 그 열기를 취소해서도 안 된다.
    ///
    /// 되돌릴 때는 그 열기의 감시를 끝낸다(사용자가 스스로 닫은 것을 「연결 실패」로 남기지 않는다).
    /// 그때부터 목록 화면이 다시 뜰 때까지는 새 열기를 받지 않는다.
    pub fn close_open(&mut self, label: &str, origin: &str) -> CloseVerdict {
        self.dismiss_failed_open(origin);
        if self.origin_of(label) != Some(origin) {
            return CloseVerdict::AlreadyHome;
        }
        self.open_watch.waiting = None;
        self.open_watch.returning = true;
        CloseVerdict::GoHome
    }

    /// 포기한 열기의 「연결 실패」 표시를 지운다. 그 장치의 표시가 있었으면 `true`.
    pub fn dismiss_failed_open(&mut self, origin: &str) -> bool {
        if self.origin_of(FAILED_OPEN_RECORD) != Some(origin) {
            return false;
        }
        self.entries.remove(FAILED_OPEN_RECORD);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = "main";
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const LAN: &str = "http://192.168.0.10:7444";
    /// 확인에 쓴 느린 호스트가 페이지를 내주는 데 걸린 시간.
    const SLOW_HOST: Duration = Duration::from_secs(7);
    // 그런 호스트도 넉넉히 열려야 한다. 기다리는 시간을 줄이다가 이 선을 넘으면 테스트가 컴파일되지 않는다.
    const _: () = assert!(HOST_DOCUMENT_TIMEOUT.as_secs() >= 2 * SLOW_HOST.as_secs());

    fn try_open(registry: &mut ViewerRegistry, origin: &str) -> Option<u64> {
        registry.begin_open(MAIN, origin, Some("책상".into()))
    }

    fn open(registry: &mut ViewerRegistry, origin: &str) -> u64 {
        try_open(registry, origin).expect("열기")
    }

    fn phases(registry: &ViewerRegistry) -> Vec<(String, ViewerPhase)> {
        registry
            .list()
            .into_iter()
            .map(|state| (state.id, state.phase))
            .collect()
    }

    #[test]
    fn host_that_shows_no_document_in_time_is_given_up() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);

        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);

        // 등록은 그대로다. 목록 화면이 실제로 다시 뜰 때까지는 답과 이벤트가 계속 막혀 있어야 한다.
        assert_eq!(registry.origin_of(MAIN), Some(DESK));
        // 목록 화면이 다시 뜨면 그 장치가 「연결 실패」로 남는다.
        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Failed);
        assert_eq!(registry.origin_of(MAIN), None);
        assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
    }

    #[test]
    fn host_document_that_reported_in_time_is_left_alone() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.host_document_seen();

        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::Leave);

        assert_eq!(registry.origin_of(MAIN), Some(DESK));
        assert_eq!(
            phases(&registry),
            [(DESK.to_string(), ViewerPhase::Opening)]
        );
        // 보고 나서 목록으로 돌아오면 평소처럼 닫힌 것이다.
        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Closed);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn watch_of_an_earlier_open_cannot_end_a_later_one() {
        let mut registry = ViewerRegistry::default();
        let first = open(&mut registry, DESK);
        // 첫 열기가 끝나기 전에 다른 장치를 열었다.
        let second = open(&mut registry, LAN);
        assert_ne!(first, second);

        assert_eq!(registry.expire_open(MAIN, first), WatchVerdict::Leave);

        assert_eq!(registry.origin_of(MAIN), Some(LAN));
        assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);
        // 두 번째 열기는 자기 시간이 다 됐을 때만 포기한다.
        assert_eq!(registry.expire_open(MAIN, second), WatchVerdict::GiveUp);
    }

    #[test]
    fn same_device_opened_again_starts_a_watch_of_its_own() {
        let mut registry = ViewerRegistry::default();
        let first = open(&mut registry, DESK);
        let second = open(&mut registry, DESK);

        assert_eq!(registry.expire_open(MAIN, first), WatchVerdict::Leave);
        registry.host_document_seen();
        assert_eq!(registry.expire_open(MAIN, second), WatchVerdict::Leave);
        assert_eq!(
            phases(&registry),
            [(DESK.to_string(), ViewerPhase::Opening)]
        );
    }

    #[test]
    fn returning_to_the_launcher_first_ends_the_watch() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        // 뒤로 가기나 「연결 끊기」로 목록 화면이 먼저 다시 떴다.
        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Closed);

        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::Leave);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn watch_gives_up_only_once() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);

        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::Leave);
    }

    #[test]
    fn document_arriving_after_the_give_up_does_not_take_the_failure_back() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);
        // 목록 화면으로 돌아가는 사이에 호스트의 문서가 늦게 떠서 보고했다. 이미 되돌리는 중이다.
        registry.host_document_seen();

        registry.end_open(MAIN);

        assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
    }

    #[test]
    fn next_open_clears_the_failure_of_the_previous_one() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.expire_open(MAIN, serial);
        registry.end_open(MAIN);

        // 다른 장치를 열면 호스트의 페이지가 `main` 을 맡는다. 그동안 앞선 장치의 기록이 남아 있으면 안 된다.
        open(&mut registry, LAN);
        assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);

        registry.host_document_seen();
        registry.end_open(MAIN);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn failed_device_opened_again_shows_the_new_attempt() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.expire_open(MAIN, serial);
        registry.end_open(MAIN);

        let again = open(&mut registry, DESK);

        assert_eq!(
            phases(&registry),
            [(DESK.to_string(), ViewerPhase::Opening)]
        );
        // 다시 실패하면 다시 「연결 실패」다.
        assert_eq!(registry.expire_open(MAIN, again), WatchVerdict::GiveUp);
        registry.end_open(MAIN);
        assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
    }

    #[test]
    fn failure_is_dismissed_for_its_own_device_only() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.expire_open(MAIN, serial);
        registry.end_open(MAIN);

        assert!(!registry.dismiss_failed_open(LAN));
        assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
        assert!(registry.dismiss_failed_open(DESK));
        assert!(registry.list().is_empty());
        assert!(!registry.dismiss_failed_open(DESK));
    }

    #[test]
    fn closing_the_device_main_was_sent_to_goes_back_to_the_launcher() {
        let mut registry = ViewerRegistry::default();
        open(&mut registry, DESK);

        // 호스트의 페이지를 기다리는 중이든 이미 떠 있든, 그 장치를 닫으면 목록 화면으로 되돌린다.
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::GoHome);
        // 등록은 목록 화면이 실제로 다시 뜰 때 지운다. 그때까지는 답과 이벤트가 계속 막혀 있어야 한다.
        assert_eq!(registry.origin_of(MAIN), Some(DESK));
    }

    #[test]
    fn clearing_a_failure_mark_does_not_move_the_launcher() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.expire_open(MAIN, serial);
        registry.end_open(MAIN);

        // 목록 화면이 떠 있고 남은 것은 표시뿐이다. 표시만 지우고 화면은 그대로 둔다.
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::AlreadyHome);
        assert!(registry.list().is_empty());
        // 지울 표시가 없어도 같다. 목록 화면을 다시 부를 까닭이 없다.
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::AlreadyHome);
    }

    #[test]
    fn closing_another_device_does_not_cancel_the_open_in_progress() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, LAN);

        // 목록 화면에 남아 있던 다른 장치의 표시를 지우려는 것이다. 지금 여는 장치는 건드리지 않는다.
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::AlreadyHome);

        assert_eq!(registry.origin_of(MAIN), Some(LAN));
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);
    }

    #[test]
    fn closing_a_given_up_device_before_the_launcher_is_back_leaves_no_mark() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        registry.expire_open(MAIN, serial);

        // 포기하고 목록 화면을 부르는 사이에 그 장치를 닫았다. 다시 뜬 목록 화면에 표시가 남지 않는다.
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::GoHome);
        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Closed);
        assert!(registry.list().is_empty());
    }

    #[test]
    fn open_is_refused_between_a_give_up_and_the_launcher_coming_back() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);

        // 목록 화면을 다시 불렀고 아직 뜨지 않았다. 이때 등록한 열기는 곧 뜨는 목록 화면이 지워 버린다.
        // 그 뒤에 호스트의 페이지가 뜨면 등록 없이 떠서, 목록 화면에 줄 답과 이벤트가 그 페이지로 들어간다.
        assert_eq!(try_open(&mut registry, LAN), None);
        // 거절은 아무것도 바꾸지 않는다. 포기한 장치의 등록과 「연결 실패」 기록이 그대로다.
        assert_eq!(registry.origin_of(MAIN), Some(DESK));

        // 목록 화면이 다시 뜨면 평소대로 연다.
        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Failed);
        assert!(try_open(&mut registry, LAN).is_some());
        assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);
    }

    #[test]
    fn open_is_refused_while_a_closed_device_is_on_its_way_back_to_the_launcher() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::GoHome);

        assert_eq!(try_open(&mut registry, LAN), None);
        // 사용자가 스스로 닫은 열기다. 감시 시간이 다 돼도 「연결 실패」로 남기지 않는다.
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::Leave);

        let left = registry.end_open(MAIN).expect("등록된 창");
        assert_eq!(left.phase, ViewerPhase::Closed);
        assert!(registry.list().is_empty());
        assert!(try_open(&mut registry, LAN).is_some());
    }

    #[test]
    fn return_that_could_not_start_does_not_block_later_opens() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::GiveUp);

        // 목록 화면을 다시 부르지 못했다. 막아 둔 채로 두면 다른 장치를 여는 길까지 없어진다.
        registry.abandon_return();

        assert!(try_open(&mut registry, LAN).is_some());
        assert_eq!(registry.origin_of(MAIN), Some(LAN));
    }

    #[test]
    fn open_that_could_not_start_leaves_nothing_behind() {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        // 이동을 시작하지 못해 바로 되돌렸다.
        registry.end_open(MAIN);

        assert_eq!(registry.expire_open(MAIN, serial), WatchVerdict::Leave);
        assert_eq!(registry.origin_of(MAIN), None);
        assert!(registry.list().is_empty());
    }
}
