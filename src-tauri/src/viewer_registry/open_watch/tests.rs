//! 모바일의 열기가 끝나는 길마다 기록과 감시, 가림 화면에 바라는 상태가 어떻게 남는지 확인한다.
//! 모바일에서만 쓰는 규칙이지만 데스크톱의 테스트로 돌린다.

use super::super::{ViewerPhase, ViewerReport};
use super::*;

/// 가림 화면에 바라는 상태가 열기의 길마다 어떻게 바뀌는지.
mod cover;
/// 사용자가 그만둔 열기가 꺼내 쓴 토큰이 어떻게 되는지.
mod token;

const MAIN: &str = "main";
const DESK: &str = "https://desk.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";
/// 열 때 넘기는 장치의 이름.
const DEVICE_NAME: &str = "책상";
/// 호스트의 페이지가 보고에 싣는 문서 제목.
const PAGE_TITLE: &str = "DESK · TailRemote";
/// 확인에 쓴 느린 호스트가 페이지를 내주는 데 걸린 시간.
const SLOW_HOST: Duration = Duration::from_secs(7);
// 그런 호스트도 넉넉히 열려야 한다. 기다리는 시간을 줄이다가 이 선을 넘으면 테스트가 컴파일되지 않는다.
const _: () = assert!(HOST_DOCUMENT_TIMEOUT.as_secs() >= 2 * SLOW_HOST.as_secs());

fn try_open(registry: &mut ViewerRegistry, origin: &str) -> Option<u64> {
    registry.begin_open(MAIN, origin, Some(DEVICE_NAME.into()))
}

fn open(registry: &mut ViewerRegistry, origin: &str) -> u64 {
    try_open(registry, origin).expect("열기")
}

/// 감시 시간이 다 됐을 때 그 열기를 포기했는가.
fn gives_up(registry: &mut ViewerRegistry, serial: u64) -> bool {
    registry.expire_open(MAIN, serial).is_some()
}

/// shim 없는 문서가 떴다고 그 열기를 실패로 끝냈는가.
fn fails(registry: &mut ViewerRegistry, serial: u64) -> bool {
    registry
        .fail_open(MAIN, serial, FailureReason::PageFailed)
        .is_some()
}

fn phases(registry: &ViewerRegistry) -> Vec<(String, ViewerPhase)> {
    registry
        .list()
        .into_iter()
        .map(|state| (state.id, state.phase))
        .collect()
}

/// 호스트의 페이지가 자기 제목을 실어 보고했다.
fn page_reports(registry: &mut ViewerRegistry) {
    let report = ViewerReport {
        phase: ViewerPhase::Connected,
        title: Some(PAGE_TITLE.into()),
        codec: None,
        width: None,
        height: None,
        fps: None,
    };
    registry.apply_report(MAIN, report).expect("등록된 창");
    registry.host_document_seen();
}

/// 목록 화면이 다시 떴다: 뜨기 시작할 때 등록을 지우고, 다 떴을 때 가림 화면을 내려 둔다.
fn launcher_is_back(registry: &mut ViewerRegistry) -> Option<ViewerState> {
    let left = registry.end_open(MAIN);
    registry.uncover_launcher(MAIN);
    left
}

#[test]
fn host_that_shows_no_document_in_time_is_given_up() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);

    // 포기한 장치를 돌려준다. 부른 쪽이 그 장치의 토큰을 되돌리는 데 쓴다.
    assert_eq!(registry.expire_open(MAIN, serial).as_deref(), Some(DESK));

    // 등록은 그대로다. 목록 화면이 실제로 다시 뜰 때까지는 답과 이벤트가 계속 막혀 있어야 한다.
    assert_eq!(registry.origin_of(MAIN), Some(DESK));
    // 목록 화면이 다시 뜨면 그 장치가 「연결 실패」로 남는다. 까닭과 장치의 이름이 실려 있어야 안내를 쓸 수 있다.
    let left = registry.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Failed);
    assert_eq!(left.reason, Some(FailureReason::PageFailed));
    assert_eq!(left.title.as_deref(), Some(DEVICE_NAME));
    assert_eq!(registry.origin_of(MAIN), None);
    assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
}

