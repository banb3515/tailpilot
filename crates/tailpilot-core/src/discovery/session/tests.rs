//! `session.rs` 의 테스트.

use super::*;
use crate::model::DeviceStatus;
use crate::tailscale::TailnetPeer;

const DESK: &str = "https://desk.tail1234.ts.net:7443";
const WINBOX: &str = "https://winbox.tail1234.ts.net:7443";

fn options(use_tailscale: bool, use_mdns: bool) -> DiscoveryOptions {
    DiscoveryOptions {
        use_tailscale,
        use_mdns,
        ..DiscoveryOptions::default()
    }
}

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

fn address(origin: &str) -> HostAddress {
    HostAddress::parse_origin(origin).expect("origin")
}

fn host() -> ProbeOutcome {
    ProbeOutcome::Host {
        name: "Desk".to_string(),
        device_type: None,
        viewing: false,
        latency_ms: 10,
    }
}

fn probed(origin: &str, outcome: ProbeOutcome) -> Event {
    Event::Probed {
        origin: origin.to_string(),
        outcome,
    }
}

fn snapshot_with(names: &[&str]) -> TailnetSnapshot {
    TailnetSnapshot {
        backend_state: "Running".to_string(),
        self_dns_name: Some("my-mac.tail1234.ts.net".to_string()),
        magic_dns_suffix: Some("tail1234.ts.net".to_string()),
        https_enabled: true,
        peers: names
            .iter()
            .map(|name| TailnetPeer {
                dns_name: format!("{name}.tail1234.ts.net"),
                os: "linux".to_string(),
                online: true,
                ..TailnetPeer::default()
            })
            .collect(),
        ..TailnetSnapshot::default()
    }
}

#[test]
fn start_probes_saved_hosts_and_starts_enabled_providers() {
    let (session, actions) = Session::start(&[saved(DESK)], &options(true, true), 42);
    assert_eq!(
        actions,
        vec![
            Action::Probe(address(DESK)),
            Action::ReadTailnet,
            Action::BrowseMdns
        ]
    );
    let report = session.report(false);
    assert_eq!(report.started_at, 42);
    assert!(!report.complete);
    assert_eq!(report.devices[0].status, DeviceStatus::Probing);
    assert_eq!(report.tailnet.provider, ProviderState::Ok);
    assert_eq!(report.mdns, ProviderState::Ok);
}

#[test]
fn disabled_providers_are_reported_as_unsupported() {
    let (session, actions) = Session::start(&[], &options(false, false), 0);
    assert!(actions.is_empty());
    let report = session.report(true);
    assert_eq!(report.tailnet.provider, ProviderState::Unsupported);
    assert_eq!(report.mdns, ProviderState::Unsupported);
    assert!(report.complete);
}

#[test]
fn tailnet_result_fills_info_and_queues_probes() {
    let (mut session, _) = Session::start(&[], &options(true, false), 0);
    let actions = session.handle(Event::Tailnet(Ok(snapshot_with(&["desk", "winbox"]))));
    assert_eq!(
        actions,
        vec![Action::Probe(address(DESK)), Action::Probe(address(WINBOX))]
    );
    let report = session.report(false);
    assert_eq!(report.tailnet.suffix.as_deref(), Some("tail1234.ts.net"));
    assert_eq!(
        report.tailnet.self_name.as_deref(),
        Some("my-mac.tail1234.ts.net")
    );
    assert_eq!(report.tailnet.https_enabled, Some(true));
    assert!(report.devices.is_empty(), "확인 전에는 보이지 않는다");
}

#[test]
fn tailnet_failure_sets_the_provider_state() {
    let (mut session, _) = Session::start(&[], &options(true, false), 0);
    session.handle(Event::Tailnet(Err(TailscaleError::NotRunning(
        "Stopped".to_string(),
    ))));
    assert_eq!(
        session.report(false).tailnet.provider,
        ProviderState::NotRunning {
            detail: "Stopped".to_string()
        }
    );
}

#[test]
fn early_mdns_result_waits_for_tailnet_so_self_can_be_excluded() {
    let (mut session, _) = Session::start(&[], &options(true, true), 0);
    let own = MdnsHost {
        name: Some("My Mac".to_string()),
        os: None,
        address: address("https://my-mac.tail1234.ts.net:7443"),
    };
    let lan = MdnsHost {
        name: Some("WINBOX".to_string()),
        os: None,
        address: address("http://192.168.0.10:7444"),
    };
    assert!(session.handle(Event::Mdns(Ok(vec![own, lan]))).is_empty());
    let actions = session.handle(Event::Tailnet(Ok(snapshot_with(&[]))));
    assert_eq!(
        actions,
        vec![Action::Probe(address("http://192.168.0.10:7444"))]
    );
}

