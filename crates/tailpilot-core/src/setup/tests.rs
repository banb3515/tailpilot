//! `setup` 의 테스트: 화면으로 나가는 JSON 모양과 플랫폼별 항목.

use serde_json::json;

use super::*;
use crate::address::HostKind;
use crate::model::{Device, DeviceStatus, TailnetInfo};
use crate::tailscale::{AndroidVpnFacts, android_status};

const ALL_PLATFORMS: [Platform; 5] = [
    Platform::Macos,
    Platform::Windows,
    Platform::Linux,
    Platform::Android,
    Platform::Ios,
];

fn tailscale(phase: TailscalePhase) -> TailscaleStatus {
    TailscaleStatus {
        phase,
        installed: phase != TailscalePhase::NotInstalled,
        ..TailscaleStatus::unknown(Platform::Macos)
    }
}

/// 그 플랫폼에서 아무것도 고르지 않은 설정에 같은 네트워크 검색만 바꾼 것.
fn settings(platform: Platform, lan_discovery: LanDiscovery) -> AppSettings {
    AppSettings {
        lan_discovery,
        ..AppSettings::defaults_for(platform)
    }
}

fn inputs<'a>(
    platform: Platform,
    lan_discovery: LanDiscovery,
    tailscale: &'a TailscaleStatus,
) -> SetupInputs<'a> {
    SetupInputs {
        platform,
        settings: settings(platform, lan_discovery),
        tailscale,
        mdns: None,
        mdns_found_host: false,
    }
}

fn ids(status: &SetupStatus) -> Vec<SetupItemId> {
    status.items.iter().map(|item| item.id).collect()
}

fn state_of(status: &SetupStatus, id: SetupItemId) -> SetupState {
    status
        .items
        .iter()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("{id:?} 없음"))
        .state
}

fn device(sources: Vec<DeviceSource>) -> Device {
    Device {
        id: "http://192.168.0.10:7444".to_string(),
        origin: "http://192.168.0.10:7444".to_string(),
        kind: HostKind::Direct,
        name: "Desk".to_string(),
        alias: None,
        host_label: "192.168.0.10:7444".to_string(),
        os: None,
        device_type: None,
        status: DeviceStatus::Online,
        latency_ms: None,
        network_path: None,
        viewing: false,
        last_seen: None,
        sources,
        saved: false,
    }
}

fn report(mdns: ProviderState, devices: Vec<Device>) -> DiscoveryReport {
    DiscoveryReport {
        devices,
        tailnet: TailnetInfo::without_snapshot(ProviderState::Ok),
        mdns,
        complete: true,
        started_at: 0,
    }
}

#[test]
fn setup_status_json_matches_the_typescript_shape() {
    let running = tailscale(TailscalePhase::Running);
    let status = build_setup_status(&inputs(Platform::Macos, LanDiscovery::Ask, &running));
    assert_eq!(
        serde_json::to_value(&status).expect("직렬화"),
        json!({
            "platform": "macos",
            "onboardingSeen": false,
            "lanDiscovery": "ask",
            "viewerWindow": "maximized",
            "pictureInPicture": true,
            "swapCtrlCmd": true,
            "inputSourceKey": true,
            "items": [
                { "id": "tailscale", "state": "ok" },
                { "id": "lanDiscovery", "state": "optional" },
                { "id": "downloads", "state": "unknown" },
                { "id": "paste", "state": "unknown" }
            ]
        })
    );
}

#[test]
fn enums_serialize_to_the_spec_names() {
    let modes = [LanDiscovery::Ask, LanDiscovery::On, LanDiscovery::Off];
    assert_eq!(
        serde_json::to_value(modes).expect("직렬화"),
        json!(["ask", "on", "off"])
    );
    let windows = [
        ViewerWindowMode::Fullscreen,
        ViewerWindowMode::Maximized,
        ViewerWindowMode::Window,
    ];
    assert_eq!(
        serde_json::to_value(windows).expect("직렬화"),
        json!(["fullscreen", "maximized", "window"])
    );
    let states = [
        SetupState::Ok,
        SetupState::Needed,
        SetupState::Optional,
        SetupState::Denied,
        SetupState::Unknown,
    ];
    assert_eq!(
        serde_json::to_value(states).expect("직렬화"),
        json!(["ok", "needed", "optional", "denied", "unknown"])
    );
    let targets = [
        SettingsTarget::LocalNetwork,
        SettingsTarget::FilesAndFolders,
        SettingsTarget::Paste,
        SettingsTarget::FirewallApps,
        SettingsTarget::AppDetails,
        SettingsTarget::Vpn,
    ];
    assert_eq!(
        serde_json::to_value(targets).expect("직렬화"),
        json!([
            "localNetwork",
            "filesAndFolders",
            "paste",
            "firewallApps",
            "appDetails",
            "vpn"
        ])
    );
}

