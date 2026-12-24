//! 이 기기의 Tailscale 상태와 연결 (`docs/ARCHITECTURE.md` 10절).
//!
//! 아무것도 자동으로 하지 않는다. 연결, 계정 전환, 앱 열기는 첫 화면에서 사용자가 눌렀을 때만 온다.
//! 플랫폼별 방법은 `desktop`(Tailscale CLI)과 `mobile`(Android 의 Kotlin 플러그인)에 있고,
//! 두 모듈은 같은 이름의 함수 넷(`status`, `connect`, `switch_account`, `open_app`)을 내놓는다.
//!
//! 주기적인 읽기(상태 줄, 권한 안내, 탐색)는 core 의 문지기(`PollGate`) 하나를 같이 쓴다.
//! Windows 에서 Tailscale 트레이 앱이 꺼져 있으면 CLI 를 실행할 때마다 백엔드가 프로필을 올렸다
//! 내리기 때문에, 그때는 문지기가 읽기를 1분에 한 번으로 줄이고 「Tailscale 열기」로 안내한다.
//! 사용자가 시킨 일은 문지기를 거치지 않고, 끝나면 문지기의 기억을 지워 다음 읽기가 새로 읽게 한다.

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tailpilot_core::tailscale::{PollGate, TailscaleControlError, TailscaleStatus};
use tauri::{AppHandle, Manager};

#[cfg(desktop)]
use self::desktop as platform;
#[cfg(mobile)]
use self::mobile as platform;
use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::state::{AppState, recover};

/// Tailscale 명령들이 같이 쓰는 상태.
#[derive(Default)]
pub struct TailscaleState {
    /// 상태 읽기는 한 번에 하나만 돈다. 읽을 때마다 CLI 를 두 번 실행하므로, 겹친 요청은
    /// 진행 중인 읽기가 끝나기를 기다렸다가 같은 결과를 받는다.
    read_gate: tokio::sync::Mutex<()>,
    /// 마지막으로 읽은 상태와, 그 읽기를 시작할 때의 `changes` 값.
    last_read: Mutex<Option<(u64, TailscaleStatus)>>,
    /// 연결·계정 전환을 마친 횟수. 그 전에 시작한 읽기의 결과는 낡았으므로 같이 쓰지 않는다.
    changes: AtomicU64,
    /// 연결과 계정 전환은 한 번에 하나만 한다.
    action_gate: tokio::sync::Mutex<()>,
    /// 주기적인 읽기가 같이 쓰는 문지기. 상태 줄·권한 안내는 `desktop::status` 로, 탐색은 `refresh_devices` 로 거친다.
    poll: PollGate,
}

impl TailscaleState {
    /// `read` 로 상태를 읽는다. 다른 요청이 이미 읽는 중이면 새로 읽지 않고 그 결과를 같이 쓴다.
    ///
    /// 다만 그 읽기가 연결·계정 전환이 끝나기 전에 시작한 것이면 같이 쓰지 않고 새로 읽는다.
    /// 같이 쓰면 방금 연결했는데도 「꺼져 있음」이 다시 나올 수 있다.
    async fn read_shared<F, Fut>(&self, read: F) -> TailscaleStatus
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = TailscaleStatus>,
    {
        let _reading = match self.read_gate.try_lock() {
            Ok(gate) => gate,
            Err(_) => {
                let gate = self.read_gate.lock().await;
                if let Some(shared) = self.shared_read() {
                    return shared;
                }
                gate
            }
        };
        let changes_at_start = self.changes.load(Ordering::SeqCst);
        let status = read().await;
        *recover(self.last_read.lock()) = Some((changes_at_start, status.clone()));
        status
    }

    /// 마지막 읽기의 결과. 그 뒤로 연결·계정 전환이 있었으면 `None`.
    fn shared_read(&self) -> Option<TailscaleStatus> {
        let changes_now = self.changes.load(Ordering::SeqCst);
        recover(self.last_read.lock())
            .as_ref()
            .filter(|(changes_at_start, _)| *changes_at_start == changes_now)
            .map(|(_, status)| status.clone())
    }

    /// 주기적인 Tailscale 읽기가 거치는 문지기.
    pub fn poll_gate(&self) -> &PollGate {
        &self.poll
    }

    /// 연결이나 계정 전환을 마쳤음을 적는다.
    ///
    /// 그 전에 시작한 읽기는 같이 쓰지 않게 되고, 문지기는 기억을 지워 다음 읽기를 새로 하게 한다.
    fn note_change(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
        self.poll.reset();
    }
}

/// 연결이나 계정 전환을 마친 뒤에 부른다. 그 전에 알아 둔 것들은 이제 낡았다.
fn after_change(state: &AppState) {
    state.tailscale.note_change();
    // 이 기기의 tailnet 이름이 생기거나 바뀐다. 예전 값은 다음 탐색이 새로 알려 줄 때까지 쓰지 않는다.
    state.forget_self_name();
}

