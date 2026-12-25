//! 데스크톱의 Viewer 창: 장치(모니터)마다 창을 하나씩 만든다.

use std::time::Duration;

use tailpilot_core::setup::ViewerWindowMode;
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use super::*;
use crate::shim;
use crate::viewer_registry::{
    PROBE_INTERVAL, PROBE_SCRIPT, ProbeVerdict, is_alive_answer, limit_title,
};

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

/// 페이지가 실패한 창을 전체 화면에서 꺼낸다(7절의 「전체 화면에서 나오기」).
///
/// 페이지가 실패를 보고했을 때와 페이지가 답하지 않게 됐을 때 셸이 부른다. Windows 의 전체 화면 창에는 제목
/// 막대도 닫기 단추도 없어서, 페이지가 죽으면 화면에 누를 것이 남지 않는다. 언제 부르는지는
/// `viewer_registry/liveness.rs` 가 정한다.
pub fn leave_fullscreen(webview: &Webview) {
    if let Err(err) = set_fullscreen(webview, false) {
        log::warn!("실패한 Viewer 창을 전체 화면에서 꺼내지 못함: {err}");
        return;
    }
    // 페이지가 살아 있으면 전체 화면 단추가 맞게 보이도록 알린다. 죽은 페이지에는 닿지 않는다.
    tell_page_fullscreen(webview, false);
}

/// 전체 화면인 Viewer 창을 모두 평소 창으로 되돌린다. Windows 의 트레이 메뉴가 부른다(15절).
///
/// 기록이 아니라 창이 알려 주는 상태를 본다. 다른 길이 모두 듣지 않을 때 쓰는 마지막 수단이기 때문이다.
#[cfg(windows)]
pub fn leave_fullscreen_everywhere(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        let is_viewer = label.starts_with(crate::viewer_registry::VIEWER_LABEL_PREFIX);
        if is_viewer && window.is_fullscreen().unwrap_or(false) {
            leave_fullscreen(window.as_ref());
        }
    }
}

pub fn is_focused(webview: &Webview) -> bool {
    webview.window().is_focused().unwrap_or(false)
}

/// 네이티브 창의 전체 화면이 바뀌었다고 그 창의 shim 에 알린다. shim 은 이미 아는 상태면 아무것도 하지 않는다.
fn tell_page_fullscreen(webview: &Webview, on: bool) {
    let script = format!("window.__tailpilot && window.__tailpilot.onNativeFullscreen({on});");
    if let Err(err) = webview.eval(script) {
        log::debug!("전체 화면 상태 전달 실패: {err}");
    }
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

/// 새로 만드는 Viewer 창을 전체 화면으로 열 것인가. 설정(`viewerWindow`, 12절)만 본다.
///
/// 장치의 첫 창, 모니터를 골라 여는 창, 호스트의 페이지가 새 창으로 여는 창이 모두 이 답을 쓴다.
/// 이미 열린 창을 앞으로 가져올 때는 묻지 않는다(그 창의 지금 상태를 그대로 둔다).
fn opens_fullscreen(mode: ViewerWindowMode) -> bool {
    match mode {
        ViewerWindowMode::Fullscreen => true,
        ViewerWindowMode::Window => false,
    }
}

fn create_window(app: &AppHandle, origin: &str, url: Url, title: &str) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let starts_fullscreen = opens_fullscreen(state.app_settings().viewer_window);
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
    let window = match build_window(app, &label, origin, url, title) {
        Ok(window) => window,
        Err(err) => {
            state.viewers().remove(&label);
            return Err(err);
        }
    };
    if starts_fullscreen {
        enter_fullscreen_on_open(app, &window);
    }
    watch_page(app, &label);
    if let Some(current) = state.viewers().aggregate(origin) {
        emit_state(app, &current);
    }
    Ok(())
}

