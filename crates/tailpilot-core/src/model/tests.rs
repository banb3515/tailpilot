//! `model.rs` 의 테스트.

use serde_json::json;

use super::*;

fn sample_device() -> Device {
    Device {
        id: "https://desk.tail1234.ts.net:7443".to_string(),
        origin: "https://desk.tail1234.ts.net:7443".to_string(),
        kind: HostKind::Tailnet,
        name: "작업실 맥".to_string(),
        alias: Some("작업실 맥".to_string()),
        host_label: "desk.tail1234.ts.net".to_string(),
        os: Some("macos".to_string()),
        device_type: Some("desktop".to_string()),
        status: DeviceStatus::Online,
        latency_ms: Some(12),
        network_path: Some("direct".to_string()),
        viewing: false,
        last_seen: None,
        sources: vec![DeviceSource::Tailscale, DeviceSource::Saved],
        saved: true,
    }
}

#[test]
fn device_json_matches_the_typescript_shape() {
    let json = serde_json::to_value(sample_device()).expect("직렬화");
    assert_eq!(
        json,
        json!({
            "id": "https://desk.tail1234.ts.net:7443",
            "origin": "https://desk.tail1234.ts.net:7443",
            "kind": "tailnet",
            "name": "작업실 맥",
            "alias": "작업실 맥",
            "hostLabel": "desk.tail1234.ts.net",
            "os": "macos",
            "deviceType": "desktop",
            "status": "online",
            "latencyMs": 12,
            "networkPath": "direct",
            "viewing": false,
            "lastSeen": null,
            "sources": ["tailscale", "saved"],
            "saved": true
        })
    );
}

#[test]
fn device_json_uses_null_for_missing_optionals() {
    let device = Device {
        id: "http://192.168.0.10:7444".to_string(),
        origin: "http://192.168.0.10:7444".to_string(),
        kind: HostKind::Direct,
        name: "192.168.0.10:7444".to_string(),
        alias: None,
        host_label: "192.168.0.10:7444".to_string(),
        os: None,
        device_type: None,
        status: DeviceStatus::NeedsPairing,
        latency_ms: None,
        network_path: None,
        viewing: false,
        last_seen: None,
        sources: vec![DeviceSource::Mdns],
        saved: false,
    };
    let json = serde_json::to_value(device).expect("직렬화");
    assert_eq!(
        json,
        json!({
            "id": "http://192.168.0.10:7444",
            "origin": "http://192.168.0.10:7444",
            "kind": "direct",
            "name": "192.168.0.10:7444",
            "alias": null,
            "hostLabel": "192.168.0.10:7444",
            "os": null,
            "deviceType": null,
            "status": "needsPairing",
            "latencyMs": null,
            "networkPath": null,
            "viewing": false,
            "lastSeen": null,
            "sources": ["mdns"],
            "saved": false
        })
    );
}

#[test]
fn status_and_source_serialize_as_camel_case_strings() {
    let statuses = [
        (DeviceStatus::Probing, "probing"),
        (DeviceStatus::Online, "online"),
        (DeviceStatus::NeedsPairing, "needsPairing"),
        (DeviceStatus::Offline, "offline"),
    ];
    for (status, expected) in statuses {
        assert_eq!(
            serde_json::to_value(status).expect("직렬화"),
            json!(expected)
        );
    }
    let sources = [
        (DeviceSource::Tailscale, "tailscale"),
        (DeviceSource::Peers, "peers"),
        (DeviceSource::Mdns, "mdns"),
        (DeviceSource::Saved, "saved"),
    ];
    for (source, expected) in sources {
        assert_eq!(
            serde_json::to_value(source).expect("직렬화"),
            json!(expected)
        );
    }
}

#[test]
fn provider_state_is_tagged_on_state() {
    let cases = [
        (ProviderState::Ok, json!({ "state": "ok" })),
        (
            ProviderState::Unsupported,
            json!({ "state": "unsupported" }),
        ),
        (
            ProviderState::NotInstalled,
            json!({ "state": "notInstalled" }),
        ),
        (
            ProviderState::NotRunning {
                detail: "Stopped".to_string(),
            },
            json!({ "state": "notRunning", "detail": "Stopped" }),
        ),
        (
            ProviderState::Error {
                detail: "시간 초과".to_string(),
            },
            json!({ "state": "error", "detail": "시간 초과" }),
        ),
    ];
    for (state, expected) in cases {
        let json = serde_json::to_value(&state).expect("직렬화");
        assert_eq!(json, expected);
        let back: ProviderState = serde_json::from_value(json).expect("역직렬화");
        assert_eq!(back, state);
    }
}

