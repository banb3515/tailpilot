//! 권한과 설정 안내 (`docs/ARCHITECTURE.md` 12절).
//!
//! 같은 네트워크 검색(mDNS)은 설정이 `on` 일 때만 돈다. 기본값 `ask` 에서는 돌지 않으므로
//! 안내를 읽기 전에 OS 권한 창이 뜨지 않는다. 항목의 상태를 정하는 규칙은 core 가 가진다.
//!
//! 같은 창에서 고르는 설정도 여기서 적는다. 새 원격 화면 창을 여는 방식과 키를 바꿔 보낼지(Ctrl 과 Cmd,
//! Mac 의 입력 소스 전환 키)는 데스크톱의 Viewer 창을 만드는 쪽(`viewer/desktop.rs`)이, 작은 창(PIP)으로 남길지는
//! Android 의 화면(`MainActivity`)이 읽어 쓴다. 입력 소스 전환 키는 조종받는 Mac 도 읽는다(`input_source`).

use tailpilot_core::Platform;
use tailpilot_core::address::HostKind;
use tailpilot_core::model::DiscoveryReport;
use tailpilot_core::setup::{
    AppSettings, LanDiscovery, SettingsTarget, SetupInputs, SetupStatus, ViewerWindowMode,
    build_setup_status,
};
use tailpilot_core::tailscale::TailscaleStatus;
use tauri::{AppHandle, Manager, State};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;
use crate::{settings_target, tailscale};

/// 이번 탐색에서 같은 네트워크 검색을 돌릴지 정한다. 모바일에는 아직 그 검색이 없다.
pub fn mdns_enabled(is_desktop: bool, mode: LanDiscovery) -> bool {
    is_desktop && mode.is_on()
}

/// 호스트를 직접 추가한 뒤의 설정값. LAN / VPN 모드 주소를 넣었다면 같은 네트워크 검색을 켠다.
///
/// 아직 고르지 않은 상태(`ask`)만 켠다. 사용자가 직접 끈 것(`off`)은 주소를 추가해도 그대로 둔다.
fn lan_discovery_after_add(current: LanDiscovery, added: HostKind) -> LanDiscovery {
    match (added, current) {
        (HostKind::Direct, LanDiscovery::Ask) => LanDiscovery::On,
        (HostKind::Direct, LanDiscovery::On | LanDiscovery::Off) | (HostKind::Tailnet, _) => {
            current
        }
    }
}

/// 호스트를 직접 추가했을 때 부른다. 설정을 쓰지 못해도 추가 자체는 끝난 일이라 기록만 남긴다.
pub fn note_host_added(state: &AppState, added: HostKind) {
    let mut settings = state.settings();
    let next = lan_discovery_after_add(settings.settings().lan_discovery, added);
    if let Err(err) = settings.set_lan_discovery(next) {
        log::warn!("같은 네트워크 검색 설정을 저장하지 못함: {err}");
    }
}

/// 안내 화면의 상태를 만든다. `finished` 는 마지막으로 끝까지 돈 탐색의 결과다.
fn assemble(
    platform: Platform,
    settings: AppSettings,
    tailscale: &TailscaleStatus,
    finished: Option<&DiscoveryReport>,
) -> SetupStatus {
    build_setup_status(&SetupInputs::from_report(
        platform, settings, tailscale, finished,
    ))
}

async fn current_status(app: &AppHandle) -> SetupStatus {
    let tailscale = tailscale::current_status(app).await;
    let state = app.state::<AppState>();
    let finished = state.complete_report();
    assemble(
        Platform::current(),
        state.app_settings(),
        &tailscale,
        finished.as_ref(),
    )
}

#[tauri::command]
pub async fn get_setup_status(app: AppHandle) -> SetupStatus {
    current_status(&app).await
}

/// 같은 네트워크 검색을 켜거나 끈다. 켜면 다음 탐색부터 검색이 돌고, 그때 OS 가 권한을 묻는다.
#[tauri::command]
pub async fn set_lan_discovery(app: AppHandle, mode: LanDiscovery) -> CommandResult<SetupStatus> {
    app.state::<AppState>()
        .settings()
        .set_lan_discovery(mode)
        .map_err(CommandError::internal)?;
    log::info!("같은 네트워크 검색 설정을 바꿈: {mode:?}");
    Ok(current_status(&app).await)
}

/// 새 원격 화면 창을 여는 방식을 적는다. 쓰지 못하면 예전 값이 그대로 남는다.
fn store_viewer_window(state: &AppState, mode: ViewerWindowMode) -> CommandResult<()> {
    state
        .settings()
        .set_viewer_window(mode)
        .map_err(CommandError::internal)
}

