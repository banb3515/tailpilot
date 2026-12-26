//! 연결의 길목 (`docs/ARCHITECTURE.md` 6절의 「Viewer 상태」, 「열기의 답」).
//!
//! 목록의 「연결」, Dock·트레이·점프 목록과 `--connect`, Android 의 앱 바로 가기와 위젯이 모두 여기를 거쳐 연다.
//! 호스트로 이동하기 전에 그 호스트가 답하는지 먼저 확인한다(core 의 연결 전 확인). 답하지 않으면 어디로도
//! 이동하지 않는다. 그래서 웹 엔진이 스스로 그리는 오류 화면이 보일 일이 없고, 목록 화면이 까닭과 할 일을
//! 자기 문구로 알린다.
//!
//! 확인하는 동안과 실패한 뒤의 상태는 창 없는 기록으로 둔다(`viewer_registry/records.rs`). `opening` 을 알린
//! 열기는 꼭 다음 셋 가운데 하나로 끝난다: 열린 창(모바일은 호스트로 간 `main`)의 상태, 까닭이 실린 `failed`,
//! `closed`. 어느 길로 끝나든 확인 중인 열기는 남지 않는다([`PendingOpen`]).
//!
//! 창과 WebView, 네트워크는 [`Shell`] 뒤에 있다. 여기에는 순서와 판단만 둔다.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;
use std::time::Duration;

use tailpilot_core::address::{HostAddress, HostKind};
use tailpilot_core::probe::{Preflight, UnreachableCause};
use tokio::sync::watch;

use crate::error::CommandResult;
use crate::state::AppState;
use crate::viewer::tell_until_current;
use crate::viewer_registry::{FailureReason, PendingScope, PendingStart, ViewerState};

/// 닿지 못한 까닭을 고르려고 Tailscale 의 상태를 읽을 때 기다리는 시간.
///
/// 데스크톱의 읽기(CLI)는 길게는 8초 걸린다. 그만큼 기다리면 호스트가 답하지 않는다는 안내가 그만큼 늦는다.
/// 제때 읽지 못하면 Tailscale 탓으로 돌리지 않고 확인이 본 대로 알린다.
pub const TAILSCALE_READ_LIMIT: Duration = Duration::from_secs(1);

/// 열어 달라는 요청이 어떻게 끝났는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// 열기가 시작됐다(창을 만들었다, `main` 을 호스트로 보냈다). 더 할 일이 없었던 것도 여기에 든다:
    /// 그 창이 이미 있다, 그 장치를 이미 확인하는 중이다, 확인하는 사이에 사용자가 그만뒀다.
    Started,
    /// 열지 못했고 그 장치에 실패 기록이 남았다. 목록 화면이 까닭을 알린다. 호스트에 닿지 못해 어디로도
    /// 이동하지 않았거나, 호스트는 답했는데 이동하는 일이 거절 없이 끝나고도 열리지 않은 것이다
    /// (Android 에서 `main` 을 가릴 화면을 올리지 못했다, 만든 창이 그사이 실패로 끝났다).
    Failed(FailureReason),
}

/// 열어 달라는 요청. 첫 화면이 아는 장치인지는 부른 쪽이 확인했다.
#[derive(Debug, Clone)]
pub struct OpenRequest {
    pub addr: HostAddress,
    /// 장치의 표시 이름. 창 제목과 목록 화면의 안내에 쓴다.
    pub title: String,
    /// 모니터를 골라 여는 것이면 그 id.
    pub display_id: Option<String>,
}

/// 길목이 바깥에 시키는 일: 창과 WebView 를 다루고, 호스트와 Tailscale 에 묻고, 첫 화면에 알린다.
/// 앱에서는 `commands.rs` 가 맡고, 테스트에서는 가짜로 바꾼다.
pub(crate) trait Shell: Sync {
    /// 확인 중인 열기를 몇 개까지 두는가. 호스트의 페이지를 띄울 WebView 가 하나뿐인 모바일은 한 번에 하나다.
    fn pending_scope(&self) -> PendingScope;

    /// 이동할 것이 없는 열기면 그 자리에서 끝내고 `true` 를 돌려준다. 확인할 것도 없다.
    ///
    /// 데스크톱은 그 장치(모니터를 골랐으면 그 모니터)의 창이 이미 있고 쓸 토큰이 없을 때다. 모바일은 `main` 이
    /// 이미 그 장치로 가 있을 때다. 모바일이 목록 화면으로 돌아가는 중이면 `withheld` 로 거절한다.
    fn settle_in_place(&self, request: &OpenRequest, has_token: bool) -> CommandResult<bool>;

