//! 탐색 실행부 테스트. 입출력을 가짜로 바꿔서 순서와 결과를 확인한다.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::*;
use crate::model::{Device, DeviceSource, DeviceStatus, ProviderState};
use crate::tailscale::parse_status;
use crate::test_support::{MockHost, MockResponse, closed_port_address};

const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/tailscale_status.json");
const DESK: &str = "https://desk.tail1234.ts.net:7443";
const WINBOX: &str = "https://winbox.tail1234.ts.net:7443";
const TUX: &str = "https://tux.tail1234.ts.net:7443";
const FRIEND: &str = "https://friend-pc.tail5678.ts.net:7443";
const OWN: &str = "https://my-mac.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";
const STARTED_AT: u64 = 1_800_000_000_000;

/// 대본대로 답하는 가짜 입출력.
struct FakeBackend {
    tailnet_results: Mutex<VecDeque<Result<TailnetSnapshot, TailscaleError>>>,
    tailnet_delay: Duration,
    mdns_result: Result<Vec<MdnsHost>, MdnsError>,
    mdns_delay: Duration,
    probe_outcomes: HashMap<String, ProbeOutcome>,
    probe_delay: Duration,
    peers_results: HashMap<String, Result<Vec<PeerRow>, ProbeError>>,
    probed: Mutex<Vec<String>>,
    peers_asked: Mutex<Vec<String>>,
    tailnet_calls: AtomicUsize,
    active_probes: AtomicUsize,
    max_active_probes: AtomicUsize,
}

impl FakeBackend {
    fn new() -> Self {
        Self {
            tailnet_results: Mutex::new(VecDeque::new()),
            tailnet_delay: Duration::from_millis(50),
            mdns_result: Ok(Vec::new()),
            mdns_delay: Duration::from_millis(200),
            probe_outcomes: HashMap::new(),
            probe_delay: Duration::from_millis(10),
            peers_results: HashMap::new(),
            probed: Mutex::new(Vec::new()),
            peers_asked: Mutex::new(Vec::new()),
            tailnet_calls: AtomicUsize::new(0),
            active_probes: AtomicUsize::new(0),
            max_active_probes: AtomicUsize::new(0),
        }
    }

    fn with_tailnet(self, result: Result<TailnetSnapshot, TailscaleError>) -> Self {
        self.tailnet_results.lock().expect("잠금").push_back(result);
        self
    }

    fn with_probe(mut self, origin: &str, outcome: ProbeOutcome) -> Self {
        self.probe_outcomes.insert(origin.to_string(), outcome);
        self
    }

    fn with_peers(mut self, origin: &str, result: Result<Vec<PeerRow>, ProbeError>) -> Self {
        self.peers_results.insert(origin.to_string(), result);
        self
    }

    fn probed(&self) -> Vec<String> {
        let mut origins = self.probed.lock().expect("잠금").clone();
        origins.sort();
        origins
    }

    fn peers_asked(&self) -> Vec<String> {
        self.peers_asked.lock().expect("잠금").clone()
    }
}

impl Backend for FakeBackend {
    async fn tailnet(&self) -> Result<TailnetSnapshot, TailscaleError> {
        tokio::time::sleep(self.tailnet_delay).await;
        self.tailnet_calls.fetch_add(1, Ordering::SeqCst);
        self.tailnet_results
            .lock()
            .expect("잠금")
            .pop_front()
            .unwrap_or_else(|| Err(TailscaleError::Failed("대본에 없는 호출".to_string())))
    }

    async fn mdns(&self, _duration: Duration) -> Result<Vec<MdnsHost>, MdnsError> {
        tokio::time::sleep(self.mdns_delay).await;
        self.mdns_result.clone()
    }

    async fn probe(&self, address: &HostAddress) -> ProbeOutcome {
        let active = self.active_probes.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active_probes.fetch_max(active, Ordering::SeqCst);
        tokio::time::sleep(self.probe_delay).await;
        self.active_probes.fetch_sub(1, Ordering::SeqCst);
        let origin = address.origin();
        self.probed.lock().expect("잠금").push(origin.clone());
        self.probe_outcomes
            .get(&origin)
            .cloned()
            .unwrap_or(ProbeOutcome::Unreachable)
    }

    async fn peers(&self, address: &HostAddress) -> Result<Vec<PeerRow>, ProbeError> {
        let origin = address.origin();
        self.peers_asked.lock().expect("잠금").push(origin.clone());
        self.peers_results
            .get(&origin)
            .cloned()
            .unwrap_or(Err(ProbeError::Status(404)))
    }
}

