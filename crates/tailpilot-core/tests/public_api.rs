//! 셸(`src-tauri`)이 부르는 공개 API 를 바깥 크레이트의 눈으로 확인한다.
//!
//! 함수 모양은 `docs/ARCHITECTURE.md` 5절과 같아야 한다. 여기서 컴파일이 깨지면 셸과의 약속이 깨진 것이다.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tailpilot_core::address::{
    AddressError, HostAddress, HostKind, ParsedInput, Scheme, normalize_token, pairing_path,
    parse_host_input,
};
use tailpilot_core::discovery::{
    DiscoveryOptions, device_from_probe, discover, discover_with_gate, known_device, known_suffix,
};
use tailpilot_core::local_host::{self, LocalHost, LocalHostError, LocalHostStatus};
use tailpilot_core::mdns::{self, MdnsError, MdnsHost};
use tailpilot_core::model::{DeviceStatus, DiscoveryReport, HostDetails, ProviderState};
use tailpilot_core::probe::{
    PeerRow, Preflight, ProbeError, ProbeOutcome, Prober, UnreachableCause,
};
use tailpilot_core::setup::{
    AppSettings, LanDiscovery, ONBOARDING_VERSION, SettingsStore, SettingsTarget, SetupInputs,
    SetupStatus, ViewerWindowMode, build_setup_status,
};
use tailpilot_core::store::{self, SavedHost, Store, StoreError};
use tailpilot_core::tailscale::{
    self, AndroidVpnFacts, PollDecision, PollGate, TailnetSnapshot, TailscaleControlError,
    TailscaleError, TailscalePhase, TailscaleStatus,
};
use tailpilot_core::{Platform, contract, normalize_os, text};

const USER_AGENT: &str = "TailPilot-test/0.0";

fn assert_send<T: Send>(_: &T) {}

/// 부르면 `T` 를 내는 `Send` 퓨처가 나오는지 타입만 확인한다. 넘겨받은 것을 부르지 않으므로
/// 퓨처가 만들어지지도 않는다. 시스템 상태를 바꾸는 함수의 모양을 안전하게 확인하는 데 쓴다.
fn assert_returns_send_future<T, F: Future<Output = T> + Send>(_: impl Fn() -> F) {}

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
    // 읽기만 하는 길. Android 의 홈 화면 위젯이 앱 없이 목록을 볼 때 쓴다.
    let _: fn(&Path) -> Result<Vec<SavedHost>, StoreError> = store::read_hosts;

    // 셸도 Viewer 페이지의 제목을 같은 함수로 다듬는다.
    let _: fn(&str, usize) -> Option<String> = text::clean_display_text;
    let _: usize = text::MAX_HOST_TEXT_CHARS;
}