#[test]
fn mdns_failure_is_reported_without_stopping_discovery() {
    let (mut session, _) = Session::start(&[], &options(false, true), 0);
    if cfg!(target_os = "android") {
        return;
    }
    session.handle(Event::Mdns(Err(MdnsError::Daemon("no socket".to_string()))));
    assert!(matches!(
        session.report(false).mdns,
        ProviderState::Error { .. }
    ));
}

#[test]
fn peers_are_asked_only_when_tailscale_is_unavailable() {
    let (mut session, _) = Session::start(&[saved(DESK)], &options(true, false), 0);
    session.handle(Event::Tailnet(Ok(snapshot_with(&["desk"]))));
    let actions = session.handle(probed(DESK, host()));
    assert_eq!(actions, vec![Action::RefreshPaths]);
}

#[test]
fn peers_bootstrap_starts_once_a_saved_tailnet_host_is_online() {
    let (mut session, _) = Session::start(&[saved(DESK)], &options(true, false), 0);
    assert!(
        session
            .handle(Event::Tailnet(Err(TailscaleError::Unsupported)))
            .is_empty()
    );
    let actions = session.handle(probed(DESK, host()));
    assert_eq!(actions, vec![Action::FetchPeers(address(DESK))]);

    let rows = vec![PeerRow {
        id: "n3".to_string(),
        name: "WINBOX".to_string(),
        dns: "winbox.tail1234.ts.net".to_string(),
        os: "windows".to_string(),
        url: WINBOX.to_string(),
        device_type: Some("desktop".to_string()),
        available: true,
        viewing: false,
        latency_ms: None,
        network_path: None,
        last_seen: None,
    }];
    let actions = session.handle(Event::Peers {
        asked: address(DESK),
        result: Ok(rows),
    });
    assert_eq!(actions, vec![Action::Probe(address(WINBOX))]);
    assert!(session.handle(probed(WINBOX, host())).is_empty());
    assert_eq!(session.report(true).devices.len(), 2);
}

#[test]
fn failed_peers_request_moves_on_to_the_next_host_up_to_the_limit() {
    let origins: Vec<String> = (1..=5)
        .map(|index| format!("https://host{index}.tail1234.ts.net:7443"))
        .collect();
    let hosts: Vec<SavedHost> = origins.iter().map(|origin| saved(origin)).collect();
    let (mut session, _) = Session::start(&hosts, &options(false, false), 0);
    let mut asked = Vec::new();
    let mut actions = Vec::new();
    for origin in &origins {
        actions.extend(session.handle(probed(origin, host())));
    }
    while let Some(Action::FetchPeers(target)) = actions.pop() {
        asked.push(target.origin());
        actions.extend(session.handle(Event::Peers {
            asked: target,
            result: Err(ProbeError::Status(404)),
        }));
    }
    assert_eq!(asked, origins[..MAX_PEERS_ATTEMPTS].to_vec());
}

#[test]
fn paths_refresh_waits_for_probes_and_mdns() {
    let (mut session, _) = Session::start(&[], &options(true, true), 0);
    if cfg!(target_os = "android") {
        return;
    }
    session.handle(Event::Tailnet(Ok(snapshot_with(&["desk", "winbox"]))));
    assert!(session.handle(probed(DESK, host())).is_empty());
    assert!(
        session
            .handle(probed(WINBOX, ProbeOutcome::NotTailRemote))
            .is_empty(),
        "mDNS 가 아직 끝나지 않았다"
    );
    let actions = session.handle(Event::Mdns(Ok(Vec::new())));
    assert_eq!(actions, vec![Action::RefreshPaths]);

    let mut refreshed = snapshot_with(&["desk"]);
    refreshed.peers[0].cur_addr = Some("203.0.113.10:41641".to_string());
    assert!(
        session
            .handle(Event::PathsRefreshed(Ok(refreshed)))
            .is_empty()
    );
    let report = session.report(true);
    assert_eq!(report.devices.len(), 1);
    assert_eq!(report.devices[0].network_path.as_deref(), Some("direct"));
}

#[test]
fn paths_refresh_is_skipped_when_nothing_is_online() {
    let (mut session, _) = Session::start(&[], &options(true, false), 0);
    session.handle(Event::Tailnet(Ok(snapshot_with(&["desk"]))));
    assert!(
        session
            .handle(probed(DESK, ProbeOutcome::Unreachable))
            .is_empty()
    );
}