fn fixture() -> TailnetSnapshot {
    parse_status(FIXTURE).expect("fixture 해석")
}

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

fn host(name: &str) -> ProbeOutcome {
    ProbeOutcome::Host {
        name: name.to_string(),
        device_type: Some("desktop".to_string()),
        viewing: false,
        latency_ms: 15,
    }
}

fn peer_row(url: &str, name: &str, available: bool) -> PeerRow {
    PeerRow {
        id: name.to_string(),
        name: name.to_string(),
        dns: String::new(),
        os: "windows".to_string(),
        url: url.to_string(),
        device_type: Some("desktop".to_string()),
        available,
        viewing: false,
        latency_ms: None,
        network_path: None,
        last_seen: None,
    }
}

fn mdns_host(origin: &str, name: &str) -> MdnsHost {
    MdnsHost {
        name: Some(name.to_string()),
        os: None,
        address: HostAddress::parse_origin(origin).expect("origin"),
    }
}

fn device<'a>(report: &'a DiscoveryReport, origin: &str) -> &'a Device {
    report
        .devices
        .iter()
        .find(|device| device.origin == origin)
        .unwrap_or_else(|| panic!("{origin} 이 목록에 없다: {:?}", report.devices))
}

/// 탐색을 돌리고 마지막 보고서와 그동안 나간 보고서를 모두 돌려준다.
async fn run_collecting(
    backend: &FakeBackend,
    saved_hosts: &[SavedHost],
    options: &DiscoveryOptions,
) -> (DiscoveryReport, Vec<DiscoveryReport>) {
    let updates: Mutex<Vec<DiscoveryReport>> = Mutex::new(Vec::new());
    let on_update = |report: &DiscoveryReport| updates.lock().expect("잠금").push(report.clone());
    let report = run(backend, saved_hosts, options, STARTED_AT, &on_update).await;
    (report, updates.into_inner().expect("잠금"))
}

#[tokio::test(start_paused = true)]
async fn saved_hosts_go_out_first_as_probing() {
    let backend = FakeBackend::new()
        .with_probe(DESK, host("Desk"))
        .with_probe(LAN, ProbeOutcome::NeedsPairing { latency_ms: 4 });
    let hosts = [saved(DESK), saved(LAN)];
    let (report, updates) = run_collecting(&backend, &hosts, &options(false, false)).await;

    let first = &updates[0];
    assert!(!first.complete);
    assert_eq!(first.devices.len(), 2);
    assert!(
        first
            .devices
            .iter()
            .all(|d| d.status == DeviceStatus::Probing)
    );

    assert!(report.complete);
    assert_eq!(report.started_at, STARTED_AT);
    assert_eq!(device(&report, DESK).status, DeviceStatus::Online);
    assert_eq!(device(&report, LAN).status, DeviceStatus::NeedsPairing);
    assert_eq!(updates.last(), Some(&report));
}

