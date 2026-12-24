//! `table.rs` 의 테스트.

use super::*;
use crate::address::Scheme;
use crate::tailscale::TailnetPeer;

const DESK: &str = "https://desk.tail1234.ts.net:7443";
const TUX: &str = "https://tux.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";

fn saved(origin: &str) -> SavedHost {
    SavedHost {
        origin: origin.to_string(),
        alias: None,
        last_name: None,
        os: None,
        device_type: None,
        added_manually: true,
        last_connected_at: None,
    }
}

fn candidate(origin: &str, source: DeviceSource, reachable: bool) -> Candidate {
    Candidate {
        address: HostAddress::parse_origin(origin).expect("origin"),
        source,
        reachable,
        reported_name: None,
        host_name: None,
        os: None,
        device_type: None,
        network_path: None,
        last_seen: None,
    }
}

fn host_outcome(name: &str) -> ProbeOutcome {
    ProbeOutcome::Host {
        name: name.to_string(),
        device_type: Some("laptop".to_string()),
        viewing: true,
        latency_ms: 21,
    }
}

fn only_device(table: &DeviceTable) -> Device {
    let devices = table.devices();
    assert_eq!(devices.len(), 1, "{devices:?}");
    devices.into_iter().next().expect("장치 하나")
}

#[test]
fn saved_hosts_start_as_probing_and_are_all_probed() {
    let (table, to_probe) = DeviceTable::with_saved(&[saved(DESK), saved(LAN)]);
    assert_eq!(to_probe.len(), 2);
    let devices = table.devices();
    assert_eq!(devices.len(), 2);
    for device in &devices {
        assert_eq!(device.status, DeviceStatus::Probing);
        assert_eq!(device.sources, vec![DeviceSource::Saved]);
        assert!(device.saved);
        assert_eq!(device.id, device.origin);
        assert_eq!(device.name, device.host_label);
    }
}

#[test]
fn invalid_and_duplicate_saved_hosts_are_skipped() {
    let hosts = [
        saved(DESK),
        saved("ftp://nope"),
        saved("HTTPS://Desk.Tail1234.ts.net:7443/"),
    ];
    let (table, to_probe) = DeviceTable::with_saved(&hosts);
    assert_eq!(to_probe.len(), 1);
    assert_eq!(table.devices().len(), 1);
}

#[test]
fn unsaved_candidates_stay_hidden_until_confirmed() {
    let (mut table, _) = DeviceTable::with_saved(&[]);
    let to_probe = table.add_candidates(vec![candidate(DESK, DeviceSource::Tailscale, true)]);
    assert_eq!(to_probe.len(), 1);
    assert!(table.devices().is_empty());

    table.record_outcome(DESK, host_outcome("Desk"));
    let device = only_device(&table);
    assert_eq!(device.status, DeviceStatus::Online);
    assert_eq!(device.name, "Desk");
    assert_eq!(device.device_type.as_deref(), Some("laptop"));
    assert_eq!(device.latency_ms, Some(21));
    assert!(device.viewing);
    assert!(!device.saved);
}

#[test]
fn unsaved_non_hosts_are_dropped_from_the_list() {
    for outcome in [ProbeOutcome::NotTailRemote, ProbeOutcome::Unreachable] {
        let (mut table, _) = DeviceTable::with_saved(&[]);
        table.add_candidates(vec![candidate(DESK, DeviceSource::Tailscale, true)]);
        table.record_outcome(DESK, outcome);
        assert!(table.devices().is_empty());
    }
}

#[test]
fn saved_non_hosts_stay_as_offline() {
    for outcome in [ProbeOutcome::NotTailRemote, ProbeOutcome::Unreachable] {
        let (mut table, _) = DeviceTable::with_saved(&[saved(DESK)]);
        table.record_outcome(DESK, outcome);
        assert_eq!(only_device(&table).status, DeviceStatus::Offline);
    }
}

#[test]
fn offline_unsaved_candidates_are_never_listed_or_probed() {
    let (mut table, _) = DeviceTable::with_saved(&[]);
    let to_probe = table.add_candidates(vec![candidate(TUX, DeviceSource::Tailscale, false)]);
    assert!(to_probe.is_empty());
    assert!(table.devices().is_empty());
}

#[test]
fn offline_saved_peer_is_shown_offline_with_last_seen_before_its_probe_ends() {
    let (mut table, _) = DeviceTable::with_saved(&[saved(TUX)]);
    let offline = Candidate {
        last_seen: Some("2026-12-20T10:00:00Z".to_string()),
        os: Some("linux".to_string()),
        host_name: Some("tux".to_string()),
        ..candidate(TUX, DeviceSource::Tailscale, false)
    };
    let to_probe = table.add_candidates(vec![offline]);
    assert!(to_probe.is_empty(), "저장된 호스트는 이미 프로브 중이다");

    let device = only_device(&table);
    assert_eq!(device.status, DeviceStatus::Offline);
    assert_eq!(device.last_seen.as_deref(), Some("2026-12-20T10:00:00Z"));
    assert_eq!(device.os.as_deref(), Some("linux"));
    assert_eq!(device.name, "tux");
    assert_eq!(
        device.sources,
        vec![DeviceSource::Tailscale, DeviceSource::Saved]
    );

    table.record_outcome(TUX, host_outcome("Tux Box"));
    let device = only_device(&table);
    assert_eq!(
        device.status,
        DeviceStatus::Online,
        "프로브 결과가 우선한다"
    );
    assert_eq!(device.last_seen, None);
}