#[test]
fn async_entry_points_return_the_spec_types_and_are_send() {
    let prober = Prober::new(USER_AGENT).expect("조회기");
    let address = HostAddress::parse_origin("http://127.0.0.1:9").expect("주소");

    // 실행하지 않고 타입만 확인한다.
    let probing = prober.probe(&address);
    assert_send(&probing);
    let _: &dyn Future<Output = ProbeOutcome> = &probing;
    let checking = prober.preflight(&address);
    assert_send(&checking);
    let _: &dyn Future<Output = Preflight> = &checking;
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

/// 연결 전 확인의 답. 셸은 이 갈래마다 다른 까닭을 고르고, 답을 복사해 가며 견준다(`connect.rs`).
/// 갈래가 늘면 여기서 컴파일이 깨진다. 그때는 셸이 새 갈래의 까닭도 정해야 한다.
#[test]
fn preflight_answers_are_the_ones_the_shell_chooses_a_reason_from() {
    fn is_reached(answer: Preflight) -> bool {
        match answer {
            Preflight::Ready | Preflight::NotTailRemote => true,
            Preflight::Unreachable(
                UnreachableCause::NameNotFound
                | UnreachableCause::NoAnswer
                | UnreachableCause::Other,
            ) => false,
        }
    }

    let silent = Preflight::Unreachable(UnreachableCause::NoAnswer);
    let copied = silent;
    assert_eq!(copied, silent);
    assert_ne!(silent, Preflight::Unreachable(UnreachableCause::Other));
    assert!(is_reached(Preflight::Ready));
    assert!(!is_reached(silent));
}

/// 10~12절에서 셸이 부르는 함수들. 여기서는 아무것도 실행하지 않는다.
#[test]
fn control_entry_points_keep_their_shapes_and_are_send() {
    let _: fn(AndroidVpnFacts) -> TailscaleStatus = tailscale::android_status;
    let _: fn(Platform) -> &'static str = tailscale::download_url;
    let _: fn(Platform) -> TailscaleStatus = TailscaleStatus::unknown;
    assert_returns_send_future::<TailscaleStatus, _>(tailscale::status);
    assert_returns_send_future::<TailscaleStatus, _>(tailscale::connect);
    assert_returns_send_future::<Result<TailscaleStatus, TailscaleControlError>, _>(|| {
        tailscale::switch_account("1a2b")
    });
    assert_returns_send_future::<Result<(), TailscaleControlError>, _>(tailscale::open_app);

    // 주기적인 읽기의 문지기. 셸이 하나를 들고 상태 줄과 탐색이 같이 쓴다.
    let gate = PollGate::new(Platform::Windows);
    assert_send(&gate);
    assert_returns_send_future::<TailscaleStatus, _>(|| gate.status());
    assert_returns_send_future::<Result<TailnetSnapshot, TailscaleError>, _>(|| gate.snapshot());
    let _: fn(&PollGate) = PollGate::reset;
    let _: fn(Option<bool>, bool, Option<Duration>) -> PollDecision = tailscale::poll_decision;
    let _: fn(Option<TailscaleStatus>) -> TailscaleStatus = tailscale::tray_closed_status;
    assert_eq!(
        tailscale::TRAY_CLOSED_READ_INTERVAL,
        Duration::from_secs(60)
    );
    let offered = tailscale::tray_closed_status(None);
    assert_eq!(offered.phase, TailscalePhase::Unreachable);
    assert!(offered.can_open_app);

    let _: fn(&str) -> Result<LocalHost, ProbeError> = LocalHost::new;
    let prober = Prober::new(USER_AGENT).expect("조회기");
    let host = LocalHost::new(USER_AGENT).expect("호스트 창구");
    assert_send(&host);
    assert_returns_send_future::<LocalHostStatus, _>(|| host.status(&prober, None));
    assert_returns_send_future::<LocalHostStatus, _>(|| {
        host.start(&prober, Some("desk.tail1234.ts.net"))
    });
    assert_returns_send_future::<Result<(), LocalHostError>, _>(|| host.open_window());

    let _: fn(PathBuf) -> Result<SettingsStore, StoreError> = SettingsStore::load;
    let _: fn(PathBuf) -> SettingsStore = SettingsStore::load_or_default;
    let _: fn(&SettingsStore) -> AppSettings = SettingsStore::settings;
    let _: fn(&mut SettingsStore, LanDiscovery) -> Result<(), StoreError> =
        SettingsStore::set_lan_discovery;
    let _: fn(&mut SettingsStore, ViewerWindowMode) -> Result<(), StoreError> =
        SettingsStore::set_viewer_window;
    let _: fn(&mut SettingsStore, bool) -> Result<(), StoreError> =
        SettingsStore::set_picture_in_picture;
    let _: fn(&mut SettingsStore, bool) -> Result<(), StoreError> =
        SettingsStore::set_swap_ctrl_cmd;
    let _: fn(&mut SettingsStore, bool) -> Result<(), StoreError> =
        SettingsStore::set_input_source_key;
    let _: fn(Platform) -> ViewerWindowMode = ViewerWindowMode::default_for;
    let _: fn(Platform) -> AppSettings = AppSettings::defaults_for;
    let _: fn(&mut SettingsStore) -> Result<(), StoreError> = SettingsStore::mark_onboarding_seen;
    let _: fn(&SetupInputs<'_>) -> SetupStatus = build_setup_status;
}

/// 안내 흐름: 설정 파일 → 같은 네트워크 검색 켜기 → 안내 항목 → 첫 화면용 JSON.
#[test]
fn setup_flow_works_end_to_end_without_network() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut settings = SettingsStore::load(dir.path().join("settings.json")).expect("불러오기");
    assert!(!settings.settings().lan_discovery.is_on());
    settings
        .set_lan_discovery(LanDiscovery::On)
        .expect("설정 저장");
    settings.mark_onboarding_seen().expect("설정 저장");
    // 원격 화면 창은 따로 고르지 않으면 이 플랫폼의 기본값으로 연다(데스크톱은 최대화한 창).
    assert_eq!(
        settings.settings().viewer_window,
        ViewerWindowMode::default_for(Platform::current())
    );
    assert_eq!(
        ViewerWindowMode::default_for(Platform::Macos),
        ViewerWindowMode::Maximized
    );
    assert_eq!(
        ViewerWindowMode::default_for(Platform::Windows),
        ViewerWindowMode::Maximized
    );
    settings
        .set_viewer_window(ViewerWindowMode::Fullscreen)
        .expect("설정 저장");
    // 작은 창(PIP)으로 남기기는 끄기 전까지 켜져 있다.
    assert!(settings.settings().picture_in_picture);
    settings.set_picture_in_picture(false).expect("설정 저장");
    // 키 설정 둘도 끄기 전까지 켜져 있다. 하나만 꺼 본다.
    assert!(settings.settings().swap_ctrl_cmd);
    assert!(settings.settings().input_source_key);
    settings.set_input_source_key(false).expect("설정 저장");
    assert!(settings.settings().lan_discovery.is_on());
    assert_eq!(
        settings.settings().onboarding_seen_version,
        ONBOARDING_VERSION
    );

    // Android: Tailscale 은 깔려 있지만 VPN 이 꺼져 있다.
    let tailscale_status = tailscale::android_status(AndroidVpnFacts {
        installed: true,
        vpn_active: false,
        vpn_looks_like_tailscale: false,
    });
    let setup = build_setup_status(&SetupInputs::from_report(
        Platform::Android,
        settings.settings(),
        &tailscale_status,
        None,
    ));
    assert_eq!(
        serde_json::to_value(&setup).expect("직렬화"),
        serde_json::json!({
            "platform": "android",
            "onboardingSeen": true,
            "lanDiscovery": "on",
            "viewerWindow": "fullscreen",
            "pictureInPicture": false,
            "swapCtrlCmd": true,
            "inputSourceKey": false,
            "items": [{ "id": "tailscale", "state": "needed" }]
        })
    );
    let status_json = serde_json::to_value(&tailscale_status).expect("직렬화");
    assert_eq!(status_json["phase"], "unknown");
    assert_eq!(status_json["canConnect"], true);
    assert_eq!(status_json["vpnActive"], false);

    let target: SettingsTarget = serde_json::from_value(serde_json::json!("vpn")).expect("해석");
    assert_eq!(target, SettingsTarget::Vpn);
}

#[test]
fn contract_values_match_the_architecture_document() {
    assert_eq!(contract::TESTED_UPSTREAM, "v2.5.0");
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
    assert_eq!(contract::local_host::LOOPBACK_PORT, 17581);
    assert_eq!(
        contract::local_host::MACOS_BUNDLE_ID,
        "com.reddawn.tailremote"
    );
    assert_eq!(
        contract::local_host::WINDOWS_REGISTRY_KEY,
        r"Software\TailRemote"
    );
    assert_eq!(contract::local_host::CLI_START, "start");
    assert_eq!(
        local_host::ADMIN_APPROVAL_CANCELLED,
        "Administrator approval was cancelled."
    );
}

/// 11절: 떠 있는 호스트의 준비 상태를 실제로 읽었는지가 첫 화면용 JSON 에 실린다.
/// 첫 화면은 이 값으로 「준비됨」과 「실행 중」을 가른다.
#[test]
fn local_host_status_says_whether_readiness_was_checked() {
    let json = serde_json::json!({
        "phase": "running",
        "version": "2.4.0",
        "issues": [],
        "readinessChecked": false,
        "needsAdminApproval": false,
        "downloadUrl": "https://github.com/LewisOrton/tailremote/releases/latest"
    });
    let status: LocalHostStatus = serde_json::from_value(json.clone()).expect("해석");
    assert!(!status.readiness_checked);
    assert_eq!(serde_json::to_value(&status).expect("직렬화"), json);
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

/// 셸은 문지기를 앱 상태에 두고 탐색에 빌려준다. Tailscale 을 쓰지 않는 탐색이라 아무것도 실행하지 않는다.
#[tokio::test]
async fn gated_discover_can_run_inside_a_spawned_task() {
    let gate = Arc::new(PollGate::new(Platform::Windows));
    let lent = Arc::clone(&gate);
    let task = tokio::spawn(async move {
        let prober = Prober::new(USER_AGENT).expect("조회기");
        let options = DiscoveryOptions {
            use_tailscale: false,
            use_mdns: false,
            ..DiscoveryOptions::default()
        };
        discover_with_gate(&[], &options, &prober, &lent, &|_| {}).await
    });
    let report = task.await.expect("작업");

    assert!(report.complete);
    assert_eq!(report.tailnet.provider, ProviderState::Unsupported);
    // 진행 중인 보고서가 없으면 아는 장치도, 접미사도 없다.
    assert_eq!(
        known_device(None, Some(&report), "https://desk.tail1234.ts.net:7443"),
        None
    );
    assert_eq!(known_suffix(Some(&report), None), None);
}