#[test]
fn command_arguments_are_read_from_the_spec_names() {
    let mode: LanDiscovery = serde_json::from_value(json!("on")).expect("해석");
    assert_eq!(mode, LanDiscovery::On);
    let target: SettingsTarget = serde_json::from_value(json!("firewallApps")).expect("해석");
    assert_eq!(target, SettingsTarget::FirewallApps);
    assert!(serde_json::from_value::<SettingsTarget>(json!("https://example.com")).is_err());
    let window: ViewerWindowMode = serde_json::from_value(json!("window")).expect("해석");
    assert_eq!(window, ViewerWindowMode::Window);
    let fullscreen: ViewerWindowMode = serde_json::from_value(json!("fullscreen")).expect("해석");
    assert_eq!(fullscreen, ViewerWindowMode::Fullscreen);
    let maximized: ViewerWindowMode = serde_json::from_value(json!("maximized")).expect("해석");
    assert_eq!(maximized, ViewerWindowMode::Maximized);
    // 명령 인자는 세 값만 받는다. 모르는 값은 기본값으로 바꿔 읽지 않고 거절한다.
    for unknown in [
        json!("minimized"),
        json!("Maximized"),
        json!("Window"),
        json!(""),
        json!(true),
        json!(null),
    ] {
        assert!(
            serde_json::from_value::<ViewerWindowMode>(unknown.clone()).is_err(),
            "{unknown}"
        );
    }
}

#[test]
fn status_of_a_user_who_never_chose_carries_the_platform_default_for_viewer_windows() {
    // 화면은 플랫폼을 따지지 않고 이 값을 그대로 보인다.
    let running = tailscale(TailscalePhase::Running);
    let shown =
        |platform| build_setup_status(&inputs(platform, LanDiscovery::Ask, &running)).viewer_window;
    assert_eq!(shown(Platform::Macos), ViewerWindowMode::Maximized);
    assert_eq!(shown(Platform::Windows), ViewerWindowMode::Maximized);
    assert_eq!(shown(Platform::Linux), ViewerWindowMode::Maximized);
    assert_eq!(shown(Platform::Android), ViewerWindowMode::Window);
}

#[test]
fn viewer_window_in_the_status_follows_the_stored_setting_on_every_platform() {
    let running = tailscale(TailscalePhase::Running);
    for platform in ALL_PLATFORMS {
        for mode in [
            ViewerWindowMode::Fullscreen,
            ViewerWindowMode::Maximized,
            ViewerWindowMode::Window,
        ] {
            let chosen = SetupInputs {
                settings: AppSettings {
                    viewer_window: mode,
                    ..AppSettings::defaults_for(platform)
                },
                ..inputs(platform, LanDiscovery::Ask, &running)
            };
            assert_eq!(
                build_setup_status(&chosen).viewer_window,
                mode,
                "{platform:?}"
            );
        }
    }
}

#[test]
fn picture_in_picture_in_the_status_follows_the_setting_on_every_platform() {
    let running = tailscale(TailscalePhase::Running);
    for platform in ALL_PLATFORMS {
        let untouched = build_setup_status(&inputs(platform, LanDiscovery::Ask, &running));
        assert!(untouched.picture_in_picture, "{platform:?}");
        let turned_off = SetupInputs {
            settings: AppSettings {
                picture_in_picture: false,
                ..AppSettings::defaults_for(platform)
            },
            ..inputs(platform, LanDiscovery::Ask, &running)
        };
        assert!(
            !build_setup_status(&turned_off).picture_in_picture,
            "{platform:?}"
        );
    }
}

