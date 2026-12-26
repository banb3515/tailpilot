//! 사용자가 스스로 그만둔 열기가 꺼내 쓴 토큰. 호스트의 문서를 보기 전에 그만뒀으면 다음 연결에 다시 쓰이는지,
//! 이미 쓴 토큰은 되살아나지 않는지 확인한다.

use super::*;
use crate::test_support::TestApp;

/// 사용자가 넣은 접속 코드.
const TOKEN: &str = "ABC123";

/// 토큰을 받아 둔 장치를 연다. 연결의 길목이 하는 순서대로, 호스트가 답한 뒤 토큰을 꺼내고 `main` 을 보낸다.
fn send_main_with_token(app: &TestApp) {
    app.state.remember_token(LAN, TOKEN.into());
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
    open(&mut app.state.viewers(), LAN);
}

/// 그 장치의 페이지가 보고했다(`bridge::viewer_report` 가 하는 일).
fn page_reports_to(app: &TestApp) {
    page_reports(&mut app.state.viewers());
    app.state.spend_token(LAN);
}

#[test]
fn cancelling_on_the_cover_before_the_page_reported_puts_the_token_back() {
    let app = TestApp::new();
    send_main_with_token(&app);
    assert!(!app.state.has_token(LAN));

    // 가림 화면에서 뒤로 가기나 「취소」를 눌렀다.
    let verdict = app.state.user_cancels_open(MAIN);

    assert_eq!(verdict, CloseVerdict::GoHome);
    // 다음에 「연결」을 누르면 접속 코드를 다시 묻지 않고 그 토큰으로 연다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn closing_the_device_before_its_page_reported_puts_the_token_back() {
    let app = TestApp::new();
    send_main_with_token(&app);

    // 가림 화면이 아닌 길로 떠났다(앱 바로 가기로 다른 장치를 골랐다, 목록 화면의 닫기).
    let verdict = app.state.user_closes_open(MAIN, LAN);

    assert_eq!(verdict, CloseVerdict::GoHome);
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn leaving_after_the_page_reported_does_not_bring_the_spent_token_back() {
    // 호스트의 문서가 보고해 가림 화면이 내려가는 참에 「취소」가 눌렸다. 연결된 화면은 그대로 둔다.
    let cancelled = TestApp::new();
    send_main_with_token(&cancelled);
    page_reports_to(&cancelled);

    let verdict = cancelled.state.user_cancels_open(MAIN);

    assert_eq!(verdict, CloseVerdict::AlreadyHome);
    assert!(!cancelled.state.has_token(LAN));

    // 원격 화면을 보다가 닫았다. 호스트가 이미 받은 토큰이다.
    let closed = TestApp::new();
    send_main_with_token(&closed);
    page_reports_to(&closed);

    let verdict = closed.state.user_closes_open(MAIN, LAN);

    assert_eq!(verdict, CloseVerdict::GoHome);
    assert!(!closed.state.has_token(LAN));
}

#[test]
fn giving_up_with_nothing_to_close_touches_no_token() {
    // `main` 은 목록 화면이다. 다른 장치를 열려고 꺼내 둔 토큰이 있어도, 닫은 열기가 없으니 되돌릴 것도 없다.
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.into());
    app.state.take_token(LAN);

    assert_eq!(app.state.user_cancels_open(MAIN), CloseVerdict::AlreadyHome);
    assert_eq!(
        app.state.user_closes_open(MAIN, LAN),
        CloseVerdict::AlreadyHome
    );

    assert!(!app.state.has_token(LAN));
}

#[test]
fn closing_another_device_leaves_the_token_of_the_open_in_progress_alone() {
    let app = TestApp::new();
    send_main_with_token(&app);
    // 다른 장치도 토큰을 꺼내 막 열려는 참이다. `main` 은 아직 그 장치로 가지 않았다.
    app.state.remember_token(DESK, TOKEN.into());
    app.state.take_token(DESK);

    // 열고 있는 장치가 아닌 장치의 닫기다. 닫은 열기가 없으니 어느 토큰도 되돌리지 않는다.
    assert_eq!(
        app.state.user_closes_open(MAIN, DESK),
        CloseVerdict::AlreadyHome
    );

    assert!(!app.state.has_token(DESK));
    assert!(!app.state.has_token(LAN));
    assert_eq!(app.state.viewers().origin_of(MAIN), Some(LAN));
}

#[test]
fn open_that_replaces_one_still_on_its_way_puts_the_earlier_token_back() {
    let app = TestApp::new();
    send_main_with_token(&app);

    // 호스트의 문서가 뜨기 전에 다른 장치의 열기가 `main` 을 차지했다(가림 화면 밑의 목록 화면에서 키보드로
    // 다른 장치를 골랐다). 앞의 열기는 여기서 밀려난다.
    let next = app
        .state
        .user_begins_open(MAIN, DESK, Some(DEVICE_NAME.into()));

    assert!(next.is_some());
    assert_eq!(app.state.viewers().origin_of(MAIN), Some(DESK));
    // 밀려난 장치를 다음에 열 때 접속 코드를 다시 묻지 않는다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn open_that_replaces_nothing_moves_no_token() {
    // 목록 화면으로 돌아가는 중이라 받지 않은 열기다. 밀려난 열기가 없다.
    let refused = TestApp::new();
    send_main_with_token(&refused);
    refused.state.viewers().close_open(MAIN, LAN);

    assert_eq!(refused.state.user_begins_open(MAIN, DESK, None), None);

    assert!(!refused.state.has_token(LAN));

    // 같은 장치를 다시 보냈다. 그 토큰은 새 열기가 쓰는 중이다.
    let again = TestApp::new();
    send_main_with_token(&again);

    assert!(again.state.user_begins_open(MAIN, LAN, None).is_some());

    assert!(!again.state.has_token(LAN));
}

#[test]
fn cancel_that_closes_nothing_leaves_the_token_of_the_shown_page_alone() {
    let app = TestApp::new();
    send_main_with_token(&app);
    // 호스트의 문서가 보고해 가림 화면을 내려 두었다. 토큰을 다 썼다고 적기 직전이다.
    page_reports(&mut app.state.viewers());

    assert_eq!(app.state.user_cancels_open(MAIN), CloseVerdict::AlreadyHome);

    // 연결된 화면은 그대로다. 그 페이지가 쓴 토큰을 다음 연결에 또 쓰게 두지 않는다.
    assert!(!app.state.has_token(LAN));
}
