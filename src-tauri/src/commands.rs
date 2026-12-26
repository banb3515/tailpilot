//! 첫 화면이 부르는 명령 (`docs/ARCHITECTURE.md` 6절).

use std::time::Duration;

use serde::Serialize;
use tailpilot_core::Platform;
use tailpilot_core::address::{AddressError, HostAddress, parse_host_input};
use tailpilot_core::contract::TESTED_UPSTREAM;
use tailpilot_core::discovery::{DiscoveryOptions, device_from_probe, discover_with_gate};
use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, DiscoveryReport, HostDetails};
use tailpilot_core::probe::{Preflight, ProbeError, ProbeOutcome};
use tailpilot_core::store::SavedHost;
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_opener::OpenerExt;

use crate::connect::{self, OpenRequest, Opened, TAILSCALE_READ_LIMIT};
use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::hosts;
use crate::quick_connect;
use crate::setup;
use crate::state::AppState;
use crate::tailscale;
use crate::viewer::{self, MAIN_LABEL};
use crate::viewer_registry::{PendingScope, ViewerState};

pub const EVENT_DISCOVERY_UPDATE: &str = "discovery://update";

const MDNS_BROWSE: Duration = Duration::from_millis(1500);
const PROBE_CONCURRENCY: usize = 16;
const MAX_INPUT_CHARS: usize = 2048;
/// 호스트의 페이지가 떠 있어서 첫 화면용 답을 싣지 않았을 때의 거절 문구.
const REPLY_WITHHELD: &str = "화면이 바뀌어 결과를 전달하지 않습니다";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    platform: Platform,
    mobile: bool,
    tested_upstream: &'static str,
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

/// `main` WebView 가 지금 호스트의 페이지를 맡고 있는가.
#[cfg(mobile)]
fn host_page_shown(app: &AppHandle) -> bool {
    viewer::main_shows_host(app)
}

/// 데스크톱의 `main` 창은 목록 화면만 띄운다. 호스트의 페이지는 따로 만든 창에 뜬다.
#[cfg(desktop)]
fn host_page_shown(_app: &AppHandle) -> bool {
    false
}

/// 첫 화면에 돌려줄 답. 호스트의 페이지가 떠 있으면(`host_page_shown`) 내용 없는 거절로 바꾼다.
///
/// 모바일은 `main` WebView 하나가 목록 화면과 호스트의 페이지를 오간다. Android 에서 Tauri 는 명령의 답을
/// 그 WebView 에 지금 떠 있는 문서에 스크립트로 넣는다(이벤트와 같은 길이다). 탐색처럼 오래 걸리는 명령이
/// 도는 사이에 화면이 호스트로 넘어가면, 장치 목록이나 사용자가 입력한 주소가 든 답이 호스트가 내려준
/// 페이지로 들어간다. 답을 기다리던 목록 화면은 그때 이미 사라졌거나 곧 사라지므로, 성공이든 실패든 싣지 않는다.
fn launcher_reply<T>(host_page_shown: bool, reply: CommandResult<T>) -> CommandResult<T> {
    if host_page_shown {
        return Err(CommandError::new(ErrorCode::Withheld, REPLY_WITHHELD));
    }
    reply
}

/// `open_viewer` 의 답. 성공은 그대로 돌려주고, 거절은 호스트의 페이지가 떠 있으면 내용 없는 거절로 바꾼다.
///
/// 호스트가 답하는지 확인하느라 몇 초가 걸릴 수 있다. 그 사이에 `main` 이 다른 장치의 페이지로 넘어가면 거절의
/// 글(주소가 실릴 수 있다)이 그 페이지의 문서로 들어간다([`launcher_reply`]). 성공에는 실린 것이 없고, 모바일은
/// 열기가 시작되면 늘 호스트의 페이지가 뜨므로 성공까지 거절로 바꾸면 잘 열린 연결이 실패로 보인다.
fn open_reply(host_page_shown: bool, reply: CommandResult<()>) -> CommandResult<()> {
    reply.or_else(|refusal| launcher_reply(host_page_shown, Err(refusal)))
}

