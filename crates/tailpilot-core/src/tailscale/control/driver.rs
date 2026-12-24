//! Tailscale 을 읽고 바꾸는 순서. 실제 실행은 [`ProcessRunner`] 에 맡긴다.
//!
//! 지키는 규칙:
//! - 연결은 `stopped` 일 때만, 인자 없는 `tailscale up` 으로 한다. 플래그를 하나라도 붙이면
//!   기존 설정과 달라 실패할 수 있다. `login`, `logout`, `down` 은 실행하지 않는다.
//! - 명령의 종료 코드로 결과를 판단하지 않는다. 끝난 뒤 상태를 다시 읽는다.
//! - 계정 전환 뒤의 연결은 계정이 정말 바뀐 것을 목록에서 확인했을 때만 한다.

mod polled;

use std::path::Path;
use std::time::Duration;

use tokio::time::{Instant, sleep};

use super::TailscaleControlError;
use super::accounts::{self, AccountsReading};
use super::backend::{self, BackendInfo, BackendReading};
use super::env::{self, AppLauncher, TailscaleEnv};
use super::hint::{UP_STOP_ON, UpHint, apply_up_hint, up_hint, with_failure_detail};
use super::types::{StatusParts, TailscaleAccount, TailscalePhase, TailscaleStatus};
use crate::process::{CommandSpec, ProcessRunner, RunLimits, StdoutMode};
use crate::tailscale::cli;

/// 연결 명령. 인자를 더하지 않는다.
const UP_ARGS: [&str; 1] = ["up"];
/// 계정 전환 명령의 앞부분. 뒤에 id 가 붙는다.
const SWITCH_VERB: &str = "switch";
const LIST_JSON_ARGS: [&str; 3] = [SWITCH_VERB, "--list", "--json"];
const LIST_TABLE_ARGS: [&str; 2] = [SWITCH_VERB, "--list"];

/// `up` 제한 시간. `up` 에는 자체 제한이 없고 `--timeout` 은 붙일 수 없다.
const UP_LIMIT: Duration = Duration::from_secs(30);
/// `switch <id>` 제한 시간.
const SWITCH_LIMIT: Duration = Duration::from_secs(20);
/// 계정 목록과 OS 도구(`open`, `tasklist`) 제한 시간.
const SHORT_LIMIT: Duration = Duration::from_secs(8);
/// 상태를 다시 읽는 간격.
const POLL_INTERVAL: Duration = Duration::from_secs(1);
/// `up` 뒤에 연결 중(`starting`)이 끝나기를 기다리는 시간.
const CONNECT_SETTLE_LIMIT: Duration = Duration::from_secs(30);
/// 계정 전환 뒤에 상태가 자리 잡기를 기다리는 시간.
const SWITCH_SETTLE_LIMIT: Duration = Duration::from_secs(10);
/// Windows 트레이 앱을 띄운 뒤 백엔드가 답하기를 기다리는 시간.
const TRAY_READY_LIMIT: Duration = Duration::from_secs(30);
/// 짧은 출력의 최대 크기.
const SHORT_OUTPUT_BYTES: usize = 256 * 1024;

const UP_LIMITS: RunLimits = RunLimits {
    limit: UP_LIMIT,
    stdout: StdoutMode::Keep(SHORT_OUTPUT_BYTES),
    stop_on_stderr: &UP_STOP_ON,
};
const SWITCH_LIMITS: RunLimits = RunLimits {
    limit: SWITCH_LIMIT,
    stdout: StdoutMode::Keep(SHORT_OUTPUT_BYTES),
    stop_on_stderr: &[],
};
const SHORT_LIMITS: RunLimits = RunLimits {
    limit: SHORT_LIMIT,
    stdout: StdoutMode::Keep(SHORT_OUTPUT_BYTES),
    stop_on_stderr: &[],
};

/// Tailscale 조작기.
pub(super) struct Controller<R> {
    runner: R,
    env: TailscaleEnv,
}

impl<R: ProcessRunner> Controller<R> {
    pub(super) fn new(runner: R, env: TailscaleEnv) -> Self {
        Self { runner, env }
    }

