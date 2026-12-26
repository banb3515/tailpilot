//! 연결하는 동안 `main` 을 가리는 화면에 바라는 상태. 열기가 어느 길로 끝나든 내려가는지, 엉뚱한 문서 위에서
//! 내려가지 않는지 확인한다.

use super::*;

#[test]
fn cover_goes_up_under_the_device_name_the_moment_main_is_registered() {
    let mut registry = ViewerRegistry::default();
    let before = registry.cover();
    assert!(!before.shown, "앱을 막 켰을 때는 내려가 있다");

    open(&mut registry, DESK);

    // 호스트로 보내기 전에 올린다. 그 뒤로 WebView 가 무엇을 그리든 보이지 않는다.
    let cover = registry.cover();
    assert!(cover.shown);
    assert_eq!(cover.name.as_deref(), Some(DEVICE_NAME));
    assert_ne!(cover.turn, before.turn);
}

#[test]
fn first_report_of_the_host_document_lowers_the_cover() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    let raised = registry.cover();

    assert!(registry.host_document_seen());

    let lowered = registry.cover();
    assert!(!lowered.shown);
    assert_ne!(lowered.turn, raised.turn);
    assert!(!registry.is_waiting(serial));
    // 그 뒤의 보고는 아무것도 바꾸지 않는다. 화면에 다시 전할 것이 없다.
    assert!(registry.host_document_seen());
    assert_eq!(registry.cover(), lowered);
}

#[test]
fn host_that_shows_no_document_stays_covered_until_the_launcher_has_loaded() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    let raised = registry.cover();

    assert!(gives_up(&mut registry, serial));

    // 올라와 있던 가림 화면을 그대로 둔다. 다시 올리라고 하면 화면 쪽이 새 열기로 본다.
    assert_eq!(registry.cover(), raised);
    // 목록 화면이 뜨기 시작했다. 아직 그려지지 않았으므로 밑에는 앞의 문서가 보일 수 있다.
    registry.end_open(MAIN);
    assert!(registry.cover().shown);
    // 다 뜬 뒤에 내린다.
    registry.uncover_launcher(MAIN);
    assert!(!registry.cover().shown);
}

#[test]
fn failure_after_the_host_document_was_shown_raises_the_cover_again() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    page_reports(&mut registry);
    let lowered = registry.cover();
    assert!(!lowered.shown);

    // 원격 화면을 보던 중에 페이지가 다시 불려 왔고, 이번에는 shim 없는 문서(엔진의 오류 화면)가 떴다.
    assert!(fails(&mut registry, serial));

    let raised = registry.cover();
    assert!(raised.shown);
    assert_eq!(raised.name.as_deref(), Some(DEVICE_NAME));
    assert_ne!(raised.turn, lowered.turn);
    // 안내에는 페이지가 보고한 문서 제목이 아니라 장치의 이름이 실린다.
    let left = launcher_is_back(&mut registry).expect("등록된 창");
    assert_eq!(left.reason, Some(FailureReason::PageFailed));
    assert_eq!(left.title.as_deref(), Some(DEVICE_NAME));
    assert!(!registry.cover().shown);
}

#[test]
fn report_while_returning_does_not_lower_the_cover_onto_the_wrong_page() {
    // 실패로 끝내고 목록 화면을 부른 사이에 호스트의 문서가 늦게 보고했다. 그 문서는 곧 사라진다.
    let mut failed = ViewerRegistry::default();
    let serial = open(&mut failed, DESK);
    assert!(fails(&mut failed, serial));
    let cover = failed.cover();

    assert!(!failed.host_document_seen());

    assert_eq!(failed.cover(), cover);
    assert!(cover.shown);

    // 원격 화면을 보다가 실패해서 가림 화면을 다시 올린 경우도 같다.
    let mut reloaded = ViewerRegistry::default();
    let serial = open(&mut reloaded, DESK);
    page_reports(&mut reloaded);
    assert!(fails(&mut reloaded, serial));

    assert!(!reloaded.host_document_seen());

    assert!(reloaded.cover().shown);

    // 사용자가 그만둬서 돌아가는 중에도 내리지 않는다. 내리면 떠나는 중인 호스트의 페이지가 드러난다.
    let mut cancelled = ViewerRegistry::default();
    open(&mut cancelled, DESK);
    cancelled.close_open(MAIN, DESK);

    assert!(!cancelled.host_document_seen());

    assert!(cancelled.cover().shown);
}

#[test]
fn open_the_user_gave_up_leaves_no_failure_and_uncovers_the_launcher() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);

    // 가림 화면에서 뒤로 가기나 「취소」를 눌렀다.
    assert_eq!(registry.close_open(MAIN, DESK), CloseVerdict::GoHome);

    assert!(!registry.is_waiting(serial));
    assert!(registry.cover().shown, "목록 화면이 뜰 때까지는 가려 둔다");
    let left = launcher_is_back(&mut registry).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Closed);
    assert!(registry.list().is_empty());
    assert!(!registry.cover().shown);
}

