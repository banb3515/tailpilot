//! `driver.rs` 의 테스트. 모든 명령은 가짜 Tailscale(`fake.rs`)이 받는다. 실제 CLI 는 한 번도 실행하지 않는다.

mod fake;
mod polled;

use std::path::PathBuf;

use super::*;
use crate::platform::DesktopOs;
use fake::{
    CLI, HOME, LOGIN_URL, Listing, Up, WORK, World, controller, mac, mac_env, stopped, windows_env,
};

const READ: [&str; 2] = ["status --json", "switch --list --json"];

#[tokio::test]
async fn status_reads_the_backend_and_the_accounts_and_changes_nothing() {
    let controller = mac(World::default());
    let status = controller.status().await;

    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(status.tailnet.as_deref(), Some("example.com"));
    assert_eq!(status.accounts.len(), 2);
    assert_eq!(status.accounts[0].label, "user@example.com");
    assert!(status.accounts[0].current);
    assert_eq!(status.accounts[1].label, "work");
    assert_eq!(
        status.accounts[1].detail.as_deref(),
        Some("example-tailnet")
    );
    assert!(status.installed && status.can_switch && status.can_open_app);
    assert!(!status.can_connect);
    assert_eq!(status.download_url, "https://tailscale.com/download/mac");
    assert_eq!(controller.runner.calls(), READ);
    assert!(controller.runner.changes().is_empty());
}

#[tokio::test]
async fn missing_cli_is_not_installed_and_runs_nothing() {
    let env = TailscaleEnv {
        cli: None,
        app: None,
        ..mac_env()
    };
    let controller = controller(env, World::default());

    for status in [controller.status().await, controller.connect().await] {
        assert_eq!(status.phase, TailscalePhase::NotInstalled);
        assert!(!status.installed && !status.can_open_app && !status.can_connect);
    }
    let switched = controller.switch_account(WORK).await.expect("상태");
    assert_eq!(switched.phase, TailscalePhase::NotInstalled);
    assert_eq!(
        controller.open_app().await,
        Err(TailscaleControlError::NotInstalled)
    );
    assert!(controller.runner.calls().is_empty());
}

#[tokio::test]
async fn unreachable_backend_is_reported_without_asking_for_accounts() {
    let controller = mac(World {
        status_failure: Some(
            "failed to connect to local Tailscale service; is Tailscale running?\n",
        ),
        ..World::default()
    });
    let status = controller.status().await;

    assert_eq!(status.phase, TailscalePhase::Unreachable);
    assert!(status.detail.is_some());
    assert!(status.accounts.is_empty());
    assert!(status.installed && status.can_open_app);
    assert!(!status.can_connect && !status.can_switch);
    assert_eq!(controller.runner.calls(), ["status --json"]);
}

#[tokio::test]
async fn another_windows_user_is_reported() {
    let controller = controller(
        windows_env(),
        World {
            status_failure: Some("Tailscale already in use by OTHER\\user, pid 1234\n"),
            ..World::default()
        },
    );
    let status = controller.status().await;
    assert_eq!(status.phase, TailscalePhase::InUseOtherUser);
    assert!(!status.can_connect && !status.can_switch);
    assert_eq!(
        status.download_url,
        "https://tailscale.com/download/windows"
    );
}

#[tokio::test]
async fn old_client_falls_back_to_the_account_table() {
    let controller = mac(World {
        listing: Listing::TableOnly,
        selected: Some(WORK),
        ..World::default()
    });
    let status = controller.status().await;

    assert_eq!(status.accounts.len(), 2);
    assert_eq!(status.accounts[1].id, WORK);
    assert_eq!(status.accounts[1].label, "user1234@github");
    assert!(status.accounts[1].current && !status.accounts[0].current);
    assert!(status.can_switch);
    assert_eq!(
        controller.runner.calls(),
        ["status --json", "switch --list --json", "switch --list"]
    );
}

#[tokio::test]
async fn stopped_without_write_access_is_access_denied() {
    let controller = mac(World {
        listing: Listing::Denied,
        ..stopped()
    });
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::AccessDenied);
    assert_eq!(
        status.detail.as_deref(),
        Some("Access denied: profiles access denied")
    );
    assert!(!status.can_connect && !status.can_switch);
    assert!(status.can_open_app);
    assert!(controller.runner.changes().is_empty());
}

#[tokio::test]
async fn running_without_write_access_stays_running() {
    let controller = mac(World {
        listing: Listing::Denied,
        ..World::default()
    });
    let status = controller.status().await;
    assert_eq!(status.phase, TailscalePhase::Running);
    assert!(status.accounts.is_empty() && !status.can_switch);
}

