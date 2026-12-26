//! 접속 코드(토큰)를 언제 꺼내고 언제 되돌리는가.

use super::*;

#[tokio::test]
async fn token_is_taken_only_after_the_host_answered() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());

    let silent = FakeShell::new(&app.state, NO_ANSWER);
    open(&app.state, &silent, &request(LAN)).await.expect("답");
    // 닿지 못한 호스트에 토큰을 쓰지 않는다. 「다시 시도」가 그 토큰으로 연다.
    assert!(app.state.has_token(LAN));

    let answering = FakeShell::new(&app.state, Preflight::Ready);
    open(&app.state, &answering, &request(LAN))
        .await
        .expect("답");
    assert_eq!(
        answering.opened(),
        [(LAN.to_string(), Some(TOKEN.to_string()))]
    );
    assert!(!app.state.has_token(LAN));
}

#[tokio::test]
async fn token_goes_back_when_the_open_fails_before_any_page_reported() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());
    let shell = FakeShell {
        open_error: Some(CommandError::new(ErrorCode::Internal, "이동하지 못함")),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    open(&app.state, &shell, &request(LAN))
        .await
        .expect_err("거절");

    assert_eq!(shell.opened(), [(LAN.to_string(), Some(TOKEN.to_string()))]);
    // 다시 시도할 때 호스트가 코드를 또 묻지 않는다.
    assert!(app.state.has_token(LAN));
}

#[tokio::test]
async fn failed_open_without_a_token_leaves_the_token_of_an_open_still_loading_alone() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());
    // 먼저 연 쪽이 토큰을 꺼내 썼고, 그 페이지는 아직 보고하지 않았다.
    let first = FakeShell::new(&app.state, Preflight::Ready);
    open(&app.state, &first, &request(LAN)).await.expect("답");
    // 같은 장치를 토큰 없이 또 열다가(다른 모니터) 창을 만들지 못했다.
    let second = FakeShell {
        open_error: Some(CommandError::new(ErrorCode::NotFound, "창을 더 열 수 없음")),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    open(&app.state, &second, &request(LAN))
        .await
        .expect_err("거절");

    assert_eq!(second.opened(), [(LAN.to_string(), None)]);
    // 되돌릴 토큰은 이 열기의 것이 아니다. 되돌리면 먼저 연 쪽이 쓰고 있는 토큰이 다음 연결에 또 쓰인다.
    assert!(!app.state.has_token(LAN));
}

#[tokio::test]
async fn open_that_is_dropped_while_it_moves_puts_the_token_back_and_tells_closed() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());
    let shell = FakeShell {
        open_never_returns: true,
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    // 호스트로 이동하는 일을 기다리던 작업이 통째로 버려졌다.
    let lan = request(LAN);
    let abandoned = tokio::time::timeout(SHORT_WAIT, open(&app.state, &shell, &lan)).await;
    assert!(abandoned.is_err());

    assert_eq!(shell.opened(), [(LAN.to_string(), Some(TOKEN.to_string()))]);
    // 꺼낸 토큰이 어디에도 쓰이지 않은 채 남으면 안 된다. 다음 연결이 그 토큰으로 연다.
    assert!(app.state.has_token(LAN));
    assert_eq!(
        shell.told(),
        [
            told(LAN, ViewerPhase::Opening),
            told(LAN, ViewerPhase::Closed)
        ]
    );
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn closing_a_device_whose_page_has_not_reported_puts_its_token_back() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());
    let shell = FakeShell::new(&app.state, Preflight::Ready);
    // 호스트가 답해서 토큰 주소로 열었다. 그 페이지는 아직 보고하지 않았다(창은 숨어 있다).
    open(&app.state, &shell, &request(LAN)).await.expect("답");
    assert!(!app.state.has_token(LAN));

    // 기다리던 사용자가 그 장치를 닫았다(「연결 끊기」).
    close(&app.state, &shell, LAN).expect("닫기");

    // 호스트의 문서를 본 적이 없는 열기다. 다시 연결할 때 호스트가 코드를 또 묻지 않는다.
    assert!(app.state.has_token(LAN));
}

#[tokio::test]
async fn closing_a_device_whose_page_reported_does_not_bring_its_token_back() {
    let app = TestApp::new();
    app.state.remember_token(LAN, TOKEN.to_string());
    let shell = FakeShell::new(&app.state, Preflight::Ready);
    open(&app.state, &shell, &request(LAN)).await.expect("답");
    // 그 장치의 페이지가 보고했다(`bridge::viewer_report`). 토큰은 다 쓴 것이다.
    app.state.spend_token(LAN);

    close(&app.state, &shell, LAN).expect("닫기");

    assert!(!app.state.has_token(LAN));
}