    /// 상태와 계정 목록을 읽는다. 아무것도 바꾸지 않는다.
    pub(super) async fn status(&self) -> TailscaleStatus {
        match self.env.cli.as_deref() {
            Some(cli) => self.read(cli).await,
            None => self.not_installed(),
        }
    }

    /// `stopped` 일 때만 연결을 시도하고, 끝난 뒤의 상태를 돌려준다.
    pub(super) async fn connect(&self) -> TailscaleStatus {
        let Some(cli) = self.env.cli.as_deref() else {
            return self.not_installed();
        };
        let before = self.read(cli).await;
        if !before.can_connect {
            return before;
        }
        self.connect_from_stopped(cli).await
    }

    /// 계정을 바꾸고, 꺼져 있으면 이어서 연결한다.
    ///
    /// id 는 방금 읽은 목록에 있는 것만 받는다. `switch` 는 id 말고 이름으로도 계정을 찾기 때문이다.
    pub(super) async fn switch_account(
        &self,
        id: &str,
    ) -> Result<TailscaleStatus, TailscaleControlError> {
        if !accounts::is_valid_id(id) {
            return Err(TailscaleControlError::InvalidAccountId);
        }
        let Some(cli) = self.env.cli.as_deref() else {
            return Ok(self.not_installed());
        };
        let before = self.read(cli).await;
        let Some(target) = before.accounts.iter().find(|account| account.id == id) else {
            return Ok(before);
        };
        if target.current {
            // 이미 그 계정이다. 꺼져 있으면 연결만 한다.
            return Ok(if before.can_connect {
                self.connect_from_stopped(cli).await
            } else {
                before
            });
        }
        if !before.can_switch {
            return Ok(before);
        }
        self.ensure_tray(cli).await;
        let failure = self.run_switch(cli, id).await;
        let after = self.settle(cli, SWITCH_SETTLE_LIMIT).await;
        if !is_current(&after, id) {
            // 계정이 바뀌지 않았다. 이어서 연결하면 사용자가 고르지 않은 원래 계정이 켜진다.
            return Ok(with_failure_detail(after, failure));
        }
        Ok(if after.can_connect {
            self.bring_up(cli).await
        } else {
            after
        })
    }

    /// Tailscale 앱을 연다.
    pub(super) async fn open_app(&self) -> Result<(), TailscaleControlError> {
        match &self.env.app {
            Some(AppLauncher::MacBundle) => self.open_mac_app().await,
            Some(AppLauncher::WindowsTray { exe }) => self
                .runner
                .launch(&CommandSpec::new(exe, &[]))
                .map_err(|error| TailscaleControlError::OpenFailed(error.to_string())),
            None if self.env.cli.is_none() => Err(TailscaleControlError::NotInstalled),
            None => Err(TailscaleControlError::OpenFailed(
                "열 수 있는 Tailscale 앱이 없습니다".to_string(),
            )),
        }
    }

    async fn open_mac_app(&self) -> Result<(), TailscaleControlError> {
        let mut failure = None;
        for spec in env::mac_open_commands() {
            match self.runner.run(&spec, &SHORT_LIMITS).await {
                Ok(output) if output.succeeded() => return Ok(()),
                Ok(output) => failure = output.message(),
                Err(error) => failure = Some(error.to_string()),
            }
        }
        Err(TailscaleControlError::OpenFailed(failure.unwrap_or_else(
            || "Tailscale 앱이 응답하지 않았습니다".to_string(),
        )))
    }

    /// `stopped` 임을 확인한 뒤에만 부른다.
    async fn connect_from_stopped(&self, cli: &Path) -> TailscaleStatus {
        if self.ensure_tray(cli).await {
            // 트레이 앱이 뜨면서 스스로 연결했을 수 있다. 다시 확인한다.
            let now = self.read(cli).await;
            if !now.can_connect {
                return now;
            }
        }
        self.bring_up(cli).await
    }

