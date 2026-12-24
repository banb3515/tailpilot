//! 셸(`src-tauri`)이 부르는 공개 API 를 바깥 크레이트의 눈으로 확인한다.
//!
//! 함수 모양은 `docs/ARCHITECTURE.md` 5절과 같아야 한다. 여기서 컴파일이 깨지면 셸과의 약속이 깨진 것이다.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tailpilot_core::address::{
    AddressError, HostAddress, HostKind, ParsedInput, Scheme, normalize_token, pairing_path,
    parse_host_input,
};
use tailpilot_core::discovery::{DiscoveryOptions, device_from_probe, discover};
use tailpilot_core::mdns::{self, MdnsError, MdnsHost};
use tailpilot_core::model::{DeviceStatus, DiscoveryReport, HostDetails, ProviderState};
use tailpilot_core::probe::{PeerRow, ProbeError, ProbeOutcome, Prober};
use tailpilot_core::store::{SavedHost, Store, StoreError};
use tailpilot_core::tailscale::{self, TailnetSnapshot, TailscaleError};
use tailpilot_core::{contract, normalize_os};

const USER_AGENT: &str = "TailPilot-test/0.0";

fn assert_send<T: Send>(_: &T) {}

#[test]
fn spec_signatures_are_kept() {
    let _: fn(&str, Option<&str>) -> Result<ParsedInput, AddressError> = parse_host_input;
    let _: fn(&str) -> Option<String> = normalize_token;
    let _: fn(&str) -> String = pairing_path;
    let _: fn(&str) -> Result<HostAddress, AddressError> = HostAddress::parse_origin;
    let _: fn(&HostAddress) -> String = HostAddress::origin;
    let _: fn(&HostAddress) -> HostKind = HostAddress::kind;
    let _: fn(&HostAddress) -> String = HostAddress::host_label;
    let _: fn(&HostAddress, &str) -> String = HostAddress::url;

    let _: fn(&[u8]) -> Result<TailnetSnapshot, TailscaleError> = tailscale::parse_status;
    let _: fn() -> Vec<PathBuf> = tailscale::candidate_paths;
    let _: fn(&str) -> Result<Prober, ProbeError> = Prober::new;

    let _: fn(PathBuf) -> Result<Store, StoreError> = Store::load;
    let _: fn(&Store) -> &[SavedHost] = Store::hosts;
    let _: for<'a> fn(&'a Store, &str) -> Option<&'a SavedHost> = Store::get;
    let _: fn(&mut Store, SavedHost) -> Result<(), StoreError> = Store::upsert;
    let _: fn(&mut Store, &str) -> Result<bool, StoreError> = Store::remove;
    let _: fn(&mut Store, &str, Option<String>) -> Result<bool, StoreError> = Store::set_alias;
    let _: fn(&mut Store, &str, u64) -> Result<bool, StoreError> = Store::touch_connected;
}

#[test]
fn async_entry_points_return_the_spec_types_and_are_send() {
    let prober = Prober::new(USER_AGENT).expect("조회기");
    let address = HostAddress::parse_origin("http://127.0.0.1:9").expect("주소");

    // 실행하지 않고 타입만 확인한다.
    let probing = prober.probe(&address);
    assert_send(&probing);
    let _: &dyn Future<Output = ProbeOutcome> = &probing;
    let details = prober.details(&address);
    assert_send(&details);
    let _: &dyn Future<Output = Result<HostDetails, ProbeError>> = &details;
    let peers = prober.peers(&address);
    assert_send(&peers);
    let _: &dyn Future<Output = Result<Vec<PeerRow>, ProbeError>> = &peers;

    let snapshot = tailscale::snapshot();
    assert_send(&snapshot);
    let _: &dyn Future<Output = Result<TailnetSnapshot, TailscaleError>> = &snapshot;
    let browsing = mdns::browse(Duration::from_millis(1));
    assert_send(&browsing);
    let _: &dyn Future<Output = Result<Vec<MdnsHost>, MdnsError>> = &browsing;
}

