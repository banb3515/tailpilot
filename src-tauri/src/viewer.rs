//! Viewer 창 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호스트가 내려준 Viewer 를 앱 창의 최상위 문서로 열고 shim 을 주입한다.
//! 데스크톱은 장치마다 창을 만들고, 모바일은 `main` WebView 하나를 호스트 주소로 보낸다.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use tailpilot_core::address::{HostAddress, pairing_path};
use tauri::ipc::CapabilityBuilder;
use tauri::{AppHandle, Emitter, Manager, Url, Webview};
use tauri_plugin_opener::OpenerExt;

use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::state::AppState;
use crate::viewer_registry::{ViewerState, hash_origin};

pub const MAIN_LABEL: &str = "main";
pub const EVENT_VIEWER_STATE: &str = "viewer://state";

/// shim 이 부를 수 있는 명령의 권한 이름. `build.rs` 의 명령 목록에서 자동으로 만들어진다.
const VIEWER_PERMISSIONS: [&str; 5] = [
    "allow-viewer-report",
    "allow-viewer-clipboard-read",
    "allow-viewer-clipboard-write",
    "allow-viewer-set-fullscreen",
    "allow-viewer-exit",
];

const MAX_DISPLAY_ID_LEN: usize = 128;
const FALLBACK_DOWNLOAD_NAME: &str = "download";

/// 처음 열 주소. 토큰이 있으면 호스트가 쿠키를 심도록 `/t/<토큰>` 으로 연다.
fn start_url(
    addr: &HostAddress,
    display_id: Option<&str>,
    token: Option<&str>,
) -> CommandResult<Url> {
    let mut url = Url::parse(&addr.url("/")).map_err(CommandError::internal)?;
    if let Some(token) = token {
        url.set_path(&pairing_path(token));
        return Ok(url);
    }
    if let Some(display) = display_id {
        if display.is_empty() || display.len() > MAX_DISPLAY_ID_LEN {
            return Err(CommandError::not_found("모니터"));
        }
        url.path_segments_mut()
            .map_err(|()| CommandError::internal("경로를 가질 수 없는 주소"))?
            .clear()
            .push("display")
            .push(display);
    }
    Ok(url)
}

fn parse_origin(origin: &str) -> CommandResult<Url> {
    Url::parse(origin).map_err(CommandError::internal)
}

pub fn emit_state(app: &AppHandle, state: &ViewerState) {
    #[cfg(mobile)]
    if main_shows_host(app) {
        return;
    }
    if let Err(err) = app.emit_to(MAIN_LABEL, EVENT_VIEWER_STATE, state) {
        log::debug!("Viewer 상태 전달 실패: {err}");
    }
}

fn open_external(app: &AppHandle, url: &Url) {
    if !matches!(url.scheme(), "http" | "https") {
        log::warn!("외부로 열 수 없는 주소 형식: {}", url.scheme());
        return;
    }
    if let Err(err) = app.opener().open_url(url.as_str(), None::<&str>) {
        log::warn!("기본 브라우저로 열지 못함: {err}");
    }
}

/// 이 창이 맡은 호스트 출처에 한해서만 shim 명령을 허용하는 권한을 등록한다.
fn ensure_capability(app: &AppHandle, label: &str, origin: &str) -> CommandResult<()> {
    let id = format!("viewer-cap-{label}-{:016x}", hash_origin(origin));
    let state = app.state::<AppState>();
    if !state.viewers().mark_capability(&id) {
        return Ok(());
    }
    let mut capability = CapabilityBuilder::new(&id)
        .remote(format!("{origin}/*"))
        .local(false)
        .window(label);
    for permission in VIEWER_PERMISSIONS {
        capability = capability.permission(permission);
    }
    app.add_capability(capability)
        .map_err(CommandError::internal)
}

/// shim 명령을 부른 WebView 가 등록된 Viewer 이고, 지금 주소가 그 호스트 출처인지 확인한다.
/// 권한 설정이 이미 같은 조건을 걸지만, 페이지가 다른 곳으로 옮겨 간 경우를 한 번 더 막는다.
pub fn caller_origin(webview: &Webview) -> CommandResult<String> {
    let state = webview.state::<AppState>();
    let origin = state
        .viewers()
        .origin_of(webview.label())
        .map(str::to_string)
        .ok_or_else(|| CommandError::not_found("Viewer 창"))?;
    let current = webview.url().map_err(CommandError::internal)?;
    if current.origin() != parse_origin(&origin)?.origin() {
        return Err(CommandError::new(
            ErrorCode::NotFound,
            "이 창에 등록된 호스트가 아닙니다",
        ));
    }
    Ok(origin)
}