#[tokio::test]
async fn loading_backend_on_an_empty_profile_needs_login() {
    let controller = mac(World {
        backend: "NoState",
        selected: None,
        ..World::default()
    });
    let status = controller.status().await;
    assert_eq!(status.phase, TailscalePhase::NeedsLogin);
    assert!(!status.can_connect);
}

#[tokio::test]
async fn unknown_backend_state_is_starting_with_the_raw_value_as_detail() {
    let controller = mac(World {
        backend: "SomethingNew",
        ..World::default()
    });
    let status = controller.status().await;
    assert_eq!(status.phase, TailscalePhase::Starting);
    assert_eq!(status.detail.as_deref(), Some("SomethingNew"));
}

#[tokio::test]
async fn connect_runs_a_bare_up_from_stopped() {
    let controller = mac(stopped());
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(
        controller.runner.calls(),
        [
            "status --json",
            "switch --list --json",
            "up",
            "status --json",
            "switch --list --json"
        ]
    );
    let changes = controller.runner.changes();
    assert_eq!(changes.len(), 1);
    let (spec, limits) = &changes[0];
    assert_eq!(spec.program, PathBuf::from(CLI));
    assert_eq!(spec.args, ["up"], "플래그를 붙이면 안 된다");
    assert!(spec.envs.contains(&("TAILSCALE_BE_CLI", "1")));
    assert_eq!(limits.limit, Duration::from_secs(30));
    assert_eq!(
        limits.stop_on_stderr,
        [
            "to authenticate, visit",
            "to approve your machine",
            "requires mentioning all"
        ]
    );
}

#[tokio::test]
async fn connect_runs_nothing_unless_stopped() {
    for backend in [
        "Running",
        "Starting",
        "NoState",
        "NeedsLogin",
        "NeedsMachineAuth",
    ] {
        let controller = mac(World {
            backend,
            starting_reads: usize::MAX,
            ..World::default()
        });
        let status = controller.connect().await;
        assert!(!status.can_connect, "{backend}");
        assert!(controller.runner.changes().is_empty(), "{backend}");
        assert_eq!(controller.runner.calls(), READ, "{backend}");
    }
}

#[tokio::test]
async fn connect_does_not_run_up_when_the_backend_is_unreachable() {
    let controller = mac(World {
        status_failure: Some("failed to connect to local Tailscale service; is Tailscale running?"),
        ..stopped()
    });
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::Unreachable);
    assert!(controller.runner.changes().is_empty());
}

#[tokio::test]
async fn login_prompt_from_up_ends_in_needs_login_with_the_login_address() {
    let controller = mac(World {
        up: Up::PromptsLogin,
        ..stopped()
    });
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::NeedsLogin);
    assert_eq!(status.auth_url.as_deref(), Some(LOGIN_URL));
    assert!(!status.can_connect);
    assert_eq!(controller.runner.count("up"), 1);
}

#[tokio::test]
async fn flags_required_error_from_up_is_shown_as_needs_login() {
    let controller = mac(World {
        up: Up::FlagsRequired,
        ..stopped()
    });
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::NeedsLogin);
    assert!(!status.can_connect);
    // 문구로 이유를 알았으니 상태는 한 번만 다시 읽는다.
    assert_eq!(controller.runner.count("status --json"), 2);
}

#[tokio::test]
async fn access_denied_from_up_is_shown_without_the_sudo_hint() {
    let controller = mac(World {
        up: Up::Denied,
        ..stopped()
    });
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::AccessDenied);
    assert_eq!(
        status.detail.as_deref(),
        Some("Access denied: prefs write access denied")
    );
    assert!(!status.can_connect);
}

#[tokio::test]
async fn failed_up_that_leaves_tailscale_stopped_says_why() {
    let controller = mac(World {
        up: Up::Fails {
            stderr: "backend error: something went wrong\n",
        },
        ..stopped()
    });
    let status = controller.connect().await;

    // 이유를 싣지 않으면 「연결」을 눌러도 아무 일도 없는 것처럼 보인다.
    assert_eq!(status.phase, TailscalePhase::Stopped);
    assert_eq!(
        status.detail.as_deref(),
        Some("backend error: something went wrong")
    );
    assert!(status.can_connect);
    assert_eq!(controller.runner.count("up"), 1);
}

#[tokio::test(start_paused = true)]
async fn connect_keeps_reading_while_the_backend_is_starting() {
    let controller = mac(World {
        up: Up::TimesOut { starting_reads: 3 },
        ..stopped()
    });
    let started = Instant::now();
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::Running);
    // 처음 한 번 + `Starting` 세 번 + `Running` 한 번.
    assert_eq!(controller.runner.count("status --json"), 5);
    assert_eq!(started.elapsed(), POLL_INTERVAL * 3);
    assert_eq!(controller.runner.count("up"), 1);
}

