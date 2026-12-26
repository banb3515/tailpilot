//! `manager.rs` 의 테스트. 호스트를 켜는 명령은 모두 가짜 창구가 받는다.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

use super::*;
use crate::local_host::tests::fake::{
    FakeSystem, MAC_EXECUTABLE, StartBehavior, mac_env, windows_default_executable, windows_env,
};

type Reading = Option<Result<HostReadiness, ProbeError>>;

/// 정해 둔 답을 차례로 돌려주는 준비 상태. 마지막 답은 되풀이한다.
struct FakeReadiness {
    replies: Mutex<VecDeque<Reading>>,
    reads: Mutex<usize>,
}

impl FakeReadiness {
    fn new(replies: Vec<Reading>) -> Self {
        Self {
            replies: Mutex::new(replies.into()),
            reads: Mutex::new(0),
        }
    }

    /// 이 기기의 tailnet 주소를 모를 때.
    fn unknown() -> Self {
        Self::new(vec![None])
    }

    fn always(reading: Result<HostReadiness, ProbeError>) -> Self {
        Self::new(vec![Some(reading)])
    }

    fn reads(&self) -> usize {
        *self.reads.lock().expect("잠금")
    }
}

impl ReadinessSource for FakeReadiness {
    async fn read(&self) -> Reading {
        *self.reads.lock().expect("잠금") += 1;
        let mut replies = self.replies.lock().expect("잠금");
        if replies.len() > 1 {
            replies.pop_front().flatten()
        } else {
            replies.front().cloned().flatten()
        }
    }
}

fn ready_mac() -> HostReadiness {
    HostReadiness {
        platform: Some("macos".to_string()),
        version: Some("2.4.1".to_string()),
        screen_recording: Some(true),
        accessibility: Some(true),
        display_count: Some(1),
        network_error: None,
    }
}

fn unreachable() -> ProbeError {
    ProbeError::Unreachable("연결 실패".to_string())
}

fn mac(system: FakeSystem) -> Manager<FakeSystem> {
    Manager::new(system, mac_env())
}

fn windows(system: FakeSystem) -> Manager<FakeSystem> {
    Manager::new(system, windows_env())
}

fn kinds(status: &LocalHostStatus) -> Vec<LocalHostIssueKind> {
    status.issues.iter().map(|issue| issue.kind).collect()
}

#[tokio::test]
async fn platform_without_a_host_is_unsupported_and_runs_nothing() {
    let env = HostEnv {
        os: None,
        ..mac_env()
    };
    let manager = Manager::new(FakeSystem::new().with_mac_install("2.4.0").listening(), env);
    let readiness = FakeReadiness::unknown();

    assert_eq!(
        manager.status(&readiness).await.phase,
        LocalHostPhase::Unsupported
    );
    assert_eq!(
        manager.start(&readiness).await.phase,
        LocalHostPhase::Unsupported
    );
    assert_eq!(
        manager.open_window().await,
        Err(LocalHostError::Unsupported)
    );
    assert!(manager.system.calls().is_empty());
    assert_eq!(readiness.reads(), 0);
}

#[tokio::test]
async fn missing_host_is_not_installed() {
    let manager = mac(FakeSystem::new());
    let status = manager.status(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::NotInstalled);
    assert_eq!(status.version, None);
    assert_eq!(
        status.download_url,
        "https://github.com/LewisOrton/tailremote/releases/latest"
    );
}

#[tokio::test]
async fn installed_but_silent_host_is_stopped() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    let readiness = FakeReadiness::always(Ok(ready_mac()));
    let status = manager.status(&readiness).await;

    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert!(status.issues.is_empty());
    assert!(!status.needs_admin_approval);
    assert!(manager.system.calls().is_empty(), "읽기만 한다");
    assert_eq!(
        readiness.reads(),
        0,
        "꺼져 있으면 tailnet 주소로 묻지 않는다"
    );
}

#[tokio::test]
async fn answering_port_without_a_tailnet_name_is_running() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0").listening());
    let status = manager.status(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert!(status.issues.is_empty());
}

