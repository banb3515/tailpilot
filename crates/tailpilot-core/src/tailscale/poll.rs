//! 주기적인 Tailscale 읽기의 문지기. Windows 에서 트레이 앱이 꺼져 있을 때 CLI 를 드물게만 실행한다.
//!
//! Windows 의 Tailscale 백엔드는 무인 모드(Run unattended)가 아니면, 연결된 클라이언트(트레이 앱이나
//! CLI)가 하나도 없을 때 사용자의 프로필을 내려놓는다. 트레이 앱이 꺼진 채로 CLI 를 실행하면 그때마다
//! 프로필을 올렸다가 다시 내린다. 첫 화면은 10초마다 상태를 읽으므로, 그대로 두면 백엔드가 쉬지 않고 흔들린다.
//!
//! 그래서 Windows 에서 트레이 앱이 꺼져 있고 마지막 읽기가 「연결됨」이 아니었으면:
//! - 상태 줄·권한 안내·탐색의 읽기를 모두 합쳐 CLI 를 [`TRAY_CLOSED_READ_INTERVAL`] 에 한 번만 실행한다.
//!   그 한 번은 누가 먼저 오든 상태 읽기(`status --json` 하나)다.
//! - 화면에는 「Tailscale 열기」로 안내하는 상태([`tray_closed_status`])를, 탐색에는 「실행 중이 아님」을 내준다.
//! - 읽기가 「연결됨」을 알리거나(무인 모드) 트레이 앱이 뜨면 평소처럼 읽는다.
//!
//! 트레이 앱이 떠 있는지는 프로세스 목록으로만 본다(백엔드를 건드리지 않는다). 확인 결과는 몇 초 동안
//! 다시 쓰고, 마지막 읽기가 「연결됨」이었으면 규칙에 필요 없으므로 확인하지 않는다.
//!
//! 사용자가 시킨 일(연결, 계정 전환, 앱 열기)은 여기를 거치지 않는다. 그 일이 끝나면 [`PollGate::reset`] 을
//! 불러 다음 읽기가 새로 읽게 한다. 다른 플랫폼에서는 아무것도 하지 않고 그대로 읽는다.

mod rule;

#[cfg(test)]
mod tests;

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use super::control::{self, TailscalePhase, TailscaleStatus};
use super::{TailnetSnapshot, TailscaleError};
use crate::platform::Platform;
use rule::tray_closed_error;

pub use rule::{PollDecision, TRAY_CLOSED_READ_INTERVAL, poll_decision, tray_closed_status};

/// 트레이 앱이 떠 있는지 확인한 결과를 다시 쓰는 시간.
/// 탐색 한 주기(10초) 안의 읽기들이 한 번의 확인을 같이 쓰고, 다음 주기에는 다시 확인한다.
const TRAY_CHECK_TTL: Duration = Duration::from_secs(5);

/// 문지기가 쓰는 입출력. 실제 구현은 이 기기의 Tailscale 이고, 테스트는 가짜를 쓴다.
pub trait PollSource: Sync {
    /// Windows 트레이 앱이 떠 있는가. 해당 없거나 알 수 없으면 `None`.
    /// Tailscale 백엔드에 연결하지 않고 알아내야 한다.
    fn tray_running(&self) -> impl Future<Output = Option<bool>> + Send;

    /// Tailscale CLI 로 상태를 읽는다. `tray_running` 은 방금 확인한 값이다(확인하지 않았으면 `None`).
    fn status(&self, tray_running: Option<bool>) -> impl Future<Output = TailscaleStatus> + Send;

    /// Tailscale CLI 로 탐색용 스냅숏을 읽는다. 연결돼 있을 때만 `Ok` 다.
    fn snapshot(&self) -> impl Future<Output = Result<TailnetSnapshot, TailscaleError>> + Send;
}

/// 이 기기의 실제 Tailscale.
struct SystemSource;

impl PollSource for SystemSource {
    async fn tray_running(&self) -> Option<bool> {
        control::tray_app_running().await
    }

    async fn status(&self, tray_running: Option<bool>) -> TailscaleStatus {
        control::polled_status(tray_running).await
    }

    async fn snapshot(&self) -> Result<TailnetSnapshot, TailscaleError> {
        super::snapshot().await
    }
}