#[tokio::test(start_paused = true)]
async fn nothing_to_do_still_ends_with_a_complete_report() {
    let backend = FakeBackend::new();
    let (report, updates) = run_collecting(&backend, &[], &options(false, false)).await;
    assert!(report.complete);
    assert!(report.devices.is_empty());
    assert_eq!(report.tailnet.provider, ProviderState::Unsupported);
    assert_eq!(report.mdns, ProviderState::Unsupported);
    assert_eq!(updates.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn tailscale_peers_are_filtered_probed_and_merged() {
    let backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_tailnet(Ok(fixture()))
        .with_probe(DESK, host("Desk"))
        .with_probe(WINBOX, ProbeOutcome::NotTailRemote);
    let (report, _) = run_collecting(&backend, &[saved(TUX)], &options(true, false)).await;

    // 휴대폰, 만료 노드, Mullvad, 자기 자신, 오프라인 피어는 프로브하지 않는다. 저장된 호스트는 한다.
    assert_eq!(backend.probed(), vec![DESK, FRIEND, TUX, WINBOX]);
    assert_eq!(report.devices.len(), 2, "{:?}", report.devices);

    let desk = device(&report, DESK);
    assert_eq!(desk.status, DeviceStatus::Online);
    assert_eq!(desk.name, "Desk");
    assert_eq!(desk.os.as_deref(), Some("macos"));
    assert_eq!(desk.device_type.as_deref(), Some("desktop"));
    assert_eq!(desk.latency_ms, Some(15));
    assert_eq!(desk.network_path.as_deref(), Some("direct"));
    assert_eq!(desk.sources, vec![DeviceSource::Tailscale]);
    assert!(!desk.saved);

    let tux = device(&report, TUX);
    assert_eq!(tux.status, DeviceStatus::Offline);
    assert_eq!(tux.last_seen.as_deref(), Some("2026-12-20T10:00:00Z"));
    assert_eq!(tux.os.as_deref(), Some("linux"));
    assert_eq!(tux.name, "tux");
    assert_eq!(
        tux.sources,
        vec![DeviceSource::Tailscale, DeviceSource::Saved]
    );

    assert_eq!(report.tailnet.provider, ProviderState::Ok);
    assert_eq!(report.tailnet.suffix.as_deref(), Some("tail1234.ts.net"));
    assert_eq!(
        report.tailnet.self_name.as_deref(),
        Some("my-mac.tail1234.ts.net")
    );
    assert_eq!(report.tailnet.https_enabled, Some(true));
    assert_eq!(report.devices[0].origin, DESK, "온라인이 먼저 온다");
}

#[tokio::test(start_paused = true)]
async fn network_paths_are_read_again_after_the_probes() {
    let mut warmed_up = fixture();
    for peer in &mut warmed_up.peers {
        if peer.dns_name.starts_with("winbox.") {
            peer.cur_addr = Some("203.0.113.20:41641".to_string());
        }
    }
    let backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_tailnet(Ok(warmed_up))
        .with_probe(WINBOX, host("WINBOX"));
    let (report, updates) = run_collecting(&backend, &[], &options(true, false)).await;

    assert_eq!(backend.tailnet_calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        device(&report, WINBOX).network_path.as_deref(),
        Some("direct")
    );
    let before_refresh = updates
        .iter()
        .find(|update| update.devices.iter().any(|d| d.origin == WINBOX))
        .expect("WINBOX 가 처음 보인 보고서");
    assert_eq!(
        device(before_refresh, WINBOX).network_path.as_deref(),
        Some("relay:tok")
    );
}

#[tokio::test(start_paused = true)]
async fn failed_path_refresh_keeps_the_first_values() {
    let backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_probe(DESK, host("Desk"));
    let (report, _) = run_collecting(&backend, &[], &options(true, false)).await;
    assert_eq!(backend.tailnet_calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        device(&report, DESK).network_path.as_deref(),
        Some("direct")
    );
    assert_eq!(report.tailnet.provider, ProviderState::Ok);
}

#[tokio::test(start_paused = true)]
async fn mdns_hosts_merge_with_tailscale_and_self_is_excluded() {
    if cfg!(target_os = "android") {
        return;
    }
    let mut backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_tailnet(Ok(fixture()))
        .with_probe(DESK, host("Desk"))
        .with_probe(OWN, host("My Mac"))
        .with_probe(LAN, ProbeOutcome::NeedsPairing { latency_ms: 2 });
    backend.mdns_result = Ok(vec![
        mdns_host(DESK, "Desk"),
        mdns_host(OWN, "My Mac"),
        mdns_host(LAN, "WINBOX LAN"),
    ]);
    // mDNS 가 Tailscale 보다 먼저 끝나도 자기 자신을 가려내야 한다.
    backend.mdns_delay = Duration::from_millis(5);
    backend.tailnet_delay = Duration::from_millis(300);
    let (report, _) = run_collecting(&backend, &[], &options(true, true)).await;

    assert!(!backend.probed().contains(&OWN.to_string()));
    assert_eq!(report.devices.len(), 2, "{:?}", report.devices);
    assert_eq!(
        device(&report, DESK).sources,
        vec![DeviceSource::Tailscale, DeviceSource::Mdns]
    );
    let lan = device(&report, LAN);
    assert_eq!(lan.status, DeviceStatus::NeedsPairing);
    assert_eq!(lan.name, "WINBOX LAN");
    assert_eq!(lan.sources, vec![DeviceSource::Mdns]);
    assert_eq!(report.mdns, ProviderState::Ok);
    assert_eq!(
        backend
            .probed()
            .iter()
            .filter(|origin| *origin == DESK)
            .count(),
        1,
        "같은 주소는 한 번만 프로브한다"
    );
}

#[tokio::test(start_paused = true)]
async fn peers_bootstrap_replaces_tailscale_when_it_is_unsupported() {
    let rows = vec![
        peer_row(WINBOX, "WINBOX", true),
        peer_row(TUX, "tux", false),
        peer_row(DESK, "Desk", true),
    ];
    let backend = FakeBackend::new()
        .with_tailnet(Err(TailscaleError::Unsupported))
        .with_probe(DESK, host("Desk"))
        .with_probe(WINBOX, host("WINBOX"))
        .with_peers(DESK, Ok(rows));
    let hosts = [saved(LAN), saved(DESK)];
    let (report, _) = run_collecting(&backend, &hosts, &options(true, false)).await;

    assert_eq!(backend.peers_asked(), vec![DESK]);
    assert_eq!(backend.probed(), vec![LAN, DESK, WINBOX]);
    assert_eq!(backend.tailnet_calls.load(Ordering::SeqCst), 1);
    assert_eq!(report.tailnet.provider, ProviderState::Unsupported);

    let winbox = device(&report, WINBOX);
    assert_eq!(winbox.status, DeviceStatus::Online);
    assert_eq!(winbox.sources, vec![DeviceSource::Peers]);
    assert_eq!(winbox.os.as_deref(), Some("windows"));
    assert_eq!(device(&report, DESK).sources, vec![DeviceSource::Saved]);
    assert_eq!(device(&report, LAN).status, DeviceStatus::Offline);
    assert_eq!(
        report.devices.len(),
        3,
        "꺼져 있는 tux 는 저장된 호스트가 아니라서 빠진다"
    );
}

#[tokio::test(start_paused = true)]
async fn peers_bootstrap_also_runs_when_tailscale_is_turned_off() {
    let backend = FakeBackend::new()
        .with_probe(DESK, host("Desk"))
        .with_probe(WINBOX, host("WINBOX"))
        .with_peers(DESK, Ok(vec![peer_row(WINBOX, "WINBOX", true)]));
    let (report, _) = run_collecting(&backend, &[saved(DESK)], &options(false, false)).await;
    assert_eq!(backend.tailnet_calls.load(Ordering::SeqCst), 0);
    assert_eq!(backend.peers_asked(), vec![DESK]);
    assert_eq!(report.devices.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn peers_bootstrap_tries_the_next_online_host_after_a_failure() {
    let backend = FakeBackend::new()
        .with_tailnet(Err(TailscaleError::NotInstalled))
        .with_probe(DESK, host("Desk"))
        .with_probe(TUX, host("tux"))
        .with_probe(WINBOX, host("WINBOX"))
        .with_peers(TUX, Ok(vec![peer_row(WINBOX, "WINBOX", true)]));
    let hosts = [saved(DESK), saved(TUX)];
    let (report, _) = run_collecting(&backend, &hosts, &options(true, false)).await;

    assert_eq!(backend.peers_asked(), vec![DESK, TUX]);
    assert_eq!(device(&report, WINBOX).status, DeviceStatus::Online);
    assert_eq!(report.tailnet.provider, ProviderState::NotInstalled);
}

#[tokio::test(start_paused = true)]
async fn peers_are_not_asked_when_tailscale_works() {
    let backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_tailnet(Ok(fixture()))
        .with_probe(DESK, host("Desk"));
    run_collecting(&backend, &[saved(DESK)], &options(true, false)).await;
    assert!(backend.peers_asked().is_empty());
}

#[tokio::test(start_paused = true)]
async fn provider_failures_do_not_hide_saved_hosts() {
    if cfg!(target_os = "android") {
        return;
    }
    let mut backend = FakeBackend::new()
        .with_tailnet(Err(TailscaleError::NotRunning("Stopped".to_string())))
        .with_probe(LAN, host("WINBOX"));
    backend.mdns_result = Err(MdnsError::Daemon("소켓을 열 수 없음".to_string()));
    let (report, _) = run_collecting(&backend, &[saved(LAN)], &options(true, true)).await;

    assert_eq!(device(&report, LAN).status, DeviceStatus::Online);
    assert_eq!(
        report.tailnet.provider,
        ProviderState::NotRunning {
            detail: "Stopped".to_string()
        }
    );
    assert!(matches!(report.mdns, ProviderState::Error { .. }));
    assert!(report.complete);
}

#[tokio::test(start_paused = true)]
async fn probe_concurrency_is_bounded() {
    const HOSTS: usize = 40;
    const LIMIT: usize = 4;
    let hosts: Vec<SavedHost> = (1..=HOSTS)
        .map(|index| saved(&format!("http://192.168.0.{index}:7444")))
        .collect();
    let backend = FakeBackend::new();
    let options = DiscoveryOptions {
        concurrency: LIMIT,
        ..options(false, false)
    };
    let (report, _) = run_collecting(&backend, &hosts, &options).await;

    assert_eq!(backend.probed().len(), HOSTS);
    assert_eq!(backend.max_active_probes.load(Ordering::SeqCst), LIMIT);
    assert!(
        report
            .devices
            .iter()
            .all(|d| d.status == DeviceStatus::Offline)
    );
}

#[tokio::test(start_paused = true)]
async fn zero_concurrency_is_treated_as_one() {
    let backend = FakeBackend::new();
    let options = DiscoveryOptions {
        concurrency: 0,
        ..options(false, false)
    };
    let hosts = [saved(DESK), saved(LAN)];
    let (report, _) = run_collecting(&backend, &hosts, &options).await;
    assert!(report.complete);
    assert_eq!(backend.max_active_probes.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn updates_are_sorted_distinct_and_only_the_last_is_complete() {
    let backend = FakeBackend::new()
        .with_tailnet(Ok(fixture()))
        .with_tailnet(Ok(fixture()))
        .with_probe(DESK, host("Desk"))
        .with_probe(WINBOX, host("WINBOX"))
        .with_probe(LAN, ProbeOutcome::NeedsPairing { latency_ms: 1 });
    let hosts = [saved(TUX), saved(LAN)];
    let (report, updates) = run_collecting(&backend, &hosts, &options(true, false)).await;

    assert!(
        updates.len() >= 3,
        "진행 중에도 알려야 한다: {}",
        updates.len()
    );
    for pair in updates.windows(2) {
        assert_ne!(pair[0], pair[1], "바뀐 것이 없으면 알리지 않는다");
    }
    for update in &updates {
        let mut sorted = update.devices.clone();
        sort_devices(&mut sorted);
        assert_eq!(update.devices, sorted);
        assert_eq!(update.started_at, STARTED_AT);
        for device in &update.devices {
            assert_eq!(device.id, device.origin);
        }
    }
    let (last, earlier) = updates.split_last().expect("보고서");
    assert!(last.complete);
    assert!(earlier.iter().all(|update| !update.complete));
    assert_eq!(last, &report);
    let statuses: Vec<DeviceStatus> = report.devices.iter().map(|d| d.status).collect();
    assert_eq!(
        statuses,
        vec![
            DeviceStatus::Online,
            DeviceStatus::Online,
            DeviceStatus::NeedsPairing,
            DeviceStatus::Offline
        ]
    );
}

fn assert_send<T: Send>(_: &T) {}

#[test]
fn discover_future_can_move_between_threads() {
    let prober = Prober::new("TailPilot-test/0.0").expect("조회기");
    let options = DiscoveryOptions::default();
    let on_update = |_: &DiscoveryReport| {};
    let future = discover(&[], &options, &prober, &on_update);
    assert_send(&future);
}

#[test]
fn default_options_follow_the_spec() {
    let options = DiscoveryOptions::default();
    assert!(options.use_tailscale);
    assert!(options.use_mdns);
    assert_eq!(options.concurrency, 16);
}

/// 실제 `Prober` 와 가짜 HTTP 호스트로 `discover` 의 배선을 확인한다.
#[tokio::test]
async fn discover_probes_saved_hosts_over_http() {
    let body = json!({ "service": "tailremote", "name": "Mock Desk", "deviceType": "laptop" });
    let mock = MockHost::start(vec![("/api/device", MockResponse::json(200, body))]).await;
    let pairing = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(401, json!({ "authRequired": true })),
    )])
    .await;
    let closed = closed_port_address().await;
    let hosts = [
        saved(&mock.address().origin()),
        saved(&pairing.address().origin()),
        saved(&closed.origin()),
    ];
    let prober = Prober::new("TailPilot-test/0.0").expect("조회기");
    let updates: Mutex<Vec<DiscoveryReport>> = Mutex::new(Vec::new());
    let on_update = |report: &DiscoveryReport| updates.lock().expect("잠금").push(report.clone());

    let report = discover(&hosts, &options(false, false), &prober, &on_update).await;

    let online = device(&report, &mock.address().origin());
    assert_eq!(online.status, DeviceStatus::Online);
    assert_eq!(online.name, "Mock Desk");
    assert_eq!(online.device_type.as_deref(), Some("laptop"));
    assert!(online.latency_ms.is_some());
    assert_eq!(
        device(&report, &pairing.address().origin()).status,
        DeviceStatus::NeedsPairing
    );
    assert_eq!(
        device(&report, &closed.origin()).status,
        DeviceStatus::Offline
    );
    assert!(report.complete);
    assert!(report.started_at > 0);
    assert!(updates.lock().expect("잠금").len() >= 2);
}
