//! 데스크톱의 Viewer 창: 장치(모니터)마다 창을 하나씩 만든다.

use std::time::Duration;

use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use super::*;
use crate::shim;
use crate::viewer_registry::limit_title;

const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 480.0;
const MIN_HEIGHT: f64 = 320.0;
/// 전체 화면 전환 애니메이션이 끝난 뒤 실제 상태를 읽기 위한 대기 시간.
const FULLSCREEN_SETTLE: Duration = Duration::from_millis(700);

pub fn open(
    app: &AppHandle,
    addr: &HostAddress,
    title: &str,
    display_id: Option<&str>,
    token: Option<&str>,
) -> CommandResult<()> {
    let origin = addr.origin();
    let url = start_url(addr, display_id, token)?;
    let wanted_path = display_id.map(|_| url.path().to_string());
    if let Some(window) = existing_window(app, &origin, wanted_path.as_deref()) {
        if token.is_some() {
            window.navigate(url).map_err(CommandError::internal)?;
        }
        return focus(&window);
    }
    create_window(app, &origin, url, title)
}

pub fn close(app: &AppHandle, origin: &str) -> CommandResult<()> {
    let labels = app.state::<AppState>().viewers().labels_for(origin);
    for label in labels {
        if let Some(window) = app.get_webview_window(&label) {
            window.close().map_err(CommandError::internal)?;
        }
    }
    Ok(())
}

/// shim 의 `viewer_exit`: 데스크톱에서는 그 창을 닫는다.
pub fn exit(webview: &Webview) -> CommandResult<()> {
    webview.window().close().map_err(CommandError::internal)
}

pub fn set_fullscreen(webview: &Webview, on: bool) -> CommandResult<()> {
    let state = webview.state::<AppState>();
    state.viewers().set_fullscreen(webview.label(), on);
    webview
        .window()
        .set_fullscreen(on)
        .map_err(CommandError::internal)
}

pub fn is_focused(webview: &Webview) -> bool {
    webview.window().is_focused().unwrap_or(false)
}

fn existing_window(
    app: &AppHandle,
    origin: &str,
    wanted_path: Option<&str>,
) -> Option<WebviewWindow> {
    let labels = app.state::<AppState>().viewers().labels_for(origin);
    labels
        .into_iter()
        .filter_map(|label| app.get_webview_window(&label))
        .find(|window| match wanted_path {
            None => true,
            Some(path) => window.url().map(|url| url.path() == path).unwrap_or(false),
        })
}

fn focus(window: &WebviewWindow) -> CommandResult<()> {
    // 최소화돼 있지 않으면 실패할 수 있는 호출이라 결과는 보지 않는다.
    let _ = window.unminimize();
    window.show().map_err(CommandError::internal)?;
    window.set_focus().map_err(CommandError::internal)
}

fn create_window(app: &AppHandle, origin: &str, url: Url, title: &str) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let label = {
        let mut viewers = state.viewers();
        // 이 함수는 호스트가 내려준 페이지의 `window.open` 으로도 불린다. 창 수에 끝을 둔다.
        if !viewers.has_room(origin) {
            return Err(CommandError::new(
                ErrorCode::NotFound,
                "이 장치의 창을 더 열 수 없습니다",
            ));
        }
        let label = viewers.allocate_label(origin);
        // shim 이 창 생성 직후 바로 보고할 수 있으므로 먼저 등록한다.
        viewers.insert(&label, origin, Some(title.to_string()));
        label
    };
    if let Err(err) = build_window(app, &label, origin, url, title) {
        state.viewers().remove(&label);
        return Err(err);
    }
    if let Some(current) = state.viewers().aggregate(origin) {
        emit_state(app, &current);
    }
    Ok(())
}

fn build_window(
    app: &AppHandle,
    label: &str,
    origin: &str,
    url: Url,
    title: &str,
) -> CommandResult<()> {
    ensure_capability(app, label, origin)?;
    let origin_url = parse_origin(origin)?;

    let nav_app = app.clone();
    let nav_origin = origin_url.clone();
    let popup_app = app.clone();
    let popup_origin = origin.to_string();
    let popup_origin_url = origin_url.clone();
    let popup_title = title.to_string();
    let download_origin = origin_url.clone();

    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(title)
        .inner_size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .initialization_script(shim::script_for_origin(origin))
        .on_navigation(move |target| allow_navigation(&nav_app, target, &nav_origin))
        .on_new_window(move |target, _features| {
            handle_new_window(
                &popup_app,
                target,
                &popup_origin,
                &popup_origin_url,
                &popup_title,
            );
            NewWindowResponse::Deny
        })
        .on_document_title_changed(|window, title| handle_title(&window, &title))
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                restore_fullscreen_state(&window);
            }
        })
        .on_download(move |webview, event| handle_download(&webview, event, &download_origin));
    // WebView2 는 클립보드 접근을 켜 두지 않으면 Viewer 가 복사할 때마다 권한 창을 띄운다.
    #[cfg(windows)]
    let builder = builder
        .additional_browser_args(crate::WEBVIEW2_ARGS)
        .enable_clipboard_access();

    let window = builder.build().map_err(CommandError::internal)?;
    let event_app = app.clone();
    let event_label = label.to_string();
    window.on_window_event(move |event| match event {
        WindowEvent::Destroyed => handle_destroyed(&event_app, &event_label),
        WindowEvent::Resized(_) => schedule_fullscreen_check(&event_app, &event_label),
        _ => {}
    });
    Ok(())
}