    /// 장치의 상태를 첫 화면에 알린다(`viewer://state`).
    fn emit(&self, state: &ViewerState);

    /// 호스트가 답하는지 확인한다. 버리면 확인을 그만둔다.
    fn preflight(&self, addr: &HostAddress) -> impl Future<Output = Preflight> + Send;

    /// Tailscale 이 연결돼 있는가. 알 수 없거나 [`TAILSCALE_READ_LIMIT`] 안에 읽지 못했으면 `None`.
    fn tailscale_connected(&self) -> impl Future<Output = Option<bool>> + Send;

    /// 호스트로 이동한다: 창을 만들거나, 있는 창을 토큰 주소로 보내거나, 모바일의 `main` 을 호스트로 보낸다.
    fn open(
        &self,
        request: &OpenRequest,
        token: Option<&str>,
    ) -> impl Future<Output = CommandResult<()>> + Send;

    /// 플랫폼의 닫기. 데스크톱은 그 장치의 창을 닫고, 모바일은 `main` 이 그 장치로 가 있으면 목록 화면을 다시 부른다.
    fn close(&self, origin: &str) -> CommandResult<()>;
}

/// 장치를 연다. 호스트가 답하는지 먼저 확인하고, 답할 때만 이동한다.
///
/// 거절하는 것은 요청을 받을 수 없거나(`withheld`) 이동하다 실패했을 때(`internal`, `notFound`)뿐이다.
/// 호스트에 닿지 못한 것은 거절이 아니라 [`Opened::Failed`] 다. 이동이 거절 없이 끝났는데 열리지 않고 실패
/// 기록이 남은 것도 그렇다.
pub(crate) async fn open(
    state: &AppState,
    shell: &impl Shell,
    request: &OpenRequest,
) -> CommandResult<Opened> {
    let origin = request.addr.origin();
    if shell.settle_in_place(request, state.has_token(&origin))? {
        return Ok(Opened::Started);
    }
    // 그 장치를 이미 확인하는 중이면 그 확인에 맡긴다. 같은 장치를 두 번 열지 않는다.
    let Some(pending) = PendingOpen::begin(state, shell, request) else {
        return Ok(Opened::Started);
    };
    let Some(outcome) = pending.check(shell.preflight(&request.addr)).await else {
        return Ok(Opened::Started);
    };
    if let Some(reason) = reason_for(shell, outcome, request.addr.kind()).await {
        return Ok(pending.fail(reason));
    }
    // 토큰은 호스트가 답한 뒤에 꺼낸다. 닿지 못한 호스트에 쓰면 다시 시도할 때 코드를 또 물어야 한다.
    let mut token = TokenInHand::take(state, &origin);
    let moved = shell.open(request, token.value()).await;
    token.moved = moved.is_ok();
    // 이동이 거절됐으면 `token` 과 `pending` 이 여기서 버려진다. 꺼낸 토큰을 되돌리고 닫혔다고 알린다.
    moved?;
    // 창이 생겼으면 그 창이 장치의 상태를 잇는다. 이동을 맡은 쪽이 실패 기록을 남겼으면 그 까닭을 답한다.
    Ok(pending.settle())
}

/// 장치를 닫는다(`close_viewer`). 확인 중인 열기를 그만두고 실패 기록을 지운 뒤 플랫폼의 닫기를 하고,
/// 그 장치에 남은 것이 없으면 닫혔다고 알린다.
///
/// 창이 남아 있으면 알리지 않는다. 데스크톱의 창은 조금 뒤에 닫히면서 스스로 알리고, 모바일의 `main` 이
/// 그 장치로 가 있으면 다시 뜬 목록 화면이 읽는다.
pub(crate) fn close(state: &AppState, shell: &impl Shell, origin: &str) -> CommandResult<()> {
    state.viewers().end_records(origin);
    // 호스트의 답을 기다리던 쪽이 듣고 그만둔다.
    state.note_pending_ended();
    // 그 장치의 열기가 토큰을 꺼내 썼는데 페이지가 아직 보고하지 않았으면(숨은 채로 뜨는 중이던 창) 다음 연결에
    // 쓰게 되돌린다. 호스트의 문서를 본 적이 없는 열기를 사용자가 그만둔 것이다. 보고한 뒤면 되돌릴 것이 없다.
    state.restore_token(origin);
    let closed = shell.close(origin);
    let left = state.viewers().aggregate(origin);
    if left.is_none() {
        tell(state, shell, &ViewerState::closed(origin));
    }
    closed
}

/// 장치의 상태를 첫 화면에 알린다. 알리는 사이에 닫기(`close_viewer`)나 새 열기가 그 장치의 기록을 바꿨으면
/// 지금 상태를 이어서 알린다([`tell_until_current`]).
fn tell(state: &AppState, shell: &impl Shell, told: &ViewerState) {
    tell_until_current(state, told, |now| shell.emit(now));
}

