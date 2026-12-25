//! 이 기기의 호스트를 살피고 켜는 순서.
//!
//! - 떠 있는지는 호스트의 포트가 답하는지로만 본다. 프로세스 이름으로는 알 수 없다
//!   (macOS 의 원격 잠금 해제 데몬이 같은 이름으로 늘 떠 있다).
//! - 켤 때는 찾은 실행 파일에 `start` 만 넘긴다. 끄기, 내려받기, 설치는 하지 않는다.
//! - 호스트의 비밀 파일, 공유 주소, 접속 코드는 읽지 않는다. `start` 의 표준 출력에는 접속 코드가 든
//!   주소가 나올 수 있어서 읽지 않고 버린다.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::time::{Instant, sleep, timeout};

use super::install::{self, Install};
use super::system::{HostEnv, HostOs, HostSystem};
use super::windows::service_may_need_approval;
use super::{
    ADMIN_APPROVAL_CANCELLED, LocalHostError, LocalHostIssue, LocalHostIssueKind, LocalHostPhase,
    LocalHostStatus,
};
use crate::contract::local_host as upstream;
use crate::probe::{HostReadiness, ProbeError};
use crate::process::{
    CommandSpec, MAX_DETAIL_CHARS, ProcessError, ProcessOutput, RunLimits, StdoutMode,
};

/// macOS 에서 앱을 여는 도구.
const MACOS_OPEN: &str = "/usr/bin/open";
/// 호스트가 `/api/status` 의 `platform` 으로 알리는 Windows 이름.
const PLATFORM_WINDOWS: &str = "windows";
/// 호스트의 포트를 다시 확인하는 간격.
const POLL_INTERVAL: Duration = Duration::from_secs(1);
/// macOS 의 `start` 제한 시간. 원본 CLI 는 스스로 15초쯤 기다린다.
const MACOS_START_LIMIT: Duration = Duration::from_secs(25);
/// Windows 의 `start` 제한 시간.
const WINDOWS_START_LIMIT: Duration = Duration::from_secs(45);
/// 관리자 승인 창이 뜰 수 있을 때의 제한 시간. 창이 떠 있는 동안 `start` 가 기다린다.
const WINDOWS_APPROVAL_START_LIMIT: Duration = Duration::from_secs(120);
/// 포트가 답한 뒤 `start` 가 스스로 끝나기를 더 기다려 주는 시간.
const START_EXIT_GRACE: Duration = Duration::from_secs(5);
/// 포트가 답한 뒤 호스트의 tailnet 주소가 열리기를 기다리는 시간.
const READY_SETTLE_LIMIT: Duration = Duration::from_secs(8);
/// 호스트 창을 여는 명령의 한도.
const OPEN_LIMITS: RunLimits = RunLimits {
    limit: Duration::from_secs(10),
    stdout: StdoutMode::Discard,
    stop_on_stderr: &[],
};

/// 호스트가 준비됐는지 묻는 곳.
pub(super) trait ReadinessSource: Sync {
    /// 호스트의 `/api/status` 를 읽는다. 이 기기의 tailnet 주소를 모르면 `None`.
    fn read(&self) -> impl Future<Output = Option<Result<HostReadiness, ProbeError>>> + Send;
}

/// 지금 본 모습.
enum Observed {
    Unsupported,
    NotInstalled,
    Stopped {
        os: HostOs,
        install: Install,
    },
    /// 포트가 답한다. 정해진 자리에서 설치를 찾지 못했어도(휴대용 복사본) 떠 있는 것이다.
    Listening {
        install: Option<Install>,
    },
}

/// 호스트 관리기.
#[derive(Debug)]
pub(super) struct Manager<S> {
    system: S,
    env: HostEnv,
    /// `start` 가 진행 중인가. 두 번 겹쳐 켜지 않게 한다.
    starting: AtomicBool,
}

impl<S: HostSystem> Manager<S> {
    pub(super) fn new(system: S, env: HostEnv) -> Self {
        Self {
            system,
            env,
            starting: AtomicBool::new(false),
        }
    }

