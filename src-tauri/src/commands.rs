//! 첫 화면이 부르는 명령 (`docs/ARCHITECTURE.md` 6절).

use std::time::Duration;

use serde::Serialize;
use tailpilot_core::address::{AddressError, HostAddress, parse_host_input};
use tailpilot_core::contract::TESTED_UPSTREAM;
use tailpilot_core::discovery::{DiscoveryOptions, device_from_probe, discover};
use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, DiscoveryReport, HostDetails};
use tailpilot_core::probe::{ProbeError, ProbeOutcome};
use tailpilot_core::store::SavedHost;
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_opener::OpenerExt;

use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::hosts;
use crate::setup;
use crate::state::AppState;
use crate::viewer::{self, MAIN_LABEL};
use crate::viewer_registry::ViewerState;

pub const EVENT_DISCOVERY_UPDATE: &str = "discovery://update";

const MDNS_BROWSE: Duration = Duration::from_millis(1500);
const PROBE_CONCURRENCY: usize = 16;
const MAX_INPUT_CHARS: usize = 2048;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    platform: &'static str,
    mobile: bool,
    tested_upstream: &'static str,
}

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else {
        "linux"
    }
}

fn address_error(err: AddressError) -> CommandError {
    let code = match err {
        AddressError::InvalidToken => ErrorCode::InvalidToken,
        _ => ErrorCode::InvalidAddress,
    };
    CommandError::new(code, err.to_string())
}

fn probe_error(err: ProbeError) -> CommandError {
    let code = match err {
        ProbeError::Unreachable(_) => ErrorCode::Unreachable,
        // LAN 모드 호스트는 쿠키 없이 상세를 주지 않는다. 연결한 뒤 Viewer 안에서 고를 수 있다.
        ProbeError::NeedsPairing => ErrorCode::NotFound,
        ProbeError::NotTailRemote | ProbeError::Status(_) | ProbeError::Parse(_) => {
            ErrorCode::NotTailRemote
        }
        ProbeError::Client(_) => ErrorCode::Internal,
    };
    CommandError::new(code, err.to_string())
}

fn parse_id(id: &str) -> CommandResult<HostAddress> {
    HostAddress::parse_origin(id).map_err(|_| CommandError::not_found("장치"))
}

fn emit_report(app: &AppHandle, report: &DiscoveryReport) {
    // 모바일에서는 `main` WebView 가 호스트의 페이지를 보여 주는 동안 장치 목록을 보내지 않는다.
    #[cfg(mobile)]
    if viewer::main_shows_host(app) {
        return;
    }
    if let Err(err) = app.emit_to(MAIN_LABEL, EVENT_DISCOVERY_UPDATE, report) {
        log::debug!("탐색 결과 전달 실패: {err}");
    }
}

/// 탐색 결과를 저장 기록에 맞춰 다듬어 보관하고 첫 화면에 알린다.
fn publish(app: &AppHandle, report: DiscoveryReport) -> DiscoveryReport {
    let state = app.state::<AppState>();
    let shown = hosts::present(&state.store(), report);
    state.set_report(shown.clone());
    emit_report(app, &shown);
    shown
}

/// 마지막 탐색 결과를 고쳐서 다시 알린다. 결과가 아직 없으면 아무것도 하지 않는다.
fn patch_report(
    app: &AppHandle,
    change: impl FnOnce(&mut DiscoveryReport),
) -> Option<DiscoveryReport> {
    let patched = app.state::<AppState>().update_report(change)?;
    Some(publish(app, patched))
}

/// 같은 장치가 있으면 바꾸고 없으면 넣는다. 순서는 `publish` 가 맞춘다.
fn upsert_device(report: &mut DiscoveryReport, device: Device) {
    match report.devices.iter_mut().find(|d| d.id == device.id) {
        Some(existing) => *existing = device,
        None => report.devices.push(device),
    }
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        platform: platform(),
        mobile: cfg!(mobile),
        tested_upstream: TESTED_UPSTREAM,
    }
}

#[tauri::command]
pub fn get_devices(state: State<'_, AppState>) -> Option<DiscoveryReport> {
    state.report()
}

