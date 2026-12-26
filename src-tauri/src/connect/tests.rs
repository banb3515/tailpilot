//! 연결의 길목을 가짜 셸로 돌려 본다. 창과 네트워크 없이, 무엇을 어떤 순서로 하고 알리는지만 확인한다.
//!
//! 까닭을 고르는 표는 `tests/reason.rs`, 토큰은 `tests/token.rs`, 알림이 다른 스레드의 일과 엇갈릴 때는
//! `tests/telling.rs` 에 있다.

mod reason;
mod telling;
mod token;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::Notify;

use super::*;
use crate::error::{CommandError, ErrorCode};
use crate::state::recover;
use crate::test_support::TestApp;
use crate::viewer_registry::ViewerPhase;

const DESK: &str = "https://desk.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";
const TOKEN: &str = "ABC123";
const NO_ANSWER: Preflight = Preflight::Unreachable(UnreachableCause::NoAnswer);
/// 붙잡아 둔 확인이 끝나지 않는 것을 볼 때 기다리는 시간.
const SHORT_WAIT: Duration = Duration::from_millis(20);
/// 서로 얽힌 요청들이 끝나기를 기다리는 시간. 평소에는 곧바로 끝난다.
const LONG_WAIT: Duration = Duration::from_secs(5);

/// 얽힌 요청들이 끝나기를 기다린다. 깨워야 할 쪽을 깨우지 않는 잘못이 있으면 멈춰 서지 않고 실패한다.
async fn settled<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(LONG_WAIT, work)
        .await
        .expect("요청들이 제때 끝나야 한다")
}

/// 가짜 셸이 알린 상태 하나: 장치, 단계, 까닭.
type Told = (String, ViewerPhase, Option<FailureReason>);

fn told(origin: &str, phase: ViewerPhase) -> Told {
    (origin.to_string(), phase, None)
}

fn told_failed(origin: &str, reason: FailureReason) -> Told {
    (origin.to_string(), ViewerPhase::Failed, Some(reason))
}

fn request(origin: &str) -> OpenRequest {
    OpenRequest {
        addr: HostAddress::parse_origin(origin).expect("주소"),
        title: "책상".to_string(),
        display_id: None,
    }
}

/// 기록을 바꾼 뒤 알리기 전의 틈에 다른 스레드가 그 장치에 하는 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CutIn {
    /// 그 장치를 닫는다(`close_viewer`). 닫혔다는 알림이 먼저 나간다.
    Close,
    /// 그 장치의 새 확인을 시작한다. 확인 중이라는 알림이 먼저 나간다.
    NewCheck,
}

/// 가짜 셸. 창을 만드는 대신 기록에 창 이름을 넣고, 시킨 일을 적어 둔다.
struct FakeShell<'a> {
    state: &'a AppState,
    scope: PendingScope,
    /// 「이동 없이 끝나는 열기인가」의 답.
    in_place: CommandResult<bool>,
    /// 호스트가 확인에 내놓는 답.
    answer: Preflight,
    /// 이 장치의 확인은 `release` 가 올 때까지 끝나지 않는다.
    held: Option<&'static str>,
    release: Notify,
    tailscale: Option<bool>,
    /// 이 장치의 호스트가 답하는 바로 그때 그 확인이 밖에서 끝난다. 닫기가 기록을 지우고, 기다리는 쪽을
    /// 깨우는 알림은 아직 보내지 않은 틈이다.
    ended_as_the_host_answers: Option<&'static str>,
    /// Tailscale 을 읽는 사이에 사용자가 이 장치를 닫는다.
    closed_while_reading_tailscale: Option<&'static str>,
    /// 이 장치가 이 단계라고 알리려는 바로 그때, 다른 스레드의 일이 먼저 끝난다. 적은 차례대로 한 번씩이다.
    cut_ins: Mutex<Vec<(&'static str, ViewerPhase, CutIn)>>,
    open_error: Option<CommandError>,
    /// 호스트로 이동하는 일이 끝나지 않는다. 그 사이에 작업이 버려지는 경우를 본다.
    open_never_returns: bool,
    /// 만든 창의 페이지가, 창을 만드는 일이 끝나기도 전에 호스트의 문서가 아닌 것으로 드러난다.
    window_fails_before_the_open_returns: bool,
    /// 모바일에서 `main` 을 가릴 화면을 올리지 못한다. 호스트로 보내지 않고 실패 기록만 남긴 채 거절 없이 끝난다.
    cover_cannot_be_raised: bool,
    close_error: Option<CommandError>,
    emitted: Mutex<Vec<ViewerState>>,
    preflights: AtomicUsize,
    tailscale_reads: AtomicUsize,
    /// 연 장치와 그때 쓴 토큰.
    opened: Mutex<Vec<(String, Option<String>)>>,
    closes: AtomicUsize,
}