#[tokio::test]
async fn ready_host_reports_its_own_version() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0").listening());
    let status = manager
        .status(&FakeReadiness::always(Ok(ready_mac())))
        .await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(status.version.as_deref(), Some("2.4.1"));
    assert!(status.issues.is_empty());
}

#[tokio::test]
async fn host_reported_problems_need_attention_in_a_fixed_order() {
    let readiness = HostReadiness {
        screen_recording: Some(false),
        accessibility: Some(false),
        display_count: Some(0),
        network_error: Some("Tailscale is reconnecting.".to_string()),
        ..ready_mac()
    };
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0").listening());
    let status = manager.status(&FakeReadiness::always(Ok(readiness))).await;

    assert_eq!(status.phase, LocalHostPhase::NeedsAttention);
    assert_eq!(
        kinds(&status),
        [
            LocalHostIssueKind::ScreenRecording,
            LocalHostIssueKind::Accessibility,
            LocalHostIssueKind::Tailscale,
            LocalHostIssueKind::NoDisplay,
        ]
    );
    assert_eq!(
        status.issues[2].detail.as_deref(),
        Some("Tailscale is reconnecting.")
    );
}

#[test]
fn windows_host_flags_are_not_read_as_mac_permissions() {
    // Windows 호스트의 `screenRecording` 은 「모니터가 있는가」다. 권한 문제로 읽으면 안 된다.
    let no_display = HostReadiness {
        platform: Some("windows".to_string()),
        screen_recording: Some(false),
        accessibility: Some(true),
        display_count: Some(0),
        ..HostReadiness::default()
    };
    let issues = issues_from(&no_display);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].kind, LocalHostIssueKind::NoDisplay);
}

#[test]
fn values_missing_from_the_answer_raise_no_issue() {
    assert!(issues_from(&HostReadiness::default()).is_empty());
}

#[tokio::test]
async fn unreadable_tailnet_address_keeps_running_with_a_tailscale_note() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0").listening());
    let status = manager
        .status(&FakeReadiness::always(Err(unreachable())))
        .await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(kinds(&status), [LocalHostIssueKind::Tailscale]);
    assert_eq!(status.issues[0].detail, None);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));

    let odd = manager
        .status(&FakeReadiness::always(Err(ProbeError::Status(403))))
        .await;
    assert_eq!(odd.phase, LocalHostPhase::Running);
    assert_eq!(kinds(&odd), [LocalHostIssueKind::Other]);
    assert!(odd.issues[0].detail.is_some());
}

#[tokio::test]
async fn running_host_is_marked_unchecked_when_its_readiness_was_not_read() {
    let listening = || mac(FakeSystem::new().with_mac_install("2.4.0").listening());

    // 이 기기의 tailnet 이름을 몰라 묻지 못했다. 떠 있는 것만 안다.
    let unknown_name = listening().status(&FakeReadiness::unknown()).await;
    assert_eq!(unknown_name.phase, LocalHostPhase::Running);
    assert!(unknown_name.issues.is_empty());
    assert!(!unknown_name.readiness_checked);

    // 물었지만 답을 읽지 못했다.
    let unreadable = listening()
        .status(&FakeReadiness::always(Err(unreachable())))
        .await;
    assert_eq!(unreadable.phase, LocalHostPhase::Running);
    assert!(!unreadable.readiness_checked);
}

#[tokio::test]
async fn running_host_is_marked_checked_when_its_status_answer_was_read() {
    let listening = || mac(FakeSystem::new().with_mac_install("2.4.0").listening());

    let ready = listening()
        .status(&FakeReadiness::always(Ok(ready_mac())))
        .await;
    assert_eq!(ready.phase, LocalHostPhase::Running);
    assert!(ready.readiness_checked);

    let without_permission = HostReadiness {
        screen_recording: Some(false),
        ..ready_mac()
    };
    let attention = listening()
        .status(&FakeReadiness::always(Ok(without_permission)))
        .await;
    assert_eq!(attention.phase, LocalHostPhase::NeedsAttention);
    assert!(attention.readiness_checked);
}