#[test]
fn host_document_that_reported_in_time_is_left_alone() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    registry.host_document_seen();

    assert!(!gives_up(&mut registry, serial));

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
fn early_report_leaves_the_cover_up_the_watch_running_and_the_host_not_shown() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    let raised = registry.cover();

    // 호스트의 문서가 시작되자마자 shim 이 보낸 이른 보고다. 문서는 아직 읽히는 중이고 그려진 것이 없다.
    let shown = registry.host_document_reported(true);

    // 호스트의 문서가 떴다고 치지 않는다. 작은 창(PIP)으로 남길 화면도 아직 없다.
    assert!(!shown);
    assert_eq!(registry.cover(), raised);
    assert!(registry.is_waiting(serial));
    // 그 문서가 끝내 다 읽히지 않으면 감시가 그 열기를 포기한다.
    assert!(gives_up(&mut registry, serial));
}

#[test]
fn first_report_that_is_not_early_ends_what_the_early_one_left_alone() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    registry.host_document_reported(true);
    let raised = registry.cover();

    // 문서를 다 읽은 뒤의 첫 보고다.
    let shown = registry.host_document_reported(false);

    assert!(shown);
    let lowered = registry.cover();
    assert!(!lowered.shown);
    assert_ne!(lowered.turn, raised.turn);
    assert!(!registry.is_waiting(serial));
    assert!(!gives_up(&mut registry, serial));
}

#[test]
fn cancel_after_only_an_early_report_still_closes_the_open() {
    let mut registry = ViewerRegistry::default();
    open(&mut registry, DESK);
    registry.host_document_reported(true);

    // 가림 화면이 아직 올라와 있다. 그 밑의 문서는 다 읽히지 않았으므로 연결된 화면으로 치지 않고 닫는다.
    assert_eq!(registry.cancel_open(MAIN), CloseVerdict::GoHome);
}

#[test]
fn report_that_arrives_while_returning_is_not_taken_whether_early_or_not() {
    for early in [true, false] {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        assert!(fails(&mut registry, serial));
        let cover = registry.cover();

        assert!(!registry.host_document_reported(early), "{early}");

        assert_eq!(registry.cover(), cover, "{early}");
    }
}

#[test]
fn watch_of_an_earlier_open_cannot_end_a_later_one() {
    let mut registry = ViewerRegistry::default();
    let first = open(&mut registry, DESK);
    // 첫 열기가 끝나기 전에 다른 장치를 열었다.
    let second = open(&mut registry, LAN);
    assert_ne!(first, second);

    assert!(!gives_up(&mut registry, first));

    assert_eq!(registry.origin_of(MAIN), Some(LAN));
    assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);
    // 두 번째 열기는 자기 시간이 다 됐을 때만 포기한다.
    assert_eq!(registry.expire_open(MAIN, second).as_deref(), Some(LAN));
}

#[test]
fn same_device_opened_again_starts_a_watch_of_its_own() {
    let mut registry = ViewerRegistry::default();
    let first = open(&mut registry, DESK);
    let second = open(&mut registry, DESK);

    assert!(!gives_up(&mut registry, first));
    registry.host_document_seen();
    assert!(!gives_up(&mut registry, second));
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

    assert!(!gives_up(&mut registry, serial));
    assert!(registry.list().is_empty());
}

#[test]
fn watch_gives_up_only_once() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);

    assert!(gives_up(&mut registry, serial));
    assert!(!gives_up(&mut registry, serial));
}

#[test]
fn document_arriving_after_the_give_up_does_not_take_the_failure_back() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));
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
    assert!(gives_up(&mut registry, again));
    registry.end_open(MAIN);
    assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
}

