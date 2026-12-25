//! TailPilot 앱 셸. 구조는 `docs/ARCHITECTURE.md` 를 따른다.

// Android 에서만 쓴다. 규칙 부분은 데스크톱에서도 테스트하려고 테스트 빌드에 넣는다.
#[cfg(any(target_os = "android", test))]
mod android_bridge;
mod bridge;
mod commands;
mod error;
mod hosts;
mod local_host;
mod settings_target;
mod setup;
mod shim;
mod state;
mod tailscale;
mod viewer;
mod viewer_registry;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use tailpilot_core::local_host::LocalHost;
use tailpilot_core::probe::Prober;
use tailpilot_core::setup::SettingsStore;
use tailpilot_core::store::Store;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::state::AppState;
use crate::viewer::MAIN_LABEL;

const HOSTS_FILE: &str = "hosts.json";
const SETTINGS_FILE: &str = "settings.json";

#[cfg(desktop)]
const MAIN_TITLE: &str = "TailPilot";
#[cfg(desktop)]
const MAIN_SIZE: (f64, f64) = (980.0, 680.0);
#[cfg(desktop)]
const MAIN_MIN_SIZE: (f64, f64) = (360.0, 520.0);

/// WebView2 에 넘기는 인자. 한 앱의 모든 창이 같은 값을 써야 한다
/// (값이 다르면 같은 데이터 폴더를 쓸 수 없어 창이 뜨지 않는다).
/// 앞의 `--disable-features` 는 wry 기본값을 그대로 옮긴 것이고, 뒤는 WebRTC H.265 수신과
/// 소리 자동 재생을 켜려는 값이다. H.265 쪽은 Windows 에서 실측하지 못했다.
#[cfg(windows)]
pub(crate) const WEBVIEW2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --enable-features=WebRtcAllowH265Receive,PlatformHEVCDecoderSupport --autoplay-policy=no-user-gesture-required";

/// 모바일에서 목록 화면이 뜨는 출처. 이 출처에서는 shim 이 동작하지 않는다.
#[cfg(mobile)]
fn home_origins(app: &AppHandle) -> Vec<String> {
    viewer::home_origins(app.config().build.dev_url.as_ref(), tauri::is_dev())
}

fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    let builder = WebviewWindowBuilder::new(app, MAIN_LABEL, WebviewUrl::App("index.html".into()));
    #[cfg(desktop)]
    let builder = builder
        .title(MAIN_TITLE)
        .inner_size(MAIN_SIZE.0, MAIN_SIZE.1)
        .min_inner_size(MAIN_MIN_SIZE.0, MAIN_MIN_SIZE.1);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(WEBVIEW2_ARGS);
    #[cfg(mobile)]
    let builder = {
        use tauri::webview::PageLoadEvent;

        let home = home_origins(app);
        let nav_app = app.clone();
        let nav_home = home.clone();
        let load_home = home.clone();
        builder
            .initialization_script(shim::script_for_single_webview(&home))
            .on_navigation(move |target| viewer::allow_main_navigation(&nav_app, target, &nav_home))
            .on_page_load(move |window, payload| {
                let origin = payload.url().origin().ascii_serialization();
                if payload.event() != PageLoadEvent::Started || !load_home.contains(&origin) {
                    return;
                }
                // 목록 화면으로 돌아왔다. 돌아올 주소를 기억하고 Viewer 기록을 지운다.
                let app = window.app_handle();
                app.state::<AppState>().set_home_url(payload.url().clone());
                viewer::forget_viewer(app);
            })
    };
    builder.build()?;
    Ok(())
}

/// 목록 창을 앞으로 가져온다. 닫혀 있으면 다시 만든다(Viewer 창만 남아 있는 경우).
#[cfg(desktop)]
fn show_main_window(app: &AppHandle) {
    let result = match app.get_webview_window(MAIN_LABEL) {
        Some(window) => {
            // 최소화돼 있지 않으면 실패할 수 있는 호출이라 결과는 보지 않는다.
            let _ = window.unminimize();
            window.show().and_then(|()| window.set_focus())
        }
        None => create_main_window(app),
    };
    if let Err(err) = result {
        log::warn!("목록 창을 열지 못함: {err}");
    }
}

