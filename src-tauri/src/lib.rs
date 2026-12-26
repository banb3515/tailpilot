//! TailPilot 앱 셸. 구조는 `docs/ARCHITECTURE.md` 를 따른다.

// Android 에서만 쓴다. 규칙 부분은 데스크톱에서도 테스트하려고 테스트 빌드에 넣는다.
#[cfg(any(target_os = "android", test))]
mod android_bridge;
#[cfg(any(target_os = "android", test))]
mod android_shortcuts;
#[cfg(any(target_os = "android", test))]
mod android_widget;
// 창을 모두 닫아도 앱을 띄워 두는 일과 창 없이 닿는 메뉴는 데스크톱에만 있다.
#[cfg(desktop)]
mod background;
mod bridge;
// Windows 에서만 쓴다. 값이 맞는지는 다른 OS 의 테스트에서도 본다.
#[cfg(any(windows, test))]
mod browser_args;
mod commands;
mod connect;
#[cfg(desktop)]
mod desktop_menu;
mod error;
mod home_widget;
mod hosts;
// 조종받는 Mac 에서만 쓴다. 규칙 부분은 다른 OS 에서도 테스트하려고 테스트 빌드에 넣는다.
#[cfg(any(target_os = "macos", test))]
mod input_source;
mod local_host;
mod quick_connect;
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

/// 저장된 호스트의 파일 이름. Android 의 위젯도 앱 데이터 폴더에서 같은 파일을 읽는다(읽기만 한다).
pub(crate) const HOSTS_FILE: &str = "hosts.json";
const SETTINGS_FILE: &str = "settings.json";

#[cfg(desktop)]
const MAIN_TITLE: &str = "TailPilot";
#[cfg(desktop)]
const MAIN_SIZE: (f64, f64) = (980.0, 680.0);
#[cfg(desktop)]
const MAIN_MIN_SIZE: (f64, f64) = (360.0, 520.0);

#[cfg(windows)]
pub(crate) use browser_args::WEBVIEW2_ARGS;

/// 모바일에서 목록 화면이 뜨는 출처. 이 출처에서는 shim 이 동작하지 않는다.
#[cfg(mobile)]
fn home_origins(app: &AppHandle) -> Vec<String> {
    viewer::home_origins(app.config().build.dev_url.as_ref(), tauri::is_dev())
}

/// 목록 창(모바일은 하나뿐인 `main`)을 만든다. 새로 만든 창은 앞에 뜨고 포커스를 받는다.
fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    main_window_builder(app).build()?;
    Ok(())
}

/// 목록 창을 만들되 포커스는 주지 않는다. macOS 에서는 앱도 앞으로 가져오지 않는다.
#[cfg(desktop)]
fn create_main_window_unfocused(app: &AppHandle) -> tauri::Result<()> {
    main_window_builder(app).focused(false).build()?;
    Ok(())
}

fn main_window_builder(app: &AppHandle) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle> {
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
                if !load_home.contains(&origin) {
                    // 목록 화면이 아니다. 로드가 끝났으면 뜬 것이 호스트의 문서인지 묻는 자리로 넘긴다(7절).
                    if payload.event() == PageLoadEvent::Finished {
                        viewer::host_page_finished(window.as_ref(), payload.url());
                    }
                    return;
                }
                let app = window.app_handle();
                match payload.event() {
                    // 목록 화면으로 돌아왔다. 돌아올 주소를 기억하고 Viewer 기록을 지운다.
                    PageLoadEvent::Started => {
                        app.state::<AppState>().set_home_url(payload.url().clone());
                        viewer::forget_viewer(app);
                    }
                    // 목록 화면이 다 떴다. 실패했거나 사용자가 그만둔 열기의 가림 화면을 이제 내린다(6절).
                    // 그다음에, 앱 바로 가기로 온 연결 요청이 이 화면을 기다리고 있으면 연다(15절). 이 순서라야
                    // 그 요청이 올리는 가림 화면보다 내리기가 먼저 적힌다.
                    PageLoadEvent::Finished => {
                        viewer::uncover_launcher(app);
                        #[cfg(target_os = "android")]
                        android_shortcuts::launcher_loaded(app);
                    }
                }
            })
    };
    builder
}

/// 목록 창을 앞으로 가져온다. 닫혀 있으면 다시 만든다(Viewer 창만 남아 있거나, 창 없이 떠 있는 경우).
#[cfg(desktop)]
pub(crate) fn show_main_window(app: &AppHandle) {
    let result = match app.get_webview_window(MAIN_LABEL) {
        Some(window) => bring_forward(&window),
        None => create_main_window(app),
    };
    if let Err(err) = result {
        log::warn!("목록 창을 열지 못함: {err}");
    }
}

/// 떠 있는 창을 앞으로 가져와 포커스를 준다. 최소화돼 있으면 되돌린다. 목록 창과 Viewer 창이 같이 쓴다.
#[cfg(desktop)]
pub(crate) fn bring_forward(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    // 최소화돼 있지 않으면 실패할 수 있는 호출이라 결과는 보지 않는다.
    let _ = window.unminimize();
    window.show()?;
    window.set_focus()
}

