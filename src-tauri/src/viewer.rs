//! Viewer 창 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호스트가 내려준 Viewer 를 앱 창의 최상위 문서로 열고 shim 을 주입한다.
//! 데스크톱은 장치마다 창을 만들고, 모바일은 `main` WebView 하나를 호스트 주소로 보낸다.

use tailpilot_core::address::{HostAddress, pairing_path};
use tauri::ipc::CapabilityBuilder;
use tauri::{AppHandle, Emitter, Manager, Url, Webview};
use tauri_plugin_opener::OpenerExt;

use crate::connect::OpenRequest;
use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::state::AppState;
#[cfg(mobile)]
use crate::viewer_registry::OpenStanding;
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
/// 시작하므로, 이미 전체 화면인 창(모바일은 시스템 막대를 숨긴 화면)에 문서가 다시 뜨면(새로 고침, 인증 뒤
/// 이동) 이것으로 알려 준다. shim 은 이미 아는 상태면 아무것도 하지 않는다.
///
/// 설정에 따라 전체 화면으로 여는 데스크톱 창의 첫 문서에는 쓰지 않는다. 그 창은 숨은 채로 만들어져 아직 전체
/// 화면이 아니고, 화면에 보이면서 전체 화면으로 바꿀 때 페이지에 알린다(`desktop::first_report`).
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

/// 장치의 상태를 첫 화면에 알린다. 기록의 잠금을 쥔 채로 부르지 않는다([`tell_until_current`]).
pub fn tell_state(app: &AppHandle, told: &ViewerState) {
    tell_until_current(&app.state::<AppState>(), told, |state| {
        emit_state(app, state)
    });
}