#[test]
fn key_settings_in_the_status_follow_the_settings_on_every_platform() {
    // 화면이 어느 플랫폼에서 보일지는 첫 화면이 정한다. 셸은 어디서나 값을 싣는다.
    let running = tailscale(TailscalePhase::Running);
    for platform in ALL_PLATFORMS {
        let untouched = build_setup_status(&inputs(platform, LanDiscovery::Ask, &running));
        assert!(untouched.swap_ctrl_cmd, "{platform:?}");
        assert!(untouched.input_source_key, "{platform:?}");
        let swap_off = SetupInputs {
            settings: AppSettings {
                swap_ctrl_cmd: false,
                ..AppSettings::defaults_for(platform)
            },
            ..inputs(platform, LanDiscovery::Ask, &running)
        };
        let status = build_setup_status(&swap_off);
        assert!(!status.swap_ctrl_cmd, "{platform:?}");
        assert!(status.input_source_key, "{platform:?}");
        let input_source_off = SetupInputs {
            settings: AppSettings {
                input_source_key: false,
                ..AppSettings::defaults_for(platform)
            },
            ..inputs(platform, LanDiscovery::Ask, &running)
        };
        let status = build_setup_status(&input_source_off);
        assert!(status.swap_ctrl_cmd, "{platform:?}");
        assert!(!status.input_source_key, "{platform:?}");
    }
}

#[test]
fn only_on_lets_lan_discovery_run() {
    assert!(LanDiscovery::On.is_on());
    assert!(!LanDiscovery::Ask.is_on());
    assert!(!LanDiscovery::Off.is_on());
    assert_eq!(LanDiscovery::default(), LanDiscovery::Ask);
}

#[test]
fn items_follow_the_platform_table_in_order() {
    let running = tailscale(TailscalePhase::Running);
    let items_for = |platform| {
        ids(&build_setup_status(&inputs(
            platform,
            LanDiscovery::Ask,
            &running,
        )))
    };
    assert_eq!(
        items_for(Platform::Macos),
        [
            SetupItemId::Tailscale,
            SetupItemId::LanDiscovery,
            SetupItemId::Downloads,
            SetupItemId::Paste
        ]
    );
    assert_eq!(
        items_for(Platform::Windows),
        [SetupItemId::Tailscale, SetupItemId::LanDiscovery]
    );
    assert_eq!(items_for(Platform::Android), [SetupItemId::Tailscale]);
    for platform in ALL_PLATFORMS {
        assert_eq!(items_for(platform)[0], SetupItemId::Tailscale);
        assert_eq!(
            build_setup_status(&inputs(platform, LanDiscovery::Ask, &running)).platform,
            platform
        );
    }
}

#[test]
fn tailscale_item_follows_the_phase() {
    let cases = [
        (TailscalePhase::Running, SetupState::Ok),
        (TailscalePhase::Stopped, SetupState::Needed),
        (TailscalePhase::NeedsLogin, SetupState::Needed),
        (TailscalePhase::NeedsApproval, SetupState::Needed),
        (TailscalePhase::Unreachable, SetupState::Needed),
        (TailscalePhase::NotInstalled, SetupState::Needed),
        (TailscalePhase::AccessDenied, SetupState::Denied),
        (TailscalePhase::InUseOtherUser, SetupState::Denied),
        (TailscalePhase::Starting, SetupState::Unknown),
        (TailscalePhase::Error, SetupState::Unknown),
        (TailscalePhase::Unknown, SetupState::Unknown),
    ];
    for (phase, expected) in cases {
        let status = tailscale(phase);
        let setup = build_setup_status(&inputs(Platform::Windows, LanDiscovery::Ask, &status));
        assert_eq!(
            state_of(&setup, SetupItemId::Tailscale),
            expected,
            "{phase:?}"
        );
    }
}

#[test]
fn android_tailscale_item_follows_the_vpn_facts() {
    let state_for = |installed, vpn_active, vpn_looks_like_tailscale| {
        let status = android_status(AndroidVpnFacts {
            installed,
            vpn_active,
            vpn_looks_like_tailscale,
        });
        let setup = build_setup_status(&inputs(Platform::Android, LanDiscovery::Ask, &status));
        state_of(&setup, SetupItemId::Tailscale)
    };
    assert_eq!(state_for(true, true, true), SetupState::Ok);
    assert_eq!(state_for(true, true, false), SetupState::Needed);
    assert_eq!(state_for(true, false, false), SetupState::Needed);
    assert_eq!(state_for(false, false, false), SetupState::Needed);
}