#[test]
fn giving_up_on_the_cover_closes_the_open_it_covers() {
    // 호스트의 문서를 기다리는 중에 가림 화면에서 뒤로 가기나 「취소」를 눌렀다.
    let mut waiting = ViewerRegistry::default();
    let serial = open(&mut waiting, DESK);

    assert_eq!(waiting.cancel_open(MAIN), CloseVerdict::GoHome);

    // 목록 화면의 닫기와 같다: 감시가 끝나고, 그 화면이 뜰 때까지 새 열기를 받지 않는다.
    assert!(!waiting.is_waiting(serial));
    assert_eq!(waiting.open_standing(MAIN, LAN), OpenStanding::Returning);
    let left = launcher_is_back(&mut waiting).expect("등록된 창");
    assert_eq!(left.phase, ViewerPhase::Closed);
    assert!(waiting.list().is_empty(), "그만둔 것은 실패가 아니다");
    assert!(!waiting.cover().shown);

    // 실패로 끝내고 목록 화면을 부른 뒤에 눌렀다. 한 번 더 부르게 하고, 실패 기록은 그대로 둔다.
    let mut failed = ViewerRegistry::default();
    let serial = open(&mut failed, DESK);
    assert!(fails(&mut failed, serial));

    assert_eq!(failed.cancel_open(MAIN), CloseVerdict::GoHome);

    assert!(failed.cover().shown);
    let left = launcher_is_back(&mut failed).expect("등록된 창");
    assert_eq!(left.reason, Some(FailureReason::PageFailed));
}

#[test]
fn giving_up_on_a_cover_that_is_on_its_way_down_keeps_the_session() {
    let mut registry = ViewerRegistry::default();
    open(&mut registry, DESK);
    // 호스트의 문서가 보고해 가림 화면을 내려 두라고 했다. 화면에서 사라지기 전에 「취소」가 눌렸다.
    page_reports(&mut registry);
    let lowered = registry.cover();

    assert_eq!(registry.cancel_open(MAIN), CloseVerdict::AlreadyHome);

    // 방금 연결된 화면을 닫지 않는다.
    assert_eq!(registry.origin_of(MAIN), Some(DESK));
    assert_eq!(
        registry.open_standing(MAIN, DESK),
        OpenStanding::AlreadyThere
    );
    // 알림이 왔다는 것은 가림 화면이 아직 보인다는 뜻이다. 내리라고 한 번 더 전하게 한다.
    let again = registry.cover();
    assert!(!again.shown);
    assert_ne!(again.turn, lowered.turn);
}

#[test]
fn giving_up_while_the_launcher_is_still_loading_keeps_it_covered_until_it_has_loaded() {
    // 실패로 끝낸 열기든 사용자가 그만둔 열기든 같다. 목록 화면이 뜨기 시작해 등록은 지워졌는데, 아직 다 뜨지 않았다.
    let endings: [(&str, Ending); 2] = [
        ("실패", |registry, serial| {
            assert!(gives_up(registry, serial));
        }),
        ("그만둠", |registry, _| {
            registry.close_open(MAIN, DESK);
        }),
    ];
    for (name, ending) in endings {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);
        ending(&mut registry, serial);
        registry.end_open(MAIN);
        let covered = registry.cover();
        assert!(covered.shown, "{name}");

        // 그 사이에 가림 화면에서 뒤로 가기나 「취소」가 눌렸다(25초의 안전장치가 보낸 것일 수도 있다).
        assert_eq!(
            registry.cancel_open(MAIN),
            CloseVerdict::AlreadyHome,
            "{name}"
        );

        // 지금 내리면 떠나는 중인 문서(엔진이 그린 오류 화면일 수 있다)나 빈 화면이 드러난다. 그대로 둔다.
        assert_eq!(registry.cover(), covered, "{name}");
        assert_ne!(registry.open_standing(MAIN, LAN), OpenStanding::Returning);
        // 목록 화면이 다 뜨면 내려간다.
        registry.uncover_launcher(MAIN);
        assert!(!registry.cover().shown, "{name}");
    }
}

#[test]
fn giving_up_while_the_loaded_launcher_is_shown_only_uncovers_it() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));
    launcher_is_back(&mut registry);
    let lowered = registry.cover();
    assert!(!lowered.shown);

    // 내려 둔 것으로 적힌 뒤에 왔다. 화면에는 아직 보인다는 뜻이니 다시 전하게 한다.
    assert_eq!(registry.cancel_open(MAIN), CloseVerdict::AlreadyHome);

    assert!(!registry.cover().shown);
    assert_ne!(registry.cover().turn, lowered.turn);
    assert_ne!(registry.open_standing(MAIN, LAN), OpenStanding::Returning);
}