#[test]
fn sending_main_to_a_host_clears_the_failures_of_every_device() {
    let mut registry = ViewerRegistry::default();
    // 연결 전 확인에서 실패한 장치들의 기록이 목록 화면에 남아 있다.
    registry.record_failure(DESK, FailureReason::TailscaleOff, None);
    registry.record_failure(LAN, FailureReason::NoAnswer, None);

    open(&mut registry, LAN);

    // 호스트의 페이지를 보고 돌아왔을 때 지난 실패의 안내가 다시 보이면 안 된다.
    assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);
}

#[test]
fn failure_is_dismissed_for_its_own_device_only() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    registry.expire_open(MAIN, serial);
    registry.end_open(MAIN);

    assert!(!registry.end_records(LAN));
    assert_eq!(phases(&registry), [(DESK.to_string(), ViewerPhase::Failed)]);
    assert!(registry.end_records(DESK));
    assert!(registry.list().is_empty());
    assert!(!registry.end_records(DESK));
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

    // 목록 화면이 떠 있고 남은 것은 표시뿐이다. 표시는 부른 쪽이 지우고(`end_records`), 화면은 그대로 둔다.
    assert!(registry.end_records(DESK));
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
    assert!(gives_up(&mut registry, serial));
}

#[test]
fn closing_a_given_up_device_before_the_launcher_is_back_leaves_no_mark() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    registry.expire_open(MAIN, serial);

    // 포기하고 목록 화면을 부르는 사이에 그 장치를 닫았다. 닫는 쪽은 기록부터 지운다(`end_records`).
    // 다시 뜬 목록 화면에 표시가 남지 않는다.
    assert!(registry.end_records(DESK));
    assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::GoHome);
    let left = registry.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Closed);
    assert!(registry.list().is_empty());
}

#[test]
fn open_is_refused_between_a_give_up_and_the_launcher_coming_back() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));
    let before = registry.cover();

    // 목록 화면을 다시 불렀고 아직 뜨지 않았다. 이때 등록한 열기는 곧 뜨는 목록 화면이 지워 버린다.
    // 그 뒤에 호스트의 페이지가 뜨면 등록 없이 떠서, 목록 화면에 줄 답과 이벤트가 그 페이지로 들어간다.
    assert_eq!(try_open(&mut registry, LAN), None);
    // 거절은 아무것도 바꾸지 않는다. 포기한 장치의 등록과 「연결 실패」 기록, 가림 화면이 그대로다.
    assert_eq!(registry.origin_of(MAIN), Some(DESK));
    assert_eq!(registry.cover(), before);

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
    assert!(!gives_up(&mut registry, serial));

    let left = registry.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Closed);
    assert!(registry.list().is_empty());
    assert!(try_open(&mut registry, LAN).is_some());
}

#[test]
fn return_that_could_not_start_does_not_block_later_opens() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));

    // 목록 화면을 다시 부르지 못했다. 막아 둔 채로 두면 다른 장치를 여는 길까지 없어진다.
    registry.abandon_return();

    assert!(try_open(&mut registry, LAN).is_some());
    assert_eq!(registry.origin_of(MAIN), Some(LAN));
}

#[test]
fn new_open_is_checked_first_while_the_launcher_is_shown() {
    let mut registry = ViewerRegistry::default();
    assert_eq!(
        registry.open_standing(MAIN, DESK),
        OpenStanding::Elsewhere,
        "앱을 막 켰을 때"
    );

    // 앞선 열기를 포기하고 목록 화면이 다시 떴다.
    let serial = open(&mut registry, DESK);
    registry.expire_open(MAIN, serial);
    registry.end_open(MAIN);

    assert_eq!(registry.open_standing(MAIN, DESK), OpenStanding::Elsewhere);
}