/// 문지기가 기억하는 것. 사용자가 시킨 일이 끝나면 모두 지운다.
#[derive(Debug, Clone, Default)]
struct Memory {
    /// 마지막으로 Tailscale CLI 를 실행한 때.
    cli_read_at: Option<Instant>,
    /// 그 읽기가 「연결됨」을 알렸는가.
    backend_running: bool,
    /// 트레이 앱을 마지막으로 확인한 때와 결과.
    tray: Option<(Instant, Option<bool>)>,
    /// 마지막으로 읽은 상태.
    status: Option<TailscaleStatus>,
}

impl Memory {
    fn after_cli_read(&self, backend_running: bool) -> Self {
        Self {
            cli_read_at: Some(Instant::now()),
            backend_running,
            ..self.clone()
        }
    }

    /// 아직 다시 쓸 수 있는 트레이 앱 확인 결과.
    fn fresh_tray(&self) -> Option<Option<bool>> {
        self.tray
            .filter(|(checked_at, _)| checked_at.elapsed() < TRAY_CHECK_TTL)
            .map(|(_, running)| running)
    }
}

/// 주기적인 Tailscale 읽기(상태 줄, 권한 안내, 탐색)가 같이 쓰는 문지기. 앱에 하나만 둔다.
pub struct PollGate {
    platform: Platform,
    memory: Mutex<Memory>,
    /// [`Self::reset`] 을 부른 횟수. 그 전에 시작한 읽기의 결과는 기억에 적지 않는다.
    resets: AtomicU64,
    /// 트레이 앱 확인은 한 번에 하나만 돈다. 겹친 요청은 그 결과를 같이 쓴다.
    tray_check: tokio::sync::Mutex<()>,
    /// 트레이 앱이 꺼져 있을 때의 읽기는 한 번에 하나만 돈다. 탐색과 상태 줄이 CLI 실행 한 번을 같이 쓴다.
    closed_tray_read: tokio::sync::Mutex<()>,
}

impl Default for PollGate {
    fn default() -> Self {
        Self::new(Platform::current())
    }
}

impl PollGate {
    /// `platform` 은 앱이 도는 플랫폼이다. Windows 가 아니면 문지기는 아무것도 줄이지 않는다.
    pub fn new(platform: Platform) -> Self {
        Self {
            platform,
            memory: Mutex::default(),
            resets: AtomicU64::new(0),
            tray_check: tokio::sync::Mutex::new(()),
            closed_tray_read: tokio::sync::Mutex::new(()),
        }
    }

    /// 사용자가 시킨 일(연결, 계정 전환, 앱 열기)이 끝난 뒤에 부른다.
    /// 기억을 지워서 다음 읽기가 트레이 앱도 다시 확인하고 CLI 로 새로 읽게 한다.
    pub fn reset(&self) {
        self.resets.fetch_add(1, Ordering::SeqCst);
        *self.memory() = Memory::default();
    }

    /// 이 기기의 Tailscale 상태를 읽는다. 아무것도 바꾸지 않는다.
    pub async fn status(&self) -> TailscaleStatus {
        self.status_from(&SystemSource).await
    }

    /// 이 기기의 Tailscale 에서 탐색용 스냅숏을 읽는다.
    pub async fn snapshot(&self) -> Result<TailnetSnapshot, TailscaleError> {
        self.snapshot_from(&SystemSource).await
    }

    /// [`Self::status`] 와 같되 입출력을 `source` 로 한다.
    pub async fn status_from(&self, source: &impl PollSource) -> TailscaleStatus {
        if !self.applies() {
            return source.status(None).await;
        }
        let epoch = self.epoch();
        let tray_running = self.tray_running(source, epoch).await;
        if tray_running == Some(false) {
            return self.closed_tray_status(source, epoch).await;
        }
        let status = self.read_status(source, tray_running, epoch).await;
        if status.phase == TailscalePhase::Running || tray_running == Some(true) {
            return status;
        }
        // 트레이 앱을 확인하지 않고 읽었는데(마지막 읽기가 「연결됨」이었다) 연결이 끊겨 있다.
        // 트레이 앱이 꺼져서 그런 것이면 CLI 가 본 것은 프로필이 내려간 상태다. 지금 확인한다.
        match self.tray_running(source, epoch).await {
            Some(false) => tray_closed_status(Some(status)),
            Some(true) | None => status,
        }
    }