#[tokio::test]
async fn host_that_is_not_running_has_no_readiness_left_to_check() {
    let without_host = HostEnv {
        os: None,
        ..mac_env()
    };
    let unsupported = Manager::new(FakeSystem::new(), without_host)
        .status(&FakeReadiness::unknown())
        .await;
    assert_eq!(unsupported.phase, LocalHostPhase::Unsupported);
    assert!(unsupported.readiness_checked);

    let not_installed = mac(FakeSystem::new())
        .status(&FakeReadiness::unknown())
        .await;
    assert_eq!(not_installed.phase, LocalHostPhase::NotInstalled);
    assert!(not_installed.readiness_checked);

    let stopped = mac(FakeSystem::new().with_mac_install("2.4.0"))
        .status(&FakeReadiness::unknown())
        .await;
    assert_eq!(stopped.phase, LocalHostPhase::Stopped);
    assert!(stopped.readiness_checked);

    let failing = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::CannotSpawn);
    let failed_start = mac(failing).start(&FakeReadiness::unknown()).await;
    assert_eq!(failed_start.phase, LocalHostPhase::Stopped);
    assert!(failed_start.readiness_checked);
}

#[tokio::test]
async fn start_without_a_tailnet_name_ends_running_but_unchecked() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    let status = manager.start(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert!(status.issues.is_empty());
    assert!(!status.readiness_checked);

    let checked = mac(FakeSystem::new().with_mac_install("2.4.0"))
        .start(&FakeReadiness::always(Ok(ready_mac())))
        .await;
    assert_eq!(checked.phase, LocalHostPhase::Running);
    assert!(checked.readiness_checked);
}

#[tokio::test]
async fn portable_copy_that_answers_is_running_without_a_version() {
    let manager = mac(FakeSystem::new().listening());
    let status = manager.status(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(status.version, None);
}

#[tokio::test]
async fn start_passes_only_the_start_verb_and_discards_stdout() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    let status = manager.start(&FakeReadiness::always(Ok(ready_mac()))).await;

    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(status.version.as_deref(), Some("2.4.1"));
    let starts = manager.system.starts();
    assert_eq!(starts.len(), 1);
    let (spec, limits) = &starts[0];
    assert_eq!(spec.program, PathBuf::from(MAC_EXECUTABLE));
    assert_eq!(spec.args, ["start"]);
    assert!(spec.envs.is_empty());
    assert_eq!(limits.limit, Duration::from_secs(25));
    assert_eq!(limits.stdout, StdoutMode::Discard);
    assert_eq!(manager.system.calls(), ["run TailRemote start"]);
}

#[tokio::test]
async fn start_runs_nothing_when_the_host_already_answers() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0").listening());
    let status = manager.start(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Running);
    assert!(manager.system.starts().is_empty());
}

#[tokio::test]
async fn start_runs_nothing_when_the_host_is_not_installed() {
    let manager = mac(FakeSystem::new());
    let status = manager.start(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::NotInstalled);
    assert!(manager.system.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn answering_port_ends_the_wait_long_before_the_cli_limit() {
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::Slow {
            listens_after_checks: Some(2),
            exits_after: None,
        });
    let manager = mac(system);
    let started = Instant::now();
    let status = manager.start(&FakeReadiness::unknown()).await;

    assert_eq!(status.phase, LocalHostPhase::Running);
    // 확인 세 번째(3초)에 포트가 답한다. 그 뒤로는 CLI 를 5초만 더 기다린다(25초를 다 쓰지 않는다).
    assert_eq!(started.elapsed(), POLL_INTERVAL * 3 + START_EXIT_GRACE);
}

#[tokio::test(start_paused = true)]
async fn cli_is_given_time_to_finish_after_the_port_answers() {
    // Windows 의 `start` 는 포트가 답한 뒤에 트레이 앱을 띄운다. 그 전에 끝내면 안 된다.
    const CLI_EXIT: Duration = Duration::from_millis(3500);
    let system = FakeSystem::new()
        .with_windows_install("2.4.0")
        .with_start(StartBehavior::Slow {
            listens_after_checks: Some(1),
            exits_after: Some(CLI_EXIT),
        });
    let manager = windows(system);
    let started = Instant::now();
    let status = manager.start(&FakeReadiness::unknown()).await;

    assert_eq!(status.phase, LocalHostPhase::Running);
    // 포트는 2초에 답했지만 CLI 가 끝난 3.5초에 돌아온다.
    assert_eq!(started.elapsed(), CLI_EXIT);
}

#[tokio::test(start_paused = true)]
async fn start_that_never_answers_ends_stopped_after_the_limit() {
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::Slow {
            listens_after_checks: None,
            exits_after: None,
        });
    let manager = mac(system);
    let started = Instant::now();
    let status = manager.start(&FakeReadiness::unknown()).await;

    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(kinds(&status), [LocalHostIssueKind::Other]);
    assert_eq!(status.issues[0].detail, None);
    assert_eq!(started.elapsed(), MACOS_START_LIMIT);
}