/// 개발 빌드 전용 확인 수단. `TAILPILOT_SMOKE_OPEN=first`(또는 장치 id)로 실행하면
/// 첫 탐색이 끝난 뒤 그 장치의 Viewer 를 「연결」 버튼과 같은 경로로 연다.
#[cfg(all(debug_assertions, desktop))]
fn spawn_smoke_open(app: &AppHandle) {
    use std::time::Duration;
    use tailpilot_core::model::DeviceStatus;

    const POLL: Duration = Duration::from_millis(500);
    const MAX_POLLS: u32 = 60;

    let Ok(target) = std::env::var("TAILPILOT_SMOKE_OPEN") else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for _ in 0..MAX_POLLS {
            tokio::time::sleep(POLL).await;
            let Some(report) = app.state::<AppState>().report() else {
                continue;
            };
            if !report.complete {
                continue;
            }
            let id = report
                .devices
                .iter()
                .find(|device| match target.as_str() {
                    "first" => device.status == DeviceStatus::Online,
                    wanted => device.id == wanted,
                })
                .map(|device| device.id.clone());
            match id {
                Some(id) => match commands::open_device(&app, &id, None) {
                    Ok(()) => log::info!("확인용 자동 연결을 시작함"),
                    Err(err) => log::error!("확인용 자동 연결 실패: {err}"),
                },
                None => log::error!("확인용 자동 연결: 대상 장치가 목록에 없음"),
            }
            return;
        }
        log::error!("확인용 자동 연결: 탐색이 끝나지 않음");
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let store = Store::load(data_dir.join(HOSTS_FILE))?;
    // 설정은 읽지 못해도 기본값으로 뜬다. 저장된 호스트 목록은 다르다. 읽지 못한 채로 뜨면
    // 다음 저장이 그 파일을 덮어쓸 수 있어서, 그때는 켜지 않는다.
    let settings = SettingsStore::load_or_default(data_dir.join(SETTINGS_FILE));
    let user_agent = format!("TailPilot/{}", app.package_info().version);
    let prober = Prober::new(&user_agent)?;
    let local_host = LocalHost::new(&user_agent)?;
    app.manage(AppState::new(store, settings, prober, local_host));
    create_main_window(app.handle())?;
    #[cfg(all(debug_assertions, desktop))]
    spawn_smoke_open(app.handle());
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 우리 코드는 개발 빌드에서 자세히, 라이브러리(mDNS, HTTP 등)는 늘 요점만 남긴다.
    let own_level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };
    let log_plugin = tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Info)
        .level_for("tailpilot_lib", own_level)
        .level_for("tailpilot_core", own_level)
        .level_for("tauri_runtime_wry", own_level)
        .build();
    let builder = tauri::Builder::default();
    // 두 번째로 실행된 앱은 이미 떠 있는 쪽의 목록 창을 앞으로 가져오고 끝난다.
    // 저장소 파일(hosts.json)을 두 프로세스가 따로 쓰는 일도 막는다.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        show_main_window(app);
    }));
    // Tailscale 앱과 OS 설정 화면을 다루는 Kotlin 플러그인을 등록한다.
    #[cfg(target_os = "android")]
    let builder = builder.plugin(android_bridge::init());
    // opener 플러그인은 기본값으로 모든 WebView 에 클릭 가로채기 스크립트를 넣는다. 그 스크립트는
    // `target=_blank` 링크의 기본 동작을 막고 자기 명령을 부르는데, 그 명령은 어느 창에도 허용하지 않았다.
    // 그대로 두면 원본 Viewer 의 「새 창으로 모니터 열기」 링크가 아무 일도 하지 않는다.
    // 스크립트를 끄면 새 창 요청이 Viewer 창의 `on_new_window` 로 온다. 우리는 Rust 쪽 `open_url` 만 쓴다.
    let opener_plugin = tauri_plugin_opener::Builder::new()
        .open_js_links_on_click(false)
        .build();
    let app = builder
        .plugin(log_plugin)
        .plugin(opener_plugin)
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_devices,
            commands::refresh_devices,
            commands::add_host,
            commands::remove_host,
            commands::rename_host,
            commands::host_details,
            commands::open_viewer,
            commands::close_viewer,
            commands::list_viewers,
            commands::open_external,
            tailscale::tailscale_status,
            tailscale::tailscale_connect,
            tailscale::tailscale_switch_account,
            tailscale::tailscale_open_app,
            local_host::local_host_status,
            local_host::local_host_start,
            local_host::local_host_open,
            setup::get_setup_status,
            setup::set_lan_discovery,
            setup::set_viewer_window,
            setup::mark_onboarding_seen,
            setup::open_settings_target,
            bridge::viewer_report,
            bridge::viewer_clipboard_read,
            bridge::viewer_clipboard_write,
            bridge::viewer_set_fullscreen,
            bridge::viewer_exit,
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("TailPilot 을 시작하지 못했습니다");
    app.run(|_app, _event| {
        // macOS 에서 Dock 아이콘을 눌렀을 때 목록 창이 닫혀 있으면 다시 연다.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            show_main_window(_app);
        }
    });
}
