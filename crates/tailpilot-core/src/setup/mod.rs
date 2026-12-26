//! 권한과 설정 안내(`docs/ARCHITECTURE.md` 12절).
//!
//! 처음 실행하면 「시작하기 전에」를 한 번 보여 주고, 같은 내용을 「권한 및 설정」에서 다시 볼 수 있다.
//! 여기서는 플랫폼마다 어떤 항목을 어떤 상태로 보여 줄지와, 그 창에서 고르는 설정값의 모양만 정한다.
//! 설정값은 창을 여는 방식, 작은 창으로 남길지, 키를 바꿔 보낼지(Ctrl 과 Cmd, Mac 의 입력 소스 키)다.
//! OS 설정을 여는 주소는 셸이 가진다.
//!
//! 권한을 받았는지 OS 가 알려 주지 않는 항목은 `unknown` 으로 둔다. 추측해서 「허용됨」이라고 하지 않는다.

mod settings;

use serde::{Deserialize, Serialize};

use crate::model::{DeviceSource, DiscoveryReport, ProviderState};
use crate::platform::Platform;
use crate::tailscale::{TailscalePhase, TailscaleStatus};

pub use settings::{AppSettings, SettingsStore};

/// 지금의 「시작하기 전에」 안내 버전. 안내할 내용이 달라져 다시 보여 줘야 하면 올린다.
pub const ONBOARDING_VERSION: u32 = 1;

/// 같은 네트워크 검색(mDNS)을 할지.
///
/// `on` 일 때만 검색이 돈다. 기본값 `ask` 에서는 돌지 않으므로 OS 권한 창도 뜨지 않는다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LanDiscovery {
    /// 아직 묻지 않았다.
    #[default]
    Ask,
    On,
    Off,
}

impl LanDiscovery {
    /// 탐색에서 같은 네트워크 검색을 돌려도 되는가.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }
}

/// 데스크톱에서 장치에 연결할 때 새로 뜨는 원격 화면 창을 어떻게 열지.
///
/// 창을 새로 만들 때만 본다. 이미 열린 창과, 창이 하나뿐인 모바일에는 영향이 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewerWindowMode {
    /// 전체 화면으로 연다.
    Fullscreen,
    /// 최대화한 창으로 연다. 전체 화면과 달리 제목 막대와 메뉴 막대(작업 표시줄)가 남는다.
    Maximized,
    /// 평소 크기의 창으로 연다.
    Window,
}

impl ViewerWindowMode {
    /// 사용자가 고른 적이 없을 때 `platform` 에서 쓰는 값. 데스크톱은 모두 최대화한 창이다.
    ///
    /// 최대화한 창은 화면을 채우면서도 어느 시스템에서나 제목 막대가 남는다. 호스트의 페이지가 멈추거나
    /// 죽어도 창을 닫거나 줄일 단추가 늘 화면에 있다. 전체 화면은 그렇지 않다. macOS 는 포인터를 위로
    /// 올려야 제목 막대가 나오고, Windows 에는 제목 막대도 닫기 단추도 없다.
    ///
    /// 모바일에는 창이 없어서 이 값을 읽어 쓰는 곳이 없다.
    pub const fn default_for(platform: Platform) -> Self {
        match platform {
            Platform::Macos | Platform::Windows | Platform::Linux => Self::Maximized,
            Platform::Android | Platform::Ios => Self::Window,
        }
    }
}

/// 안내 항목.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SetupItemId {
    /// Tailscale 모드 장치 목록과 연결.
    Tailscale,
    /// 같은 네트워크의 장치 검색. macOS 「로컬 네트워크」 권한, Windows 방화벽 허용.
    LanDiscovery,
    /// macOS: 받은 파일을 다운로드 폴더에 저장.
    Downloads,
    /// macOS: 원격으로 붙여넣기(「다른 앱에서 붙여넣기」).
    Paste,
}

/// 안내 항목의 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SetupState {
    Ok,
    /// 사용자가 해 줘야 쓸 수 있다.
    Needed,
    /// 안 해도 되는 선택 기능이다.
    Optional,
    /// 막혀 있다.
    Denied,
    /// OS 가 알려 주지 않아 알 수 없다.
    Unknown,
}

/// 셸이 열어 줄 OS 설정 화면. 실제 주소는 셸 안의 고정 목록에 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsTarget {
    /// macOS: 개인정보 보호 및 보안 > 로컬 네트워크.
    LocalNetwork,
    /// macOS: 개인정보 보호 및 보안 > 파일 및 폴더.
    FilesAndFolders,
    /// macOS: 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기.
    Paste,
    /// Windows: 방화벽에서 허용되는 앱.
    FirewallApps,
    /// Android: 이 앱의 정보 화면.
    AppDetails,
    /// Android: VPN 설정.
    Vpn,
}

/// 안내 항목 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupItem {
    pub id: SetupItemId,
    pub state: SetupState,
}

/// 안내 화면에 필요한 전부.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub platform: Platform,
    /// 지금 버전의 「시작하기 전에」를 이미 보았는가.
    pub onboarding_seen: bool,
    pub lan_discovery: LanDiscovery,
    /// 새 원격 화면 창을 여는 방식. 고른 값이 있으면 그 값이고, 없으면 이 플랫폼의 기본값이다.
    /// 화면은 플랫폼을 따지지 않고 이 값을 그대로 보인다.
    pub viewer_window: ViewerWindowMode,
    /// 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지. 읽어 쓰는 곳은 Android 뿐이다.
    pub picture_in_picture: bool,
    /// Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지. 읽어 쓰는 곳은 데스크톱의 Viewer 창이다.
    pub swap_ctrl_cmd: bool,
    /// Mac 을 조종할 때 Caps Lock 과 한/영 키로 Mac 의 입력 소스를 바꿀지. 읽어 쓰는 곳은 Windows 의 Viewer 창이다.
    pub input_source_key: bool,
    /// 이 플랫폼에 해당하는 항목만, 보여 줄 순서대로.
    pub items: Vec<SetupItem>,
}