#[tokio::test]
async fn failed_start_shows_the_hosts_own_error_line_only() {
    let stderr = "http://192.168.0.10:7444/t/ABC123\nError: Could not launch TailRemote: denied\n";
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::Fails { stderr });
    let manager = mac(system);
    let status = manager.start(&FakeReadiness::unknown()).await;

    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert_eq!(kinds(&status), [LocalHostIssueKind::Other]);
    assert_eq!(
        status.issues[0].detail.as_deref(),
        Some("Could not launch TailRemote: denied")
    );
}

#[tokio::test]
async fn failed_start_without_an_error_line_shows_no_detail() {
    let stderr = "Direct:   enabled (port 7444)\n  - http://192.168.0.10:7444/t/ABC123\n";
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::Fails { stderr });
    let status = mac(system).start(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(status.issues[0].detail, None);
}

#[tokio::test]
async fn start_that_cannot_be_spawned_is_reported() {
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::CannotSpawn);
    let status = mac(system).start(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(kinds(&status), [LocalHostIssueKind::Other]);
    assert!(status.issues[0].detail.is_some());
}

#[tokio::test(start_paused = true)]
async fn start_waits_briefly_for_the_tailnet_address_to_open() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    let readiness = FakeReadiness::new(vec![
        Some(Err(unreachable())),
        Some(Err(unreachable())),
        Some(Ok(ready_mac())),
    ]);
    let started = Instant::now();
    let status = manager.start(&readiness).await;

    assert_eq!(status.phase, LocalHostPhase::Running);
    assert!(status.issues.is_empty());
    assert_eq!(started.elapsed(), POLL_INTERVAL * 2);
    assert_eq!(readiness.reads(), 3);
}

#[tokio::test(start_paused = true)]
async fn start_stops_waiting_for_the_tailnet_address_after_the_settle_limit() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    let started = Instant::now();
    let status = manager
        .start(&FakeReadiness::always(Err(unreachable())))
        .await;

    assert_eq!(status.phase, LocalHostPhase::Running);
    assert_eq!(kinds(&status), [LocalHostIssueKind::Tailscale]);
    assert_eq!(started.elapsed(), READY_SETTLE_LIMIT);
}

#[tokio::test]
async fn windows_stopped_service_warns_about_admin_approval() {
    const STOPPED: u32 = 1;
    const AUTO_START: u32 = 2;
    let manager = windows(
        FakeSystem::new()
            .with_windows_install("2.4.0")
            .with_service(STOPPED, AUTO_START),
    );
    let status = manager.status(&FakeReadiness::unknown()).await;
    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert_eq!(status.version.as_deref(), Some("2.4.0"));
    assert!(status.needs_admin_approval);
    assert_eq!(
        manager.system.calls(),
        [
            r"run reg.exe query HKLM\Software\TailRemote /reg:64",
            "run sc.exe query TailRemote",
            "run sc.exe qc TailRemote"
        ]
    );
}

#[tokio::test]
async fn windows_without_a_startable_service_needs_no_approval() {
    const STOPPED: u32 = 1;
    const RUNNING: u32 = 4;
    const AUTO_START: u32 = 2;
    const DISABLED: u32 = 4;
    let cases = [
        FakeSystem::new().with_windows_install("2.4.0"),
        FakeSystem::new()
            .with_windows_install("2.4.0")
            .with_service(RUNNING, AUTO_START),
        FakeSystem::new()
            .with_windows_install("2.4.0")
            .with_service(STOPPED, DISABLED),
    ];
    for system in cases {
        let status = windows(system).status(&FakeReadiness::unknown()).await;
        assert_eq!(status.phase, LocalHostPhase::Stopped);
        assert!(!status.needs_admin_approval);
    }
}