/// 탐색은 이 창의 호스트 안에서만 허용하고, 그 밖의 주소는 기본 브라우저로 넘긴다.
fn allow_navigation(app: &AppHandle, target: &Url, origin: &Url) -> bool {
    if target.origin() == origin.origin() || target.scheme() == "about" {
        return true;
    }
    open_external(app, target);
    false
}

/// Viewer 가 `target=_blank` 로 여는 `/display/<id>` 는 우리 창으로 하나 더 연다.
fn handle_new_window(app: &AppHandle, target: Url, origin: &str, origin_url: &Url, title: &str) {
    if target.origin() != origin_url.origin() {
        open_external(app, &target);
        return;
    }
    let app = app.clone();
    let origin = origin.to_string();
    let title = title.to_string();
    // 이 핸들러 안에서 창을 만들면 Windows 에서 교착이 생기므로 다른 스레드에서 만든다.
    std::thread::spawn(move || {
        let result = match existing_window(&app, &origin, Some(target.path())) {
            Some(window) => focus(&window),
            None => create_window(&app, &origin, target, &title),
        };
        if let Err(err) = result {
            log::warn!("추가 Viewer 창을 열지 못함: {err}");
        }
    });
}

fn handle_title(window: &WebviewWindow, title: &str) {
    // 문서 제목은 호스트가 내려준 페이지가 정한다. 창과 첫 화면에 넘기기 전에 길이를 줄인다.
    let title = limit_title(title);
    if let Err(err) = window.set_title(&title) {
        log::debug!("창 제목 설정 실패: {err}");
    }
    let app = window.app_handle();
    let next = app
        .state::<AppState>()
        .viewers()
        .set_title(window.label(), &title);
    if let Some(next) = next {
        emit_state(app, &next);
    }
}

/// 새로 뜬 문서는 전체 화면이 아니라고 알고 시작한다. 창이 전체 화면인 채로 페이지가
/// 다시 뜨면(새로 고침, 인증 뒤 이동) 알려 줘야 Viewer 의 전체 화면 버튼이 맞게 보인다.
fn restore_fullscreen_state(window: &WebviewWindow) {
    if !window.is_fullscreen().unwrap_or(false) {
        return;
    }
    if let Err(err) = window.eval(ANNOUNCE_FULLSCREEN) {
        log::debug!("전체 화면 상태 전달 실패: {err}");
    }
}

/// 호스트가 주는 파일(`/api/files/download`)만 받아 다운로드 폴더에 둔다.
fn handle_download(webview: &Webview, event: DownloadEvent<'_>, origin: &Url) -> bool {
    match event {
        DownloadEvent::Requested { url, destination } => {
            if url.origin() != origin.origin() {
                log::warn!("다른 출처의 다운로드를 막음");
                return false;
            }
            let Ok(dir) = webview.path().download_dir() else {
                log::warn!("다운로드 폴더를 찾지 못함");
                return false;
            };
            *destination = download::unique_destination(&dir, destination.as_os_str());
            true
        }
        DownloadEvent::Finished { success, .. } => {
            if !success {
                log::warn!("다운로드가 끝나지 못함");
            }
            true
        }
        _ => true,
    }
}

fn handle_destroyed(app: &AppHandle, label: &str) {
    let next = app.state::<AppState>().viewers().remove(label);
    if let Some(next) = next {
        emit_state(app, &next);
    }
}

/// 사용자가 OS 버튼으로 전체 화면을 켜고 끈 경우를 shim 에 알려 Viewer 의 표시를 맞춘다.
/// 전환 도중에는 값이 흔들리므로 잠시 뒤 한 번만 읽는다.
fn schedule_fullscreen_check(app: &AppHandle, label: &str) {
    if !app
        .state::<AppState>()
        .viewers()
        .begin_fullscreen_check(label)
    {
        return;
    }
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FULLSCREEN_SETTLE).await;
        let state = app.state::<AppState>();
        state.viewers().end_fullscreen_check(&label);
        let Some(window) = app.get_webview_window(&label) else {
            return;
        };
        let Ok(actual) = window.is_fullscreen() else {
            return;
        };
        if !state.viewers().set_fullscreen(&label, actual) {
            return;
        }
        let script =
            format!("window.__tailpilot && window.__tailpilot.onNativeFullscreen({actual});");
        if let Err(err) = window.eval(script) {
            log::debug!("전체 화면 상태 전달 실패: {err}");
        }
    });
}
