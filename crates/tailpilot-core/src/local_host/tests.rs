//! `local_host` 의 테스트: 화면으로 나가는 JSON 모양과 설치 찾기.
//!
//! 가짜 창구(`fake.rs`)는 `manager/tests.rs` 도 같이 쓴다. 실제 호스트는 한 번도 건드리지 않는다.

pub(super) mod fake;

use std::path::{Path, PathBuf};

use serde_json::json;

use super::install::{self, Install};
use super::system::{HostEnv, HostOs};
use super::*;
use crate::test_support::{MockHost, MockResponse};
use fake::{
    FakeSystem, MAC_BUNDLE, MAC_EXECUTABLE, mac_env, windows_default_executable, windows_env,
};

async fn find_mac(system: &FakeSystem) -> Option<Install> {
    install::find(system, &mac_env(), HostOs::Macos).await
}

async fn find_windows(system: &FakeSystem) -> Option<Install> {
    install::find(system, &windows_env(), HostOs::Windows).await
}

#[test]
fn status_json_matches_the_typescript_shape() {
    let status = LocalHostStatus {
        phase: LocalHostPhase::NeedsAttention,
        version: Some("2.4.0".to_string()),
        issues: vec![
            LocalHostIssue {
                kind: LocalHostIssueKind::ScreenRecording,
                detail: None,
            },
            LocalHostIssue {
                kind: LocalHostIssueKind::Tailscale,
                detail: Some("Tailscale is reconnecting.".to_string()),
            },
        ],
        readiness_checked: true,
        needs_admin_approval: false,
        download_url: "https://github.com/LewisOrton/tailremote/releases/latest".to_string(),
    };
    assert_eq!(
        serde_json::to_value(&status).expect("직렬화"),
        json!({
            "phase": "needsAttention",
            "version": "2.4.0",
            "issues": [
                { "kind": "screenRecording", "detail": null },
                { "kind": "tailscale", "detail": "Tailscale is reconnecting." }
            ],
            "readinessChecked": true,
            "needsAdminApproval": false,
            "downloadUrl": "https://github.com/LewisOrton/tailremote/releases/latest"
        })
    );
}

#[test]
fn phases_and_issue_kinds_serialize_to_the_spec_names() {
    let phases = [
        LocalHostPhase::Unsupported,
        LocalHostPhase::NotInstalled,
        LocalHostPhase::Stopped,
        LocalHostPhase::Starting,
        LocalHostPhase::Running,
        LocalHostPhase::NeedsAttention,
    ];
    assert_eq!(
        serde_json::to_value(phases).expect("직렬화"),
        json!([
            "unsupported",
            "notInstalled",
            "stopped",
            "starting",
            "running",
            "needsAttention"
        ])
    );
    let kinds = [
        LocalHostIssueKind::ScreenRecording,
        LocalHostIssueKind::Accessibility,
        LocalHostIssueKind::Tailscale,
        LocalHostIssueKind::NoDisplay,
        LocalHostIssueKind::Other,
    ];
    assert_eq!(
        serde_json::to_value(kinds).expect("직렬화"),
        json!([
            "screenRecording",
            "accessibility",
            "tailscale",
            "noDisplay",
            "other"
        ])
    );
}

#[test]
fn status_without_a_host_carries_only_the_download_link() {
    let status = LocalHostStatus::without_host(LocalHostPhase::Unsupported);
    assert_eq!(status.version, None);
    assert!(status.issues.is_empty());
    assert!(
        status.readiness_checked,
        "호스트가 없으면 확인할 준비 상태도 없다"
    );
    assert!(!status.needs_admin_approval);
    assert_eq!(
        status.download_url,
        "https://github.com/LewisOrton/tailremote/releases/latest"
    );
}

#[tokio::test]
async fn mac_bundle_with_the_host_id_is_found_with_its_version() {
    let system = FakeSystem::new().with_mac_install("2.4.0");
    assert_eq!(
        find_mac(&system).await,
        Some(Install {
            executable: PathBuf::from(MAC_EXECUTABLE),
            version: Some("2.4.0".to_string()),
        })
    );
    assert!(
        system.calls().is_empty(),
        "macOS 에서는 아무것도 실행하지 않는다"
    );
}

#[tokio::test]
async fn mac_bundle_with_another_id_is_skipped_for_the_user_copy() {
    let user_bundle = "/Users/tester/Applications/TailRemote.app";
    let user_executable = Path::new(user_bundle).join("Contents/MacOS/TailRemote");
    let system = FakeSystem::new()
        .with_mac_bundle(MAC_BUNDLE, "com.example.impostor", "9.9.9")
        .with_file(MAC_EXECUTABLE)
        .with_mac_bundle(user_bundle, "com.reddawn.tailremote", "2.3.0")
        .with_file(&user_executable);
    assert_eq!(
        find_mac(&system).await,
        Some(Install {
            executable: user_executable,
            version: Some("2.3.0".to_string()),
        })
    );
}