/// 같은 이름이 있으면 `이름 (1).확장자` 처럼 번호를 붙인다.
fn unique_destination(dir: &Path, suggested: &OsStr) -> PathBuf {
    let name = Path::new(suggested)
        .file_name()
        .unwrap_or(OsStr::new(FALLBACK_DOWNLOAD_NAME));
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let stem = first
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(FALLBACK_DOWNLOAD_NAME)
        .to_string();
    let extension = first
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_string);
    (1u32..)
        .map(|n| match &extension {
            Some(ext) => dir.join(format!("{stem} ({n}).{ext}")),
            None => dir.join(format!("{stem} ({n})")),
        })
        .find(|candidate| !candidate.exists())
        .unwrap_or(first)
}

#[cfg(desktop)]
mod desktop {
    use std::time::Duration;

    use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
    use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

    use super::*;
    use crate::shim;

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
    fn handle_new_window(
        app: &AppHandle,
        target: Url,
        origin: &str,
        origin_url: &Url,
        title: &str,
    ) {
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
        if let Err(err) = window.set_title(title) {
            log::debug!("창 제목 설정 실패: {err}");
        }
        let app = window.app_handle();
        let next = app
            .state::<AppState>()
            .viewers()
            .set_title(window.label(), title);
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
        let script = "window.__tailpilot && window.__tailpilot.onNativeFullscreen(true);";
        if let Err(err) = window.eval(script) {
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
                *destination = unique_destination(&dir, destination.as_os_str());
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
}

/// 모바일의 `main` WebView 하나가 갈 수 있는 곳을 정하는 규칙.
#[cfg(any(mobile, test))]
mod single_webview;

#[cfg(mobile)]
mod mobile {
    use super::single_webview::Navigation;
    use super::*;

    pub fn open(
        app: &AppHandle,
        addr: &HostAddress,
        title: &str,
        display_id: Option<&str>,
        token: Option<&str>,
    ) -> CommandResult<()> {
        let origin = addr.origin();
        let url = start_url(addr, display_id, token)?;
        let main = app
            .get_webview_window(MAIN_LABEL)
            .ok_or_else(|| CommandError::internal("main 창이 없습니다"))?;
        ensure_capability(app, MAIN_LABEL, &origin)?;
        {
            let state = app.state::<AppState>();
            let mut viewers = state.viewers();
            viewers.remove(MAIN_LABEL);
            viewers.insert(MAIN_LABEL, &origin, Some(title.to_string()));
        }
        let moved = main.navigate(url).map_err(CommandError::internal);
        if moved.is_err() {
            // 이동을 시작하지 못했으면 목록 화면이 그대로 떠 있다. 등록을 되돌려야
            // 목록 화면이 계속 이벤트를 받는다.
            app.state::<AppState>().viewers().remove(MAIN_LABEL);
        }
        moved
    }

    pub fn close(app: &AppHandle, _origin: &str) -> CommandResult<()> {
        go_home(app)
    }

    /// shim 의 `viewer_exit`: 목록 화면으로 돌아간다.
    pub fn exit(webview: &Webview) -> CommandResult<()> {
        go_home(webview.app_handle())
    }

    pub fn set_fullscreen(_webview: &Webview, _on: bool) -> CommandResult<()> {
        // 모바일은 화면 전체가 이미 WebView 다.
        Ok(())
    }

    pub fn is_focused(_webview: &Webview) -> bool {
        true
    }

    /// `main` WebView 가 호스트의 페이지를 맡고 있는가. 그동안에는 첫 화면용 이벤트를 보내지 않는다.
    /// Tauri 는 이벤트를 그 WebView 의 지금 문서에 스크립트로 넣으므로, 보내면 장치 목록 같은
    /// 내용이 호스트가 내려준 페이지에 들어간다.
    pub fn main_shows_host(app: &AppHandle) -> bool {
        let state = app.state::<AppState>();
        state.viewers().origin_of(MAIN_LABEL).is_some()
    }

    /// 목록 화면이 다시 떴을 때 남아 있는 Viewer 기록을 지운다.
    pub fn forget_viewer(app: &AppHandle) {
        let next = app.state::<AppState>().viewers().remove(MAIN_LABEL);
        if let Some(next) = next {
            emit_state(app, &next);
        }
    }

    /// `main` WebView 는 목록 화면과, 지금 열어 둔 호스트로만 갈 수 있다.
    pub fn allow_main_navigation(app: &AppHandle, target: &Url, home_origins: &[String]) -> bool {
        let state = app.state::<AppState>();
        let viewer_origin = state.viewers().origin_of(MAIN_LABEL).map(str::to_string);
        match single_webview::judge(target, home_origins, viewer_origin.as_deref()) {
            Navigation::Allow => true,
            Navigation::External => {
                open_external_off_ui_thread(app, target);
                false
            }
            Navigation::Block => {
                log::warn!("웹 주소가 아닌 탐색을 막음: {}", target.scheme());
                false
            }
        }
    }

    /// 탐색 판단은 Android 의 화면(UI) 스레드에서 불린다. 외부 앱을 여는 호출은 그 스레드에 일을
    /// 맡기고 끝나기를 기다리므로, 여기서 바로 부르면 서로를 기다리며 앱이 멈춘다.
    fn open_external_off_ui_thread(app: &AppHandle, target: &Url) {
        let app = app.clone();
        let target = target.clone();
        tauri::async_runtime::spawn_blocking(move || open_external(&app, &target));
    }

    fn go_home(app: &AppHandle) -> CommandResult<()> {
        let state = app.state::<AppState>();
        let home = state
            .home_url()
            .ok_or_else(|| CommandError::internal("목록 화면 주소를 모릅니다"))?;
        let main = app
            .get_webview_window(MAIN_LABEL)
            .ok_or_else(|| CommandError::internal("main 창이 없습니다"))?;
        // Viewer 기록은 여기서 지우지 않는다. 목록 화면이 실제로 뜰 때 `forget_viewer` 가 지운다.
        // 그때까지는 호스트의 페이지가 떠 있으므로 첫 화면용 이벤트가 계속 막혀 있어야 한다.
        main.navigate(home).map_err(CommandError::internal)
    }
}

#[cfg(desktop)]
pub use desktop::{close, exit, is_focused, open, set_fullscreen};
#[cfg(mobile)]
pub use mobile::{
    allow_main_navigation, close, exit, forget_viewer, is_focused, main_shows_host, open,
    set_fullscreen,
};
#[cfg(mobile)]
pub use single_webview::home_origins;

#[cfg(test)]
mod tests {
    use super::*;

    fn address(origin: &str) -> HostAddress {
        HostAddress::parse_origin(origin).expect("주소")
    }

    #[test]
    fn viewer_windows_are_granted_only_shim_commands() {
        // 첫 화면용 명령(Tailscale 연결, 호스트 켜기, 설정 열기 등)은 호스트가 내려준 페이지에 주지 않는다.
        assert!(
            VIEWER_PERMISSIONS
                .iter()
                .all(|permission| permission.starts_with("allow-viewer-"))
        );
    }

    #[test]
    fn start_url_defaults_to_root() {
        let url = start_url(&address("https://desk.tail1234.ts.net:7443"), None, None)
            .expect("주소 생성");
        assert_eq!(url.as_str(), "https://desk.tail1234.ts.net:7443/");
    }

    #[test]
    fn start_url_encodes_display_id_as_one_segment() {
        let url = start_url(
            &address("https://desk.tail1234.ts.net:7443"),
            Some("DISPLAY 1/2"),
            None,
        )
        .expect("주소 생성");
        assert_eq!(url.path(), "/display/DISPLAY%201%2F2");
    }

    #[test]
    fn start_url_prefers_pairing_path_when_token_is_given() {
        let url = start_url(
            &address("http://192.168.0.10:7444"),
            Some("1"),
            Some("ABC123"),
        )
        .expect("주소 생성");
        assert_eq!(url.as_str(), "http://192.168.0.10:7444/t/ABC123");
    }

    #[test]
    fn start_url_rejects_empty_or_oversized_display_id() {
        let addr = address("http://192.168.0.10:7444");
        assert!(start_url(&addr, Some(""), None).is_err());
        let long = "x".repeat(MAX_DISPLAY_ID_LEN + 1);
        assert!(start_url(&addr, Some(&long), None).is_err());
    }

    #[test]
    fn unique_destination_keeps_name_when_free_and_numbers_when_taken() {
        let dir = std::env::temp_dir().join(format!("tailpilot-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("임시 폴더");
        let first = unique_destination(&dir, OsStr::new("report.pdf"));
        assert_eq!(first, dir.join("report.pdf"));
        std::fs::write(&first, b"x").expect("파일 쓰기");
        let second = unique_destination(&dir, OsStr::new("report.pdf"));
        assert_eq!(second, dir.join("report (1).pdf"));
        std::fs::remove_dir_all(&dir).expect("임시 폴더 삭제");
    }

    #[test]
    fn unique_destination_ignores_directories_in_suggested_name() {
        let dir = std::env::temp_dir();
        let path = unique_destination(&dir, OsStr::new("../../etc/tailpilot-x-not-there"));
        assert_eq!(path, dir.join("tailpilot-x-not-there"));
    }
}