#[test]
fn device_main_was_already_sent_to_needs_no_new_open() {
    let mut registry = ViewerRegistry::default();
    open(&mut registry, DESK);

    // 호스트의 문서를 기다리는 중이든 이미 떠 있든 같다. 다시 열면 같은 열기를 처음부터 다시 시작하게 된다.
    assert_eq!(
        registry.open_standing(MAIN, DESK),
        OpenStanding::AlreadyThere
    );
    registry.host_document_seen();
    assert_eq!(
        registry.open_standing(MAIN, DESK),
        OpenStanding::AlreadyThere
    );
    // 다른 장치는 새 열기다.
    assert_eq!(registry.open_standing(MAIN, LAN), OpenStanding::Elsewhere);
}

#[test]
fn no_open_is_taken_while_main_is_on_its_way_back_to_the_launcher() {
    let mut given_up = ViewerRegistry::default();
    let serial = open(&mut given_up, DESK);
    given_up.expire_open(MAIN, serial);
    let mut closed = ViewerRegistry::default();
    open(&mut closed, DESK);
    closed.close_open(MAIN, DESK);

    for registry in [&given_up, &closed] {
        // 떠나는 중인 그 장치도 「이미 가 있다」가 아니다. 곧 목록 화면이 뜬다.
        assert_eq!(registry.open_standing(MAIN, DESK), OpenStanding::Returning);
        assert_eq!(registry.open_standing(MAIN, LAN), OpenStanding::Returning);
    }

    // 목록 화면을 다시 부르지 못했으면 막아 두지 않는다.
    given_up.abandon_return();
    assert_ne!(given_up.open_standing(MAIN, LAN), OpenStanding::Returning);
}

#[test]
fn open_that_could_not_start_leaves_nothing_behind() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);

    // 이동을 시작하지 못해 바로 되돌렸다.
    assert!(registry.abort_open(MAIN, serial));

    assert!(!gives_up(&mut registry, serial));
    assert_eq!(registry.origin_of(MAIN), None);
    assert!(registry.list().is_empty());
    // 가림 화면 밑에 목록 화면이 그대로 있다. 내려 두어야 다시 쓸 수 있다.
    assert!(!registry.cover().shown);
    assert!(try_open(&mut registry, LAN).is_some());
}

#[test]
fn undoing_an_open_that_was_closed_or_replaced_meanwhile_changes_nothing() {
    // 가림 화면이 올라오기를 기다리는 사이에 사용자가 그만뒀다. 목록 화면을 이미 다시 불렀다.
    let mut closed = ViewerRegistry::default();
    let serial = open(&mut closed, DESK);
    closed.close_open(MAIN, DESK);

    assert!(!closed.abort_open(MAIN, serial));

    // 돌아가는 중이라는 기록이 남아 있어야 그 화면이 뜨기 전에 새 열기를 받지 않는다.
    assert_eq!(closed.origin_of(MAIN), Some(DESK));
    assert_eq!(closed.open_standing(MAIN, LAN), OpenStanding::Returning);

    // 그 사이에 다른 장치의 열기가 `main` 을 차지했다. 그 열기를 건드리면 안 된다.
    let mut replaced = ViewerRegistry::default();
    let first = open(&mut replaced, DESK);
    let second = open(&mut replaced, LAN);

    assert!(!replaced.abort_open(MAIN, first));

    assert_eq!(replaced.origin_of(MAIN), Some(LAN));
    assert!(replaced.is_waiting(second));
    assert!(replaced.cover().shown);
}

#[test]
fn document_without_the_shim_fails_the_open_before_its_time_is_up() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);

    let failed = registry.fail_open(MAIN, serial, FailureReason::PageFailed);

    assert_eq!(failed.as_deref(), Some(DESK));
    // 포기했을 때와 같다: 등록은 남고, 목록 화면이 뜰 때까지 새 열기를 받지 않는다.
    assert_eq!(registry.origin_of(MAIN), Some(DESK));
    assert_eq!(registry.open_standing(MAIN, LAN), OpenStanding::Returning);
    assert!(registry.cover().shown);
    // 감시가 뒤늦게 돌아도 할 일이 없다.
    assert!(!gives_up(&mut registry, serial));
    let left = registry.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Failed);
    assert_eq!(left.reason, Some(FailureReason::PageFailed));
    assert_eq!(left.title.as_deref(), Some(DEVICE_NAME));
}

