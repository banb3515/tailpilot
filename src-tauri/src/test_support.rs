//! 여러 테스트가 같이 쓰는 준비물. 실제 앱 데이터 폴더나 네트워크는 건드리지 않는다.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tailpilot_core::address::HostAddress;
use tailpilot_core::local_host::LocalHost;
use tailpilot_core::model::{
    Device, DeviceSource, DeviceStatus, DiscoveryReport, ProviderState, TailnetInfo,
};
use tailpilot_core::probe::Prober;
use tailpilot_core::setup::SettingsStore;
use tailpilot_core::store::Store;

use crate::state::AppState;

const USER_AGENT: &str = "TailPilot-test/0.0";
const HOSTS_FILE: &str = "hosts.json";
const SETTINGS_FILE: &str = "settings.json";

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

/// 의존성을 늘리지 않으려고 둔 최소한의 임시 폴더. 버려질 때 지워진다.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "tailpilot-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("임시 폴더");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // 정리 실패는 테스트 결과와 무관하다.
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// 임시 폴더에 저장소를 둔 앱 상태. 폴더는 `dir` 이 버려질 때 지워진다.
pub struct TestApp {
    dir: TempDir,
    pub state: AppState,
}

impl TestApp {
    pub fn new() -> Self {
        let dir = TempDir::new();
        let store = Store::load(dir.path().join(HOSTS_FILE)).expect("호스트 저장소");
        let settings = SettingsStore::load(dir.path().join(SETTINGS_FILE)).expect("설정");
        let prober = Prober::new(USER_AGENT).expect("조회기");
        let local_host = LocalHost::new(USER_AGENT).expect("호스트 창구");
        Self {
            state: AppState::new(store, settings, prober, local_host),
            dir,
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.dir.path().join(SETTINGS_FILE)
    }
}

/// 목록의 장치 한 대. 알게 된 경로만 다르게 준다.
pub fn device(origin: &str, sources: Vec<DeviceSource>) -> Device {
    let addr = HostAddress::parse_origin(origin).expect("주소");
    Device {
        id: origin.to_string(),
        origin: origin.to_string(),
        kind: addr.kind(),
        name: addr.host_label(),
        alias: None,
        host_label: addr.host_label(),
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

/// Tailscale 의 답을 아직 담지 않은 보고서. `mdns` 는 그 검색의 상태다.
pub fn report(devices: Vec<Device>, mdns: ProviderState, complete: bool) -> DiscoveryReport {
    DiscoveryReport {
        devices,
        tailnet: TailnetInfo::without_snapshot(ProviderState::Ok),
        mdns,
        complete,
        started_at: 0,
    }
}