/// 목록 창을 화면에 나오게만 한다. 닫혀 있으면 만든다. 사용자가 하던 일에서 포커스를 가져오지 않는다.
///
/// 화면에 보인 적 없는 Viewer 창이 실패해서 그 알림을 보일 때만 쓴다(`viewer/desktop/failure.rs`).
#[cfg(desktop)]
pub(crate) fn show_main_window_unfocused(app: &AppHandle) {
    let result = match app.get_webview_window(MAIN_LABEL) {
        Some(window) => {
            // 최소화돼 있지 않으면 실패할 수 있는 호출이라 결과는 보지 않는다.
            let _ = window.unminimize();
            window.show()
        }
        None => create_main_window_unfocused(app),
    };
    if let Err(err) = result {
        log::warn!("목록 창을 포커스 없이 보이지 못함: {err}");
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
                Some(id) => match commands::open_device(&app, &id, None).await {
                    Ok(connect::Opened::Started) => log::info!("확인용 자동 연결을 시작함"),
                    Ok(connect::Opened::Failed(reason)) => {
                        log::error!("확인용 자동 연결: 장치에 닿지 못함: {reason:?}")
                    }
                    Err(err) => log::error!("확인용 자동 연결 실패: {err}"),
                },
                None => log::error!("확인용 자동 연결: 대상 장치가 목록에 없음"),
            }
            return;
        }
        log::error!("확인용 자동 연결: 탐색이 끝나지 않음");
    });
}

/// 데스크톱에서 앱을 켤 때: 창 없이 닿는 메뉴를 붙이고, 첫 창을 정한다(15절).
///
/// `--connect <장치 id>` 로 실행됐으면(Windows 의 점프 목록) 목록 창을 만들지 않고 그 장치를 바로 연다.
/// 열지 못하면 그때 목록 창이 뜬다.
#[cfg(desktop)]
fn start_desktop(app: &AppHandle) -> tauri::Result<()> {
    if desktop_menu::install(app) {
        background::spawn_refresh_loop(app);
    }
    match desktop_menu::launch_args::connect_request_os(std::env::args_os().skip(1)) {
        Some(id) => desktop_menu::connect(app, id),
        None => create_main_window(app)?,
    }
    Ok(())
}

/// 데스크톱의 앱 이벤트.
#[cfg(desktop)]
fn handle_run_event(app: &AppHandle, event: &tauri::RunEvent) {
    // 마지막 창이 닫혀도 끝내지 않는다. macOS 는 Dock 에, Windows 는 트레이 아이콘에 남는다.
    if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
        let reachable = desktop_menu::reachable_without_windows(app);
        if background::keeps_running(*code, reachable) {
            api.prevent_exit();
        }
    }
    // macOS 에서 Dock 아이콘을 누르거나 앱을 다시 열면 쓰던 창으로 돌아간다(15절). 그러려고 어느 창을 마지막에
    // 썼는지 적어 둔다.
    #[cfg(target_os = "macos")]
    match event {
        tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } => desktop_menu::dock::come_back(app, *has_visible_windows),
        tauri::RunEvent::WindowEvent { label, event, .. } => {
            desktop_menu::dock::note_window_event(app, label, event);
        }
        _ => {}
    }
}

/// 호스트에 물어볼 때 밝히는 이름.
pub(crate) fn user_agent(version: &str) -> String {
    format!("TailPilot/{version}")
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let store = Store::load(data_dir.join(HOSTS_FILE))?;
    // 설정은 읽지 못해도 기본값으로 뜬다. 저장된 호스트 목록은 다르다. 읽지 못한 채로 뜨면
    // 다음 저장이 그 파일을 덮어쓸 수 있어서, 그때는 켜지 않는다.
    let settings = SettingsStore::load_or_default(data_dir.join(SETTINGS_FILE));
    let user_agent = user_agent(&app.package_info().version.to_string());
    let prober = Prober::new(&user_agent)?;
    let local_host = LocalHost::new(&user_agent)?;
    app.manage(AppState::new(store, settings, prober, local_host));
    // 이 Mac 이 조종받는 동안 Control+Space 로 입력 소스를 바꾼다(7절의 「키 설정」).
    #[cfg(target_os = "macos")]
    input_source::start(app.handle());
    #[cfg(desktop)]
    start_desktop(app.handle())?;
    #[cfg(mobile)]
    create_main_window(app.handle())?;
    // 화면에서 생긴 일(앱 바로 가기의 연결 요청, 작은 창 닫힘)은 앱 상태가 마련된 뒤부터 듣는다.
    #[cfg(target_os = "android")]
    android_bridge::listen_to_screen(app.handle());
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
    // 두 번째로 실행된 앱은 이미 떠 있는 쪽의 창을 앞으로 가져오고 끝난다(목록 창, macOS 에서는 쓰던 창).
    // `--connect <장치 id>` 로 실행됐으면 떠 있는 쪽이 그 창 대신 그 장치를 연다(15절).
    // 저장소 파일(hosts.json)을 두 프로세스가 따로 쓰는 일도 막는다.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        desktop_menu::handle_relaunch(app, &args);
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
            setup::set_picture_in_picture,
            setup::set_swap_ctrl_cmd,
            setup::set_input_source_key,
            setup::mark_onboarding_seen,
            setup::open_settings_target,
            home_widget::home_widget_status,
            home_widget::add_home_widget,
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
        #[cfg(desktop)]
        handle_run_event(_app, &_event);
    });
}
