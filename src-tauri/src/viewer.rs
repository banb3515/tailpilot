//! Viewer 창 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호스트가 내려준 Viewer 를 앱 창의 최상위 문서로 열고 shim 을 주입한다.
//! 데스크톱은 장치마다 창을 만들고, 모바일은 `main` WebView 하나를 호스트 주소로 보낸다.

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

/// 네이티브 쪽이 전체 화면이라고 shim 에 알리는 스크립트. 새로 뜬 문서는 전체 화면이 아니라고 알고
/// 시작하므로, 전체 화면인 채로 페이지가 뜨면(데스크톱에서 처음부터 전체 화면으로 연 창의 첫 문서,
/// 새로 고침, 인증 뒤 이동) 이것으로 알려 준다. shim 은 이미 아는 상태면 아무것도 하지 않는다.
const ANNOUNCE_FULLSCREEN: &str =
    "window.__tailpilot && window.__tailpilot.onNativeFullscreen(true);";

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

/// 기본 브라우저로 넘겨도 되는 주소인가. 웹 주소(`http`, `https`)뿐이다.
/// 파일(`file:`)이나 다른 앱을 여는 주소는 호스트의 페이지가 시키더라도, 창에 끌어 놓은 파일이더라도 열지 않는다.
fn is_web_address(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

fn open_external(app: &AppHandle, url: &Url) {
    if !is_web_address(url) {
        log::warn!("외부로 열 수 없는 주소 형식: {}", url.scheme());
        return;
    }
    if let Err(err) = app.opener().open_url(url.as_str(), None::<&str>) {
        log::warn!("기본 브라우저로 열지 못함: {err}");
    }
}

/// 창 이름과 호스트 출처의 조합마다 하나인 권한 이름.
fn capability_id(label: &str, origin: &str) -> String {
    format!("viewer-cap-{label}-{:016x}", hash_origin(origin))
}

/// 이 창이 맡은 호스트 출처에 한해서만 shim 명령을 허용하는 권한을 등록한다.
///
/// Tauri 에는 실행 중에 더한 권한을 지우는 방법이 없다. 그래서 같은 조합은 한 번만 등록하고,
/// 데스크톱은 닫힌 창의 이름을 다시 써서 조합의 수가 장치마다 정해진 창 수를 넘지 않게 한다.
fn ensure_capability(app: &AppHandle, label: &str, origin: &str) -> CommandResult<()> {
    let id = capability_id(label, origin);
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

#[cfg(desktop)]
mod desktop;

/// 받은 파일을 둘 자리를 정하는 규칙. 데스크톱에서만 쓴다.
#[cfg(any(desktop, test))]
mod download;

/// 모바일의 `main` WebView 하나가 갈 수 있는 곳을 정하는 규칙.
#[cfg(any(mobile, test))]
mod single_webview;

#[cfg(mobile)]
mod mobile;

#[cfg(windows)]
pub use desktop::leave_fullscreen_everywhere;
#[cfg(desktop)]
pub use desktop::{close, exit, is_focused, leave_fullscreen, open, set_fullscreen};
#[cfg(mobile)]
pub use mobile::{
    allow_main_navigation, announce_fullscreen, close, exit, forget_viewer, is_focused,
    main_shows_host, note_host_document, open, set_fullscreen,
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
    fn only_web_addresses_are_handed_to_the_default_browser() {
        for web in ["https://example.com/docs", "http://192.168.0.10:7444/"] {
            let target = Url::parse(web).expect("주소");
            assert!(is_web_address(&target), "{web}");
        }
        // 파일, 앱을 여는 주소, 스크립트는 넘기지 않는다. 호스트의 페이지가 이 기기의 파일이나 다른 앱을 열게 하지 못한다.
        for other in [
            "file:///Users/tester/Documents/report.pdf",
            "data:text/html,<p>x</p>",
            "javascript:alert(1)",
            "about:blank",
            "tel:+15550100",
            "smb://192.168.0.10/share",
            "ms-settings:privacy",
        ] {
            let target = Url::parse(other).expect("주소");
            assert!(!is_web_address(&target), "{other}");
        }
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
    fn reopened_windows_do_not_add_capabilities() {
        use crate::viewer_registry::{MAX_WINDOWS_PER_DEVICE, ViewerRegistry};

        const ORIGIN: &str = "https://desk.tail1234.ts.net:7443";
        let mut registry = ViewerRegistry::default();
        let first = registry.allocate_label(ORIGIN);
        registry.insert(&first, ORIGIN, None);
        registry.mark_capability(&capability_id(&first, ORIGIN));
        // 호스트의 페이지가 창을 하나 더 열고 그 창이 스스로 닫히는 일을 되풀이한다.
        let mut added = 0;
        for _ in 0..(MAX_WINDOWS_PER_DEVICE * 10) {
            let label = registry.allocate_label(ORIGIN);
            registry.insert(&label, ORIGIN, None);
            if registry.mark_capability(&capability_id(&label, ORIGIN)) {
                added += 1;
            }
            registry.remove(&label);
        }
        assert_eq!(added, 1, "추가 창의 권한은 처음 한 번만 만든다");
    }

    #[test]
    fn capability_is_tied_to_both_the_window_and_the_host() {
        let id = capability_id("viewer-a", "https://desk.tail1234.ts.net:7443");
        assert_ne!(
            id,
            capability_id("viewer-b", "https://desk.tail1234.ts.net:7443")
        );
        assert_ne!(id, capability_id("viewer-a", "http://192.168.0.10:7444"));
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
}
