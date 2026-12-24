//! 첫 화면으로 넘어가는 Tailscale 상태.
//!
//! JSON 모양은 `docs/ARCHITECTURE.md` 10절의 TypeScript 형식과 같아야 한다.

use serde::{Deserialize, Serialize};

use crate::platform::Platform;

/// 설치 안내 주소: 플랫폼을 고르는 공통 페이지.
const DOWNLOAD_URL: &str = "https://tailscale.com/download";
const DOWNLOAD_URL_MACOS: &str = "https://tailscale.com/download/mac";
const DOWNLOAD_URL_WINDOWS: &str = "https://tailscale.com/download/windows";
const DOWNLOAD_URL_ANDROID: &str =
    "https://play.google.com/store/apps/details?id=com.tailscale.ipn";
/// 계정 전환을 보여 주는 최소 계정 수.
const MIN_ACCOUNTS_TO_SWITCH: usize = 2;

/// 이 기기의 Tailscale 이 어떤 단계에 있는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TailscalePhase {
    /// 연결됨.
    Running,
    /// 연결 중이거나 상태를 읽는 중.
    Starting,
    /// 로그인돼 있지만 꺼져 있다. 「연결」을 낼 수 있다.
    Stopped,
    /// 로그인이 필요하다. Tailscale 앱에서 한다.
    NeedsLogin,
    /// tailnet 관리자의 기기 승인을 기다린다.
    NeedsApproval,
    /// 설치돼 있지만 Tailscale 앱·서비스가 떠 있지 않다.
    Unreachable,
    NotInstalled,
    /// 이 사용자는 상태만 읽을 수 있다.
    AccessDenied,
    /// Windows: 다른 사용자가 쓰는 중이다.
    InUseOtherUser,
    /// Android: 다른 앱의 상태를 읽을 수 없어 VPN 여부로만 짐작한다.
    Unknown,
    Error,
}

impl TailscalePhase {
    /// Tailscale 백엔드가 상태를 알려 준 단계인가. 계정 전환은 이때만 낸다.
    pub(crate) const fn backend_answered(self) -> bool {
        matches!(
            self,
            Self::Running | Self::Starting | Self::Stopped | Self::NeedsLogin | Self::NeedsApproval
        )
    }
}

/// Tailscale 계정(프로필) 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleAccount {
    /// `tailscale switch` 에 넘기는 값.
    pub id: String,
    /// 별명이 계정과 다르면 별명, 아니면 계정.
    pub label: String,
    /// tailnet 이름.
    pub detail: Option<String>,
    pub current: bool,
}

/// 이 기기의 Tailscale 상태와 지금 할 수 있는 일.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleStatus {
    pub phase: TailscalePhase,
    /// Tailscale 이 준 설명(있을 때만).
    pub detail: Option<String>,
    /// 현재 tailnet 이름.
    pub tailnet: Option<String>,
    /// `needsLogin` 일 때의 https 로그인 주소.
    pub auth_url: Option<String>,
    /// 읽지 못하면 비어 있다.
    pub accounts: Vec<TailscaleAccount>,
    pub installed: bool,
    pub can_connect: bool,
    pub can_switch: bool,
    pub can_open_app: bool,
    /// Android 전용: VPN 이 켜져 있는가.
    pub vpn_active: Option<bool>,
    /// Android 전용: 그 VPN 이 Tailscale 로 보이는가.
    pub vpn_looks_like_tailscale: Option<bool>,
    /// 설치 안내 주소(https).
    pub download_url: String,
}

/// 데스크톱에서 상태를 만들 때 넣는 재료.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusParts {
    pub(crate) platform: Platform,
    pub(crate) phase: TailscalePhase,
    pub(crate) detail: Option<String>,
    pub(crate) tailnet: Option<String>,
    pub(crate) auth_url: Option<String>,
    pub(crate) accounts: Vec<TailscaleAccount>,
    /// 열 수 있는 Tailscale 앱(메뉴 막대·트레이 앱)이 있는가.
    pub(crate) app_available: bool,
}