#[tauri::command]
pub async fn refresh_devices(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<DiscoveryReport> {
    let Ok(_running) = state.refresh_gate.try_lock() else {
        // 이미 도는 탐색이 끝나기를 기다렸다가 그 결과를 돌려준다.
        let _finished = state.refresh_gate.lock().await;
        return state
            .report()
            .ok_or_else(|| CommandError::internal("탐색 결과가 없습니다"));
    };
    let saved = state.saved_hosts();
    let options = DiscoveryOptions {
        use_tailscale: true,
        // 같은 네트워크 검색은 사용자가 켰을 때만 돈다. 그래야 안내 없이 OS 권한 창이 뜨지 않는다.
        use_mdns: setup::mdns_enabled(cfg!(desktop), state.app_settings().lan_discovery),
        mdns_duration: MDNS_BROWSE,
        concurrency: PROBE_CONCURRENCY,
    };
    let progress_app = app.clone();
    let on_update = move |report: &DiscoveryReport| {
        publish(&progress_app, report.clone());
    };
    let report = discover(&saved, &options, &state.prober, &on_update).await;
    let shown = publish(&app, report);
    hosts::remember_seen(&state, &shown);
    let online = shown
        .devices
        .iter()
        .filter(|device| device.status == DeviceStatus::Online)
        .count();
    log::info!(
        "탐색 완료: 장치 {}대, 연결 가능 {}대, 같은 네트워크 검색 {}",
        shown.devices.len(),
        online,
        if options.use_mdns { "켬" } else { "끔" }
    );
    Ok(shown)
}

#[tauri::command]
pub async fn add_host(
    app: AppHandle,
    state: State<'_, AppState>,
    input: String,
    alias: Option<String>,
) -> CommandResult<Device> {
    if input.chars().count() > MAX_INPUT_CHARS {
        return Err(CommandError::new(
            ErrorCode::InvalidAddress,
            "주소가 너무 깁니다",
        ));
    }
    let suffix = state.report().and_then(|report| report.tailnet.suffix);
    let parsed = parse_host_input(&input, suffix.as_deref()).map_err(address_error)?;
    let addr = parsed.address;
    let origin = addr.origin();

    let outcome = state.prober.probe(&addr).await;
    let (host_name, device_type) = match &outcome {
        ProbeOutcome::Host {
            name, device_type, ..
        } => (Some(name.clone()), device_type.clone()),
        ProbeOutcome::NeedsPairing { .. } => (None, None),
        ProbeOutcome::NotTailRemote => {
            return Err(CommandError::new(
                ErrorCode::NotTailRemote,
                "이 주소에서 TailRemote 호스트가 응답하지 않습니다",
            ));
        }
        ProbeOutcome::Unreachable => {
            return Err(CommandError::new(
                ErrorCode::Unreachable,
                "이 주소에 연결할 수 없습니다",
            ));
        }
    };

    let saved = {
        let mut store = state.store();
        let previous = store.get(&origin).cloned();
        let next = SavedHost {
            origin: origin.clone(),
            alias: hosts::clean_alias(alias)
                .or_else(|| previous.as_ref().and_then(|p| p.alias.clone())),
            last_name: host_name.or_else(|| previous.as_ref().and_then(|p| p.last_name.clone())),
            os: previous.as_ref().and_then(|p| p.os.clone()),
            device_type: device_type
                .or_else(|| previous.as_ref().and_then(|p| p.device_type.clone())),
            added_manually: true,
            last_connected_at: previous.as_ref().and_then(|p| p.last_connected_at),
        };
        store.upsert(next.clone()).map_err(CommandError::internal)?;
        next
    };
    match parsed.token {
        Some(token) => state.remember_token(&origin, token),
        None => state.forget_token(&origin),
    }
    setup::note_host_added(&state, addr.kind());

    let device = device_from_probe(&saved, outcome).map_err(address_error)?;
    let shown = patch_report(&app, |report| upsert_device(report, device.clone()));
    // 다듬은 결과(상태 보정 포함)가 있으면 그쪽의 값을 돌려준다.
    let listed = shown.and_then(|report| report.devices.into_iter().find(|d| d.id == device.id));
    Ok(listed.unwrap_or(device))
}

#[tauri::command]
pub fn remove_host(app: AppHandle, state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let origin = parse_id(&id)?.origin();
    let removed = state
        .store()
        .remove(&origin)
        .map_err(CommandError::internal)?;
    if !removed {
        return Err(CommandError::not_found("저장된 장치"));
    }
    state.forget_token(&origin);
    patch_report(&app, |report| {
        // 저장돼 있어서만 보이던 장치는 목록에서 빼고, 탐색으로도 보이는 장치는 표시만 바꾼다.
        report.devices.retain(|device| {
            device.id != origin || device.sources.iter().any(|s| *s != DeviceSource::Saved)
        });
        for device in report.devices.iter_mut().filter(|d| d.id == origin) {
            device.saved = false;
            device.alias = None;
            device.sources.retain(|s| *s != DeviceSource::Saved);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn rename_host(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    alias: Option<String>,
) -> CommandResult<()> {
    let addr = parse_id(&id)?;
    let origin = addr.origin();
    let alias = hosts::clean_alias(alias);
    let known = state
        .report()
        .and_then(|report| report.devices.into_iter().find(|d| d.id == origin));

    let saved = {
        let mut store = state.store();
        let next = match (store.get(&origin).cloned(), &known) {
            (Some(saved), _) => SavedHost { alias, ..saved },
            (None, Some(device)) => SavedHost {
                alias,
                ..hosts::saved_from_device(device)
            },
            (None, None) => return Err(CommandError::not_found("장치")),
        };
        store.upsert(next.clone()).map_err(CommandError::internal)?;
        next
    };

    patch_report(&app, |report| {
        for device in report.devices.iter_mut().filter(|d| d.id == origin) {
            hosts::mark_saved(device, &saved, &addr);
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn host_details(state: State<'_, AppState>, id: String) -> CommandResult<HostDetails> {
    let addr = parse_id(&id)?;
    state.prober.details(&addr).await.map_err(probe_error)
}

/// 창을 만드는 명령은 비동기로 둔다. 동기 명령 안에서 창을 만들면 Windows 에서 교착이 생긴다.
#[tauri::command]
pub async fn open_viewer(
    app: AppHandle,
    id: String,
    display_id: Option<String>,
) -> CommandResult<()> {
    open_device(&app, &id, display_id.as_deref())
}

/// 첫 화면이 아는 장치의 Viewer 를 연다.
pub fn open_device(app: &AppHandle, id: &str, display_id: Option<&str>) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let addr = parse_id(id)?;
    let origin = addr.origin();
    let known = state
        .report()
        .and_then(|report| report.devices.into_iter().find(|d| d.id == origin));
    let saved = state.store().get(&origin).cloned();
    // 첫 화면이 아는 장치만 연다. 임의의 주소를 창으로 여는 통로가 되지 않게 한다.
    let title = match (&known, &saved) {
        (Some(device), _) => device.name.clone(),
        (None, Some(saved)) => hosts::display_name(saved, &addr),
        (None, None) => return Err(CommandError::not_found("장치")),
    };
    let token = state.take_token(&origin);
    // 저장은 여기서 하지 않는다. 실제로 연결되면 shim 보고를 받아 `hosts::remember_connected` 가 한다.
    viewer::open(app, &addr, &title, display_id, token.as_deref())
}

#[tauri::command]
pub async fn close_viewer(app: AppHandle, id: String) -> CommandResult<()> {
    let origin = parse_id(&id)?.origin();
    viewer::close(&app, &origin)
}

#[tauri::command]
pub fn list_viewers(state: State<'_, AppState>) -> Vec<ViewerState> {
    state.viewers().list()
}

/// 도움말 링크를 기본 브라우저로 연다. `https` 주소만 받는다.
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> CommandResult<()> {
    let parsed = Url::parse(&url)
        .map_err(|_| CommandError::new(ErrorCode::InvalidAddress, "주소 형식이 아닙니다"))?;
    if parsed.scheme() != "https" {
        return Err(CommandError::new(
            ErrorCode::InvalidAddress,
            "https 주소만 열 수 있습니다",
        ));
    }
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(CommandError::internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_serializes_as_camel_case() {
        let info = AppInfo {
            version: "0.1.0".into(),
            platform: "macos",
            mobile: false,
            tested_upstream: TESTED_UPSTREAM,
        };
        let json = serde_json::to_value(&info).expect("직렬화");
        assert_eq!(json["testedUpstream"], TESTED_UPSTREAM);
        assert_eq!(json["mobile"], false);
    }

    #[test]
    fn address_errors_map_to_ui_codes() {
        assert_eq!(
            address_error(AddressError::InvalidToken).code,
            ErrorCode::InvalidToken
        );
        assert_eq!(
            address_error(AddressError::Empty).code,
            ErrorCode::InvalidAddress
        );
    }

    #[test]
    fn probe_errors_map_to_ui_codes() {
        assert_eq!(
            probe_error(ProbeError::Unreachable("x".into())).code,
            ErrorCode::Unreachable
        );
        assert_eq!(
            probe_error(ProbeError::NotTailRemote).code,
            ErrorCode::NotTailRemote
        );
        assert_eq!(
            probe_error(ProbeError::Status(500)).code,
            ErrorCode::NotTailRemote
        );
        assert_eq!(
            probe_error(ProbeError::NeedsPairing).code,
            ErrorCode::NotFound
        );
    }
}
