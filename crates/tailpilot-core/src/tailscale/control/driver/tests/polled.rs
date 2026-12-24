//! `driver/polled.rs` 의 테스트: 주기적인 읽기가 쓰는 트레이 앱 확인과 상태 읽기.

use super::fake::{World, controller, mac, stopped, windows_env};
use super::{READ, TailscaleEnv, TailscalePhase};

const TASKLIST: &str = "tasklist.exe /FI IMAGENAME eq tailscale-ipn.exe /FO CSV /NH";

fn closed_tray(world: World) -> World {
    World {
        tray_running: false,
        ..world
    }
}

fn loading() -> World {
    World {
        backend: "NoState",
        ..World::default()
    }
}

#[tokio::test]
async fn tray_state_is_unknown_off_windows_and_runs_nothing() {
    let controller = mac(World::default());
    assert_eq!(controller.tray_state().await, None);
    assert!(controller.runner.calls().is_empty());
}

#[tokio::test]
async fn tray_state_asks_the_process_list_and_never_the_tailscale_backend() {
    let open = controller(windows_env(), World::default());
    assert_eq!(open.tray_state().await, Some(true));
    assert_eq!(open.runner.calls(), [TASKLIST]);

    let closed = controller(windows_env(), closed_tray(World::default()));
    assert_eq!(closed.tray_state().await, Some(false));
    assert_eq!(closed.runner.calls(), [TASKLIST]);
}

#[tokio::test]
async fn tray_state_is_unknown_when_the_process_list_cannot_be_read() {
    let controller = controller(
        windows_env(),
        World {
            tasklist_fails: true,
            ..closed_tray(World::default())
        },
    );
    // 「꺼져 있다」고 단정하지 않는다. 모르면 읽기를 줄이지 않는다.
    assert_eq!(controller.tray_state().await, None);
}

#[tokio::test]
async fn tray_state_is_unknown_without_a_tray_app_to_open() {
    let env = TailscaleEnv {
        app: None,
        ..windows_env()
    };
    let controller = controller(env, closed_tray(World::default()));
    assert_eq!(controller.tray_state().await, None);
    assert!(controller.runner.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn connect_still_starts_the_tray_app_when_the_process_list_cannot_be_read() {
    let controller = controller(
        windows_env(),
        World {
            tasklist_fails: true,
            ..closed_tray(stopped())
        },
    );
    let status = controller.connect().await;
    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(controller.runner.count("launch tailscale-ipn.exe"), 1);
}

#[tokio::test]
async fn read_with_a_closed_tray_runs_the_cli_once_and_skips_the_account_list() {
    for world in [loading(), stopped()] {
        let controller = controller(windows_env(), closed_tray(world));
        let status = controller.polled_status(Some(false)).await;

        assert_ne!(status.phase, TailscalePhase::Running);
        assert!(status.accounts.is_empty());
        assert_eq!(controller.runner.calls(), ["status --json"]);
    }
}

#[tokio::test]
async fn read_with_a_closed_tray_reads_the_accounts_once_tailscale_is_connected() {
    // 무인 모드: 트레이 앱 없이도 연결돼 있다. 평소처럼 다 읽는다.
    let controller = controller(windows_env(), closed_tray(World::default()));
    let status = controller.polled_status(Some(false)).await;

    assert_eq!(status.phase, TailscalePhase::Running);
    assert_eq!(status.accounts.len(), 2);
    assert!(status.can_switch);
    assert_eq!(controller.runner.calls(), READ);
}

#[tokio::test]
async fn read_with_an_open_or_unknown_tray_is_the_ordinary_status_read() {
    for tray_running in [None, Some(true)] {
        let controller = controller(windows_env(), stopped());
        let status = controller.polled_status(tray_running).await;

        assert_eq!(status.phase, TailscalePhase::Stopped);
        assert!(status.can_connect);
        assert_eq!(status.accounts.len(), 2);
        assert_eq!(controller.runner.calls(), READ);
    }
}

#[tokio::test]
async fn read_with_a_closed_tray_and_no_cli_is_not_installed() {
    let env = TailscaleEnv {
        cli: None,
        app: None,
        ..windows_env()
    };
    let controller = controller(env, World::default());
    let status = controller.polled_status(Some(false)).await;
    assert_eq!(status.phase, TailscalePhase::NotInstalled);
    assert!(controller.runner.calls().is_empty());
}