impl<'a> FakeShell<'a> {
    fn new(state: &'a AppState, answer: Preflight) -> Self {
        Self {
            state,
            scope: PendingScope::PerDevice,
            in_place: Ok(false),
            answer,
            held: None,
            release: Notify::new(),
            tailscale: None,
            ended_as_the_host_answers: None,
            closed_while_reading_tailscale: None,
            cut_ins: Mutex::new(Vec::new()),
            open_error: None,
            open_never_returns: false,
            window_fails_before_the_open_returns: false,
            cover_cannot_be_raised: false,
            close_error: None,
            emitted: Mutex::new(Vec::new()),
            preflights: AtomicUsize::new(0),
            tailscale_reads: AtomicUsize::new(0),
            opened: Mutex::new(Vec::new()),
            closes: AtomicUsize::new(0),
        }
    }

    fn told(&self) -> Vec<Told> {
        recover(self.emitted.lock())
            .iter()
            .map(|state| (state.id.clone(), state.phase, state.reason))
            .collect()
    }

    /// 그 장치에 대해 마지막으로 알린 상태. 첫 화면의 줄은 이것을 보인다.
    fn last_told(&self, origin: &str) -> Option<Told> {
        self.told().into_iter().rfind(|(id, _, _)| id == origin)
    }

    fn opened(&self) -> Vec<(String, Option<String>)> {
        recover(self.opened.lock()).clone()
    }

    fn preflights(&self) -> usize {
        self.preflights.load(Ordering::SeqCst)
    }

    fn tailscale_reads(&self) -> usize {
        self.tailscale_reads.load(Ordering::SeqCst)
    }

    /// 그 장치의 창 이름. 진짜 셸은 출처에서 만든다.
    fn window_of(origin: &str) -> String {
        format!("viewer-{}", origin.len())
    }

    /// 그 장치의 창을 없애고 실패 기록을 남긴 뒤 장치의 상태를 알린다(`viewer::desktop::failure`).
    fn fail_window_of(&self, origin: &str, title: &str) {
        let left = {
            let mut viewers = self.state.viewers();
            viewers.remove(&Self::window_of(origin));
            viewers.record_failure(origin, FailureReason::PageFailed, Some(title.to_string()))
        };
        self.emit(&left);
    }

    /// `state` 를 알리려는 참에 끼어들 일이 정해져 있으면 그 일을 먼저 한다.
    fn cut_in_before(&self, state: &ViewerState) {
        // 끼어든 일도 알린다. 그 알림에 또 끼어들지 않게, 하는 동안에는 남은 일을 꺼내 쥐고 있는다.
        let mut planned = std::mem::take(&mut *recover(self.cut_ins.lock()));
        if let Some(&(origin, phase, cut_in)) = planned.first()
            && origin == state.id
            && phase == state.phase
        {
            planned.remove(0);
            self.run(cut_in, origin);
        }
        *recover(self.cut_ins.lock()) = planned;
    }