    /// 지금 상태를 읽는다. 아무것도 바꾸지 않는다.
    pub(super) async fn status(&self, readiness: &impl ReadinessSource) -> LocalHostStatus {
        let observed = self.observe().await;
        self.describe(observed, readiness).await
    }

    /// 꺼져 있을 때만 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다.
    pub(super) async fn start(&self, readiness: &impl ReadinessSource) -> LocalHostStatus {
        let Some(_in_flight) = StartFlag::raise(&self.starting) else {
            // 이미 켜는 중이다. 지금 상태(`starting`)만 알려 준다.
            return self.status(readiness).await;
        };
        match self.observe().await {
            Observed::Stopped { os, install } => self.start_stopped(os, &install, readiness).await,
            other => self.describe(other, readiness).await,
        }
    }

    /// 호스트의 자체 창을 연다. 권한 부여는 그 창에서 한다.
    pub(super) async fn open_window(&self) -> Result<(), LocalHostError> {
        let os = self.env.os.ok_or(LocalHostError::Unsupported)?;
        let install = install::find(&self.system, &self.env, os)
            .await
            .ok_or(LocalHostError::NotInstalled)?;
        let opened = match os {
            // 실행 파일을 직접 띄우지 않는다. 그러면 호스트의 권한 요청이 우리 앱 이름으로 뜬다.
            HostOs::Macos => self.open_macos_bundle().await,
            HostOs::Windows => self
                .system
                .launch(&CommandSpec::new(&install.executable, &[]))
                .map_err(|error| error.to_string()),
        };
        opened.map_err(LocalHostError::OpenFailed)
    }

    async fn open_macos_bundle(&self) -> Result<(), String> {
        let spec = CommandSpec::new(MACOS_OPEN, &["-b", upstream::MACOS_BUNDLE_ID]);
        match self.system.run(&spec, &OPEN_LIMITS).await {
            Ok(output) if output.succeeded() => Ok(()),
            Ok(output) => Err(output
                .message()
                .unwrap_or_else(|| "TailRemote 가 응답하지 않았습니다".to_string())),
            Err(error) => Err(error.to_string()),
        }
    }

    async fn observe(&self) -> Observed {
        let Some(os) = self.env.os else {
            return Observed::Unsupported;
        };
        let install = install::find(&self.system, &self.env, os).await;
        if self.system.is_listening().await {
            return Observed::Listening { install };
        }
        match install {
            Some(install) => Observed::Stopped { os, install },
            None => Observed::NotInstalled,
        }
    }

    async fn describe(
        &self,
        observed: Observed,
        readiness: &impl ReadinessSource,
    ) -> LocalHostStatus {
        match observed {
            Observed::Unsupported => LocalHostStatus::without_host(LocalHostPhase::Unsupported),
            Observed::NotInstalled => LocalHostStatus::without_host(LocalHostPhase::NotInstalled),
            Observed::Listening { install } => {
                running_status(install.as_ref(), readiness.read().await)
            }
            Observed::Stopped { os, install } => {
                let phase = if self.starting.load(Ordering::SeqCst) {
                    LocalHostPhase::Starting
                } else {
                    LocalHostPhase::Stopped
                };
                let needs_approval = self.needs_admin_approval(os).await;
                not_running_status(phase, &install, Vec::new(), needs_approval)
            }
        }
    }

    async fn start_stopped(
        &self,
        os: HostOs,
        install: &Install,
        readiness: &impl ReadinessSource,
    ) -> LocalHostStatus {
        let needs_approval = self.needs_admin_approval(os).await;
        match self.launch(os, install, needs_approval).await {
            Ok(()) => self.settle_ready(install, readiness).await,
            Err(issue) => not_running_status(
                LocalHostPhase::Stopped,
                install,
                vec![issue],
                needs_approval,
            ),
        }
    }