#[test]
fn open_that_could_not_leave_the_launcher_does_not_count_as_the_launcher_loading() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    // 호스트로 보내지 못했다. 목록 화면은 다시 불리지 않고 그대로 떠 있다.
    assert!(registry.abort_open(MAIN, serial));
    let lowered = registry.cover();

    // 다 뜨기를 기다릴 화면이 없다. 가림 화면이 남았다는 알림이 오면 바로 다시 내리라고 전한다.
    assert_eq!(registry.cancel_open(MAIN), CloseVerdict::AlreadyHome);

    assert!(!registry.cover().shown);
    assert_ne!(registry.cover().turn, lowered.turn);
}

#[test]
fn return_that_could_not_start_lowers_the_cover() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));

    // 목록 화면을 다시 부르지 못했다. 그 화면이 뜰 일이 없으니, 두면 가림 화면 밑에 갇힌다.
    registry.abandon_return();

    assert!(!registry.cover().shown);
}

#[test]
fn launcher_that_finished_loading_after_a_new_open_began_leaves_its_cover_up() {
    let mut registry = ViewerRegistry::default();
    let serial = open(&mut registry, DESK);
    assert!(gives_up(&mut registry, serial));
    // 목록 화면이 뜨기 시작하자마자 다른 장치의 열기가 등록됐다(앱 바로 가기의 요청).
    registry.end_open(MAIN);
    let next = open(&mut registry, LAN);
    let raised = registry.cover();

    // 그 뒤에야 목록 화면이 다 떴다는 알림이 왔다. 지금 가리고 있는 것은 새 열기다.
    registry.uncover_launcher(MAIN);

    assert_eq!(registry.cover(), raised);
    assert!(registry.is_waiting(next));
}

#[test]
fn cover_wish_changes_its_number_only_when_the_screen_has_something_to_do() {
    let mut registry = ViewerRegistry::default();
    let start = registry.cover().turn;
    // 내려가 있는 것을 내리라고 해도 전할 것이 없다.
    registry.uncover_launcher(MAIN);
    assert_eq!(registry.cover().turn, start);

    let first = open(&mut registry, DESK);
    let raised = registry.cover().turn;
    assert_ne!(raised, start);
    // 올라와 있는 채로 다른 장치를 열면 새로 올린 것이다. 이름이 바뀌고 화면 쪽의 안전장치도 다시 돈다.
    let second = open(&mut registry, LAN);
    let raised_again = registry.cover().turn;
    assert_ne!(raised_again, raised);
    assert!(!fails(&mut registry, first));
    assert_eq!(registry.cover().turn, raised_again);

    registry.host_document_seen();
    let lowered = registry.cover().turn;
    assert_ne!(lowered, raised_again);
    assert!(fails(&mut registry, second));
    let covered = registry.cover().turn;
    assert_ne!(covered, lowered);
    launcher_is_back(&mut registry);
    assert_ne!(registry.cover().turn, covered);
}

/// 열기가 끝나는 길 하나. 방금 연 기록과 그 열기의 번호를 받아 그 길을 끝까지 간다.
type Ending = fn(&mut ViewerRegistry, u64);

#[test]
fn cover_is_down_and_main_is_free_after_every_way_an_open_can_end() {
    let endings: [(&str, Ending); 9] = [
        ("호스트의 문서가 보고했다", |registry, _| {
            assert!(registry.host_document_seen());
        }),
        ("shim 없는 문서가 떴다", |registry, serial| {
            assert!(fails(registry, serial));
            launcher_is_back(registry);
        }),
        ("제때 뜨지 않았다", |registry, serial| {
            assert!(gives_up(registry, serial));
            launcher_is_back(registry);
        }),
        ("목록 화면에서 닫았다", |registry, _| {
            registry.close_open(MAIN, DESK);
            launcher_is_back(registry);
        }),
        ("가림 화면에서 그만뒀다", |registry, _| {
            registry.cancel_open(MAIN);
            launcher_is_back(registry);
        }),
        ("이동을 시작하지 못했다", |registry, serial| {
            assert!(registry.abort_open(MAIN, serial));
        }),
        (
            "실패한 뒤 목록 화면을 부르지 못했다",
            |registry, serial| {
                assert!(gives_up(registry, serial));
                registry.abandon_return();
            },
        ),
        (
            "그만둔 뒤 목록 화면을 부르지 못했다",
            |registry, _| {
                registry.close_open(MAIN, DESK);
                registry.abandon_return();
            },
        ),
        ("보던 중에 실패했다", |registry, serial| {
            page_reports(registry);
            assert!(fails(registry, serial));
            launcher_is_back(registry);
        }),
    ];

    for (name, ending) in endings {
        let mut registry = ViewerRegistry::default();
        let serial = open(&mut registry, DESK);

        ending(&mut registry, serial);

        assert!(!registry.cover().shown, "{name}: 가림 화면이 남았다");
        assert!(!registry.is_waiting(serial), "{name}: 감시가 남았다");
        assert_ne!(
            registry.open_standing(MAIN, LAN),
            OpenStanding::Returning,
            "{name}: 새 열기가 막혀 있다"
        );
    }
}