/// 사용자가 Tailscale 앱을 연 뒤에 부른다. 앱이 뜨면 상태가 곧 달라지므로, 아껴 둔 값이 아니라
/// 새로 읽은 값이 다음에 나가게 문지기의 기억을 지운다.
///
/// 문지기는 Windows 에서만 기억을 쓴다. 다른 플랫폼에서는 이 호출로 달라지는 것이 없다.
fn after_open_app(state: &AppState) {
    state.tailscale.poll_gate().reset();
}

fn control_error(err: TailscaleControlError) -> CommandError {
    match err {
        TailscaleControlError::Unsupported
        | TailscaleControlError::NotInstalled
        | TailscaleControlError::InvalidAccountId => {
            CommandError::new(ErrorCode::NotFound, err.to_string())
        }
        TailscaleControlError::OpenFailed(_) => CommandError::internal(err),
    }
}

/// 지금의 Tailscale 상태. 첫 화면의 상태 줄과 권한 안내가 같이 쓴다.
pub async fn current_status(app: &AppHandle) -> TailscaleStatus {
    let state = app.state::<AppState>();
    state.tailscale.read_shared(|| platform::status(app)).await
}

#[tauri::command]
pub async fn tailscale_status(app: AppHandle) -> TailscaleStatus {
    current_status(&app).await
}

/// `stopped` 일 때만 연결을 시도하고, 끝난 뒤의 상태를 돌려준다. 길게는 1분쯤 걸린다.
#[tauri::command]
pub async fn tailscale_connect(app: AppHandle) -> TailscaleStatus {
    let state = app.state::<AppState>();
    let _acting = state.tailscale.action_gate.lock().await;
    let status = platform::connect(&app).await;
    after_change(&state);
    log::info!("Tailscale 연결을 시도한 뒤의 상태: {:?}", status.phase);
    status
}

/// 계정을 바꾸고, 꺼져 있으면 이어서 연결한다. 열려 있는 Viewer 가 끊긴다는 확인은 첫 화면이 받는다.
#[tauri::command]
pub async fn tailscale_switch_account(
    app: AppHandle,
    id: String,
) -> CommandResult<TailscaleStatus> {
    let state = app.state::<AppState>();
    let _acting = state.tailscale.action_gate.lock().await;
    let status = platform::switch_account(&app, &id)
        .await
        .map_err(control_error)?;
    after_change(&state);
    log::info!("Tailscale 계정을 바꾼 뒤의 상태: {:?}", status.phase);
    Ok(status)
}

