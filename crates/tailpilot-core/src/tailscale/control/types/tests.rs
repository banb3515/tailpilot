//! `types.rs` 의 테스트.

use serde_json::json;

use super::*;

fn account(id: &str, current: bool) -> TailscaleAccount {
    TailscaleAccount {
        id: id.to_string(),
        label: format!("user-{id}@example.com"),
        detail: Some("example.com".to_string()),
        current,
    }
}

fn parts(phase: TailscalePhase, accounts: Vec<TailscaleAccount>) -> StatusParts {
    StatusParts {
        platform: Platform::Macos,
        phase,
        detail: None,
        tailnet: Some("example.com".to_string()),
        auth_url: Some("https://login.tailscale.com/a/abc123".to_string()),
        accounts,
        app_available: true,
    }
}

#[test]
fn status_json_matches_the_typescript_shape() {
    let status = TailscaleStatus::from_parts(StatusParts {
        detail: Some("Logged out.".to_string()),
        ..parts(
            TailscalePhase::NeedsLogin,
            vec![account("1a2b", false), account("3c4d", true)],
        )
    });
    assert_eq!(
        serde_json::to_value(&status).expect("직렬화"),
        json!({
            "phase": "needsLogin",
            "detail": "Logged out.",
            "tailnet": "example.com",
            "authUrl": "https://login.tailscale.com/a/abc123",
            "accounts": [
                { "id": "1a2b", "label": "user-1a2b@example.com", "detail": "example.com", "current": false },
                { "id": "3c4d", "label": "user-3c4d@example.com", "detail": "example.com", "current": true }
            ],
            "installed": true,
            "canConnect": false,
            "canSwitch": true,
            "canOpenApp": true,
            "vpnActive": null,
            "vpnLooksLikeTailscale": null,
            "downloadUrl": "https://tailscale.com/download/mac"
        })
    );
}

#[test]
fn every_phase_serializes_to_the_spec_name() {
    let phases = [
        TailscalePhase::Running,
        TailscalePhase::Starting,
        TailscalePhase::Stopped,
        TailscalePhase::NeedsLogin,
        TailscalePhase::NeedsApproval,
        TailscalePhase::Unreachable,
        TailscalePhase::NotInstalled,
        TailscalePhase::AccessDenied,
        TailscalePhase::InUseOtherUser,
        TailscalePhase::Unknown,
        TailscalePhase::Error,
    ];
    assert_eq!(
        serde_json::to_value(phases).expect("직렬화"),
        json!([
            "running",
            "starting",
            "stopped",
            "needsLogin",
            "needsApproval",
            "unreachable",
            "notInstalled",
            "accessDenied",
            "inUseOtherUser",
            "unknown",
            "error"
        ])
    );
}

#[test]
fn connect_is_offered_only_when_stopped() {
    for phase in [
        TailscalePhase::Running,
        TailscalePhase::Starting,
        TailscalePhase::NeedsLogin,
        TailscalePhase::NeedsApproval,
        TailscalePhase::Unreachable,
        TailscalePhase::AccessDenied,
        TailscalePhase::InUseOtherUser,
        TailscalePhase::Error,
    ] {
        let status = TailscaleStatus::from_parts(parts(phase, Vec::new()));
        assert!(!status.can_connect, "{phase:?}");
    }
    let stopped = TailscaleStatus::from_parts(parts(TailscalePhase::Stopped, Vec::new()));
    assert!(stopped.can_connect);
}

#[test]
fn switch_needs_two_accounts_and_an_answering_backend() {
    let two = vec![account("1a2b", true), account("3c4d", false)];
    let running = TailscaleStatus::from_parts(parts(TailscalePhase::Running, two.clone()));
    assert!(running.can_switch);
    let one =
        TailscaleStatus::from_parts(parts(TailscalePhase::Running, vec![account("1a2b", true)]));
    assert!(!one.can_switch);
    let denied = TailscaleStatus::from_parts(parts(TailscalePhase::AccessDenied, two));
    assert!(!denied.can_switch);
}