/// 방금 만든 창을 전체 화면으로 바꾼다.
///
/// 만들 때부터 전체 화면으로 주는 `WebviewWindowBuilder::fullscreen(true)` 는 쓰지 않는다. 창을 평소 크기로
/// 만든 다음 shim 의 `viewer_set_fullscreen` 이 쓰는 함수([`set_fullscreen`])로 바꾼다. 기록과 창이 그때와 같은
/// 길로 바뀌고, 페이지에는 첫 문서가 다 떴을 때 [`restore_fullscreen_state`] 가 알린다.
///
/// 그렇게 정한 까닭(tauri 2.13.1, tauri-runtime-wry 2.14, tao 0.38 의 코드를 읽었다. 실행해 보지는 않았다):
/// - macOS: 만들 때부터 전체 화면이면 tao 가 창의 틀을 `inner_size` 가 아니라 화면 전체로 잡는다. 전체 화면에서
///   나오면 OS 가 그 틀로 되돌리므로 화면을 가득 채운 창이 남는다. 평소 크기로 만들고 바꾸면 나왔을 때
///   [`DEFAULT_WIDTH`] × [`DEFAULT_HEIGHT`] 창이 된다. 전환은 OS 가 애니메이션과 함께 한다.
/// - Windows: 두 방법이 같은 코드로 간다(tao 가 창을 만든 다음 같은 전체 화면 함수를 부른다). 테두리 없는
///   전체 화면이고, 나오면 들어가기 전의 자리와 크기로 돌아간다.
/// - 잃는 것: macOS 에서 만들 때부터 준 전체 화면은 OS 가 전환을 거절해도(다른 화면 전환이 도는 중일 때 등)
///   tao 가 0.5초마다 다시 시도한다. 여기서는 다시 시도하지 않는다. 거절되면 창은 평소 크기로 남는다.
///
/// 거절될 때는 크기 변경 이벤트가 오지 않으므로 확인을 따로 한 번 예약한다. 그 확인이 기록을 창이 알려 주는
/// 상태로 고치고 페이지에 알린다.
///
/// 그 확인의 한계(macOS): tao 는 전환을 요청받은 때부터 전체 화면이라고 답하고, OS 가 실패를 알렸을 때
/// (`windowDidFailToEnterFullScreen:`)만 되돌린다. 그래서 확인이 고치는 것은 그때까지 OS 가 알린 거절뿐이다.
/// 알림이 확인보다 늦거나 오지 않으면 창은 평소 크기인데 기록과 페이지는 전체 화면으로 남는다. 코드를
/// 따라가 보면 그때 Viewer 의 전체 화면 단추를 한 번 누르면 다시 맞춰지지만, 이것도 실행해 본 것은 아니다.
fn enter_fullscreen_on_open(app: &AppHandle, window: &WebviewWindow) {
    if let Err(err) = set_fullscreen(window.as_ref(), true) {
        // 창은 이미 열렸다. 전체 화면이 되지 않으면 평소 크기의 창으로 쓴다.
        log::warn!("새 Viewer 창을 전체 화면으로 바꾸지 못함: {err}");
    }
    schedule_fullscreen_check(app, window.label());
}

fn build_window(
    app: &AppHandle,
    label: &str,
    origin: &str,
    url: Url,
    title: &str,
) -> CommandResult<WebviewWindow> {
    ensure_capability(app, label, origin)?;
    let origin_url = parse_origin(origin)?;
    // 키 설정(12절)은 창을 만드는 지금 읽는다. 장치의 첫 창도, 호스트의 페이지가 새 창으로 여는 창도 이 함수로
    // 만들어지므로 둘 다 지금의 값을 받는다. 이미 만든 창에는 닿지 않는다.
    let keys = shim::KeySettings::from(app.state::<AppState>().app_settings());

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
        .initialization_script(shim::script_for_origin(origin, keys))
        // tauri 는 창에 끌어 놓은 것을 스스로 받아 창 이벤트로 바꾸고 페이지에는 주지 않는다. 원본의 파일 끌어 놓기
        // (7절의 「파일 보내기」)가 들으려면 엔진이 받아야 하므로 이 창에서는 그 처리기를 끈다. 목록 창은 그대로 둔다.
        // 페이지가 받지 않은 드롭은 엔진의 기본 동작으로 가고, 아래의 탐색과 새 창 처리기가 거른다.
        .disable_drag_drop_handler()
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
    Ok(window)
}