#[test]
fn discovery_report_json_matches_the_typescript_shape() {
    let report = DiscoveryReport {
        devices: vec![sample_device()],
        tailnet: TailnetInfo {
            provider: ProviderState::Ok,
            suffix: Some("tail1234.ts.net".to_string()),
            self_name: Some("my-mac.tail1234.ts.net".to_string()),
            https_enabled: Some(true),
        },
        mdns: ProviderState::Unsupported,
        complete: true,
        started_at: 1_800_000_000_000,
    };
    let json = serde_json::to_value(&report).expect("직렬화");
    assert_eq!(
        json,
        json!({
            "devices": [serde_json::to_value(sample_device()).expect("직렬화")],
            "tailnet": {
                "provider": { "state": "ok" },
                "suffix": "tail1234.ts.net",
                "selfName": "my-mac.tail1234.ts.net",
                "httpsEnabled": true
            },
            "mdns": { "state": "unsupported" },
            "complete": true,
            "startedAt": 1_800_000_000_000_u64
        })
    );
    let back: DiscoveryReport = serde_json::from_value(json).expect("역직렬화");
    assert_eq!(back, report);
}

#[test]
fn tailnet_info_without_snapshot_has_null_fields() {
    let info = TailnetInfo::without_snapshot(ProviderState::NotInstalled);
    assert_eq!(
        serde_json::to_value(info).expect("직렬화"),
        json!({
            "provider": { "state": "notInstalled" },
            "suffix": null,
            "selfName": null,
            "httpsEnabled": null
        })
    );
}

#[test]
fn host_details_json_matches_the_typescript_shape() {
    let details = HostDetails {
        name: "Desk".to_string(),
        platform: Some("macos".to_string()),
        version: Some("2.4.0".to_string()),
        displays: vec![DisplayInfo {
            id: "virtual".to_string(),
            name: "TailRemote Display".to_string(),
            width: 1920,
            height: 1080,
            refresh_rate: None,
            primary: false,
            is_virtual: true,
        }],
        connections: 1,
        same_device: false,
    };
    assert_eq!(
        serde_json::to_value(details).expect("직렬화"),
        json!({
            "name": "Desk",
            "platform": "macos",
            "version": "2.4.0",
            "displays": [{
                "id": "virtual",
                "name": "TailRemote Display",
                "width": 1920,
                "height": 1080,
                "refreshRate": null,
                "primary": false,
                "isVirtual": true
            }],
            "connections": 1,
            "sameDevice": false
        })
    );
}

#[test]
fn tailscale_errors_map_to_provider_states() {
    assert_eq!(
        ProviderState::from(&TailscaleError::Unsupported),
        ProviderState::Unsupported
    );
    assert_eq!(
        ProviderState::from(&TailscaleError::NotInstalled),
        ProviderState::NotInstalled
    );
    assert_eq!(
        ProviderState::from(&TailscaleError::NotRunning("Stopped".to_string())),
        ProviderState::NotRunning {
            detail: "Stopped".to_string()
        }
    );
    for error in [
        TailscaleError::Timeout,
        TailscaleError::Failed("exit 1".to_string()),
        TailscaleError::Parse("bad json".to_string()),
    ] {
        assert!(matches!(
            ProviderState::from(&error),
            ProviderState::Error { .. }
        ));
    }
}

#[test]
fn os_is_normalized_from_any_casing() {
    assert_eq!(normalize_os("macOS").as_deref(), Some("macos"));
    assert_eq!(normalize_os("Windows").as_deref(), Some("windows"));
    assert_eq!(normalize_os(" LINUX ").as_deref(), Some("linux"));
    assert_eq!(normalize_os("android"), None);
    assert_eq!(normalize_os("iOS"), None);
    assert_eq!(normalize_os(""), None);
}

#[test]
fn device_type_is_normalized() {
    assert_eq!(normalize_device_type("Laptop").as_deref(), Some("laptop"));
    assert_eq!(normalize_device_type("desktop").as_deref(), Some("desktop"));
    assert_eq!(normalize_device_type("phone"), None);
}

fn report_with(tailnet: TailnetInfo, complete: bool) -> DiscoveryReport {
    DiscoveryReport {
        devices: Vec::new(),
        tailnet,
        mdns: ProviderState::Ok,
        complete,
        started_at: 0,
    }
}

#[test]
fn report_published_before_the_tailscale_answer_has_not_heard_from_it() {
    let placeholder = TailnetInfo::without_snapshot(ProviderState::Ok);
    assert!(!report_with(placeholder.clone(), false).heard_from_tailscale());
    // 탐색이 끝났으면 답이 비어 있어도 그것이 답이다.
    assert!(report_with(placeholder, true).heard_from_tailscale());
}

#[test]
fn report_with_any_tailscale_answer_has_heard_from_it() {
    let placeholder = TailnetInfo::without_snapshot(ProviderState::Ok);
    let answers = [
        TailnetInfo {
            self_name: Some("desk.tail1234.ts.net".to_string()),
            ..placeholder.clone()
        },
        TailnetInfo {
            suffix: Some("tail1234.ts.net".to_string()),
            ..placeholder.clone()
        },
        TailnetInfo {
            https_enabled: Some(false),
            ..placeholder
        },
        TailnetInfo::without_snapshot(ProviderState::NotInstalled),
        TailnetInfo::without_snapshot(ProviderState::NotRunning {
            detail: "Stopped".to_string(),
        }),
    ];
    for tailnet in answers {
        assert!(
            report_with(tailnet.clone(), false).heard_from_tailscale(),
            "{tailnet:?}"
        );
    }
}