#[test]
fn lan_discovery_is_optional_until_turned_on() {
    let running = tailscale(TailscalePhase::Running);
    for mode in [LanDiscovery::Ask, LanDiscovery::Off] {
        let found = SetupInputs {
            mdns: Some(&ProviderState::Ok),
            mdns_found_host: true,
            ..inputs(Platform::Macos, mode, &running)
        };
        let setup = build_setup_status(&found);
        assert_eq!(
            state_of(&setup, SetupItemId::LanDiscovery),
            SetupState::Optional
        );
        assert_eq!(setup.lan_discovery, mode);
    }
}

#[test]
fn lan_discovery_is_never_assumed_to_be_allowed() {
    let running = tailscale(TailscalePhase::Running);
    let error = ProviderState::Error {
        detail: "bind".to_string(),
    };
    let state_for = |platform, mdns: Option<&ProviderState>, mdns_found_host| {
        let on = SetupInputs {
            mdns,
            mdns_found_host,
            ..inputs(platform, LanDiscovery::On, &running)
        };
        state_of(&build_setup_status(&on), SetupItemId::LanDiscovery)
    };
    for platform in [Platform::Macos, Platform::Windows] {
        assert_eq!(state_for(platform, None, false), SetupState::Unknown);
        // 검색이 오류 없이 끝나도 장치를 못 찾았으면 허용됐는지 알 수 없다.
        assert_eq!(
            state_for(platform, Some(&ProviderState::Ok), false),
            SetupState::Unknown
        );
        assert_eq!(
            state_for(platform, Some(&error), false),
            SetupState::Unknown
        );
        assert_eq!(
            state_for(platform, Some(&ProviderState::Ok), true),
            SetupState::Ok
        );
    }
    assert_eq!(
        state_for(Platform::Linux, Some(&ProviderState::Ok), false),
        SetupState::Ok
    );
    assert_eq!(state_for(Platform::Linux, None, false), SetupState::Unknown);
}

#[test]
fn onboarding_seen_follows_the_stored_version() {
    let running = tailscale(TailscalePhase::Running);
    let seen = SetupInputs {
        settings: AppSettings {
            onboarding_seen_version: ONBOARDING_VERSION,
            lan_discovery: LanDiscovery::On,
            ..AppSettings::defaults_for(Platform::Macos)
        },
        ..inputs(Platform::Macos, LanDiscovery::Ask, &running)
    };
    let setup = build_setup_status(&seen);
    assert!(setup.onboarding_seen);
    assert_eq!(setup.lan_discovery, LanDiscovery::On);
    let fresh = build_setup_status(&inputs(Platform::Macos, LanDiscovery::Ask, &running));
    assert!(!fresh.onboarding_seen);
}

#[test]
fn inputs_from_a_report_notice_hosts_found_by_mdns() {
    let running = tailscale(TailscalePhase::Running);
    let on = settings(Platform::Macos, LanDiscovery::On);

    let none = SetupInputs::from_report(Platform::Macos, on, &running, None);
    assert_eq!(none.mdns, None);
    assert!(!none.mdns_found_host);

    let quiet = report(ProviderState::Ok, vec![device(vec![DeviceSource::Saved])]);
    let from_quiet = SetupInputs::from_report(Platform::Macos, on, &running, Some(&quiet));
    assert_eq!(from_quiet.mdns, Some(&ProviderState::Ok));
    assert!(!from_quiet.mdns_found_host);
    assert_eq!(
        state_of(&build_setup_status(&from_quiet), SetupItemId::LanDiscovery),
        SetupState::Unknown
    );

    let found = report(
        ProviderState::Ok,
        vec![device(vec![DeviceSource::Mdns, DeviceSource::Saved])],
    );
    let from_found = SetupInputs::from_report(Platform::Macos, on, &running, Some(&found));
    assert!(from_found.mdns_found_host);
    assert_eq!(
        state_of(&build_setup_status(&from_found), SetupItemId::LanDiscovery),
        SetupState::Ok
    );
}