    fn run(&self, cut_in: CutIn, origin: &str) {
        match cut_in {
            CutIn::Close => close(self.state, self, origin).expect("닫기"),
            CutIn::NewCheck => {
                let begun = self.state.viewers().begin_pending(origin, None, self.scope);
                if let PendingStart::Begun { state: shown, .. } = begun {
                    self.emit(&shown);
                }
            }
        }
    }
}

impl Shell for FakeShell<'_> {
    fn pending_scope(&self) -> PendingScope {
        self.scope
    }

    fn settle_in_place(&self, _request: &OpenRequest, _has_token: bool) -> CommandResult<bool> {
        self.in_place.clone()
    }

    fn emit(&self, state: &ViewerState) {
        self.cut_in_before(state);
        recover(self.emitted.lock()).push(state.clone());
    }

    async fn preflight(&self, addr: &HostAddress) -> Preflight {
        self.preflights.fetch_add(1, Ordering::SeqCst);
        if self.held == Some(addr.origin().as_str()) {
            self.release.notified().await;
        }
        if self.ended_as_the_host_answers == Some(addr.origin().as_str()) {
            self.state.viewers().end_records(&addr.origin());
        }
        self.answer
    }

    async fn tailscale_connected(&self) -> Option<bool> {
        self.tailscale_reads.fetch_add(1, Ordering::SeqCst);
        if let Some(origin) = self.closed_while_reading_tailscale {
            close(self.state, self, origin).expect("닫기");
        }
        self.tailscale
    }

    async fn open(&self, request: &OpenRequest, token: Option<&str>) -> CommandResult<()> {
        let origin = request.addr.origin();
        recover(self.opened.lock()).push((origin.clone(), token.map(str::to_string)));
        if let Some(error) = &self.open_error {
            return Err(error.clone());
        }
        if self.open_never_returns {
            std::future::pending::<()>().await;
        }
        if self.cover_cannot_be_raised {
            // 가리지 못한 채로는 보내지 않는다. 기록만 남기고, 알리는 일은 길목에 맡긴다(`viewer::mobile::open`).
            let title = Some(request.title.clone());
            self.state
                .viewers()
                .record_failure(&origin, FailureReason::PageFailed, title);
            return Ok(());
        }
        // 창을 만든 쪽이 기록에 넣고 그 장치의 상태를 알린다(`viewer::desktop::create_window`).
        let shown = {
            let mut viewers = self.state.viewers();
            viewers.insert(
                &Self::window_of(&origin),
                &origin,
                Some(request.title.clone()),
            );
            viewers.aggregate(&origin)
        };
        if let Some(shown) = shown {
            self.emit(&shown);
        }
        if self.window_fails_before_the_open_returns {
            self.fail_window_of(&origin, &request.title);
        }
        Ok(())
    }

    fn close(&self, _origin: &str) -> CommandResult<()> {
        // 진짜 창은 조금 뒤에 닫히고, 닫힐 때 스스로 알린다. 여기서는 불린 것만 센다.
        self.closes.fetch_add(1, Ordering::SeqCst);
        match &self.close_error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

/// 어느 길로 끝났든 확인 중인 열기가 남아 있으면 안 된다. 남으면 그 장치의 줄이 「연결 중」에 멈춘다.
fn assert_no_check_left(state: &AppState) {
    assert_eq!(state.viewers().pending_count(), 0);
}

#[tokio::test]
async fn host_that_does_not_answer_is_never_opened_and_leaves_a_failure_record() {
    let app = TestApp::new();
    let shell = FakeShell::new(&app.state, NO_ANSWER);

    let opened = open(&app.state, &shell, &request(LAN)).await.expect("답");

    assert_eq!(opened, Opened::Failed(FailureReason::NoAnswer));
    // 어디로도 이동하지 않았다. 웹 엔진이 오류 화면을 그릴 일이 없다.
    assert!(shell.opened().is_empty());
    assert_eq!(
        shell.told(),
        [
            told(LAN, ViewerPhase::Opening),
            told_failed(LAN, FailureReason::NoAnswer),
        ]
    );
    assert_no_check_left(&app.state);
    // 목록 화면이 나중에 떠도 `list_viewers` 로 읽는다. 장치의 이름이 실려 있다.
    let listed = app.state.viewers().list();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].reason, Some(FailureReason::NoAnswer));
    assert_eq!(listed[0].title.as_deref(), Some("책상"));
}