#[tokio::test(start_paused = true)]
async fn connect_stops_waiting_after_the_settle_limit() {
    let controller = mac(World {
        up: Up::TimesOut {
            starting_reads: usize::MAX,
        },
        ..stopped()
    });
    let started = Instant::now();
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::Starting);
    assert!(!status.can_connect);
    assert_eq!(started.elapsed(), CONNECT_SETTLE_LIMIT);
    assert_eq!(controller.runner.count("up"), 1);
}

#[tokio::test]
async fn malformed_account_id_is_rejected_before_anything_runs() {
    let controller = mac(World::default());
    for id in [
        "",
        "--list",
        "UPPER",
        "user@example.com",
        "0123456789abcdef0",
    ] {
        assert_eq!(
            controller.switch_account(id).await,
            Err(TailscaleControlError::InvalidAccountId),
            "{id}"
        );
    }
    assert!(controller.runner.calls().is_empty());
}

#[tokio::test]
async fn account_id_that_is_not_listed_is_not_passed_to_switch() {
    let controller = mac(World::default());
    let status = controller.switch_account("cafe").await.expect("상태");
    assert_eq!(status.phase, TailscalePhase::Running);
    assert!(controller.runner.changes().is_empty());
    assert_eq!(controller.runner.calls(), READ);
}

#[tokio::test]
async fn switch_runs_switch_with_the_id_and_reads_the_result() {
    let controller = mac(World::default());
    let status = controller.switch_account(WORK).await.expect("상태");

    assert_eq!(status.phase, TailscalePhase::Running);
    assert!(status.accounts[1].current && !status.accounts[0].current);
    let changes = controller.runner.changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].0.args, ["switch", WORK]);
    assert_eq!(changes[0].1.limit, Duration::from_secs(20));
    assert_eq!(
        controller.runner.calls(),
        [
            "status --json",
            "switch --list --json",
            "switch 3c4d",
            "status --json",
            "switch --list --json"
        ]
    );
}

#[tokio::test]
async fn switch_connects_afterwards_when_the_new_account_is_stopped() {
    let controller = mac(World {
        after_switch: "Stopped",
        ..World::default()
    });
    let status = controller.switch_account(WORK).await.expect("상태");

    assert_eq!(status.phase, TailscalePhase::Running);
    let args: Vec<Vec<String>> = controller
        .runner
        .changes()
        .into_iter()
        .map(|(spec, _)| spec.args)
        .collect();
    assert_eq!(args, [vec!["switch", WORK], vec!["up"]]);
}

#[tokio::test]
async fn switch_does_not_connect_when_the_new_account_needs_login() {
    let controller = mac(World {
        after_switch: "NeedsLogin",
        ..World::default()
    });
    let status = controller.switch_account(WORK).await.expect("상태");
    assert_eq!(status.phase, TailscalePhase::NeedsLogin);
    assert_eq!(controller.runner.count("up"), 0);
}

#[tokio::test]
async fn failed_switch_does_not_connect_the_account_the_user_did_not_pick() {
    // 원래 계정이 꺼져 있을 때 전환이 실패했다. 이어서 `up` 을 실행하면 원래 계정이 켜진다.
    let controller = mac(World {
        switch_failure: Some("Failed to switch to account: profile not found\n"),
        ..stopped()
    });
    let status = controller.switch_account(WORK).await.expect("상태");

    assert_eq!(status.phase, TailscalePhase::Stopped);
    assert!(status.accounts[0].current && !status.accounts[1].current);
    assert_eq!(
        status.detail.as_deref(),
        Some("Failed to switch to account: profile not found")
    );
    assert_eq!(controller.runner.count("switch 3c4d"), 1);
    assert_eq!(controller.runner.count("up"), 0);
}

#[tokio::test]
async fn switch_that_cannot_be_confirmed_does_not_connect() {
    // 전환 뒤에 계정 목록을 읽지 못하면 바뀌었는지 알 수 없다. 그때는 연결하지 않고 상태만 알린다.
    // 「연결」은 사용자가 직접 누를 수 있게 남는다.
    let controller = mac(World {
        after_switch: "Stopped",
        listing_after_switch: Some(Listing::Unreadable),
        ..World::default()
    });
    let status = controller.switch_account(WORK).await.expect("상태");

    assert_eq!(status.phase, TailscalePhase::Stopped);
    assert!(status.accounts.is_empty() && status.can_connect);
    assert_eq!(controller.runner.count("switch 3c4d"), 1);
    assert_eq!(controller.runner.count("up"), 0);
}