impl TailscaleStatus {
    /// 재료에서 상태를 만든다. 할 수 있는 일(`can_*`)은 단계에서 정해진다.
    pub(crate) fn from_parts(parts: StatusParts) -> Self {
        let installed = parts.phase != TailscalePhase::NotInstalled;
        let draft = Self {
            phase: parts.phase,
            detail: parts.detail,
            tailnet: parts.tailnet,
            auth_url: parts.auth_url,
            accounts: parts.accounts,
            installed,
            can_connect: false,
            can_switch: false,
            can_open_app: installed && parts.app_available,
            vpn_active: None,
            vpn_looks_like_tailscale: None,
            download_url: download_url(parts.platform).to_string(),
        };
        draft.with_phase(parts.phase)
    }

    /// 단계를 바꾸고 거기에 맞춰 할 수 있는 일을 다시 정한 상태를 돌려준다.
    ///
    /// 백엔드가 답한 단계 사이에서만 쓴다(설치 여부와 앱을 열 수 있는지는 그대로 둔다).
    pub(crate) fn with_phase(self, phase: TailscalePhase) -> Self {
        let can_switch = phase.backend_answered() && self.accounts.len() >= MIN_ACCOUNTS_TO_SWITCH;
        Self {
            phase,
            can_connect: phase == TailscalePhase::Stopped,
            can_switch,
            auth_url: self
                .auth_url
                .filter(|_| phase == TailscalePhase::NeedsLogin),
            ..self
        }
    }

    /// 설명을 바꾼 상태를 돌려준다.
    pub(crate) fn with_detail(self, detail: Option<String>) -> Self {
        Self { detail, ..self }
    }

    /// 아무것도 알 수 없을 때의 값. Android·iOS 에서 VPN 정보를 얻기 전에 쓴다.
    pub fn unknown(platform: Platform) -> Self {
        Self {
            phase: TailscalePhase::Unknown,
            detail: None,
            tailnet: None,
            auth_url: None,
            accounts: Vec::new(),
            installed: false,
            can_connect: false,
            can_switch: false,
            can_open_app: false,
            vpn_active: None,
            vpn_looks_like_tailscale: None,
            download_url: download_url(platform).to_string(),
        }
    }
}

/// Android 에서 알아낼 수 있는 전부. 셸의 Kotlin 플러그인이 채운다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidVpnFacts {
    /// Tailscale 앱(`com.tailscale.ipn`)이 설치돼 있는가.
    pub installed: bool,
    /// VPN 이 켜져 있는가.
    pub vpn_active: bool,
    /// 그 VPN 의 주소·DNS 가 Tailscale 것으로 보이는가.
    pub vpn_looks_like_tailscale: bool,
}

/// Android 의 상태를 만든다. 다른 앱의 상태를 읽을 수 없으므로 단계는 늘 `unknown` 이다.
///
/// 계정 전환은 제공하지 않는다. 「연결」은 Tailscale 이 설치돼 있고 Tailscale VPN 이 켜져 있지 않을 때 낸다.
pub fn android_status(facts: AndroidVpnFacts) -> TailscaleStatus {
    let looks_like_tailscale = facts.vpn_active && facts.vpn_looks_like_tailscale;
    TailscaleStatus {
        installed: facts.installed,
        can_connect: facts.installed && !looks_like_tailscale,
        can_open_app: facts.installed,
        vpn_active: Some(facts.vpn_active),
        vpn_looks_like_tailscale: Some(looks_like_tailscale),
        ..TailscaleStatus::unknown(Platform::Android)
    }
}

/// Tailscale 설치 안내 주소.
pub fn download_url(platform: Platform) -> &'static str {
    match platform {
        Platform::Macos => DOWNLOAD_URL_MACOS,
        Platform::Windows => DOWNLOAD_URL_WINDOWS,
        Platform::Android => DOWNLOAD_URL_ANDROID,
        Platform::Linux | Platform::Ios => DOWNLOAD_URL,
    }
}

#[cfg(test)]
mod tests;