#[test]
fn auth_url_is_kept_only_for_needs_login() {
    let login = TailscaleStatus::from_parts(parts(TailscalePhase::NeedsLogin, Vec::new()));
    assert!(login.auth_url.is_some());
    let running = TailscaleStatus::from_parts(parts(TailscalePhase::Running, Vec::new()));
    assert_eq!(running.auth_url, None);
    assert_eq!(login.with_phase(TailscalePhase::Stopped).auth_url, None);
}

#[test]
fn not_installed_offers_nothing_but_the_download_link() {
    let status = TailscaleStatus::from_parts(StatusParts {
        platform: Platform::Windows,
        ..parts(TailscalePhase::NotInstalled, Vec::new())
    });
    assert!(!status.installed);
    assert!(!status.can_connect && !status.can_switch && !status.can_open_app);
    assert_eq!(
        status.download_url,
        "https://tailscale.com/download/windows"
    );
}

#[test]
fn app_can_be_opened_only_when_there_is_one() {
    let without_app = TailscaleStatus::from_parts(StatusParts {
        app_available: false,
        ..parts(TailscalePhase::Unreachable, Vec::new())
    });
    assert!(!without_app.can_open_app);
    let with_app = TailscaleStatus::from_parts(parts(TailscalePhase::Unreachable, Vec::new()));
    assert!(with_app.can_open_app);
}

#[test]
fn unknown_status_has_no_capabilities() {
    let status = TailscaleStatus::unknown(Platform::Ios);
    assert_eq!(status.phase, TailscalePhase::Unknown);
    assert!(!status.installed);
    assert!(!status.can_connect && !status.can_switch && !status.can_open_app);
    assert_eq!(status.vpn_active, None);
    assert_eq!(status.download_url, "https://tailscale.com/download");
}

#[test]
fn android_facts_are_read_from_camel_case_json() {
    let facts: AndroidVpnFacts = serde_json::from_value(json!({
        "installed": true, "vpnActive": true, "vpnLooksLikeTailscale": false
    }))
    .expect("해석");
    assert_eq!(
        facts,
        AndroidVpnFacts {
            installed: true,
            vpn_active: true,
            vpn_looks_like_tailscale: false,
        }
    );
}

#[test]
fn android_status_reports_vpn_facts_in_the_unknown_phase() {
    let on = android_status(AndroidVpnFacts {
        installed: true,
        vpn_active: true,
        vpn_looks_like_tailscale: true,
    });
    assert_eq!(on.phase, TailscalePhase::Unknown);
    assert_eq!(on.vpn_active, Some(true));
    assert_eq!(on.vpn_looks_like_tailscale, Some(true));
    assert!(!on.can_connect && on.can_open_app && !on.can_switch);
    assert_eq!(
        on.download_url,
        "https://play.google.com/store/apps/details?id=com.tailscale.ipn"
    );

    let other_vpn = android_status(AndroidVpnFacts {
        installed: true,
        vpn_active: true,
        vpn_looks_like_tailscale: false,
    });
    assert!(other_vpn.can_connect);
    assert_eq!(other_vpn.vpn_looks_like_tailscale, Some(false));

    let off = android_status(AndroidVpnFacts {
        installed: true,
        vpn_active: false,
        vpn_looks_like_tailscale: true,
    });
    assert!(off.can_connect);
    assert_eq!(off.vpn_looks_like_tailscale, Some(false));
}

#[test]
fn android_without_tailscale_offers_only_the_store_link() {
    let status = android_status(AndroidVpnFacts {
        installed: false,
        vpn_active: false,
        vpn_looks_like_tailscale: false,
    });
    assert!(!status.installed);
    assert!(!status.can_connect && !status.can_open_app && !status.can_switch);
    assert!(status.accounts.is_empty());
}

#[test]
fn download_urls_are_https() {
    for platform in [
        Platform::Macos,
        Platform::Windows,
        Platform::Linux,
        Platform::Android,
        Platform::Ios,
    ] {
        assert!(download_url(platform).starts_with("https://"));
    }
}