#[tokio::test]
async fn windows_start_allows_more_time_when_approval_may_be_asked() {
    let plain = windows(FakeSystem::new().with_windows_install("2.4.0"));
    plain.start(&FakeReadiness::unknown()).await;
    let (spec, limits) = plain.system.starts().remove(0);
    assert_eq!(spec.program, windows_default_executable());
    assert_eq!(spec.args, ["start"]);
    assert_eq!(limits.limit, Duration::from_secs(45));

    let with_service = windows(
        FakeSystem::new()
            .with_windows_install("2.4.0")
            .with_service(1, 2),
    );
    with_service.start(&FakeReadiness::unknown()).await;
    assert_eq!(
        with_service.system.starts()[0].1.limit,
        Duration::from_secs(120)
    );
}

#[tokio::test]
async fn cancelled_admin_approval_is_reported_with_the_fixed_text() {
    let stderr =
        "Error: Administrator approval was cancelled while starting the TailRemote service.\r\n";
    let system = FakeSystem::new()
        .with_windows_install("2.4.0")
        .with_service(1, 2)
        .with_start(StartBehavior::Fails { stderr });
    let status = windows(system).start(&FakeReadiness::unknown()).await;

    assert_eq!(status.phase, LocalHostPhase::Stopped);
    assert!(status.needs_admin_approval);
    assert_eq!(kinds(&status), [LocalHostIssueKind::Other]);
    assert_eq!(
        status.issues[0].detail.as_deref(),
        Some("Administrator approval was cancelled.")
    );
    assert_eq!(
        status.issues[0].detail.as_deref(),
        Some(ADMIN_APPROVAL_CANCELLED)
    );
}

#[tokio::test(start_paused = true)]
async fn second_start_while_one_is_running_only_reports_starting() {
    let system = FakeSystem::new()
        .with_mac_install("2.4.0")
        .with_start(StartBehavior::Slow {
            listens_after_checks: Some(1),
            exits_after: None,
        });
    let manager = mac(system);
    let readiness = FakeReadiness::unknown();
    let (first, second) = tokio::join!(manager.start(&readiness), manager.start(&readiness));

    assert_eq!(first.phase, LocalHostPhase::Running);
    assert_eq!(second.phase, LocalHostPhase::Starting);
    assert!(
        second.readiness_checked,
        "켜는 중에는 확인할 것이 아직 없다"
    );
    assert_eq!(manager.system.starts().len(), 1);
    // 끝난 뒤에는 다시 켤 수 있어야 한다(깃발이 내려갔다).
    assert!(!manager.starting.load(Ordering::SeqCst));
}

#[tokio::test]
async fn open_window_uses_launch_services_on_mac() {
    let manager = mac(FakeSystem::new().with_mac_install("2.4.0"));
    assert_eq!(manager.open_window().await, Ok(()));
    assert_eq!(
        manager.system.calls(),
        ["run open -b com.reddawn.tailremote"]
    );
    assert!(manager.system.starts().is_empty());
}

#[tokio::test]
async fn open_window_launches_the_executable_without_arguments_on_windows() {
    let manager = windows(FakeSystem::new().with_windows_install("2.4.0"));
    assert_eq!(manager.open_window().await, Ok(()));
    let calls = manager.system.calls();
    assert_eq!(
        calls.last().map(String::as_str),
        Some("launch TailRemote.exe")
    );
}

#[tokio::test]
async fn open_window_fails_cleanly() {
    let missing = mac(FakeSystem::new());
    assert_eq!(
        missing.open_window().await,
        Err(LocalHostError::NotInstalled)
    );
    let broken = mac(FakeSystem::new().with_mac_install("2.4.0").failing_open());
    assert_eq!(
        broken.open_window().await,
        Err(LocalHostError::OpenFailed(
            "Unable to find application".to_string()
        ))
    );
}