#[test]
fn same_origin_from_several_sources_is_one_device() {
    let (mut table, _) = DeviceTable::with_saved(&[saved(DESK)]);
    let from_mdns = Candidate {
        reported_name: Some("Desk (mDNS)".to_string()),
        os: Some("windows".to_string()),
        ..candidate(DESK, DeviceSource::Mdns, true)
    };
    let from_tailscale = Candidate {
        host_name: Some("desk-host".to_string()),
        os: Some("macos".to_string()),
        network_path: Some("direct".to_string()),
        ..candidate(DESK, DeviceSource::Tailscale, true)
    };
    assert!(table.add_candidates(vec![from_mdns]).is_empty());
    assert!(table.add_candidates(vec![from_tailscale]).is_empty());
    table.record_outcome(DESK, host_outcome(""));

    let device = only_device(&table);
    assert_eq!(
        device.sources,
        vec![
            DeviceSource::Tailscale,
            DeviceSource::Mdns,
            DeviceSource::Saved
        ]
    );
    assert_eq!(
        device.os.as_deref(),
        Some("macos"),
        "Tailscale 값이 우선한다"
    );
    assert_eq!(device.name, "Desk (mDNS)");
    assert_eq!(device.network_path.as_deref(), Some("direct"));
}

#[test]
fn name_precedence_is_alias_then_host_then_tailscale_then_label() {
    let with = |alias: Option<&str>, last_name: Option<&str>| SavedHost {
        alias: alias.map(str::to_string),
        last_name: last_name.map(str::to_string),
        ..saved(DESK)
    };
    let peer = Candidate {
        host_name: Some("desk-host".to_string()),
        ..candidate(DESK, DeviceSource::Tailscale, true)
    };
    let name_of = |saved_host: SavedHost, probed: Option<&str>, with_peer: bool| {
        let (mut table, _) = DeviceTable::with_saved(&[saved_host]);
        if with_peer {
            table.add_candidates(vec![peer.clone()]);
        }
        if let Some(name) = probed {
            table.record_outcome(DESK, host_outcome(name));
        }
        only_device(&table).name
    };

    assert_eq!(
        name_of(with(Some("내 책상"), Some("Old")), Some("Desk"), true),
        "내 책상"
    );
    assert_eq!(name_of(with(None, Some("Old")), Some("Desk"), true), "Desk");
    assert_eq!(name_of(with(None, Some("Old")), None, true), "Old");
    assert_eq!(name_of(with(None, None), Some(""), true), "desk-host");
    assert_eq!(
        name_of(with(Some("  "), None), None, false),
        "desk.tail1234.ts.net"
    );
}

#[test]
fn saved_details_fill_in_for_missing_live_details() {
    let host = SavedHost {
        os: Some("Windows".to_string()),
        device_type: Some("desktop".to_string()),
        ..saved(LAN)
    };
    let (mut table, _) = DeviceTable::with_saved(&[host]);
    let device = only_device(&table);
    assert_eq!(device.kind, HostKind::Direct);
    assert_eq!(device.host_label, "192.168.0.10:7444");
    assert_eq!(device.os.as_deref(), Some("windows"));
    assert_eq!(device.device_type.as_deref(), Some("desktop"));

    table.record_outcome(LAN, ProbeOutcome::NeedsPairing { latency_ms: 3 });
    let device = only_device(&table);
    assert_eq!(device.status, DeviceStatus::NeedsPairing);
    assert_eq!(device.latency_ms, Some(3));
    assert!(!device.viewing);
}

#[test]
fn network_path_is_shown_only_while_online() {
    let (mut table, _) = DeviceTable::with_saved(&[saved(DESK)]);
    let peer = Candidate {
        network_path: Some("relay:tok".to_string()),
        ..candidate(DESK, DeviceSource::Tailscale, true)
    };
    table.add_candidates(vec![peer]);
    assert_eq!(only_device(&table).network_path, None);
    table.record_outcome(DESK, host_outcome("Desk"));
    assert_eq!(
        only_device(&table).network_path.as_deref(),
        Some("relay:tok")
    );
    table.record_outcome(DESK, ProbeOutcome::Unreachable);
    assert_eq!(only_device(&table).network_path, None);
}

#[test]
fn refresh_network_paths_updates_known_devices_only() {
    let (mut table, _) = DeviceTable::with_saved(&[saved(DESK)]);
    table.record_outcome(DESK, host_outcome("Desk"));
    let snapshot = TailnetSnapshot {
        peers: vec![
            TailnetPeer {
                dns_name: "desk.tail1234.ts.net".to_string(),
                cur_addr: Some("203.0.113.10:41641".to_string()),
                ..TailnetPeer::default()
            },
            TailnetPeer {
                dns_name: "tux.tail1234.ts.net".to_string(),
                cur_addr: Some("203.0.113.11:41641".to_string()),
                ..TailnetPeer::default()
            },
        ],
        ..TailnetSnapshot::default()
    };
    table.refresh_network_paths(&snapshot);
    assert_eq!(only_device(&table).network_path.as_deref(), Some("direct"));
}