fn emit_report(app: &AppHandle, report: &DiscoveryReport) {
    // 모바일에서는 `main` WebView 가 호스트의 페이지를 보여 주는 동안 장치 목록을 보내지 않는다.
    if host_page_shown(app) {
        return;
    }
    if let Err(err) = app.emit_to(MAIN_LABEL, EVENT_DISCOVERY_UPDATE, report) {
        log::debug!("탐색 결과 전달 실패: {err}");
    }
}

/// 탐색 결과를 저장 기록에 맞춰 다듬어 보관하고 첫 화면에 알린다.
fn publish(app: &AppHandle, report: DiscoveryReport) -> DiscoveryReport {
    let state = app.state::<AppState>();
    let shown = hosts::present(state.store().hosts(), report);
    state.set_report(shown.clone());
    emit_report(app, &shown);
    // 끝난 탐색의 결과만 바로 연결 목록(15절)에 쓴다. 도는 중의 결과에는 아직 확인하지 못한 장치가 섞여 있다.
    if shown.complete {
        quick_connect::on_report_stored(app, &shown);
    }
    shown
}

/// 마지막 탐색 결과를 고쳐서 다시 알린다. 결과가 아직 없으면 아무것도 하지 않는다.
fn patch_report(app: &AppHandle, change: impl Fn(&mut DiscoveryReport)) -> Option<DiscoveryReport> {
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
        platform: Platform::current(),
        mobile: cfg!(mobile),
        tested_upstream: TESTED_UPSTREAM,
    }
}