#[tokio::test]
async fn mac_bundle_needs_a_readable_plist_and_the_executable() {
    let without_executable =
        FakeSystem::new().with_mac_bundle(MAC_BUNDLE, "com.reddawn.tailremote", "2.4.0");
    assert_eq!(find_mac(&without_executable).await, None);

    let binary_plist = FakeSystem::new()
        .with_text(
            Path::new(MAC_BUNDLE).join("Contents/Info.plist"),
            "bplist00",
        )
        .with_file(MAC_EXECUTABLE);
    assert_eq!(find_mac(&binary_plist).await, None);

    assert_eq!(find_mac(&FakeSystem::new()).await, None);
}

#[tokio::test]
async fn mac_search_without_a_home_folder_checks_only_applications() {
    let user_bundle = "/Users/tester/Applications/TailRemote.app";
    let system = FakeSystem::new()
        .with_mac_bundle(user_bundle, "com.reddawn.tailremote", "2.3.0")
        .with_file(Path::new(user_bundle).join("Contents/MacOS/TailRemote"));
    let env = HostEnv {
        home_dir: None,
        ..mac_env()
    };
    assert_eq!(install::find(&system, &env, HostOs::Macos).await, None);
}

#[tokio::test]
async fn windows_default_folder_is_found_with_the_registry_version() {
    let system = FakeSystem::new().with_windows_install("2.4.0");
    assert_eq!(
        find_windows(&system).await,
        Some(Install {
            executable: windows_default_executable(),
            version: Some("2.4.0".to_string()),
        })
    );
    assert_eq!(
        system.calls(),
        [r"run reg.exe query HKLM\Software\TailRemote /reg:64"]
    );
}

#[tokio::test]
async fn windows_install_location_from_the_machine_registry_is_used() {
    let location = r"D:\Apps\TailRemote";
    let executable = PathBuf::from(location).join("TailRemote.exe");
    let values = format!(
        "    InstallLocation    REG_SZ    {location}\r\n    Version    REG_SZ    2.4.0\r\n"
    );
    let system = FakeSystem::new()
        .with_file(&executable)
        .with_registry("HKLM", &values);
    assert_eq!(
        find_windows(&system).await,
        Some(Install {
            executable,
            version: Some("2.4.0".to_string()),
        })
    );
}

#[tokio::test]
async fn windows_falls_back_to_the_user_registry() {
    let location = r"C:\Users\tester\TailRemote";
    let executable = PathBuf::from(location).join("TailRemote.exe");
    let values = format!(
        "    InstallLocation    REG_SZ    {location}\r\n    Version    REG_SZ    2.3.0\r\n"
    );
    let system = FakeSystem::new()
        .with_file(&executable)
        .with_registry("HKCU", &values);
    assert_eq!(
        find_windows(&system).await,
        Some(Install {
            executable,
            version: Some("2.3.0".to_string()),
        })
    );
    assert_eq!(
        system.calls(),
        [
            r"run reg.exe query HKLM\Software\TailRemote /reg:64",
            r"run reg.exe query HKCU\Software\TailRemote /reg:64"
        ]
    );
}

#[tokio::test]
async fn windows_rejects_relative_or_missing_install_locations() {
    let relative = FakeSystem::new()
        .with_file(PathBuf::from("TailRemote").join("TailRemote.exe"))
        .with_registry("HKLM", "    InstallLocation    REG_SZ    TailRemote\r\n");
    assert_eq!(find_windows(&relative).await, None);

    let missing_file = FakeSystem::new().with_registry(
        "HKLM",
        "    InstallLocation    REG_SZ    C:\\Program Files\\TailRemote\r\n",
    );
    assert_eq!(find_windows(&missing_file).await, None);

    assert_eq!(find_windows(&FakeSystem::new()).await, None);
}

#[tokio::test]
async fn readiness_is_read_from_the_given_tailnet_name_only() {
    let prober = Prober::new("TailPilot-test/0.0").expect("조회기");
    let unknown = TailnetReadiness::new(&prober, None);
    assert!(unknown.address.is_none());
    assert_eq!(unknown.read().await, None);

    let named = TailnetReadiness::new(&prober, Some("Desk.Tail1234.ts.net."));
    assert_eq!(
        named.address.as_ref().map(HostAddress::origin).as_deref(),
        Some("https://desk.tail1234.ts.net:7443")
    );
    let invalid = TailnetReadiness::new(&prober, Some("not a host name"));
    assert!(invalid.address.is_none());
}

#[tokio::test]
async fn readiness_source_asks_the_host_status_endpoint() {
    let body = json!({
        "name": "Desk", "platform": "macos", "screenRecording": false, "accessibility": true,
        "displays": [{ "id": 1 }], "update": { "current": "2.4.0" }
    });
    let host = MockHost::start(vec![("/api/status", MockResponse::json(200, body))]).await;
    let prober = Prober::new("TailPilot-test/0.0").expect("조회기");
    let source = TailnetReadiness {
        prober: &prober,
        address: Some(host.address()),
    };
    let readiness = source.read().await.expect("주소 있음").expect("응답");
    assert_eq!(readiness.screen_recording, Some(false));
    assert_eq!(readiness.version.as_deref(), Some("2.4.0"));
    assert_eq!(host.requests()[0].path, "/api/status");
}