    /// `tailscale up` 을 실행하고 그 뒤의 상태를 돌려준다.
    async fn bring_up(&self, cli: &Path) -> TailscaleStatus {
        let result = self
            .runner
            .run(&cli::command(cli, &UP_ARGS), &UP_LIMITS)
            .await;
        let hint = up_hint(&result);
        let status = match hint {
            UpHint::None | UpHint::Failed(_) => self.settle(cli, CONNECT_SETTLE_LIMIT).await,
            UpHint::NeedsLogin | UpHint::NeedsApproval | UpHint::AccessDenied(_) => {
                self.read(cli).await
            }
        };
        apply_up_hint(status, hint)
    }

    /// `tailscale switch <id>` 를 실행하고, 실패했다고 알린 글이 있으면 돌려준다.
    ///
    /// 종료 코드는 결과를 말해 주지 않아서 보지 않는다(바뀌었는데 1 로 끝나기도 한다).
    /// 정말 바뀌었는지는 부른 쪽이 계정 목록을 다시 읽어 확인한다.
    async fn run_switch(&self, cli: &Path, id: &str) -> Option<String> {
        let spec = cli::command(cli, &[SWITCH_VERB, id]);
        match self.runner.run(&spec, &SWITCH_LIMITS).await {
            // 실패 이유는 표준 오류로만 나온다. 표준 출력은 진행 안내다.
            Ok(output) => backend::clean_detail(&String::from_utf8_lossy(&output.stderr)),
            Err(error) => {
                log::warn!("Tailscale 계정 전환 명령을 실행하지 못했습니다: {error}");
                Some(error.to_string())
            }
        }
    }

    /// Windows: 트레이 앱이 떠 있지 않으면 띄우고 백엔드가 답할 때까지 기다린다. 새로 띄웠으면 `true`.
    ///
    /// 트레이 앱 없이 CLI 로만 연결하면 CLI 가 끝날 때 연결도 같이 끝난다.
    async fn ensure_tray(&self, cli: &Path) -> bool {
        let Some(AppLauncher::WindowsTray { exe }) = &self.env.app else {
            return false;
        };
        // 떠 있는지 알 수 없으면 꺼져 있는 것으로 보고 띄운다.
        if self.tray_running(exe).await.unwrap_or(false) {
            return false;
        }
        if let Err(error) = self.runner.launch(&CommandSpec::new(exe, &[])) {
            log::warn!("Tailscale 트레이 앱을 띄우지 못했습니다: {error}");
            return false;
        }
        self.wait_for_backend(cli).await;
        true
    }

    /// 그 트레이 앱이 떠 있는가. 프로세스 목록을 읽지 못했으면 `None`.
    async fn tray_running(&self, exe: &Path) -> Option<bool> {
        let image_name = exe.file_name().and_then(|name| name.to_str())?;
        let spec = env::tasklist_command(&self.env.system_root, image_name);
        match self.runner.run(&spec, &SHORT_LIMITS).await {
            Ok(output) if output.succeeded() => Some(env::tasklist_lists(
                &String::from_utf8_lossy(&output.stdout),
                image_name,
            )),
            _ => None,
        }
    }