#[tauri::command]
pub fn get_devices(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<DiscoveryReport>> {
    launcher_reply(host_page_shown(&app), Ok(state.report()))
}

#[tauri::command]
pub async fn refresh_devices(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<DiscoveryReport> {
    let reply = run_discovery(&app, &state).await;
    // 탐색은 길게는 수십 초 걸린다. 그 사이에 화면이 호스트로 넘어갔으면 목록을 싣지 않는다.
    launcher_reply(host_page_shown(&app), reply)
}

/// 앱이 돌리는 탐색의 설정. Android 의 위젯이 앱 없이 장치를 다시 확인할 때도 같은 값으로 돈다.
pub(crate) fn discovery_options(use_mdns: bool) -> DiscoveryOptions {
    DiscoveryOptions {
        use_tailscale: true,
        use_mdns,
        mdns_duration: MDNS_BROWSE,
        concurrency: PROBE_CONCURRENCY,
    }
}

/// 탐색을 돌린다. 진행 중이면 그 탐색이 끝나기를 기다렸다가 같은 결과를 돌려준다.
///
/// 첫 화면의 `refresh_devices` 말고도, 데스크톱에서 목록 창이 쉬는 동안 셸이 스스로 부른다(15절).
pub(crate) async fn run_discovery(
    app: &AppHandle,
    state: &AppState,
) -> CommandResult<DiscoveryReport> {
    let Ok(_running) = state.refresh_gate.try_lock() else {
        // 이미 도는 탐색이 끝나기를 기다렸다가 그 결과를 돌려준다.
        let _finished = state.refresh_gate.lock().await;
        return state
            .report()
            .ok_or_else(|| CommandError::internal("탐색 결과가 없습니다"));
    };
    let saved = state.saved_hosts();
    // 같은 네트워크 검색은 사용자가 켰을 때만 돈다. 그래야 안내 없이 OS 권한 창이 뜨지 않는다.
    let options = discovery_options(setup::mdns_enabled(
        cfg!(desktop),
        state.app_settings().lan_discovery,
    ));
    let progress_app = app.clone();
    let on_update = move |report: &DiscoveryReport| {
        publish(&progress_app, report.clone());
    };
    // Tailscale 은 상태 줄과 같은 문지기를 거쳐 읽는다(Windows 에서 트레이 앱이 꺼져 있으면 읽기를 줄인다).
    let gate = state.tailscale.poll_gate();
    let report = discover_with_gate(&saved, &options, &state.prober, gate, &on_update).await;
    let shown = publish(app, report);
    hosts::remember_seen(state, &shown);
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
    let reply = save_host(&app, &state, &input, alias).await;
    launcher_reply(host_page_shown(&app), reply)
}

/// 저장해 둘 호스트 이름. 호스트가 이번에 알려 준 이름을 쓰고, 없으면 전에 알던 이름을 그대로 둔다.
///
/// 프로브는 호스트가 이름을 비워 보냈거나 다듬고 남은 글자가 없으면 빈 이름을 준다. 그것도 「없음」이다.
/// 빈 이름으로 덮으면 저장소가 그 칸을 비워, 전에 알던 이름을 잃는다.
fn name_to_keep(reported: Option<String>, known: Option<String>) -> Option<String> {
    reported.filter(|name| !name.is_empty()).or(known)
}

/// 주소를 해석하고 프로브한 뒤 저장한다.
async fn save_host(
    app: &AppHandle,
    state: &AppState,
    input: &str,
    alias: Option<String>,
) -> CommandResult<Device> {
    if input.chars().count() > MAX_INPUT_CHARS {
        return Err(CommandError::new(
            ErrorCode::InvalidAddress,
            "주소가 너무 깁니다",
        ));
    }
    // 탐색이 막 시작된 동안에도 접미사를 잃지 않게, 마지막으로 끝난 탐색의 값까지 본다.
    let suffix = state.known_suffix();
    let parsed = parse_host_input(input, suffix.as_deref()).map_err(address_error)?;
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
            last_name: name_to_keep(
                host_name,
                previous.as_ref().and_then(|p| p.last_name.clone()),
            ),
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
    setup::note_host_added(state, addr.kind());

    let device = device_from_probe(&saved, outcome).map_err(address_error)?;
    let shown = patch_report(app, |report| upsert_device(report, device.clone()));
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
    let known = state.known_device(&origin);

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
pub async fn host_details(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<HostDetails> {
    let reply = read_details(&state, &id).await;
    launcher_reply(host_page_shown(&app), reply)
}

async fn read_details(state: &AppState, id: &str) -> CommandResult<HostDetails> {
    let addr = parse_id(id)?;
    state.prober.details(&addr).await.map_err(probe_error)
}

/// 창을 만드는 명령은 비동기로 둔다. 동기 명령 안에서 창을 만들면 Windows 에서 교착이 생긴다.
///
/// 열기가 시작됐거나 실패 기록을 남기고 끝났으면 답한다. 호스트에 닿지 못한 것은 거절하지 않는다.
/// 그 까닭은 `viewer://state` 와 `list_viewers` 로 간다(6절의 「열기의 답」).
#[tauri::command]
pub async fn open_viewer(
    app: AppHandle,
    id: String,
    display_id: Option<String>,
) -> CommandResult<()> {
    let reply = open_device(&app, &id, display_id.as_deref())
        .await
        .map(|_opened| ());
    open_reply(host_page_shown(&app), reply)
}

/// 첫 화면이 아는 장치의 Viewer 를 연다. 목록의 「연결」과 첫 화면 밖의 바로 연결(15절)이 모두 여기로 온다.
///
/// 호스트가 답하는지 먼저 확인하고, 답할 때만 이동한다(`connect::open`). 닿지 못한 것은 거절이 아니라
/// [`Opened::Failed`] 다. 그 까닭은 실패 기록으로 남아 목록 화면이 알린다.
pub async fn open_device(
    app: &AppHandle,
    id: &str,
    display_id: Option<&str>,
) -> CommandResult<Opened> {
    let state = app.state::<AppState>();
    let request = open_request(&state, id, display_id)?;
    // 저장은 여기서 하지 않는다. 실제로 연결되면 shim 보고를 받아 `hosts::remember_connected` 가 한다.
    connect::open(&state, &AppShell(app), &request).await
}

/// 장치 id 를 열기 요청으로 바꾼다. 첫 화면이 아는 장치만 받는다. 임의의 주소를 창으로 여는 통로가 되지 않게 한다.
fn open_request(
    state: &AppState,
    id: &str,
    display_id: Option<&str>,
) -> CommandResult<OpenRequest> {
    let addr = parse_id(id)?;
    let origin = addr.origin();
    let known = state.known_device(&origin);
    let saved = state.store().get(&origin).cloned();
    let title = match (&known, &saved) {
        (Some(device), _) => device.name.clone(),
        (None, Some(saved)) => hosts::display_name(saved, &addr),
        (None, None) => return Err(CommandError::not_found("장치")),
    };
    Ok(OpenRequest {
        addr,
        title,
        display_id: display_id.map(str::to_string),
    })
}

/// 연결의 길목(`connect.rs`)이 시키는 일을 이 앱의 창과 WebView 로 하는 쪽.
struct AppShell<'a>(&'a AppHandle);

impl connect::Shell for AppShell<'_> {
    fn pending_scope(&self) -> PendingScope {
        if cfg!(mobile) {
            PendingScope::OneAtATime
        } else {
            PendingScope::PerDevice
        }
    }

    fn settle_in_place(&self, request: &OpenRequest, has_token: bool) -> CommandResult<bool> {
        viewer::settle_in_place(self.0, request, has_token)
    }

    fn emit(&self, state: &ViewerState) {
        viewer::emit_state(self.0, state);
    }

    async fn preflight(&self, addr: &HostAddress) -> Preflight {
        self.0.state::<AppState>().prober.preflight(addr).await
    }

    async fn tailscale_connected(&self) -> Option<bool> {
        tailscale::connected_within(self.0, TAILSCALE_READ_LIMIT).await
    }

    async fn open(&self, request: &OpenRequest, token: Option<&str>) -> CommandResult<()> {
        let display_id = request.display_id.as_deref();
        #[cfg(desktop)]
        let moved = viewer::open(self.0, &request.addr, &request.title, display_id, token);
        // 모바일은 이동하기 전에 화면 쪽의 일을 기다릴 수 있어서 비동기다.
        #[cfg(mobile)]
        let moved = viewer::open(self.0, &request.addr, &request.title, display_id, token).await;
        moved
    }

    fn close(&self, origin: &str) -> CommandResult<()> {
        viewer::close(self.0, origin)
    }
}

/// 장치를 닫는다. 확인 중이던 열기는 그만두고, 남아 있던 실패 기록은 지운다(`connect::close`).
#[tauri::command]
pub async fn close_viewer(app: AppHandle, id: String) -> CommandResult<()> {
    let origin = parse_id(&id)?.origin();
    connect::close(&app.state::<AppState>(), &AppShell(&app), &origin)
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
    use tailpilot_core::model::{ProviderState, TailnetInfo};

    use super::*;
    use crate::test_support::{TestApp, device, report};

    #[test]
    fn app_info_serializes_as_camel_case() {
        let info = AppInfo {
            version: "0.1.1".into(),
            platform: Platform::Macos,
            mobile: false,
            tested_upstream: TESTED_UPSTREAM,
        };
        let json = serde_json::to_value(&info).expect("직렬화");
        assert_eq!(json["platform"], "macos");
        assert_eq!(json["testedUpstream"], TESTED_UPSTREAM);
        assert_eq!(json["mobile"], false);
    }

    #[test]
    fn reply_reaches_the_first_screen_unchanged_while_it_is_shown() {
        assert_eq!(launcher_reply(false, Ok(7)).ok(), Some(7));
        let failed: CommandResult<u8> = Err(CommandError::not_found("장치"));
        let passed = launcher_reply(false, failed).expect_err("거절");
        assert_eq!(passed.code, ErrorCode::NotFound);
        assert_eq!(passed.message, "찾을 수 없습니다: 장치");
    }

    #[test]
    fn reply_is_withheld_once_the_host_page_took_over_the_webview() {
        // 모바일: 명령이 도는 사이에 `main` WebView 가 호스트의 페이지로 넘어갔다.
        // 답은 그 페이지의 문서로 들어가므로, 장치 목록이든 실패 이유든 싣지 않는다.
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let report = DiscoveryReport {
            devices: Vec::new(),
            tailnet: TailnetInfo::without_snapshot(ProviderState::Ok),
            mdns: ProviderState::Ok,
            complete: true,
            started_at: 1,
        };
        let withheld = launcher_reply(true, Ok(report)).expect_err("거절");
        // 첫 화면이 다른 실패와 가려서 조용히 버릴 수 있게 따로 둔 코드다.
        assert_eq!(withheld.code, ErrorCode::Withheld);
        assert_eq!(withheld.message, REPLY_WITHHELD);

        // 실패 이유에는 사용자가 입력한 다른 장치의 주소가 실릴 수 있다.
        let failed: CommandResult<()> = Err(address_error(AddressError::InvalidHost(DESK.into())));
        let withheld = launcher_reply(true, failed).expect_err("거절");
        assert_eq!(withheld.code, ErrorCode::Withheld);
        assert!(!withheld.message.contains(DESK), "{}", withheld.message);
    }

    #[test]
    fn open_reply_passes_success_through_even_after_the_host_page_took_over() {
        // 모바일: 열기가 시작되면 `main` 은 곧 호스트의 페이지를 맡는다. 성공의 답에는 실린 것이 없으므로 그대로 둔다.
        // 거절로 바꾸면 목록 화면이 잘 열린 연결에 실패 안내를 띄운다.
        assert!(open_reply(true, Ok(())).is_ok());
        assert!(open_reply(false, Ok(())).is_ok());
    }

    #[test]
    fn open_reply_withholds_a_refusal_once_the_host_page_took_over() {
        // 확인하느라 몇 초가 걸리는 사이에 화면이 다른 장치의 페이지로 넘어갔다.
        // 거절의 글에는 장치의 주소가 실릴 수 있다. 그 페이지의 문서로 들어가면 안 된다.
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let refused: CommandResult<()> = Err(address_error(AddressError::InvalidHost(DESK.into())));

        let withheld = open_reply(true, refused).expect_err("거절");

        assert_eq!(withheld.code, ErrorCode::Withheld);
        assert!(!withheld.message.contains(DESK), "{}", withheld.message);
    }

    #[test]
    fn open_reply_keeps_the_refusal_while_the_first_screen_is_shown() {
        let refused: CommandResult<()> = Err(CommandError::not_found("장치"));

        let passed = open_reply(false, refused).expect_err("거절");

        assert_eq!(passed.code, ErrorCode::NotFound);
    }

    #[test]
    fn device_the_first_screen_does_not_know_is_refused_before_anything_is_checked() {
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let app = TestApp::new();

        let unknown = open_request(&app.state, DESK, None).expect_err("거절");
        // 장치 id 의 모양이 아닌 글(경로가 붙은 주소)도 같은 거절이다.
        let malformed =
            open_request(&app.state, &format!("{DESK}/t/ABC123"), None).expect_err("거절");

        assert_eq!(unknown.code, ErrorCode::NotFound);
        assert_eq!(malformed.code, ErrorCode::NotFound);
    }

    #[test]
    fn open_request_carries_the_name_the_list_shows_for_the_device() {
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        const LAN: &str = "http://192.168.0.10:7444";
        let app = TestApp::new();
        // 탐색으로 본 장치는 목록에 보이는 이름을, 저장만 된 장치는 별칭을 쓴다.
        let listed = Device {
            name: "책상".into(),
            ..device(DESK, vec![DeviceSource::Tailscale])
        };
        app.state
            .set_report(report(vec![listed], ProviderState::Ok, true));
        let saved = SavedHost {
            alias: Some("거실".into()),
            ..hosts::saved_from_device(&device(LAN, vec![DeviceSource::Saved]))
        };
        app.state.store().upsert(saved).expect("저장");

        let seen = open_request(&app.state, DESK, Some("2")).expect("요청");
        let kept = open_request(&app.state, LAN, None).expect("요청");

        assert_eq!(seen.addr.origin(), DESK);
        assert_eq!(seen.title, "책상");
        assert_eq!(seen.display_id.as_deref(), Some("2"));
        assert_eq!(kept.title, "거실");
        assert_eq!(kept.display_id, None);
    }

    #[test]
    fn name_reported_by_the_host_replaces_the_known_one() {
        assert_eq!(
            name_to_keep(Some("Desk".into()), Some("책상".into())).as_deref(),
            Some("Desk")
        );
        assert_eq!(
            name_to_keep(Some("Desk".into()), None).as_deref(),
            Some("Desk")
        );
        // 인증이 필요한 LAN 모드 호스트는 이름을 알려 주지 않는다.
        assert_eq!(
            name_to_keep(None, Some("책상".into())).as_deref(),
            Some("책상")
        );
        assert_eq!(name_to_keep(None, None), None);
    }

    #[test]
    fn empty_name_from_the_host_does_not_erase_the_known_one() {
        // 호스트가 이름을 비워 보내거나 보이는 글자가 없는 이름을 보내면 프로브는 빈 이름을 준다.
        // 그 빈 이름이 전에 알던 이름을 지우면 저장소에는 이름이 없는 장치가 남는다.
        assert_eq!(
            name_to_keep(Some(String::new()), Some("책상".into())).as_deref(),
            Some("책상")
        );
        assert_eq!(name_to_keep(Some(String::new()), None), None);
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