/// 이 창에 그대로 띄울 주소인가. 이 창의 호스트 출처이거나 `about:` 일 때뿐이다.
///
/// 창에 끌어 놓은 파일을 호스트의 페이지가 받지 않으면(연결되기 전, 파일이 아닌 것) 엔진은 그 파일의 주소
/// (`file:`)로 창을 옮기려 한다. 그 주소는 어느 호스트의 출처와도 같지 않으므로 여기서 걸린다.
fn stays_in_window(target: &Url, origin: &Url) -> bool {
    target.origin() == origin.origin() || target.scheme() == "about"
}

/// 탐색은 이 창의 호스트 안에서만 허용하고, 그 밖의 웹 주소는 기본 브라우저로 넘긴다. 웹 주소가 아니면 열지 않는다.
fn allow_navigation(app: &AppHandle, target: &Url, origin: &Url) -> bool {
    if stays_in_window(target, origin) {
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
    // 문서 제목은 호스트가 내려준 페이지가 정한다. 창과 첫 화면에 넘기기 전에 다듬고 길이를 줄인다.
    // 남는 글자가 없으면(빈 제목, 보이지 않는 글자뿐인 제목) 지금의 창 제목과 기록을 그대로 둔다.
    let Some(title) = limit_title(title) else {
        return;
    };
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
/// 뜨면(처음부터 전체 화면으로 연 창의 첫 문서, 새로 고침, 인증 뒤 이동) 알려 줘야 Viewer 의
/// 전체 화면 버튼이 맞게 보이고, 그 버튼으로 전체 화면에서 나올 수 있다.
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
/// 처음부터 전체 화면으로 연 창이 실제로 전체 화면이 됐는지도 이것으로 확인한다.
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
        tell_page_fullscreen(window.as_ref(), actual);
    });
}

/// 방금 만든 창의 페이지가 살아 있는지 지켜본다(7절의 「페이지 감시」). 창이 닫히면 스스로 끝난다.
///
/// shim 은 상태가 바뀔 때만 보고하므로, 페이지를 그리던 프로세스가 죽거나 호스트의 문서가 끝내 뜨지 않으면
/// 셸이 알 길이 없다. 그래서 [`PROBE_INTERVAL`] 마다 창에 묻는다. 무엇을 죽은 것으로 보는지는
/// `viewer_registry/liveness.rs` 가 정한다.
fn watch_page(app: &AppHandle, label: &str) {
    let Some(watch) = app.state::<AppState>().viewers().begin_watch(label) else {
        return;
    };
    let app = app.clone();
    let label = label.to_string();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(PROBE_INTERVAL).await;
            if !probe_page(&app, &label, watch) {
                return;
            }
        }
    });
}

/// 감시의 한 차례: 지난 물음들에 답이 없었으면 실패로 알리고, 창에 다시 묻는다. 감시를 이어 가면 `true`.
fn probe_page(app: &AppHandle, label: &str, watch: u64) -> bool {
    let verdict = app.state::<AppState>().viewers().probe_tick(label, watch);
    let Some(window) = app.get_webview_window(label) else {
        return false;
    };
    match verdict {
        ProbeVerdict::Stop => return false,
        ProbeVerdict::Probe => {}
        ProbeVerdict::Unresponsive {
            state,
            leave_fullscreen: leaves,
        } => {
            // 장치의 이름과 주소는 기록에 남기지 않는다.
            log::warn!("Viewer 의 페이지가 답하지 않아 연결 실패로 표시함");
            emit_state(app, &state);
            if leaves {
                leave_fullscreen(window.as_ref());
            }
        }
    }
    let answer_app = app.clone();
    let answer_label = label.to_string();
    let asked = window.eval_with_callback(PROBE_SCRIPT, move |answer| {
        if is_alive_answer(&answer) {
            note_page_alive(&answer_app, &answer_label, watch);
        }
    });
    if let Err(err) = asked {
        log::debug!("Viewer 의 페이지에 묻지 못함: {err}");
    }
    true
}