#[test]
fn contract_values_match_the_architecture_document() {
    assert_eq!(contract::TESTED_UPSTREAM, "v2.4.0");
    assert_eq!(contract::TAILNET_PORT, 7443);
    assert_eq!(contract::DIRECT_DEFAULT_PORT, 7444);
    assert_eq!(contract::DEVICE_PATH, "/api/device");
    assert_eq!(contract::STATUS_PATH, "/api/status");
    assert_eq!(contract::PEERS_PATH, "/api/peers");
    assert_eq!(contract::SERVICE_NAME, "tailremote");
    assert_eq!(contract::MDNS_SERVICE_TYPE, "_tailremote._tcp.local.");
    assert_eq!(contract::TOKEN_ALPHABET, "0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    assert_eq!(
        contract::SHIM_DOM_IDS,
        ["stage", "connection", "authForm", "softKeyboard", "screen"]
    );
    assert_eq!(contract::viewer_path(None), "/");
    assert_eq!(contract::viewer_path(Some("2")), "/display/2");
}

/// 주소를 직접 추가하는 흐름: 입력 해석 → 저장 → 장치 한 줄 → 첫 화면용 JSON.
#[test]
fn add_host_flow_works_end_to_end_without_network() {
    let parsed = parse_host_input("HTTP://192.168.0.10:7444/T/abc123", None).expect("입력 해석");
    assert_eq!(parsed.address.scheme, Scheme::Http);
    assert_eq!(parsed.address.kind(), HostKind::Direct);
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
    let token = parsed.token.as_deref().expect("토큰");
    assert_eq!(
        parsed.address.url(&pairing_path(token)),
        "http://192.168.0.10:7444/t/ABC123"
    );

    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(dir.path().join("hosts.json")).expect("불러오기");
    let saved = SavedHost {
        origin: parsed.address.origin(),
        alias: Some("거실 PC".to_string()),
        last_name: Some("WINBOX".to_string()),
        os: normalize_os("Windows"),
        device_type: None,
        added_manually: true,
        last_connected_at: None,
    };
    store.upsert(saved.clone()).expect("저장");
    assert!(
        store
            .touch_connected(&saved.origin, 1_800_000_000)
            .expect("시각")
    );

    let outcome = ProbeOutcome::NeedsPairing { latency_ms: 3 };
    let device = device_from_probe(&saved, outcome).expect("장치");
    assert_eq!(device.status, DeviceStatus::NeedsPairing);
    let json = serde_json::to_value(&device).expect("직렬화");
    assert_eq!(json["id"], "http://192.168.0.10:7444");
    assert_eq!(json["kind"], "direct");
    assert_eq!(json["name"], "거실 PC");
    assert_eq!(json["hostLabel"], "192.168.0.10:7444");
    assert_eq!(json["os"], "windows");
    assert_eq!(json["status"], "needsPairing");
    assert_eq!(json["sources"], serde_json::json!(["saved"]));
}

/// 셸은 탐색을 별도 작업으로 돌린다. 소유한 값을 옮겨 넣고 `tokio::spawn` 할 수 있어야 한다.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn discover_can_run_inside_a_spawned_task() {
    let updates: Arc<Mutex<Vec<DiscoveryReport>>> = Arc::default();
    let sink = Arc::clone(&updates);
    let task = tokio::spawn(async move {
        let prober = Prober::new(USER_AGENT).expect("조회기");
        let options = DiscoveryOptions {
            use_tailscale: false,
            use_mdns: false,
            ..DiscoveryOptions::default()
        };
        let on_update =
            move |report: &DiscoveryReport| sink.lock().expect("잠금").push(report.clone());
        discover(&[], &options, &prober, &on_update).await
    });
    let report = task.await.expect("작업");

    assert!(report.complete);
    assert!(report.devices.is_empty());
    assert_eq!(report.tailnet.provider, ProviderState::Unsupported);
    assert_eq!(report.mdns, ProviderState::Unsupported);
    let updates = updates.lock().expect("잠금");
    assert_eq!(updates.last(), Some(&report));
}