#[test]
fn online_saved_tailnet_hosts_follow_saved_order() {
    let (mut table, _) = DeviceTable::with_saved(&[saved(TUX), saved(LAN), saved(DESK)]);
    assert!(table.online_saved_tailnet_hosts().is_empty());
    assert!(!table.has_online_tailnet_device());
    for origin in [DESK, TUX, LAN] {
        table.record_outcome(origin, host_outcome("x"));
    }
    let origins: Vec<String> = table
        .online_saved_tailnet_hosts()
        .iter()
        .map(HostAddress::origin)
        .collect();
    assert_eq!(origins, vec![TUX, DESK]);
    assert!(table.has_online_tailnet_device());
}

#[test]
fn outcome_for_an_unknown_origin_is_ignored() {
    let (mut table, _) = DeviceTable::with_saved(&[]);
    table.record_outcome(DESK, host_outcome("Desk"));
    assert!(table.devices().is_empty());
}

#[test]
fn devices_sort_by_status_then_name() {
    let device = |name: &str, status: DeviceStatus, host: &str| {
        let address = HostAddress {
            scheme: Scheme::Http,
            host: host.to_string(),
            port: 7444,
        };
        Device {
            id: address.origin(),
            origin: address.origin(),
            kind: address.kind(),
            name: name.to_string(),
            alias: None,
            host_label: address.host_label(),
            os: None,
            device_type: None,
            status,
            latency_ms: None,
            network_path: None,
            viewing: false,
            last_seen: None,
            sources: vec![DeviceSource::Saved],
            saved: true,
        }
    };
    let mut devices = vec![
        device("zeta", DeviceStatus::Offline, "192.168.0.1"),
        device("beta", DeviceStatus::Probing, "192.168.0.2"),
        device("Bravo", DeviceStatus::Online, "192.168.0.3"),
        device("gamma", DeviceStatus::NeedsPairing, "192.168.0.4"),
        device("alpha", DeviceStatus::Online, "192.168.0.5"),
        device("alpha", DeviceStatus::Offline, "192.168.0.7"),
        device("alpha", DeviceStatus::Offline, "192.168.0.6"),
        device("charlie", DeviceStatus::Online, "192.168.0.8"),
    ];
    sort_devices(&mut devices);
    let order: Vec<(&str, &str)> = devices
        .iter()
        .map(|d| (d.name.as_str(), d.host_label.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            ("alpha", "192.168.0.5:7444"),
            ("Bravo", "192.168.0.3:7444"),
            ("charlie", "192.168.0.8:7444"),
            ("gamma", "192.168.0.4:7444"),
            ("beta", "192.168.0.2:7444"),
            ("alpha", "192.168.0.6:7444"),
            ("alpha", "192.168.0.7:7444"),
            ("zeta", "192.168.0.1:7444"),
        ]
    );
}

#[test]
fn device_from_probe_follows_the_same_rules_as_discovery() {
    let host = SavedHost {
        alias: Some("거실 PC".to_string()),
        os: Some("windows".to_string()),
        ..saved(LAN)
    };
    let device = device_from_probe(&host, host_outcome("WINBOX")).expect("장치");
    assert_eq!(device.id, LAN);
    assert_eq!(device.name, "거실 PC");
    assert_eq!(device.alias.as_deref(), Some("거실 PC"));
    assert_eq!(device.status, DeviceStatus::Online);
    assert_eq!(device.os.as_deref(), Some("windows"));
    assert_eq!(device.device_type.as_deref(), Some("laptop"));
    assert_eq!(device.latency_ms, Some(21));
    assert_eq!(device.sources, vec![DeviceSource::Saved]);
    assert!(device.saved);

    let (mut table, _) = DeviceTable::with_saved(std::slice::from_ref(&host));
    table.record_outcome(LAN, host_outcome("WINBOX"));
    assert_eq!(only_device(&table), device);
}

#[test]
fn device_from_probe_maps_every_outcome_to_a_visible_status() {
    let status_of = |outcome: ProbeOutcome| {
        device_from_probe(&saved(DESK), outcome)
            .expect("장치")
            .status
    };
    assert_eq!(status_of(host_outcome("Desk")), DeviceStatus::Online);
    assert_eq!(
        status_of(ProbeOutcome::NeedsPairing { latency_ms: 1 }),
        DeviceStatus::NeedsPairing
    );
    assert_eq!(
        status_of(ProbeOutcome::NotTailRemote),
        DeviceStatus::Offline
    );
    assert_eq!(status_of(ProbeOutcome::Unreachable), DeviceStatus::Offline);
}

#[test]
fn device_from_probe_rejects_an_invalid_origin() {
    let result = device_from_probe(&saved("desk.tail1234.ts.net"), ProbeOutcome::Unreachable);
    assert!(result.is_err());
}