    /// `start` 를 실행하고 끝나기를 기다린다. 기다리는 동안 포트가 답하면 제한 시간을 다 쓰지 않고 돌아온다.
    ///
    /// 포트가 답한 뒤에도 `start` 를 바로 끝내지는 않는다. Windows 의 `start` 는 서비스를 켠 다음에
    /// 트레이 앱을 띄우는데, 그 사이에 끝내면 트레이 앱이 뜨지 않는다.
    async fn launch(
        &self,
        os: HostOs,
        install: &Install,
        needs_approval: bool,
    ) -> Result<(), LocalHostIssue> {
        let spec = CommandSpec::new(&install.executable, &[upstream::CLI_START]);
        let limits = RunLimits {
            limit: start_limit(os, needs_approval),
            stdout: StdoutMode::Discard,
            stop_on_stderr: &[],
        };
        let run = self.system.run(&spec, &limits);
        tokio::pin!(run);
        let finished = tokio::select! {
            ended = &mut run => Some(ended),
            () = self.wait_until_listening() => None,
        };
        let ended = match finished {
            Some(ended) => ended,
            None => match timeout(START_EXIT_GRACE, &mut run).await {
                Ok(ended) => ended,
                Err(_) => return Ok(()),
            },
        };
        if self.system.is_listening().await {
            return Ok(());
        }
        Err(start_failure(ended))
    }

    async fn wait_until_listening(&self) {
        loop {
            sleep(POLL_INTERVAL).await;
            if self.system.is_listening().await {
                return;
            }
        }
    }