/// 창이 물음에 답했다. 답이 없는 창으로 보이던 중이었으면 첫 화면에 되돌아온 상태를 알린다.
fn note_page_alive(app: &AppHandle, label: &str, watch: u64) {
    let recovered = app
        .state::<AppState>()
        .viewers()
        .probe_answered(label, watch);
    if let Some(state) = recovered {
        emit_state(app, &state);
    }
}

#[cfg(test)]
mod tests {
    use tailpilot_core::Platform;
    use tailpilot_core::setup::{AppSettings, ViewerWindowMode};

    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const LAN: &str = "http://192.168.0.10:7444";
    /// 호스트의 페이지가 받지 않은 드롭(연결 전의 드롭, 파일이 아닌 것)에 엔진이 창을 옮기려 할 수 있는 주소.
    const DROPPED: [&str; 8] = [
        "file:///Users/tester/Documents/report.pdf",
        "file:///C:/Users/tester/Documents/report.pdf",
        "file://desk.tail1234.ts.net/share/report.pdf",
        "file:///Users/tester/Documents/",
        "data:text/html,<p>dropped</p>",
        "blob:https://other.tail1234.ts.net:7443/0a1b2c3d",
        "javascript:alert(1)",
        "smb://192.168.0.10/share/report.pdf",
    ];

    fn url(text: &str) -> Url {
        Url::parse(text).expect("주소")
    }

    #[test]
    fn navigation_stays_in_the_window_only_inside_the_host_origin() {
        for origin in [DESK, LAN] {
            let origin = url(origin);
            for path in ["/", "/display/1", "/t/ABC123", "/?token=ABC123"] {
                let target = origin.join(path).expect("경로");
                assert!(stays_in_window(&target, &origin), "{target}");
            }
            assert!(stays_in_window(&url("about:blank"), &origin));
        }
        // 포트, 스킴, 호스트 가운데 하나만 달라도 다른 출처다.
        let origin = url(DESK);
        for other in [
            "https://desk.tail1234.ts.net/",
            "http://desk.tail1234.ts.net:7443/",
            "https://other.tail1234.ts.net:7443/",
            "https://desk.tail1234.ts.net.example.com:7443/",
            LAN,
        ] {
            assert!(!stays_in_window(&url(other), &origin), "{other}");
        }
    }

    #[test]
    fn dropped_file_can_neither_load_in_the_viewer_window_nor_open_elsewhere() {
        // 드래그 앤 드롭을 엔진에 맡겼으므로(`disable_drag_drop_handler`), 페이지가 받지 않은 드롭은 엔진의 기본 동작으로
        // 간다. 탐색이든 새 창 요청이든 이 두 판단을 거치고, 둘 다 거절하면 창은 그대로이고 아무것도 열리지 않는다.
        for origin in [DESK, LAN] {
            let origin = url(origin);
            for dropped in DROPPED {
                let target = url(dropped);
                assert!(!stays_in_window(&target, &origin), "{dropped}");
                assert!(!is_web_address(&target), "{dropped}");
            }
        }
    }

    #[test]
    fn new_window_opens_in_fullscreen_only_when_the_setting_says_so() {
        assert!(opens_fullscreen(ViewerWindowMode::Fullscreen));
        assert!(!opens_fullscreen(ViewerWindowMode::Window));
    }

    #[test]
    fn new_window_follows_the_platform_default_when_the_user_never_chose() {
        // 설정 파일이 없거나 이 설정이 생기기 전의 파일이면 플랫폼의 기본값을 쓴다(12절): macOS 만 전체 화면이다.
        // 이 빌드가 도는 플랫폼의 값(`AppSettings::default()`)으로 보면 Windows 에서 테스트가 깨진다.
        let never_chosen = |platform| AppSettings::defaults_for(platform).viewer_window;
        assert!(opens_fullscreen(never_chosen(Platform::Macos)));
        assert!(!opens_fullscreen(never_chosen(Platform::Windows)));
        assert!(!opens_fullscreen(never_chosen(Platform::Linux)));
    }
}