#[test]
fn fail_open_is_ignored_while_main_is_on_its_way_back_to_the_launcher() {
    // 이미 실패로 끝낸 열기다. 늦게 온 판단이 까닭을 바꾸거나 가림 화면을 다시 올리라고 하면 안 된다.
    let mut failed = ViewerRegistry::default();
    let serial = open(&mut failed, DESK);
    assert!(fails(&mut failed, serial));
    let cover = failed.cover();

    let again = failed.fail_open(MAIN, serial, FailureReason::NotTailRemote);

    assert_eq!(again, None);
    assert_eq!(failed.cover(), cover);
    let left = failed.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.reason, Some(FailureReason::PageFailed));

    // 사용자가 스스로 닫아 돌아가는 중이다. 그 사이에 떠난 문서를 두고 실패라고 하지 않는다.
    let mut closed = ViewerRegistry::default();
    let serial = open(&mut closed, DESK);
    closed.close_open(MAIN, DESK);

    assert!(!fails(&mut closed, serial));

    let left = closed.end_open(MAIN).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Closed);
    assert!(closed.list().is_empty());
}

#[test]
fn fail_open_is_ignored_for_an_open_that_is_over_or_was_replaced() {
    let mut registry = ViewerRegistry::default();
    let first = open(&mut registry, DESK);
    registry.host_document_seen();
    // 목록 화면으로 돌아온 뒤에, 떠나기 전에 물어 둔 것의 답이 왔다.
    launcher_is_back(&mut registry);

    assert!(!fails(&mut registry, first));

    assert!(registry.list().is_empty());
    assert!(!registry.cover().shown);

    // 그 답이 다음 열기가 시작된 뒤에 왔다. 다른 장치의 열기를 실패로 끝내면 안 된다.
    let second = open(&mut registry, LAN);

    assert!(!fails(&mut registry, first));

    assert_eq!(registry.origin_of(MAIN), Some(LAN));
    assert!(registry.is_waiting(second));
    assert_eq!(phases(&registry), [(LAN.to_string(), ViewerPhase::Opening)]);
}

#[test]
fn open_is_waiting_only_until_it_is_seen_failed_closed_or_replaced() {
    let mut seen = ViewerRegistry::default();
    let serial = open(&mut seen, DESK);
    assert!(seen.is_waiting(serial));
    seen.host_document_seen();
    assert!(!seen.is_waiting(serial));

    let mut failed = ViewerRegistry::default();
    let serial = open(&mut failed, DESK);
    assert!(fails(&mut failed, serial));
    assert!(!failed.is_waiting(serial));

    // 가림 화면이 올라오기를 기다리는 사이에 닫았다. 호스트로 보내면 안 된다.
    let mut closed = ViewerRegistry::default();
    let serial = open(&mut closed, DESK);
    closed.close_open(MAIN, DESK);
    assert!(!closed.is_waiting(serial));

    let mut replaced = ViewerRegistry::default();
    let first = open(&mut replaced, DESK);
    let second = open(&mut replaced, LAN);
    assert!(!replaced.is_waiting(first));
    assert!(replaced.is_waiting(second));
}

#[test]
fn open_number_is_known_only_while_main_is_sent_to_a_host() {
    let mut registry = ViewerRegistry::default();
    assert_eq!(registry.open_serial(MAIN), None);

    let serial = open(&mut registry, DESK);

    // 호스트의 문서가 뜬 뒤에도 그 열기의 번호다. 나중에 뜬 문서를 두고 물을 때 쓴다.
    assert_eq!(registry.open_serial(MAIN), Some(serial));
    registry.host_document_seen();
    assert_eq!(registry.open_serial(MAIN), Some(serial));
    registry.end_open(MAIN);
    assert_eq!(registry.open_serial(MAIN), None);
}