/// 새 원격 화면 창을 전체 화면, 최대화한 창, 보통 창 가운데 무엇으로 열지 고른다. 다음에 만드는 창부터 쓰이고,
/// 이미 열린 창은 건드리지 않는다. 모바일은 값을 적어 두기만 한다(WebView 가 하나라 읽는 곳이 없다).
#[tauri::command]
pub async fn set_viewer_window(
    app: AppHandle,
    mode: ViewerWindowMode,
) -> CommandResult<SetupStatus> {
    store_viewer_window(&app.state::<AppState>(), mode)?;
    log::info!("원격 화면 창을 여는 방식을 바꿈: {mode:?}");
    Ok(current_status(&app).await)
}

/// 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지 적는다. 쓰지 못하면 예전 값이 그대로 남는다.
fn store_picture_in_picture(state: &AppState, enabled: bool) -> CommandResult<()> {
    state
        .settings()
        .set_picture_in_picture(enabled)
        .map_err(CommandError::internal)
}

/// 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지 고른다. 읽어 쓰는 곳은 Android 뿐이고,
/// 다른 플랫폼은 값을 적어 두기만 한다. 첫 화면에서만 부를 수 있으므로 그때 호스트의 페이지는 떠 있지 않다.
/// 바뀐 값은 다음에 호스트의 페이지가 뜰 때 Android 쪽에 전해진다(`viewer/mobile.rs`).
#[tauri::command]
pub async fn set_picture_in_picture(app: AppHandle, enabled: bool) -> CommandResult<SetupStatus> {
    store_picture_in_picture(&app.state::<AppState>(), enabled)?;
    log::info!("작은 창(PIP)으로 남기기 설정을 바꿈: {enabled}");
    Ok(current_status(&app).await)
}

/// Ctrl 과 Cmd 를 맞바꿔 보낼지 적는다. 쓰지 못하면 예전 값이 그대로 남는다.
fn store_swap_ctrl_cmd(state: &AppState, enabled: bool) -> CommandResult<()> {
    state
        .settings()
        .set_swap_ctrl_cmd(enabled)
        .map_err(CommandError::internal)
}

/// Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지 고른다. 바꾸는 일은 호스트가 내려준 페이지가
/// 스스로 하고, 셸은 Viewer 창을 만들 때 그 페이지의 설정값만 적어 준다(7절의 「키 설정」). 다음에 만드는 창부터
/// 쓰이고, 이미 열린 창은 건드리지 않는다. 모바일은 값을 적어 두기만 한다.
#[tauri::command]
pub async fn set_swap_ctrl_cmd(app: AppHandle, enabled: bool) -> CommandResult<SetupStatus> {
    store_swap_ctrl_cmd(&app.state::<AppState>(), enabled)?;
    log::info!("Ctrl 과 Cmd 맞바꾸기 설정을 바꿈: {enabled}");
    Ok(current_status(&app).await)
}

/// Caps Lock 과 한/영 키로 Mac 의 입력 소스를 바꿀지 적는다. 쓰지 못하면 예전 값이 그대로 남는다.
fn store_input_source_key(state: &AppState, enabled: bool) -> CommandResult<()> {
    state
        .settings()
        .set_input_source_key(enabled)
        .map_err(CommandError::internal)
}

/// Mac 의 입력 소스 전환 키를 쓸지 고른다. 읽어 쓰는 곳은 둘이고, 다른 플랫폼은 값을 적어 두기만 한다.
/// - Windows: Caps Lock 과 한/영 키를 Control+Space 로 바꿔 보낼지. 다음에 만드는 Viewer 창부터 쓰인다.
/// - macOS: 이 Mac 이 조종받는 동안 Control+Space 로 입력 소스를 바꿀지. 바로 쓰인다(`input_source`).
#[tauri::command]
pub async fn set_input_source_key(app: AppHandle, enabled: bool) -> CommandResult<SetupStatus> {
    store_input_source_key(&app.state::<AppState>(), enabled)?;
    #[cfg(target_os = "macos")]
    crate::input_source::setting_changed(&app);
    log::info!("Mac 의 입력 소스 전환 키 설정을 바꿈: {enabled}");
    Ok(current_status(&app).await)
}

#[tauri::command]
pub fn mark_onboarding_seen(state: State<'_, AppState>) -> CommandResult<()> {
    state
        .settings()
        .mark_onboarding_seen()
        .map_err(CommandError::internal)
}

/// OS 설정의 해당 화면을 연다. 주소는 받지 않는다. `settings_target` 의 고정 목록에서 고른다.
#[tauri::command]
pub async fn open_settings_target(app: AppHandle, target: SettingsTarget) -> CommandResult<()> {
    settings_target::open(&app, target).await
}

#[cfg(test)]
mod tests;