/// 확인 중인 열기 하나를 쥔 손.
///
/// 버려질 때 그 기록이 아직 이 열기의 것이면 지우고, 그래서 장치의 상태가 달라졌으면 알린다. 길목이 어느
/// 자리에서 끝나든(돌려주든, 거절하든, 기다리던 작업이 통째로 버려지든) 이 한 가지 규칙으로 정리된다.
/// 기록이 이미 이 열기의 것이 아니면(실패 기록으로 바꿨다, 밖에서 끝냈다) 아무것도 하지 않는다.
struct PendingOpen<'a, S: Shell> {
    state: &'a AppState,
    shell: &'a S,
    origin: String,
    ticket: u64,
}

impl<'a, S: Shell> PendingOpen<'a, S> {
    /// 확인을 시작하고 첫 화면에 알린다. 그 장치가 이미 확인 중이면 `None`.
    fn begin(state: &'a AppState, shell: &'a S, request: &OpenRequest) -> Option<Self> {
        let origin = request.addr.origin();
        let title = Some(request.title.clone());
        let started = state
            .viewers()
            .begin_pending(&origin, title, shell.pending_scope());
        let PendingStart::Begun {
            ticket,
            state: shown,
            replaced,
        } = started
        else {
            return None;
        };
        if !replaced.is_empty() {
            // 밀려난 장치의 답을 기다리던 쪽이 듣고 그만둔다.
            state.note_pending_ended();
        }
        for left in &replaced {
            tell(state, shell, left);
        }
        tell(state, shell, &shown);
        Some(Self {
            state,
            shell,
            origin,
            ticket,
        })
    }

    /// 기록이 아직 이 열기의 것인가.
    fn is_current(&self) -> bool {
        self.state.viewers().is_pending(&self.origin, self.ticket)
    }

    /// 호스트의 답을 기다린다. 그 사이에 이 열기가 밖에서 끝났으면(닫았다, 다른 장치의 열기에 밀려났다) `None`.
    /// 그때 `preflight` 는 버려지고 확인도 거기서 멎는다.
    async fn check(&self, preflight: impl Future<Output = Preflight>) -> Option<Preflight> {
        let mut ended = self.state.pending_ended();
        let mut preflight = pin!(preflight);
        loop {
            // 듣기 시작하기 전에 끝난 것은 알림으로 오지 않는다. 기록을 직접 본다.
            if !self.is_current() {
                return None;
            }
            if let Some(outcome) = unless_changed(preflight.as_mut(), &mut ended).await {
                return self.is_current().then_some(outcome);
            }
        }
    }

    /// 확인이 통과하지 못했다. 확인 중인 열기를 실패 기록으로 바꾸고 알린다.
    /// 까닭을 고르는 사이에 이 열기가 밖에서 끝났으면 기록을 남기지 않는다.
    fn fail(self, reason: FailureReason) -> Opened {
        let failed = self
            .state
            .viewers()
            .fail_pending(&self.origin, self.ticket, reason);
        match failed {
            Some(shown) => {
                tell(self.state, self.shell, &shown);
                Opened::Failed(reason)
            }
            None => Opened::Started,
        }
    }

    /// 호스트로 이동하는 일이 거절 없이 끝났다. 확인 중인 열기를 지우고, 이 열기가 어떻게 끝났는지 돌려준다.
    ///
    /// 거절 없이 끝났어도 열리지 않았을 수 있다. 그때는 이동을 맡은 쪽이 그 장치에 실패 기록을 남겼다. 확인 중인
    /// 열기를 지우고 나서 그 장치에 보이는 것이 실패 기록이면(까닭은 실패 기록에만 실린다) 그 까닭으로 답한다.
    /// 열렸다고 답하면 부른 쪽(앱 바로 가기, Dock 과 트레이)이 연 것으로 알고 움직인다. 그 실패는 여기서 한 번만
    /// 알린다. 버려질 때는 이미 이 열기의 기록이 없어서 다시 알리지 않는다.
    fn settle(self) -> Opened {
        let (changed, left) = {
            let mut viewers = self.state.viewers();
            let changed = viewers.end_pending(&self.origin, self.ticket);
            (changed, viewers.aggregate(&self.origin))
        };
        if let Some(shown) = &changed {
            tell(self.state, self.shell, shown);
        }
        match left.and_then(|shown| shown.reason) {
            Some(reason) => Opened::Failed(reason),
            None => Opened::Started,
        }
    }
}

