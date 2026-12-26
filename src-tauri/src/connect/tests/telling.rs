//! 기록을 바꾼 뒤 알리기 전의 틈에 다른 스레드의 일(닫기, 새 확인)이 끼어들 때.
//!
//! 그쪽의 알림이 먼저 나가도, 첫 화면에 마지막으로 닿는 알림은 지금 상태여야 한다.

use super::*;

#[tokio::test]
async fn close_that_cuts_in_before_the_check_is_told_does_not_leave_the_row_connecting() {
    let app = TestApp::new();
    let shell = FakeShell {
        cut_ins: Mutex::new(vec![(DESK, ViewerPhase::Opening, CutIn::Close)]),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    assert_eq!(opened, Opened::Started);
    assert!(shell.opened().is_empty());
    assert_eq!(shell.preflights(), 0);
    // 「닫혔다」가 「확인 중」보다 먼저 나갔다. 마지막으로 나간 알림이 지금 상태여야 한다.
    // 「확인 중」으로 끝나면 그 뒤에 알릴 일이 없어서 그 줄이 「연결 중」에 멈춘다.
    assert_eq!(shell.told().last(), Some(&told(DESK, ViewerPhase::Closed)));
    assert!(app.state.viewers().list().is_empty());
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn close_that_cuts_in_before_the_failure_is_told_does_not_leave_its_notice_up() {
    let app = TestApp::new();
    let shell = FakeShell {
        cut_ins: Mutex::new(vec![(LAN, ViewerPhase::Failed, CutIn::Close)]),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    open(&app.state, &shell, &request(LAN)).await.expect("답");

    // 실패 기록은 닫기가 지웠다. 그 뒤에 나간 실패 알림이 마지막이면 지워진 기록의 안내가 화면에 남는다.
    assert_eq!(shell.told().last(), Some(&told(LAN, ViewerPhase::Closed)));
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn close_that_cuts_in_while_a_stale_state_is_being_corrected_is_told_last() {
    let app = TestApp::new();
    let shell = FakeShell {
        cut_ins: Mutex::new(vec![
            (LAN, ViewerPhase::Failed, CutIn::NewCheck),
            (LAN, ViewerPhase::Opening, CutIn::Close),
        ]),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };
    // 첫 「확인 중」은 그대로 나간다. 끼어드는 일은 실패를 알릴 때부터다.
    open(&app.state, &shell, &request(LAN)).await.expect("답");

    // 실패를 알리기 전에 「다시 시도」가 눌렸고, 그것을 「확인 중」으로 고쳐 알리기 전에 사용자가 닫았다.
    // 고쳐 알린 것도 낡았으면 또 고쳐야 한다. 아니면 그 줄이 「연결 중」에 멈춘다.
    assert_eq!(shell.told().last(), Some(&told(LAN, ViewerPhase::Closed)));
    assert!(app.state.viewers().list().is_empty());
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn new_check_that_cuts_in_before_a_failed_open_is_told_closed_stays_shown_as_checking() {
    let app = TestApp::new();
    let shell = FakeShell {
        open_error: Some(CommandError::new(ErrorCode::Internal, "창을 만들지 못함")),
        cut_ins: Mutex::new(vec![(DESK, ViewerPhase::Closed, CutIn::NewCheck)]),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    open(&app.state, &shell, &request(DESK))
        .await
        .expect_err("거절");

    // 이 열기의 「닫혔다」가 새 확인의 「확인 중」보다 늦게 나갔다. 그 줄은 새 확인이 끝날 때까지 「연결 중」이어야 한다.
    assert_eq!(shell.told().last(), Some(&told(DESK, ViewerPhase::Opening)));
    assert_eq!(app.state.viewers().pending_count(), 1);
}

#[test]
fn new_check_that_cuts_in_before_a_close_is_told_stays_shown_as_checking() {
    let app = TestApp::new();
    let shell = FakeShell {
        cut_ins: Mutex::new(vec![(DESK, ViewerPhase::Closed, CutIn::NewCheck)]),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };
    app.state
        .viewers()
        .record_failure(DESK, FailureReason::NoAnswer, None);

    // 안내를 닫는 것과 「다시 시도」가 겹쳤다. 닫기가 기록을 지운 뒤, 알리기 전에 새 확인이 시작됐다.
    close(&app.state, &shell, DESK).expect("닫기");

    assert_eq!(shell.told().last(), Some(&told(DESK, ViewerPhase::Opening)));
    assert_eq!(app.state.viewers().pending_count(), 1);
}

#[tokio::test]
async fn new_check_of_a_replaced_device_that_cuts_in_before_it_is_told_closed_stays_shown() {
    let app = TestApp::new();
    let shell = FakeShell {
        scope: PendingScope::OneAtATime,
        held: Some(DESK),
        cut_ins: Mutex::new(vec![(DESK, ViewerPhase::Closed, CutIn::NewCheck)]),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    // 다른 장치의 열기가 앞선 확인을 밀어냈다. 밀려났다고 알리기 전에 그 장치를 또 눌러 새 확인이 시작됐다.
    let desk = request(DESK);
    let older = open(&app.state, &shell, &desk);
    let newer = async {
        tokio::task::yield_now().await;
        open(&app.state, &shell, &request(LAN)).await
    };
    let (older, newer) = settled(async { tokio::join!(older, newer) }).await;

    assert_eq!(older.expect("답"), Opened::Started);
    assert_eq!(newer.expect("답"), Opened::Started);
    assert!(shell.opened().is_empty());
    // 늦게 나간 「닫혔다」가 마지막이면, 새 확인이 도는 동안 그 줄이 「연결」로 보인다.
    assert_eq!(
        shell.last_told(DESK),
        Some(told(DESK, ViewerPhase::Opening))
    );
    // 새 확인에 다시 밀려난 쪽은 닫힌 것으로 끝난다.
    assert_eq!(shell.last_told(LAN), Some(told(LAN, ViewerPhase::Closed)));
}