#[tokio::test]
async fn switching_to_the_current_account_runs_no_switch() {
    let controller = mac(World::default());
    let status = controller.switch_account(HOME).await.expect("상태");
    assert_eq!(status.phase, TailscalePhase::Running);
    assert!(controller.runner.changes().is_empty());

    let stopped_controller = mac(stopped());
    let status = stopped_controller.switch_account(HOME).await.expect("상태");
    assert_eq!(status.phase, TailscalePhase::Running);
    let changes = stopped_controller.runner.changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].0.args, ["up"]);
}

#[tokio::test]
async fn switch_is_not_run_without_write_access() {
    let controller = mac(World {
        listing: Listing::Denied,
        ..World::default()
    });
    let status = controller.switch_account(WORK).await.expect("상태");
    assert_eq!(status.phase, TailscalePhase::Running);
    assert!(controller.runner.changes().is_empty());
}

#[tokio::test(start_paused = true)]
async fn windows_starts_the_tray_app_before_connecting() {
    let controller = controller(
        windows_env(),
        World {
            tray_running: false,
            ..stopped()
        },
    );
    let status = controller.connect().await;

    assert_eq!(status.phase, TailscalePhase::Running);
    let calls = controller.runner.calls();
    let position = |line: &str| {
        calls
            .iter()
            .position(|call| call == line)
            .unwrap_or_else(|| panic!("{line} 없음: {calls:?}"))
    };
    assert!(calls[2].starts_with("tasklist.exe /FI IMAGENAME eq tailscale-ipn.exe"));
    assert!(position("launch tailscale-ipn.exe") < position("up"));
    assert_eq!(controller.runner.count("launch tailscale-ipn.exe"), 1);
}

#[tokio::test]
async fn windows_leaves_a_running_tray_app_alone() {
    let controller = controller(windows_env(), stopped());
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(controller.runner.count("launch tailscale-ipn.exe"), 0);
    assert_eq!(controller.runner.count("up"), 1);
}

#[tokio::test(start_paused = true)]
async fn windows_skips_up_when_the_tray_app_connects_by_itself() {
    let controller = controller(
        windows_env(),
        World {
            tray_running: false,
            after_tray_launch: Some("Running"),
            ..stopped()
        },
    );
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(controller.runner.count("launch tailscale-ipn.exe"), 1);
    assert_eq!(controller.runner.count("up"), 0);
}

#[tokio::test(start_paused = true)]
async fn windows_starts_the_tray_app_before_switching() {
    let controller = controller(
        windows_env(),
        World {
            tray_running: false,
            ..World::default()
        },
    );
    controller.switch_account(WORK).await.expect("상태");
    let calls = controller.runner.calls();
    let launch = calls
        .iter()
        .position(|call| call == "launch tailscale-ipn.exe");
    let switch = calls.iter().position(|call| call == "switch 3c4d");
    assert!(launch.is_some() && launch < switch, "{calls:?}");
}

#[tokio::test]
async fn mac_open_falls_back_through_the_bundle_ids() {
    let controller = mac(World {
        open_failures: 1,
        ..World::default()
    });
    assert_eq!(controller.open_app().await, Ok(()));
    assert_eq!(
        controller.runner.calls(),
        [
            "open -g -b io.tailscale.ipn.macsys",
            "open -g -b io.tailscale.ipn.macos"
        ]
    );
}

#[tokio::test]
async fn mac_open_reports_the_last_failure() {
    let controller = mac(World {
        open_failures: 3,
        ..World::default()
    });
    assert_eq!(
        controller.open_app().await,
        Err(TailscaleControlError::OpenFailed(
            "Unable to find application".to_string()
        ))
    );
    assert_eq!(controller.runner.calls().len(), 3);
}

#[tokio::test]
async fn windows_open_launches_the_tray_app_without_waiting() {
    let controller = controller(windows_env(), World::default());
    assert_eq!(controller.open_app().await, Ok(()));
    assert_eq!(controller.runner.calls(), ["launch tailscale-ipn.exe"]);
}

#[tokio::test]
async fn open_fails_when_only_the_cli_is_installed() {
    let env = TailscaleEnv {
        os: DesktopOs::Linux,
        app: None,
        ..mac_env()
    };
    let controller = controller(env, World::default());
    assert!(matches!(
        controller.open_app().await,
        Err(TailscaleControlError::OpenFailed(_))
    ));
    let status = controller.status().await;
    assert!(!status.can_open_app);
    assert_eq!(status.download_url, "https://tailscale.com/download");
}