impl<S: Shell> Drop for PendingOpen<'_, S> {
    fn drop(&mut self) {
        let left = self.state.viewers().end_pending(&self.origin, self.ticket);
        if let Some(left) = left {
            tell(self.state, self.shell, &left);
        }
    }
}

/// 이 열기가 꺼내 쥔 토큰. 호스트로 이동하지 못한 채 버려지면 다음 연결에 쓰게 되돌린다.
///
/// 이동이 거절됐을 때뿐 아니라 이동을 기다리던 작업이 통째로 버려졌을 때도 되돌아간다. 이 열기가 꺼낸 토큰이
/// 없으면 아무것도 하지 않는다. 그때 되돌리면 같은 장치의 다른 열기가 쓰고 있는 토큰이 다음 연결에 또 쓰인다.
struct TokenInHand<'a> {
    state: &'a AppState,
    origin: &'a str,
    token: Option<String>,
    /// 호스트로 이동했다. 그 뒤의 일(페이지가 보고했다, 뜨지 못했다, 닫았다)은 그쪽이 정리한다.
    moved: bool,
}

impl<'a> TokenInHand<'a> {
    fn take(state: &'a AppState, origin: &'a str) -> Self {
        Self {
            state,
            origin,
            token: state.take_token(origin),
            moved: false,
        }
    }

    fn value(&self) -> Option<&str> {
        self.token.as_deref()
    }
}

impl Drop for TokenInHand<'_> {
    fn drop(&mut self) {
        if !self.moved && self.token.is_some() {
            self.state.restore_token(self.origin);
        }
    }
}

/// `work` 가 끝나기를 기다린다. 그 전에 `ended` 가 바뀌면 `None` 을 돌려준다.
async fn unless_changed<F: Future>(
    mut work: Pin<&mut F>,
    ended: &mut watch::Receiver<u64>,
) -> Option<F::Output> {
    // 보내는 쪽은 앱 상태가 쥐고 있어서 닫히지 않는다. 끝났다면 값이 바뀐 것이다.
    let mut changed = pin!(ended.changed());
    poll_fn(|cx| {
        // 알림을 먼저 본다. 둘이 같이 끝났으면 부른 쪽이 기록을 다시 본다.
        if changed.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        work.as_mut().poll(cx).map(Some)
    })
    .await
}

/// 확인이 통과하지 못했으면 그 까닭. 통과했으면 `None`.
async fn reason_for(
    shell: &impl Shell,
    outcome: Preflight,
    kind: HostKind,
) -> Option<FailureReason> {
    let tailscale_connected = if asks_tailscale(outcome, kind) {
        shell.tailscale_connected().await
    } else {
        None
    };
    failure_reason(outcome, kind, tailscale_connected)
}

/// 까닭을 고르는 데 Tailscale 의 상태가 필요한가. 닿지 못한 tailnet 장치일 때뿐이다.
///
/// Tailscale 은 확인이 실패한 뒤에만 읽는다. 읽은 상태로 연결을 막지 않는다. Android 의 상태는 짐작이고
/// 데스크톱의 상태는 낡았을 수 있어서, 호스트가 답했으면 그 답을 믿는다.
fn asks_tailscale(outcome: Preflight, kind: HostKind) -> bool {
    kind == HostKind::Tailnet && matches!(outcome, Preflight::Unreachable(_))
}

/// 확인 결과에서 목록 화면에 알릴 까닭을 고른다. 통과했으면 `None`.
///
/// `tailscale_connected` 는 Tailscale 이 연결돼 있는가이고, 알 수 없으면 `None` 이다. 연결돼 있지 않다고 확실히
/// 알 때만 그것을 까닭으로 든다. 모르면 확인이 본 대로 알린다.
pub fn failure_reason(
    outcome: Preflight,
    kind: HostKind,
    tailscale_connected: Option<bool>,
) -> Option<FailureReason> {
    let cause = match outcome {
        Preflight::Ready => return None,
        Preflight::NotTailRemote => return Some(FailureReason::NotTailRemote),
        Preflight::Unreachable(cause) => cause,
    };
    let is_tailnet = kind == HostKind::Tailnet;
    if is_tailnet && tailscale_connected == Some(false) {
        return Some(FailureReason::TailscaleOff);
    }
    Some(match cause {
        UnreachableCause::NameNotFound if is_tailnet => FailureReason::NameNotFound,
        // 직접(LAN) 호스트의 이름은 tailnet 과 상관이 없다. 사용자에게는 응답이 없는 것과 같다.
        UnreachableCause::NameNotFound | UnreachableCause::NoAnswer => FailureReason::NoAnswer,
        UnreachableCause::Other => FailureReason::PageFailed,
    })
}

#[cfg(test)]
mod tests;