#[tauri::command]
pub async fn tailscale_open_app(app: AppHandle) -> CommandResult<()> {
    let opened = platform::open_app(&app).await.map_err(control_error);
    after_open_app(&app.state::<AppState>());
    opened
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tailpilot_core::Platform;
    use tailpilot_core::model::{DiscoveryReport, ProviderState, TailnetInfo};
    use tailpilot_core::tailscale::{PollSource, TailnetSnapshot, TailscaleError, TailscalePhase};
    use tokio::sync::Notify;

    use super::*;
    use crate::test_support::{TestApp, report};

    fn status(phase: TailscalePhase) -> TailscaleStatus {
        TailscaleStatus {
            phase,
            ..TailscaleStatus::unknown(Platform::Macos)
        }
    }

    #[tokio::test]
    async fn overlapping_reads_share_one_result() {
        let state = TailscaleState::default();
        let reads = AtomicUsize::new(0);
        let release = Notify::new();
        let slow_read = || async {
            reads.fetch_add(1, Ordering::SeqCst);
            release.notified().await;
            status(TailscalePhase::Running)
        };
        let never_read = || async {
            reads.fetch_add(1, Ordering::SeqCst);
            status(TailscalePhase::Error)
        };

        let first = state.read_shared(slow_read);
        let second = async {
            // 첫 요청이 읽기를 시작한 뒤에 들어온다.
            tokio::task::yield_now().await;
            let joined = state.read_shared(never_read);
            release.notify_one();
            joined.await
        };
        let (first, second) = tokio::join!(first, second);

        assert_eq!(first.phase, TailscalePhase::Running);
        assert_eq!(second.phase, TailscalePhase::Running);
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn read_that_started_before_a_change_is_not_shared_with_later_requests() {
        let state = TailscaleState::default();
        let release = Notify::new();
        // 연결이 끝나기 전에 읽기 시작해서 「꺼져 있음」을 본 요청.
        let stale_read = || async {
            release.notified().await;
            status(TailscalePhase::Stopped)
        };
        let fresh_read = || async { status(TailscalePhase::Running) };

        let first = state.read_shared(stale_read);
        let second = async {
            tokio::task::yield_now().await;
            // 그 사이에 연결이 끝났다. 이 뒤에 온 요청은 앞의 읽기를 같이 쓰면 안 된다.
            state.note_change();
            let later = state.read_shared(fresh_read);
            release.notify_one();
            later.await
        };
        let (first, second) = tokio::join!(first, second);

        assert_eq!(first.phase, TailscalePhase::Stopped);
        assert_eq!(second.phase, TailscalePhase::Running);
    }

    #[tokio::test]
    async fn reads_one_after_another_each_read_again() {
        let state = TailscaleState::default();
        let first = state
            .read_shared(|| async { status(TailscalePhase::Stopped) })
            .await;
        let second = state
            .read_shared(|| async { status(TailscalePhase::Running) })
            .await;
        assert_eq!(first.phase, TailscalePhase::Stopped);
        assert_eq!(second.phase, TailscalePhase::Running);
    }

    /// Windows 에서 트레이 앱이 꺼져 있고 연결돼 있지 않은 가짜 Tailscale. CLI 를 실행한 횟수를 센다.
    #[derive(Default)]
    struct ClosedTray {
        cli_runs: AtomicUsize,
    }

    impl PollSource for ClosedTray {
        async fn tray_running(&self) -> Option<bool> {
            Some(false)
        }

        async fn status(&self, _tray_running: Option<bool>) -> TailscaleStatus {
            self.cli_runs.fetch_add(1, Ordering::SeqCst);
            // 로그인돼 있지만 꺼져 있다고 읽힌다. 트레이 앱이 없어서 프로필이 내려가 있을 뿐이다.
            TailscaleStatus {
                phase: TailscalePhase::Stopped,
                installed: true,
                can_connect: true,
                can_open_app: true,
                ..TailscaleStatus::unknown(Platform::Windows)
            }
        }

        async fn snapshot(&self) -> Result<TailnetSnapshot, TailscaleError> {
            self.cli_runs.fetch_add(1, Ordering::SeqCst);
            Err(TailscaleError::NotRunning("Stopped".into()))
        }
    }

    fn windows_state() -> TailscaleState {
        TailscaleState {
            poll: PollGate::new(Platform::Windows),
            ..TailscaleState::default()
        }
    }

    /// 탐색 한 주기의 읽기: 탐색의 스냅숏과 상태 줄.
    async fn poll_once(state: &TailscaleState, tailscale: &ClosedTray) -> TailscaleStatus {
        let snapshot = state.poll_gate().snapshot_from(tailscale).await;
        assert!(matches!(snapshot, Err(TailscaleError::NotRunning(_))));
        state.poll_gate().status_from(tailscale).await
    }

    #[tokio::test]
    async fn finished_user_action_makes_the_next_periodic_read_fresh() {
        let state = windows_state();
        let tailscale = ClosedTray::default();
        // 트레이 앱이 꺼져 있다. 여러 주기가 지나도 CLI 는 한 번만 실행된다.
        for _ in 0..3 {
            let shown = poll_once(&state, &tailscale).await;
            assert_eq!(shown.phase, TailscalePhase::Unreachable);
            assert!(shown.can_open_app && !shown.can_connect);
        }
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 1);

        // 연결이나 계정 전환이 끝났다.
        state.note_change();

        poll_once(&state, &tailscale).await;
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn opening_the_app_makes_the_next_periodic_read_fresh_without_other_effects() {
        let mut app = TestApp::new();
        app.state.tailscale = windows_state();
        let state = &app.state;
        let tailscale = ClosedTray::default();
        poll_once(&state.tailscale, &tailscale).await;
        poll_once(&state.tailscale, &tailscale).await;
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 1);
        let changes_before = state.tailscale.changes.load(Ordering::SeqCst);

        after_open_app(state);

        poll_once(&state.tailscale, &tailscale).await;
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 2);
        // 문지기의 기억만 지운다. 다른 플랫폼에서는 문지기가 그 기억을 쓰지 않으므로 달라지는 것이 없다.
        assert_eq!(
            state.tailscale.changes.load(Ordering::SeqCst),
            changes_before
        );
    }

    #[tokio::test]
    async fn after_change_resets_the_poll_gate_and_forgets_the_tailnet_name() {
        const SELF: &str = "desk.tail1234.ts.net";
        let mut app = TestApp::new();
        app.state.tailscale = windows_state();
        let state = &app.state;
        let tailscale = ClosedTray::default();
        state.set_report(DiscoveryReport {
            tailnet: TailnetInfo {
                self_name: Some(SELF.into()),
                ..TailnetInfo::without_snapshot(ProviderState::Ok)
            },
            ..report(Vec::new(), ProviderState::Ok, true)
        });
        assert_eq!(state.self_name(Duration::ZERO).await.as_deref(), Some(SELF));
        poll_once(&state.tailscale, &tailscale).await;
        poll_once(&state.tailscale, &tailscale).await;
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 1);

        after_change(state);

        poll_once(&state.tailscale, &tailscale).await;
        assert_eq!(tailscale.cli_runs.load(Ordering::SeqCst), 2);
        assert_eq!(state.self_name(Duration::ZERO).await, None);
    }

    #[test]
    fn control_errors_map_to_ui_codes() {
        assert_eq!(
            control_error(TailscaleControlError::InvalidAccountId).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            control_error(TailscaleControlError::NotInstalled).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            control_error(TailscaleControlError::Unsupported).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            control_error(TailscaleControlError::OpenFailed("x".into())).code,
            ErrorCode::Internal
        );
    }
}