    /// 트레이 앱이 꺼져 있을 때의 상태. 탐색과 같은 때에 와도 CLI 는 한 번만 실행되게 줄을 세운다.
    async fn closed_tray_status(&self, source: &impl PollSource, epoch: u64) -> TailscaleStatus {
        let _one_at_a_time = self.closed_tray_read.lock().await;
        let status = match self.closed_tray_decision() {
            PollDecision::ReadCli => self.read_status(source, Some(false), epoch).await,
            PollDecision::ServeLast => return tray_closed_status(self.memory().status.clone()),
        };
        if status.phase == TailscalePhase::Running {
            status
        } else {
            tray_closed_status(Some(status))
        }
    }

    /// [`Self::snapshot`] 과 같되 입출력을 `source` 로 한다.
    pub async fn snapshot_from(
        &self,
        source: &impl PollSource,
    ) -> Result<TailnetSnapshot, TailscaleError> {
        if !self.applies() {
            return source.snapshot().await;
        }
        let epoch = self.epoch();
        if self.tray_running(source, epoch).await != Some(false) {
            return self.read_snapshot(source, epoch).await;
        }
        let _one_at_a_time = self.closed_tray_read.lock().await;
        if self.closed_tray_decision() == PollDecision::ServeLast {
            return Err(tray_closed_error());
        }
        // 아껴 둔 한 번의 읽기는 탐색이 먼저 와도 상태 읽기로 한다. 탐색이 매번 먼저 오더라도
        // 상태 줄이 내줄 값이 그 읽기로 새로워지고, 연결돼 있는지도 거기서 알 수 있다.
        let status = self.read_status(source, Some(false), epoch).await;
        if status.phase != TailscalePhase::Running {
            return Err(tray_closed_error());
        }
        // 무인 모드로 연결돼 있다. 이제부터는 평소처럼 읽는다.
        self.read_snapshot(source, epoch).await
    }

    fn applies(&self) -> bool {
        self.platform == Platform::Windows
    }

    fn epoch(&self) -> u64 {
        self.resets.load(Ordering::SeqCst)
    }

    /// 다른 스레드가 잠금을 쥔 채 패닉했어도 기억은 그대로 쓴다. 다음 읽기가 덮어쓰는 값뿐이다.
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 기억을 고친다. 읽기를 시작한 뒤에 [`Self::reset`] 이 있었으면 그 결과는 낡았으므로 적지 않는다.
    fn remember(&self, epoch: u64, change: impl FnOnce(&Memory) -> Memory) {
        let mut memory = self.memory();
        if self.epoch() == epoch {
            *memory = change(&memory);
        }
    }

    /// 트레이 앱이 꺼져 있을 때 지금 CLI 를 실행해도 되는가.
    fn closed_tray_decision(&self) -> PollDecision {
        let memory = self.memory();
        let since_cli_read = memory.cli_read_at.map(|read_at| read_at.elapsed());
        poll_decision(Some(false), memory.backend_running, since_cli_read)
    }

    /// 트레이 앱이 떠 있는가. 마지막 읽기가 「연결됨」이었으면 규칙에 필요 없으므로 확인하지 않는다(`None`).
    async fn tray_running(&self, source: &impl PollSource, epoch: u64) -> Option<bool> {
        if self.memory().backend_running {
            return None;
        }
        if let Some(known) = self.memory().fresh_tray() {
            return known;
        }
        let _checking = self.tray_check.lock().await;
        // 기다리는 동안 다른 요청이 확인을 마쳤을 수 있다.
        if let Some(known) = self.memory().fresh_tray() {
            return known;
        }
        let running = source.tray_running().await;
        self.remember(epoch, |memory| Memory {
            tray: Some((Instant::now(), running)),
            ..memory.clone()
        });
        running
    }

    async fn read_status(
        &self,
        source: &impl PollSource,
        tray_running: Option<bool>,
        epoch: u64,
    ) -> TailscaleStatus {
        let status = source.status(tray_running).await;
        let backend_running = status.phase == TailscalePhase::Running;
        self.remember(epoch, |memory| Memory {
            status: Some(status.clone()),
            ..memory.after_cli_read(backend_running)
        });
        status
    }

    async fn read_snapshot(
        &self,
        source: &impl PollSource,
        epoch: u64,
    ) -> Result<TailnetSnapshot, TailscaleError> {
        let result = source.snapshot().await;
        // 스냅숏은 `BackendState` 가 `Running` 일 때만 `Ok` 다.
        self.remember(epoch, |memory| memory.after_cli_read(result.is_ok()));
        result
    }
}