/// 안내 항목을 정하는 데 쓰는 재료.
#[derive(Debug, Clone, Copy)]
pub struct SetupInputs<'a> {
    pub platform: Platform,
    pub settings: AppSettings,
    pub tailscale: &'a TailscaleStatus,
    /// 마지막 탐색의 mDNS 상태. 아직 탐색한 적이 없으면 `None`.
    pub mdns: Option<&'a ProviderState>,
    /// 마지막 탐색에서 같은 네트워크 검색으로 찾은 장치가 있었는가.
    /// 하나라도 찾았다면 OS 가 검색을 허용한 것이다.
    pub mdns_found_host: bool,
}

impl<'a> SetupInputs<'a> {
    /// 마지막 탐색 결과에서 mDNS 쪽 재료를 꺼내 묶는다.
    pub fn from_report(
        platform: Platform,
        settings: AppSettings,
        tailscale: &'a TailscaleStatus,
        last_report: Option<&'a DiscoveryReport>,
    ) -> Self {
        Self {
            platform,
            settings,
            tailscale,
            mdns: last_report.map(|report| &report.mdns),
            mdns_found_host: last_report.is_some_and(found_by_mdns),
        }
    }
}

fn found_by_mdns(report: &DiscoveryReport) -> bool {
    report
        .devices
        .iter()
        .any(|device| device.sources.contains(&DeviceSource::Mdns))
}

/// 이 플랫폼의 안내 항목과 상태를 만든다.
pub fn build_setup_status(inputs: &SetupInputs<'_>) -> SetupStatus {
    let items = item_ids(inputs.platform)
        .iter()
        .map(|&id| SetupItem {
            id,
            state: item_state(id, inputs),
        })
        .collect();
    SetupStatus {
        platform: inputs.platform,
        onboarding_seen: inputs.settings.onboarding_seen(),
        lan_discovery: inputs.settings.lan_discovery,
        viewer_window: inputs.settings.viewer_window,
        picture_in_picture: inputs.settings.picture_in_picture,
        swap_ctrl_cmd: inputs.settings.swap_ctrl_cmd,
        input_source_key: inputs.settings.input_source_key,
        items,
    }
}

/// 플랫폼별 항목. 보여 줄 순서다.
fn item_ids(platform: Platform) -> &'static [SetupItemId] {
    match platform {
        Platform::Macos => &[
            SetupItemId::Tailscale,
            SetupItemId::LanDiscovery,
            SetupItemId::Downloads,
            SetupItemId::Paste,
        ],
        Platform::Windows | Platform::Linux => &[SetupItemId::Tailscale, SetupItemId::LanDiscovery],
        // LAN / VPN 모드 호스트는 권한 없이 주소나 공유 URL 로 추가한다.
        Platform::Android | Platform::Ios => &[SetupItemId::Tailscale],
    }
}

fn item_state(id: SetupItemId, inputs: &SetupInputs<'_>) -> SetupState {
    match id {
        SetupItemId::Tailscale => tailscale_state(inputs.tailscale),
        SetupItemId::LanDiscovery => lan_discovery_state(inputs),
        // 다운로드 폴더와 클립보드는 처음 쓸 때 OS 가 묻고, 결과를 물어볼 방법이 없다.
        SetupItemId::Downloads | SetupItemId::Paste => SetupState::Unknown,
    }
}

fn tailscale_state(status: &TailscaleStatus) -> SetupState {
    match status.phase {
        TailscalePhase::Running => SetupState::Ok,
        TailscalePhase::Stopped
        | TailscalePhase::NeedsLogin
        | TailscalePhase::NeedsApproval
        | TailscalePhase::Unreachable
        | TailscalePhase::NotInstalled => SetupState::Needed,
        TailscalePhase::AccessDenied | TailscalePhase::InUseOtherUser => SetupState::Denied,
        TailscalePhase::Starting | TailscalePhase::Error => SetupState::Unknown,
        // Android: VPN 이 켜져 있고 Tailscale 것으로 보일 때만 된 것으로 본다.
        TailscalePhase::Unknown => match (status.vpn_active, status.vpn_looks_like_tailscale) {
            (Some(true), Some(true)) => SetupState::Ok,
            (Some(_), _) => SetupState::Needed,
            (None, _) => SetupState::Unknown,
        },
    }
}

fn lan_discovery_state(inputs: &SetupInputs<'_>) -> SetupState {
    if !inputs.settings.lan_discovery.is_on() {
        return SetupState::Optional;
    }
    let browsed = matches!(inputs.mdns, Some(ProviderState::Ok));
    // macOS 와 Windows 는 막혀 있어도 검색이 오류 없이 빈 결과로 끝난다.
    // 그래서 장치를 실제로 찾았을 때만 허용된 것으로 본다. Linux 에는 묻는 권한이 없다.
    let permission_free = inputs.platform == Platform::Linux;
    if browsed && (inputs.mdns_found_host || permission_free) {
        SetupState::Ok
    } else {
        SetupState::Unknown
    }
}

#[cfg(test)]
mod tests;