#[tokio::test]
async fn host_that_answers_is_opened_and_its_window_takes_over_the_row() {
    let app = TestApp::new();
    let shell = FakeShell::new(&app.state, Preflight::Ready);

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    assert_eq!(opened, Opened::Started);
    assert_eq!(shell.opened(), [(DESK.to_string(), None)]);
    assert_eq!(shell.preflights(), 1);
    // 확인을 시작할 때 한 번, 창을 만든 쪽이 한 번. 확인이 끝났다고 따로 알릴 것은 없다.
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Opening)
        ]
    );
    assert_no_check_left(&app.state);
    assert_eq!(app.state.viewers().labels_for(DESK).len(), 1);
}

#[tokio::test]
async fn open_whose_window_failed_before_it_returned_ends_as_that_failure() {
    let app = TestApp::new();
    let shell = FakeShell {
        window_fails_before_the_open_returns: true,
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    // 창을 만드는 일은 거절 없이 끝났다. 그 창은 이미 없어졌고, 확인 중인 열기가 남아 실패를 가리고 있었다.
    // 부른 쪽에는 열렸다고 하지 않고 그 실패를 답한다.
    assert_eq!(opened, Opened::Failed(FailureReason::PageFailed));
    assert_eq!(
        shell.last_told(DESK),
        Some(told_failed(DESK, FailureReason::PageFailed))
    );
    // 실패는 한 번만 알린다.
    let failures = shell
        .told()
        .into_iter()
        .filter(|(_, phase, _)| *phase == ViewerPhase::Failed);
    assert_eq!(failures.count(), 1);
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn open_that_left_a_failure_record_without_moving_answers_failed_with_its_reason() {
    let app = TestApp::new();
    let shell = FakeShell {
        scope: PendingScope::OneAtATime,
        cover_cannot_be_raised: true,
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let opened = open(&app.state, &shell, &request(LAN)).await.expect("답");

    // 호스트는 답했지만 그 페이지로 가지 못했다. 열렸다고 답하면 부른 쪽(앱 바로 가기)이 연 것으로 적는다.
    assert_eq!(opened, Opened::Failed(FailureReason::PageFailed));
    assert_eq!(shell.opened().len(), 1);
    // 실패는 한 번만 알린다. 목록 화면이 그 기록으로 까닭을 보인다.
    assert_eq!(
        shell.told(),
        [
            told(LAN, ViewerPhase::Opening),
            told_failed(LAN, FailureReason::PageFailed),
        ]
    );
    assert_no_check_left(&app.state);
    let listed = app.state.viewers().list();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title.as_deref(), Some("책상"));
}

#[tokio::test]
async fn open_that_started_does_not_answer_with_the_failure_of_an_earlier_attempt() {
    let app = TestApp::new();
    let silent = FakeShell::new(&app.state, NO_ANSWER);
    open(&app.state, &silent, &request(LAN)).await.expect("답");

    // 「다시 시도」를 눌렀고 이번에는 호스트가 답해 창이 만들어졌다.
    let answering = FakeShell::new(&app.state, Preflight::Ready);
    let opened = open(&app.state, &answering, &request(LAN))
        .await
        .expect("답");

    assert_eq!(opened, Opened::Started);
}

#[tokio::test]
async fn open_that_fails_after_the_host_answered_is_told_as_closed() {
    let app = TestApp::new();
    let shell = FakeShell {
        open_error: Some(CommandError::new(ErrorCode::Internal, "창을 만들지 못함")),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let refused = open(&app.state, &shell, &request(DESK))
        .await
        .expect_err("거절");

    // 오류는 부른 쪽으로 간다. 줄은 「연결 중」에서 풀린다.
    assert_eq!(refused.code, ErrorCode::Internal);
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Closed)
        ]
    );
    assert_no_check_left(&app.state);
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn second_request_for_a_device_being_checked_returns_without_a_second_check() {
    let app = TestApp::new();
    let shell = FakeShell {
        held: Some(DESK),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let desk = request(DESK);
    let first = open(&app.state, &shell, &desk);
    let second = async {
        // 첫 요청이 호스트의 답을 기다리는 사이에 같은 장치를 또 눌렀다.
        tokio::task::yield_now().await;
        let again = open(&app.state, &shell, &desk).await;
        shell.release.notify_one();
        again
    };
    let (first, second) = settled(async { tokio::join!(first, second) }).await;

    assert_eq!(first.expect("답"), Opened::Started);
    assert_eq!(second.expect("답"), Opened::Started);
    assert_eq!(shell.preflights(), 1);
    assert_eq!(shell.opened().len(), 1);
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn closing_the_device_ends_its_check_and_tells_closed() {
    let app = TestApp::new();
    // 호스트는 끝내 답하지 않는다. 그 답을 기다리지 않고 끝나야 한다.
    let shell = FakeShell {
        held: Some(DESK),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    let desk = request(DESK);
    let opening = open(&app.state, &shell, &desk);
    let closing = async {
        tokio::task::yield_now().await;
        close(&app.state, &shell, DESK)
    };
    let (opened, closed) = settled(async { tokio::join!(opening, closing) }).await;

    assert_eq!(opened.expect("답"), Opened::Started);
    closed.expect("닫기");
    assert!(shell.opened().is_empty());
    // 사용자가 스스로 그만둔 열기다. 실패로 남기지 않는다.
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Closed)
        ]
    );
    assert_no_check_left(&app.state);
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn newer_device_replaces_the_one_being_checked_where_only_one_page_can_be_shown() {
    let app = TestApp::new();
    let shell = FakeShell {
        scope: PendingScope::OneAtATime,
        held: Some(DESK),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let desk = request(DESK);
    let older = open(&app.state, &shell, &desk);
    let newer = async {
        tokio::task::yield_now().await;
        open(&app.state, &shell, &request(LAN)).await
    };
    let (older, newer) = settled(async { tokio::join!(older, newer) }).await;

    // 밀려난 요청은 조용히 끝난다. 그 줄은 닫힌 것으로 알려 「연결 중」에서 풀린다.
    assert_eq!(older.expect("답"), Opened::Started);
    assert_eq!(newer.expect("답"), Opened::Started);
    assert_eq!(shell.opened(), [(LAN.to_string(), None)]);
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Closed),
            told(LAN, ViewerPhase::Opening),
            told(LAN, ViewerPhase::Opening),
        ]
    );
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn check_that_was_ended_just_as_the_host_answered_opens_nothing() {
    let app = TestApp::new();
    let shell = FakeShell {
        ended_as_the_host_answers: Some(DESK),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    // 사용자가 그만둔 열기다. 호스트가 답했어도 이동하지 않는다.
    assert_eq!(opened, Opened::Started);
    assert!(shell.opened().is_empty());
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn devices_are_checked_side_by_side_where_each_opens_a_window_of_its_own() {
    let app = TestApp::new();
    let shell = FakeShell {
        held: Some(DESK),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let desk = request(DESK);
    let slow = open(&app.state, &shell, &desk);
    let other = async {
        tokio::task::yield_now().await;
        let opened = open(&app.state, &shell, &request(LAN)).await;
        shell.release.notify_one();
        opened
    };
    let (slow, other) = settled(async { tokio::join!(slow, other) }).await;

    assert_eq!(slow.expect("답"), Opened::Started);
    assert_eq!(other.expect("답"), Opened::Started);
    assert_eq!(
        shell.opened(),
        [(LAN.to_string(), None), (DESK.to_string(), None)]
    );
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn open_with_nothing_to_navigate_is_not_checked() {
    let app = TestApp::new();
    let shell = FakeShell {
        in_place: Ok(true),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    // 그 창이 이미 떠 있다. 호스트가 지금 답하는지와 상관없이 그 창을 보인다.
    assert_eq!(opened, Opened::Started);
    assert_eq!(shell.preflights(), 0);
    assert!(shell.told().is_empty());
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn request_refused_before_the_check_leaves_no_record() {
    let app = TestApp::new();
    let shell = FakeShell {
        in_place: Err(CommandError::new(ErrorCode::Withheld, "돌아가는 중")),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    let refused = open(&app.state, &shell, &request(DESK))
        .await
        .expect_err("거절");

    assert_eq!(refused.code, ErrorCode::Withheld);
    assert_eq!(shell.preflights(), 0);
    assert!(shell.told().is_empty());
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn check_that_is_dropped_midway_leaves_no_record_and_tells_closed() {
    let app = TestApp::new();
    let shell = FakeShell {
        held: Some(DESK),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };

    // 답을 기다리던 작업이 통째로 버려졌다(부른 쪽이 사라졌다).
    let desk = request(DESK);
    let abandoned = tokio::time::timeout(SHORT_WAIT, open(&app.state, &shell, &desk)).await;
    assert!(abandoned.is_err());

    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Closed)
        ]
    );
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn tailnet_host_that_could_not_be_reached_is_explained_by_tailscale_being_off() {
    let app = TestApp::new();
    let shell = FakeShell {
        tailscale: Some(false),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    assert_eq!(opened, Opened::Failed(FailureReason::TailscaleOff));
    assert_eq!(shell.tailscale_reads(), 1);
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told_failed(DESK, FailureReason::TailscaleOff),
        ]
    );
    assert_no_check_left(&app.state);
}

#[tokio::test]
async fn tailscale_that_could_not_be_read_in_time_is_not_blamed() {
    let app = TestApp::new();
    // 읽기가 제때 끝나지 않았거나 알 수 없는 상태였다.
    let shell = FakeShell {
        tailscale: None,
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    assert_eq!(opened, Opened::Failed(FailureReason::NoAnswer));
    assert_eq!(shell.tailscale_reads(), 1);
}

#[tokio::test]
async fn tailscale_is_read_only_to_explain_a_tailnet_host_that_could_not_be_reached() {
    let app = TestApp::new();
    let off = |answer| FakeShell {
        tailscale: Some(false),
        ..FakeShell::new(&app.state, answer)
    };

    // 직접(LAN) 호스트는 Tailscale 과 상관이 없다.
    let direct = off(NO_ANSWER);
    let opened = open(&app.state, &direct, &request(LAN)).await.expect("답");
    assert_eq!(opened, Opened::Failed(FailureReason::NoAnswer));
    assert_eq!(direct.tailscale_reads(), 0);

    // 무엇인가 답했다. Tailscale 은 연결돼 있다는 뜻이다.
    let foreign = off(Preflight::NotTailRemote);
    let opened = open(&app.state, &foreign, &request(DESK))
        .await
        .expect("답");
    assert_eq!(opened, Opened::Failed(FailureReason::NotTailRemote));
    assert_eq!(foreign.tailscale_reads(), 0);

    // 답한 호스트는 Tailscale 을 묻지 않고 연다. 읽은 상태로 연결을 막지 않는다.
    let healthy = off(Preflight::Ready);
    let opened = open(&app.state, &healthy, &request(DESK))
        .await
        .expect("답");
    assert_eq!(opened, Opened::Started);
    assert_eq!(healthy.tailscale_reads(), 0);
}

#[tokio::test]
async fn failed_check_of_a_device_closed_meanwhile_records_nothing() {
    let app = TestApp::new();
    let shell = FakeShell {
        tailscale: Some(false),
        closed_while_reading_tailscale: Some(DESK),
        ..FakeShell::new(&app.state, NO_ANSWER)
    };

    let opened = open(&app.state, &shell, &request(DESK)).await.expect("답");

    // 까닭을 고르는 사이에 사용자가 그 장치를 닫았다. 닫은 장치에 실패 안내를 띄우지 않는다.
    assert_eq!(opened, Opened::Started);
    assert_eq!(
        shell.told(),
        [
            told(DESK, ViewerPhase::Opening),
            told(DESK, ViewerPhase::Closed)
        ]
    );
    assert!(app.state.viewers().list().is_empty());
}

#[tokio::test]
async fn new_check_replaces_the_failure_notice_of_the_last_one() {
    let app = TestApp::new();
    let silent = FakeShell::new(&app.state, NO_ANSWER);
    open(&app.state, &silent, &request(LAN)).await.expect("답");

    // 「다시 시도」를 눌렀고 이번에는 호스트가 답했다.
    let answering = FakeShell::new(&app.state, Preflight::Ready);
    open(&app.state, &answering, &request(LAN))
        .await
        .expect("답");

    let listed = app.state.viewers().list();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].phase, ViewerPhase::Opening);
    assert_eq!(listed[0].reason, None);
}

#[test]
fn closing_a_device_that_has_only_a_failure_record_tells_closed() {
    let app = TestApp::new();
    let shell = FakeShell::new(&app.state, Preflight::Ready);
    app.state
        .viewers()
        .record_failure(DESK, FailureReason::NoAnswer, None);

    close(&app.state, &shell, DESK).expect("닫기");

    // 닫힐 창이 없으니 알려 줄 쪽도 없다. 여기서 알려야 목록 화면의 안내가 사라진다.
    assert_eq!(shell.told(), [told(DESK, ViewerPhase::Closed)]);
    assert!(app.state.viewers().list().is_empty());
    assert_eq!(shell.closes.load(Ordering::SeqCst), 1);
}

#[test]
fn closing_a_device_whose_window_is_still_there_leaves_the_news_to_that_window() {
    let app = TestApp::new();
    let shell = FakeShell::new(&app.state, Preflight::Ready);
    {
        let mut viewers = app.state.viewers();
        viewers.insert("viewer-a", DESK, None);
        viewers.record_failure(DESK, FailureReason::PageFailed, None);
    }

    close(&app.state, &shell, DESK).expect("닫기");

    // 창은 조금 뒤에 닫히고 그때 스스로 알린다. 실패 기록은 지금 지운다.
    assert!(shell.told().is_empty());
    let left = app.state.viewers().aggregate(DESK).expect("창의 상태");
    assert_eq!(left.reason, None);
    assert_eq!(shell.closes.load(Ordering::SeqCst), 1);
}

#[test]
fn error_of_the_platform_close_is_passed_on_after_the_records_are_gone() {
    let app = TestApp::new();
    let shell = FakeShell {
        close_error: Some(CommandError::new(ErrorCode::Internal, "닫지 못함")),
        ..FakeShell::new(&app.state, Preflight::Ready)
    };
    app.state
        .viewers()
        .record_failure(DESK, FailureReason::NoAnswer, None);

    let refused = close(&app.state, &shell, DESK).expect_err("거절");

    assert_eq!(refused.code, ErrorCode::Internal);
    // 기록은 지워졌고 남은 것이 없다. 그 사실은 알린다.
    assert_eq!(shell.told(), [told(DESK, ViewerPhase::Closed)]);
}
