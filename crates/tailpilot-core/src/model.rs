//! 첫 화면(UI)으로 넘어가는 타입.
//!
//! JSON 모양은 `docs/ARCHITECTURE.md` 6절의 TypeScript 형식과 같아야 한다.
//! 필드를 바꾸면 이 파일 아래의 JSON 테스트도 같이 고친다.

use serde::{Deserialize, Serialize};

use crate::address::HostKind;
use crate::contract;
use crate::tailscale::{TailnetSnapshot, TailscaleError};

/// 목록에 보이는 장치 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceStatus {
    Probing,
    Online,
    NeedsPairing,
    Offline,
}

/// 장치를 알게 된 경로. 선언 순서가 `Device.sources` 의 정렬 순서다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceSource {
    Tailscale,
    Peers,
    Mdns,
    Saved,
}

/// 목록의 장치 한 대.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// `origin` 과 같다.
    pub id: String,
    pub origin: String,
    pub kind: HostKind,
    /// 표시 이름: 별칭 > 호스트가 알려준 이름 > Tailscale HostName > `host_label`.
    pub name: String,
    pub alias: Option<String>,
    pub host_label: String,
    /// `macos` | `windows` | `linux`.
    pub os: Option<String>,
    /// `laptop` | `desktop`.
    pub device_type: Option<String>,
    pub status: DeviceStatus,
    /// 우리가 보낸 프로브의 왕복 시간.
    pub latency_ms: Option<u32>,
    /// `direct` | `relay:<지역>`.
    pub network_path: Option<String>,
    /// 호스트가 「이 기기가 보고 있다」고 답했는가.
    pub viewing: bool,
    /// RFC 3339. 오프라인일 때만 채운다.
    pub last_seen: Option<String>,
    pub sources: Vec<DeviceSource>,
    pub saved: bool,
}

/// 탐색 수단(Tailscale, mDNS)의 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ProviderState {
    Ok,
    Unsupported,
    NotInstalled,
    NotRunning { detail: String },
    Error { detail: String },
}

impl From<&TailscaleError> for ProviderState {
    fn from(error: &TailscaleError) -> Self {
        match error {
            TailscaleError::Unsupported => ProviderState::Unsupported,
            TailscaleError::NotInstalled => ProviderState::NotInstalled,
            TailscaleError::NotRunning(state) => ProviderState::NotRunning {
                detail: state.clone(),
            },
            TailscaleError::Timeout | TailscaleError::Failed(_) | TailscaleError::Parse(_) => {
                ProviderState::Error {
                    detail: error.to_string(),
                }
            }
        }
    }
}

/// 이 기기의 Tailscale 상태 요약.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TailnetInfo {
    pub provider: ProviderState,
    /// 예: `tail1234.ts.net`.
    pub suffix: Option<String>,
    /// 이 기기의 MagicDNS 전체 이름.
    pub self_name: Option<String>,
    pub https_enabled: Option<bool>,
}

impl TailnetInfo {
    /// 스냅숏을 얻기 전, 또는 얻지 못했을 때의 값.
    pub fn without_snapshot(provider: ProviderState) -> Self {
        Self {
            provider,
            suffix: None,
            self_name: None,
            https_enabled: None,
        }
    }

    /// 스냅숏에서 요약을 만든다.
    pub fn from_snapshot(snapshot: &TailnetSnapshot) -> Self {
        Self {
            provider: ProviderState::Ok,
            suffix: snapshot.magic_dns_suffix.clone(),
            self_name: snapshot.self_dns_name.clone(),
            https_enabled: Some(snapshot.https_enabled),
        }
    }
}

/// 탐색 한 번의 결과. 진행 중에도 같은 모양으로 여러 번 내보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryReport {
    pub devices: Vec<Device>,
    pub tailnet: TailnetInfo,
    pub mdns: ProviderState,
    pub complete: bool,
    /// unix ms.
    pub started_at: u64,
}

impl DiscoveryReport {
    /// 이 보고서가 Tailscale 의 답을 담고 있는가.
    ///
    /// 탐색은 Tailscale 결과를 받기 전에도 보고서를 내보내고, 그때의 tailnet 칸은 `ok` 자리표시에
    /// 값이 모두 비어 있다. 그 빈칸을 「이름이 없다」로 읽지 않으려고 구분한다.
    pub fn heard_from_tailscale(&self) -> bool {
        let tailnet = &self.tailnet;
        let has_answer = tailnet.self_name.is_some()
            || tailnet.suffix.is_some()
            || tailnet.https_enabled.is_some();
        self.complete || tailnet.provider != ProviderState::Ok || has_answer
    }
}

/// 호스트의 모니터 한 개.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: Option<f64>,
    pub primary: bool,
    pub is_virtual: bool,
}

/// 호스트 상세(`/api/status` 에서 쓰는 부분).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostDetails {
    pub name: String,
    pub platform: Option<String>,
    /// 호스트 버전(`update.current`).
    pub version: Option<String>,
    pub displays: Vec<DisplayInfo>,
    pub connections: u32,
    pub same_device: bool,
}

/// 운영체제 이름을 `macos` | `windows` | `linux` 로 맞춘다. 그 밖의 값은 `None`.
pub fn normalize_os(raw: &str) -> Option<String> {
    pick_known(raw, &contract::HOST_OS_NAMES)
}

/// 장치 종류를 `laptop` | `desktop` 으로 맞춘다. 그 밖의 값은 `None`.
pub fn normalize_device_type(raw: &str) -> Option<String> {
    pick_known(raw, &contract::DEVICE_TYPES)
}

fn pick_known(raw: &str, known: &[&str]) -> Option<String> {
    let lowered = raw.trim().to_ascii_lowercase();
    known.contains(&lowered.as_str()).then_some(lowered)
}

#[cfg(test)]
mod tests;