    /// 백엔드가 `unreachable`·`starting` 을 벗어날 때까지 기다린다.
    async fn wait_for_backend(&self, cli: &Path) {
        let deadline = Instant::now() + TRAY_READY_LIMIT;
        loop {
            let phase = self.read_backend(cli).await.phase();
            let waiting = matches!(
                phase,
                TailscalePhase::Unreachable | TailscalePhase::Starting
            );
            if !waiting || Instant::now() >= deadline {
                return;
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    /// 상태를 다시 읽는다. 연결 중(`starting`)이면 `limit` 까지 1초마다 다시 읽는다.
    async fn settle(&self, cli: &Path, limit: Duration) -> TailscaleStatus {
        let deadline = Instant::now() + limit;
        loop {
            let reading = self.read_backend(cli).await;
            if reading.phase() != TailscalePhase::Starting || Instant::now() >= deadline {
                return self.finish(cli, reading).await;
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    async fn read(&self, cli: &Path) -> TailscaleStatus {
        let reading = self.read_backend(cli).await;
        self.finish(cli, reading).await
    }

    async fn read_backend(&self, cli: &Path) -> BackendReading {
        let spec = cli::command(cli, &cli::STATUS_ARGS);
        backend::read(self.runner.run(&spec, &cli::STATUS_LIMITS).await)
    }

    /// 계정 목록을 더해 상태를 완성한다. 백엔드가 답하지 않았으면 목록은 묻지 않는다.
    async fn finish(&self, cli: &Path, reading: BackendReading) -> TailscaleStatus {
        let accounts = if reading.phase().backend_answered() {
            self.read_accounts(cli).await
        } else {
            AccountsReading::Unavailable
        };
        compose(&self.env, reading, accounts)
    }

    /// `switch --list --json` 으로 읽고, 그 플래그를 모르는 버전이면 표로 읽는다.
    async fn read_accounts(&self, cli: &Path) -> AccountsReading {
        let spec = cli::command(cli, &LIST_JSON_ARGS);
        let result = self.runner.run(&spec, &SHORT_LIMITS).await;
        if !accounts::needs_table_fallback(&result) {
            return accounts::read_json(result);
        }
        let spec = cli::command(cli, &LIST_TABLE_ARGS);
        accounts::read_table(self.runner.run(&spec, &SHORT_LIMITS).await)
    }

    fn not_installed(&self) -> TailscaleStatus {
        let reading = BackendReading::Failed {
            phase: TailscalePhase::NotInstalled,
            detail: None,
        };
        compose(&self.env, reading, AccountsReading::Unavailable)
    }
}

/// 읽은 것을 화면용 상태로 묶는다.
fn compose(
    env: &TailscaleEnv,
    reading: BackendReading,
    accounts: AccountsReading,
) -> TailscaleStatus {
    let phase = reading.phase();
    let (detail, info) = match reading {
        BackendReading::Answered(info) => (unknown_state_detail(&info), info),
        BackendReading::Failed { detail, .. } => (detail, BackendInfo::default()),
    };
    let listed = match &accounts {
        AccountsReading::Listed(listed) => listed.clone(),
        AccountsReading::AccessDenied(_) | AccountsReading::Unavailable => Vec::new(),
    };
    let status = TailscaleStatus::from_parts(StatusParts {
        platform: env.os.platform(),
        phase,
        detail,
        tailnet: info.tailnet,
        auth_url: info.auth_url,
        accounts: listed,
        app_available: env.app.is_some(),
    });
    refine(status, &accounts)
}

/// 모르는 `BackendState` 는 설명에 그대로 남긴다.
fn unknown_state_detail(info: &BackendInfo) -> Option<String> {
    const KNOWN_WAITING_STATES: [&str; 2] = ["Starting", "NoState"];
    let state = info.state.as_deref()?;
    let unknown = backend::phase_of_state(Some(state)) == TailscalePhase::Starting
        && !KNOWN_WAITING_STATES.contains(&state);
    unknown.then(|| state.to_string())
}

/// 계정 목록에서 알게 된 것으로 단계를 고친다.
fn refine(status: TailscaleStatus, accounts: &AccountsReading) -> TailscaleStatus {
    match (status.phase, accounts) {
        // 계정 목록은 쓰기 권한이 있어야 보인다. 못 보면 연결도 못 한다.
        (TailscalePhase::Stopped, AccountsReading::AccessDenied(detail)) => status
            .with_phase(TailscalePhase::AccessDenied)
            .with_detail(detail.clone()),
        (TailscalePhase::Starting, AccountsReading::Listed(listed)) if on_empty_profile(listed) => {
            status.with_phase(TailscalePhase::NeedsLogin)
        }
        _ => status,
    }
}

/// 계정은 있는데 고른 것이 없으면 빈 프로필에 있는 것이다. 로그인이 필요하다.
fn on_empty_profile(accounts: &[TailscaleAccount]) -> bool {
    !accounts.is_empty() && accounts.iter().all(|account| !account.current)
}

/// 그 id 의 계정이 지금 계정인가. 계정 목록을 읽지 못했으면 확인할 수 없으므로 `false` 다.
fn is_current(status: &TailscaleStatus, id: &str) -> bool {
    status
        .accounts
        .iter()
        .any(|account| account.id == id && account.current)
}

#[cfg(test)]
mod tests;