/// 장치의 상태를 `emit` 으로 알리고, 그사이 기록이 바뀌었으면 지금 상태를 이어서 알린다.
///
/// 기록을 바꾸는 일과 알리는 일은 한 잠금 안에 있지 않다. 다른 스레드가 그 틈에 기록을 바꾸고 먼저 알리면,
/// 여기서 알리는 낡은 상태가 마지막이 된다. 그 뒤로는 알릴 일이 없어서 첫 화면의 줄이 「연결 중」에, 또는 이미
/// 지워진 실패 기록의 안내에 멈춘다. 방금 알린 것이 지금 상태일 때까지 되풀이한다. 고쳐 알리는 사이에도 또 바뀔
/// 수 있다. 창 쪽과 shim 의 보고(`bridge.rs`), 연결의 길목(`connect.rs`)이 모두 이것으로 알린다.
pub fn tell_until_current(state: &AppState, told: &ViewerState, emit: impl Fn(&ViewerState)) {
    let mut told = told.clone();
    loop {
        emit(&told);
        let now = state
            .viewers()
            .aggregate(&told.id)
            .unwrap_or_else(|| ViewerState::closed(&told.id));
        if now == told {
            return;
        }
        told = now;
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

/// `stated`(문서가 스스로 밝힌 `location.origin`)가 `registered`(그 WebView 의 열기에 등록된 출처)와 같은 출처인가.
///
/// 글이 아니라 출처로 견준다. 셸은 포트를 늘 적고(`:443`) `location.origin` 은 기본 포트를 적지 않는다. 엔진이
/// 스스로 그린 문서의 출처는 「null」이라 주소로 읽히지 않고, 밝히지 않은 것과 함께 다른 출처로 친다.
pub fn is_same_origin(registered: &str, stated: Option<&str>) -> bool {
    stated
        .and_then(|stated| Url::parse(stated).ok())
        .is_some_and(|stated| is_page_of(Some(registered), &stated))
}

/// 이동할 것이 없는 열기면 그 자리에서 끝내고 `true` 를 돌려준다(`connect::Shell::settle_in_place`).
///
/// 그 장치(모니터를 골랐으면 그 모니터)의 창이 이미 있고 쓸 토큰이 없을 때다. 있는 창을 다루면 끝이라 호스트가
/// 지금 답하는지는 묻지 않는다. 토큰이 있으면 열려 있는 창도 토큰 주소로 이동하므로 확인부터 한다.
#[cfg(desktop)]
pub fn settle_in_place(
    app: &AppHandle,
    request: &OpenRequest,
    has_token: bool,
) -> CommandResult<bool> {
    if has_token {
        return Ok(false);
    }
    let display_id = request.display_id.as_deref();
    let url = start_url(&request.addr, display_id, None)?;
    let wanted_path = display_id.map(|_| url.path().to_string());
    let origin = request.addr.origin();
    if desktop::existing_window(app, &origin, wanted_path.as_deref()).is_none() {
        return Ok(false);
    }
    // 있는 창을 어떻게 할지(앞으로 가져온다)는 여는 쪽이 정한다.
    //
    // 위에서 본 창이 이 사이에 닫혔으면 여는 쪽은 창을 새로 만든다. 그 창은 호스트가 답하는지 확인하지 않고
    // 만들어지지만 숨은 채로 시작하므로, 호스트가 답하지 않아도 엔진의 화면이 보이지 않는다. 그 페이지가 보고하지
    // 않으면 창은 없어지고 목록 화면이 알린다. 그 틈을 막으려면 여는 쪽을 둘로 나눠야 해서 그대로 둔다.
    desktop::open(app, &request.addr, &request.title, display_id, None)?;
    Ok(true)
}

/// 이동할 것이 없는 열기면 `true` 를 돌려준다(`connect::Shell::settle_in_place`).
///
/// `main` 이 이미 그 장치로 가 있으면(가는 중 포함) 더 할 일이 없다. 다시 보내면 같은 열기를 처음부터 다시 시작한다.
/// 목록 화면으로 돌아가는 중이면 거절한다. 그 화면이 뜨기 전에는 호스트가 답해도 열 수 없다.
#[cfg(mobile)]
pub fn settle_in_place(
    app: &AppHandle,
    request: &OpenRequest,
    _has_token: bool,
) -> CommandResult<bool> {
    let origin = request.addr.origin();
    let standing = app
        .state::<AppState>()
        .viewers()
        .open_standing(MAIN_LABEL, &origin);
    match standing {
        OpenStanding::Returning => Err(CommandError::new(
            ErrorCode::Withheld,
            mobile::RETURNING_HOME,
        )),
        OpenStanding::AlreadyThere => Ok(true),
        OpenStanding::Elsewhere => Ok(false),
    }
}

/// 페이지 로드가 끝났다는 알림(`on_page_load` 의 `Finished`)을 받는다. 그 주소가 이 WebView 에 등록된 호스트의
/// 페이지일 때만 플랫폼 쪽([`page_finished`])에 넘긴다.
///
/// 엔진은 빈 문서나 다른 출처의 주소로도 끝 알림을 보낸다. 주소가 그 호스트의 것이 아니면 호스트의 문서가 떴는지
/// 물을 까닭이 없다. 알림은 화면(UI) 스레드에서 온다.
pub fn host_page_finished(webview: &Webview, url: &Url) {
    let registered = webview
        .state::<AppState>()
        .viewers()
        .origin_of(webview.label())
        .map(str::to_string);
    if is_page_of(registered.as_deref(), url) {
        page_finished(webview);
    }
}

/// `url` 이 `registered`(그 WebView 에 등록된 호스트의 출처)의 페이지인가.
fn is_page_of(registered: Option<&str>, url: &Url) -> bool {
    registered
        .and_then(|origin| Url::parse(origin).ok())
        .is_some_and(|origin| origin.origin() == url.origin())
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
pub use desktop::{
    close, exit, first_report, is_focused, leave_fullscreen, open, page_finished, set_fullscreen,
};
#[cfg(mobile)]
pub use mobile::{
    allow_main_navigation, announce_fullscreen, cancel_open, close, exit, first_report,
    forget_viewer, is_focused, main_shows_host, note_host_document, open, page_finished,
    set_fullscreen, uncover_launcher,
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
    fn finished_load_counts_only_when_it_is_a_page_of_the_registered_host() {
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let url = |text: &str| Url::parse(text).expect("주소");

        for page in ["/", "/display/1", "/t/ABC123", "/?x=1#y"] {
            let finished = url(DESK).join(page).expect("경로");
            assert!(is_page_of(Some(DESK), &finished), "{finished}");
        }
        // 다른 출처, 빈 문서, 엔진이 스스로 띄운 화면의 주소는 그 호스트의 페이지가 아니다.
        // 이런 로드가 끝난 것을 보고 호스트의 문서가 떴는지 물으면 안 된다.
        for other in [
            "http://desk.tail1234.ts.net:7443/",
            "https://desk.tail1234.ts.net/",
            "http://192.168.0.10:7444/",
            "http://tauri.localhost/index.html",
            "about:blank",
            "chrome-error://chromewebdata/",
            "data:text/html,<p>x</p>",
        ] {
            assert!(!is_page_of(Some(DESK), &url(other)), "{other}");
        }
    }

    #[test]
    fn finished_load_in_a_webview_that_holds_no_host_is_ignored() {
        const DESK: &str = "https://desk.tail1234.ts.net:7443";
        let finished = Url::parse(DESK).expect("주소");

        // 목록 화면으로 돌아와 등록이 지워진 뒤에 늦게 온 알림이다.
        assert!(!is_page_of(None, &finished));
        // 등록된 글이 주소로 읽히지 않으면 견줄 출처가 없다.
        assert!(!is_page_of(Some("desk"), &finished));
    }

    #[test]
    fn origin_stated_by_a_document_is_compared_as_an_origin_not_as_text() {
        const DEFAULT_PORT: &str = "https://desk.tail1234.ts.net:443";
        const PLAIN: &str = "http://192.168.0.10:80";

        // 기본 포트는 적든 빼든 같은 출처다.
        for stated in [DEFAULT_PORT, "https://desk.tail1234.ts.net"] {
            assert!(is_same_origin(DEFAULT_PORT, Some(stated)), "{stated}");
        }
        assert!(is_same_origin(PLAIN, Some("http://192.168.0.10")));

        for other in [
            Some("http://desk.tail1234.ts.net"),
            Some("https://desk.tail1234.ts.net:7443"),
            Some("https://laptop.tail1234.ts.net"),
            Some("desk.tail1234.ts.net"),
            Some("null"),
            Some(""),
            None,
        ] {
            assert!(!is_same_origin(DEFAULT_PORT, other), "{other:?}");
        }
        // 출처가 없는 주소끼리는 글이 같아도 같은 출처가 아니다.
        assert!(!is_same_origin("about:blank", Some("about:blank")));
    }

    #[test]
    fn page_of_every_kind_of_address_passes_the_origin_check() {
        // 사용자가 적는 주소와, 그 주소로 뜬 문서의 `location.origin`. 뒤의 것은 브라우저의 규칙(WHATWG URL)대로
        // 적은 글이다. 여기서 하나라도 걸리면 멀쩡한 창이 20초 동안 숨어 있다가 실패로 끝난다.
        for (typed, stated) in [
            (
                "https://Desk.Tail1234.ts.net:443",
                "https://desk.tail1234.ts.net",
            ),
            (
                "https://desk.tail1234.ts.net.",
                "https://desk.tail1234.ts.net:7443",
            ),
            ("http://192.168.0.10", "http://192.168.0.10:7444"),
            ("http://192.168.0.10:80", "http://192.168.0.10"),
            ("http://192.168.0.10:443", "http://192.168.0.10:443"),
            ("http://DESK.local:7444", "http://desk.local:7444"),
            ("http://[::1]:7444", "http://[::1]:7444"),
            ("http://[FE80:0:0:0:0:0:0:1]:80", "http://[fe80::1]"),
            (
                "http://[::ffff:192.168.0.10]:7444",
                "http://[::ffff:c0a8:a]:7444",
            ),
        ] {
            let registered = address(typed).origin();

            assert!(is_same_origin(&registered, Some(stated)), "{typed}");
            // 토큰 주소도 같은 출처에서 뜬다.
            let opened = start_url(&address(typed), None, Some("ABC123")).expect("주소");
            assert!(is_page_of(Some(&registered), &opened), "{typed}");
        }
    }

    #[test]
    fn state_reported_by_a_page_is_told_the_way_that_never_ends_on_a_stale_one() {
        // 보고를 반영한 뒤 알리기 전에 다른 스레드가 그 창을 실패로 끝낼 수 있다. 낡은 상태가 마지막이면 그 줄이
        // 「연결 중」에 멈춘다. 명령은 WebView 없이 부를 수 없어서 알리는 줄이 그대로 있는지를 본다.
        const BRIDGE: &str = include_str!("bridge.rs");
        let command = BRIDGE
            .split_once("pub fn viewer_report(")
            .and_then(|(_, rest)| rest.split_once("\n}"))
            .map(|(body, _)| body)
            .expect("viewer_report");

        assert!(command.contains("viewer::tell_state("));
        assert!(!command.contains("emit_state("));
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