    /// 포트가 답한 뒤의 상태. 호스트의 tailnet 주소가 아직 안 열렸으면 잠깐 기다린다.
    async fn settle_ready(
        &self,
        install: &Install,
        readiness: &impl ReadinessSource,
    ) -> LocalHostStatus {
        let deadline = Instant::now() + READY_SETTLE_LIMIT;
        loop {
            let reading = readiness.read().await;
            let pending = matches!(reading, Some(Err(ProbeError::Unreachable(_))));
            if !pending || Instant::now() >= deadline {
                return running_status(Some(install), reading);
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    async fn needs_admin_approval(&self, os: HostOs) -> bool {
        os == HostOs::Windows
            && service_may_need_approval(&self.system, &self.env.system_root).await
    }
}

/// `start` 가 진행 중임을 알리는 깃발. 버려질 때 내린다(도중에 취소돼도 내려간다).
struct StartFlag<'a>(&'a AtomicBool);

impl<'a> StartFlag<'a> {
    /// 깃발을 올린다. 이미 올라가 있으면 `None`.
    fn raise(flag: &'a AtomicBool) -> Option<Self> {
        let raised = flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok();
        // 올리지 못했을 때는 값을 만들지 않는다. 만들었다 버리면 남이 올린 깃발을 내려 버린다.
        raised.then(|| Self(flag))
    }
}

impl Drop for StartFlag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

const fn start_limit(os: HostOs, needs_approval: bool) -> Duration {
    match (os, needs_approval) {
        (HostOs::Macos, _) => MACOS_START_LIMIT,
        (HostOs::Windows, false) => WINDOWS_START_LIMIT,
        (HostOs::Windows, true) => WINDOWS_APPROVAL_START_LIMIT,
    }
}

fn not_running_status(
    phase: LocalHostPhase,
    install: &Install,
    issues: Vec<LocalHostIssue>,
    needs_admin_approval: bool,
) -> LocalHostStatus {
    LocalHostStatus {
        phase,
        version: install.version.clone(),
        issues,
        // 떠 있지 않으면 확인할 준비 상태가 없다.
        readiness_checked: true,
        needs_admin_approval,
        download_url: upstream::DOWNLOAD_URL.to_string(),
    }
}

/// 포트가 답할 때의 상태. 호스트가 스스로 알린 문제가 있으면 `needsAttention` 이다.
///
/// 준비 상태를 읽지 못했으면(이 기기의 이름을 모름, 닿지 못함, 답을 알아보지 못함) `running` 은
/// 「떠 있다」까지만 뜻한다. 그 사실을 `readiness_checked` 에 남겨 화면이 「준비됨」이라고 하지 않게 한다.
fn running_status(
    install: Option<&Install>,
    reading: Option<Result<HostReadiness, ProbeError>>,
) -> LocalHostStatus {
    let installed_version = install.and_then(|install| install.version.clone());
    let readiness_checked = matches!(reading, Some(Ok(_)));
    let (phase, version, issues) = match reading {
        None => (LocalHostPhase::Running, installed_version, Vec::new()),
        Some(Ok(readiness)) => {
            let issues = issues_from(&readiness);
            let phase = if issues.is_empty() {
                LocalHostPhase::Running
            } else {
                LocalHostPhase::NeedsAttention
            };
            (phase, readiness.version.or(installed_version), issues)
        }
        // 떠 있는 것은 확실하다. 이유를 짐작해 단계를 바꾸지 않고 알게 된 것만 덧붙인다.
        Some(Err(error)) => (
            LocalHostPhase::Running,
            installed_version,
            vec![unreadable_issue(&error)],
        ),
    };
    LocalHostStatus {
        phase,
        version,
        issues,
        readiness_checked,
        needs_admin_approval: false,
        download_url: upstream::DOWNLOAD_URL.to_string(),
    }
}

/// 호스트가 알린 값에서 손봐야 할 것을 고른다. 응답에 없는 값으로는 문제를 만들지 않는다.
pub(super) fn issues_from(readiness: &HostReadiness) -> Vec<LocalHostIssue> {
    // Windows 호스트는 권한 대신 「모니터가 있는가」를 `screenRecording` 으로 알리고 `accessibility` 는 늘 참이다.
    let has_privacy_permissions = readiness.platform.as_deref() != Some(PLATFORM_WINDOWS);
    let denied = |granted: Option<bool>| has_privacy_permissions && granted == Some(false);
    let mut issues = Vec::new();
    if denied(readiness.screen_recording) {
        issues.push(issue(LocalHostIssueKind::ScreenRecording, None));
    }
    if denied(readiness.accessibility) {
        issues.push(issue(LocalHostIssueKind::Accessibility, None));
    }
    if let Some(error) = &readiness.network_error {
        issues.push(issue(LocalHostIssueKind::Tailscale, Some(error.clone())));
    }
    if readiness.display_count == Some(0) {
        issues.push(issue(LocalHostIssueKind::NoDisplay, None));
    }
    issues
}

/// 포트는 답하는데 tailnet 주소로는 상태를 읽지 못했을 때.
fn unreadable_issue(error: &ProbeError) -> LocalHostIssue {
    match error {
        // Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있으면 호스트가 그 주소를 열지 못한다.
        ProbeError::Unreachable(_) => issue(LocalHostIssueKind::Tailscale, None),
        other => issue(LocalHostIssueKind::Other, Some(other.to_string())),
    }
}

fn issue(kind: LocalHostIssueKind, detail: Option<String>) -> LocalHostIssue {
    LocalHostIssue { kind, detail }
}

/// `start` 가 끝났는데도 포트가 답하지 않을 때의 이유.
fn start_failure(ended: Result<ProcessOutput, ProcessError>) -> LocalHostIssue {
    let detail = match ended {
        Ok(output) => cli_error(&output),
        Err(error) => Some(error.to_string()),
    };
    issue(LocalHostIssueKind::Other, detail)
}

/// CLI 가 `Error: …` 로 알린 이유. 그 줄 말고는 화면으로 내보내지 않는다.
fn cli_error(output: &ProcessOutput) -> Option<String> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr
        .lines()
        .find_map(|line| line.trim().strip_prefix(upstream::CLI_ERROR_PREFIX))?
        .trim();
    if message
        .to_ascii_lowercase()
        .contains(upstream::ADMIN_APPROVAL_CANCELLED_HINT)
    {
        return Some(ADMIN_APPROVAL_CANCELLED.to_string());
    }
    let shortened: String = message.chars().take(MAX_DETAIL_CHARS).collect();
    (!shortened.is_empty()).then_some(shortened)
}

#[cfg(test)]
mod tests;
