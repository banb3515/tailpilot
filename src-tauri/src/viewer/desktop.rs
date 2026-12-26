//! 데스크톱의 Viewer 창: 장치(모니터)마다 창을 하나씩 만든다.
//!
//! 창은 숨긴 채로 만들고, 그 페이지(shim)가 처음 보고했을 때 화면에 보인다([`first_report`]). 호스트의 문서가
//! 떴다는 것은 그 보고로만 알 수 있다. 그 전에 창에 떠 있는 것은 빈 화면이거나 웹 엔진이 스스로 그린 화면
//! (오류 화면)일 수 있다. 호스트의 문서가 끝내 뜨지 않은 창은 보이지 않은 채로 없애고, 목록 화면이 까닭을
//! 알린다([`failure`]).

use std::time::Duration;

use tailpilot_core::setup::ViewerWindowMode;
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use super::*;
use crate::shim;
use crate::viewer_registry::{ViewerPhase, limit_title};

/// 호스트의 문서가 뜨지 못한 창을 없애는 일.
mod failure;
/// 창의 페이지에 묻는 일.
mod page_watch;

pub use page_watch::page_finished;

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
    let Some(window) = existing_window(app, &origin, wanted_path.as_deref()) else {
        return create_window(app, &origin, url, title);
    };
    let state = app.state::<AppState>();
    let is_revealed = state.viewers().is_revealed(window.label());
    match existing_window_step(is_revealed, token.is_some()) {
        ExistingWindowStep::Leave => Ok(()),
        ExistingWindowStep::ReturnToken => {
            state.restore_token(&origin);
            Ok(())
        }
        ExistingWindowStep::Focus => focus(&window),
        ExistingWindowStep::Navigate => {
            window.navigate(url).map_err(CommandError::internal)?;
            focus(&window)
        }
    }
}

/// 이미 있는 창을 다시 열라는 요청에 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExistingWindowStep {
    /// 그대로 둔다. 그 창은 아직 숨어 있다. 그 페이지가 보고하면 스스로 보이고, 끝내 보고하지 않으면 없어진다.
    Leave,
    /// 그대로 두고, 이 요청이 받은 토큰을 다음 연결에 쓰게 되돌린다. 숨어 있는 창은 토큰 주소로 옮기지 않는다.
    ReturnToken,
    /// 앞으로 가져온다(「창 보기」). 아무것도 불러오지 않는다.
    Focus,
    /// 토큰 주소로 옮긴 뒤 앞으로 가져온다.
    Navigate,
}

/// 이미 있는 창을 다시 열라는 요청에 할 일을 고른다.
///
/// 숨어 있는 창은 토큰이 있어도 건드리지 않는다. 앞으로 가져오면 호스트의 문서가 뜨기 전의 화면이 보인다.
/// 그때 쓰지 않은 토큰은 되돌린다. 토큰을 받지 않은 요청은 되돌릴 것이 없다. 되돌리면 그 창을 만든 열기가
/// 쓰고 있는 토큰이 다음 연결에 또 쓰인다.
///
/// 보인 창을 토큰 주소로 옮기는 것은 길목(`connect.rs`)이 호스트가 답하는지 확인한 뒤다. 토큰이 없으면 옮기지
/// 않으므로 그 확인도 없다(`settle_in_place`).
fn existing_window_step(is_revealed: bool, has_token: bool) -> ExistingWindowStep {
    match (is_revealed, has_token) {
        (false, false) => ExistingWindowStep::Leave,
        (false, true) => ExistingWindowStep::ReturnToken,
        (true, false) => ExistingWindowStep::Focus,
        (true, true) => ExistingWindowStep::Navigate,
    }
}

pub fn close(app: &AppHandle, origin: &str) -> CommandResult<()> {
    // 닫을 창을 먼저 표시해 둔다. 표시한 창은 닫히기 전에 그 페이지가 보고해도 화면에 보이지 않는다. 아직 만들고
    // 있는 창은 여기서 닫을 수 없다. 만드는 쪽이 다 만든 뒤에 표시를 보고 닫는다([`create_window`]).
    let labels = app.state::<AppState>().viewers().begin_close(origin);
    for label in labels {
        close_window(app, &label)?;
    }
    Ok(())
}

/// 그 이름의 창을 닫는다. 창이 없으면(아직 만들고 있다, 이미 닫혔다) 아무 일도 없다.
fn close_window(app: &AppHandle, label: &str) -> CommandResult<()> {
    match app.get_webview_window(label) {
        Some(window) => window.close().map_err(CommandError::internal),
        None => Ok(()),
    }
}

/// 이 창의 페이지가 등록된 뒤로 처음 보고했다(`bridge::viewer_report`). 보고의 단계는 묻지 않는다.
/// 호스트가 자기 안내를 `failed` 로 띄운 페이지도 호스트의 문서다.
///
/// 문서가 시작될 때의 이른 보고여도 창을 보인다. 원본은 처음 400ms 동안 화면의 주사율을 재는데, 숨어 있는 창은
/// 그 재는 일에 쓰는 프레임을 받지 못해 60Hz 로 굳는다.
///
/// 숨긴 채로 만든 창을 이제 화면에 보이고 앞으로 가져온 뒤, 설정에 따라 전체 화면으로 바꾼다(7절). 그 장치에
/// 남아 있던 실패 기록은 지운다. 창마다 한 번뿐이다. 뒤에 뜬 문서의 보고는 창을 다시 앞으로 가져오지 않는다.
///
/// 창을 만드는 함수([`create_window`])가 끝났는지는 보지 않는다. 페이지는 그보다 먼저 보고할 수 있다.
/// 필요한 것은 창을 만들기 전에 해 둔 등록과 지금의 설정뿐이다.
pub fn first_report(webview: &Webview) {
    let state = webview.state::<AppState>();
    let Some(first_phase) = state.viewers().reveal(webview.label()) else {
        return;
    };
    show_window(webview);
    if enters_fullscreen_when_shown(state.app_settings().viewer_window, first_phase) {
        enter_fullscreen_when_shown(webview);
    }
}

/// 숨긴 채로 만든 창을 화면에 보이고 앞으로 가져온다.
///
/// 보이지 않는 창은 포커스를 받지 못하므로 먼저 보인다. 창을 만들 때 WebView 에 포커스를 주지 않았으니
/// ([`build_window`]) 여기서 준다. 그래야 누른 키가 호스트의 페이지로 간다.
fn show_window(webview: &Webview) {
    let window = webview.window();
    let shown = window
        .show()
        .and_then(|()| window.set_focus())
        .and_then(|()| webview.set_focus());
    if let Err(err) = shown {
        log::warn!("Viewer 창을 화면에 보이고 앞으로 가져오는 일을 마치지 못함: {err}");
    }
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

pub(super) fn existing_window(
    app: &AppHandle,
    origin: &str,
    wanted_path: Option<&str>,
) -> Option<WebviewWindow> {
    // 화면에 보인 창을 먼저 본다. 「창 보기」가 아직 숨어 있는 창을 고르지 않게 한다.
    let labels = app.state::<AppState>().viewers().labels_shown_first(origin);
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
        ViewerWindowMode::Maximized | ViewerWindowMode::Window => false,
    }
}

/// 새로 만드는 Viewer 창을 최대화한 채로 만들 것인가. 어느 창이 이 답을 쓰는지는 [`opens_fullscreen`] 과 같다.
///
/// 첫 보고의 단계는 묻지 않는다. 최대화한 창에는 제목 막대와 닫기 단추가 그대로 있어서, 페이지가 실패를 알리며
/// 떠도 꺼내 줄 것이 없다.
fn opens_maximized(mode: ViewerWindowMode) -> bool {
    match mode {
        ViewerWindowMode::Maximized => true,
        ViewerWindowMode::Fullscreen | ViewerWindowMode::Window => false,
    }
}

/// 방금 화면에 보인 창을 전체 화면으로 바꿀 것인가. `first_phase` 는 그 창의 페이지가 처음 알린 단계다.
///
/// 설정이 전체 화면이어도 페이지가 실패를 알리며 떴으면(호스트가 띄운 자기 안내) 평소 창으로 둔다. 전체 화면인
/// 창의 페이지가 실패하면 평소 창으로 꺼내는 규칙(7절의 「전체 화면에서 나오기」)과 같은 까닭이다.
fn enters_fullscreen_when_shown(mode: ViewerWindowMode, first_phase: ViewerPhase) -> bool {
    opens_fullscreen(mode) && first_phase != ViewerPhase::Failed
}

/// 숨긴 창을 하나 만든다. 그 페이지가 처음 보고하면 화면에 보인다([`first_report`]).
///
/// 호스트의 페이지가 스스로 여는 추가 창(다른 모니터, `target=_blank`)도 이 길로 만든다. 그 창도 숨긴 채로
/// 시작하고 같은 기한을 받는다. 끝내 보고하지 않으면 없어지고, 그 장치에 보이는 창이 있는 동안에는 실패를
/// 따로 알리지 않는다(`failure.rs`).
///
/// 만드는 사이에 그 장치를 닫으라는 요청(「연결 끊기」)이 올 수 있다. 그때는 닫을 창이 아직 없어서 기록에 표시만
/// 남는다([`close`]). 다 만든 뒤에 그 표시를 보고 여기서 닫는다.
fn create_window(app: &AppHandle, origin: &str, url: Url, title: &str) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let (label, watch) = {
        let mut viewers = state.viewers();
        // 이 함수는 호스트가 내려준 페이지의 `window.open` 으로도 불린다. 창 수에 끝을 둔다.
        if !viewers.has_room(origin) {
            return Err(CommandError::new(
                ErrorCode::NotFound,
                "이 장치의 창을 더 열 수 없습니다",
            ));
        }
        let label = viewers.allocate_label(origin);
        // shim 이 창 생성 직후 바로 보고할 수 있으므로 먼저 등록한다. 그 창을 가리킬 감시의 번호도 이때 받는다.
        let watch = viewers.insert_watched(&label, origin, Some(title.to_string()));
        (label, watch)
    };
    if let Err(err) = build_window(app, &label, watch, origin, url, title) {
        state.viewers().remove_watched(&label, watch);
        return Err(err);
    }
    page_watch::watch_page(app, &label, watch);
    // 만드는 사이에 온 「연결 끊기」다. 창이 닫히면서 장치의 상태를 알린다([`handle_destroyed`]).
    if state.viewers().is_closing(&label, watch) {
        return close_window(app, &label);
    }
    // 기록의 잠금은 이 줄에서 놓는다. 쥔 채로 알리지 않는다.
    let opened = state.viewers().aggregate(origin);
    if let Some(opened) = opened {
        tell_state(app, &opened);
    }
    Ok(())
}

/// 방금 화면에 보인 창을 전체 화면으로 바꾼다.
///
/// 만들 때부터 전체 화면으로 주는 `WebviewWindowBuilder::fullscreen(true)` 는 쓰지 않는다. 창을 평소 크기로
/// 만들고, 보인 다음에 shim 의 `viewer_set_fullscreen` 이 쓰는 함수([`set_fullscreen`])로 바꾼다. 기록과 창이
/// 그때와 같은 길로 바뀐다. 페이지에는 여기서 바로 알린다. 첫 문서가 다 떴다는 알림([`restore_fullscreen_state`])은
/// 창을 보이기 전에 지나갔을 수 있고, 그때 창은 전체 화면이 아니었다. Windows 의 단축키 안내(4초)도 창이 보인
/// 뒤에 시작한다.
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
fn enter_fullscreen_when_shown(webview: &Webview) {
    match set_fullscreen(webview, true) {
        Ok(()) => tell_page_fullscreen(webview, true),
        // 창은 이미 보였다. 전체 화면이 되지 않으면 평소 크기의 창으로 쓴다.
        Err(err) => log::warn!("새 Viewer 창을 전체 화면으로 바꾸지 못함: {err}"),
    }
    schedule_fullscreen_check(webview.app_handle(), webview.label());
}

/// 창을 숨긴 채로 만든다. `watch` 는 이 창을 등록할 때 받은 감시의 번호다.
///
/// 호스트의 문서가 떴다고 그 페이지가 보고할 때까지 화면에 내지 않는다([`first_report`]). 숨어 있는 동안에는
/// 포커스도 주지 않는다. 주게 두면 wry 가 창을 만들면서 Windows 에서는 보이지 않는 창의 WebView 로 포커스를
/// 옮기고, macOS 에서는 앱을 앞으로 가져온다(wry 0.58 의 코드를 읽었다. 실행해 보지는 않았다). 포커스는 창을
/// 보일 때 준다([`show_window`]).
///
/// 최대화는 전체 화면과 달리 만들 때 건다. 숨어 있는 동안 끝나므로 작은 창이 먼저 보이고 커지는 일이 없다.
/// - macOS: tao 는 창을 [`DEFAULT_WIDTH`] × [`DEFAULT_HEIGHT`] 로 만든 다음 주 스레드의 다음 차례에 `zoom:` 을
///   부른다. 숨은 창은 애니메이션 없이 바로 커지고 그대로 숨어 있다(macOS 27 에서 tao 0.38 만으로 만든 창을 재
///   보았다). 보이기 직전에 걸면 창이 먼저 보이고, 그 뒤에 0.3초쯤 커진다.
/// - Windows: tao 0.38 은 숨은 창을 최대화하라고 하면 적어만 두고, 창을 보일 때 최대화한 채로 보인다. 그 전의
///   tao 는 숨은 창을 그 자리에서 보였다. 코드를 읽었고 실행해 보지는 않았다.
///
/// 어느 쪽이든 최대화를 풀면 [`DEFAULT_WIDTH`] × [`DEFAULT_HEIGHT`] 창이 된다.
fn build_window(
    app: &AppHandle,
    label: &str,
    watch: u64,
    origin: &str,
    url: Url,
    title: &str,
) -> CommandResult<()> {
    ensure_capability(app, label, origin)?;
    let origin_url = parse_origin(origin)?;
    // 키 설정과 최대화할지(12절)는 창을 만드는 지금 읽는다. 장치의 첫 창도, 호스트의 페이지가 새 창으로 여는 창도
    // 이 함수로 만들어지므로 둘 다 지금의 값을 받는다. 이미 만든 창에는 닿지 않는다.
    let settings = app.state::<AppState>().app_settings();
    let keys = shim::KeySettings::from(settings);

    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(title)
        .inner_size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .maximized(opens_maximized(settings.viewer_window))
        .visible(false)
        .focused(false)
        .initialization_script(shim::script_for_origin(origin, keys))
        // tauri 는 창에 끌어 놓은 것을 스스로 받아 창 이벤트로 바꾸고 페이지에는 주지 않는다. 원본의 파일 끌어 놓기
        // (7절의 「파일 보내기」)가 들으려면 엔진이 받아야 하므로 이 창에서는 그 처리기를 끈다. 목록 창은 그대로 둔다.
        // 페이지가 받지 않은 드롭은 엔진의 기본 동작으로 가고, 탐색과 새 창 처리기([`with_page_handlers`])가 거른다.
        .disable_drag_drop_handler();
    let builder = with_page_handlers(builder, app, origin, &origin_url, title);
    // WebView2 는 클립보드 접근을 켜 두지 않으면 Viewer 가 복사할 때마다 권한 창을 띄운다.
    #[cfg(windows)]
    let builder = builder
        .additional_browser_args(crate::WEBVIEW2_ARGS)
        .enable_clipboard_access();

    let window = builder.build().map_err(CommandError::internal)?;
    listen_to_window(app, &window, watch);
    Ok(())
}

/// 창의 페이지가 하는 일을 듣는 처리기를 붙인다: 이동, 새 창, 문서 제목, 로드, 내려받기.
fn with_page_handlers<'a>(
    builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
    app: &AppHandle,
    origin: &str,
    origin_url: &Url,
    title: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let nav_app = app.clone();
    let nav_origin = origin_url.clone();
    let popup_app = app.clone();
    let popup_origin = origin.to_string();
    let popup_origin_url = origin_url.clone();
    let popup_title = title.to_string();
    let download_origin = origin_url.clone();
    builder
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
                host_page_finished(window.as_ref(), payload.url());
            }
        })
        .on_download(move |webview, event| handle_download(&webview, event, &download_origin))
}

/// 방금 만든 창이 닫히는 것과 크기가 바뀌는 것을 듣는다.
fn listen_to_window(app: &AppHandle, window: &WebviewWindow, watch: u64) {
    let label = window.label();
    let event_app = app.clone();
    let event_label = label.to_string();
    window.on_window_event(move |event| match event {
        WindowEvent::Destroyed => handle_destroyed(&event_app, &event_label, watch),
        WindowEvent::Resized(_) => schedule_fullscreen_check(&event_app, &event_label),
        _ => {}
    });
    // 창은 위의 알림을 듣기 시작하기 전에도 닫힐 수 있다(만들자마자 온 「연결 끊기」). 그때는 닫혔다는 알림이
    // 오지 않으므로 여기서 지운다. 이미 지워졌으면 아무 일도 없다.
    if app.get_webview_window(label).is_none() {
        handle_destroyed(app, label, watch);
    }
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
            Some(window) => bring_forward_if_shown(&app, &window),
            None => create_window(&app, &origin, target, &title),
        };
        if let Err(err) = result {
            log::warn!("추가 Viewer 창을 열지 못함: {err}");
        }
    });
}

/// 호스트의 페이지가 이미 있는 창을 또 열라고 했다. 화면에 보인 창이면 앞으로 가져오고, 아직 숨어 있으면
/// 그대로 둔다.
fn bring_forward_if_shown(app: &AppHandle, window: &WebviewWindow) -> CommandResult<()> {
    let is_revealed = app
        .state::<AppState>()
        .viewers()
        .is_revealed(window.label());
    // 호스트의 페이지가 여는 창에는 토큰이 없다. 그래서 답은 「그대로 둔다」 아니면 「앞으로 가져온다」다.
    match existing_window_step(is_revealed, false) {
        ExistingWindowStep::Focus => focus(window),
        _ => Ok(()),
    }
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
        tell_state(app, &next);
    }
}

/// 새로 뜬 문서는 전체 화면이 아니라고 알고 시작한다. 창이 전체 화면인 채로 페이지가
/// 뜨면(새로 고침, 인증 뒤 이동) 알려 줘야 Viewer 의 전체 화면 버튼이 맞게 보이고, 그 버튼으로
/// 전체 화면에서 나올 수 있다. 숨어 있는 창은 전체 화면이 아니므로 그 첫 문서에는 알리지 않는다.
/// 그 창을 보이면서 전체 화면으로 바꿀 때 따로 알린다([`enter_fullscreen_when_shown`]).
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

/// 창이 닫혔다. 그 창의 기록을 지우고 장치에 남은 상태를 알린다.
fn handle_destroyed(app: &AppHandle, label: &str, watch: u64) {
    if let Some(next) = forget_window(&app.state::<AppState>(), label, watch) {
        tell_state(app, &next);
    }
}

/// 닫힌 창의 기록을 지우고 장치에 남은 상태를 돌려준다.
///
/// 실패로 끝내면서 이미 지운 창이면(`failure.rs`) 할 일이 없다. 그 이름을 새 창이 다시 쓰고 있어도 그 창의
/// 기록은 건드리지 않는다(`watch` 로 가린다).
///
/// 화면에 보인 적 없이 닫힌 창이면(페이지가 뜨기를 기다리다 누른 「연결 끊기」) 그 열기는 호스트의 문서를 보지
/// 못하고 끝난 것이다. 그 열기가 꺼내 쓴 토큰을 다음 연결에 쓰게 되돌린다. 보인 적 있는 창은 되돌리지 않는다.
/// 그 장치의 페이지가 이미 보고했고, 그 뒤에 꺼낸 토큰이 있어도 어느 열기의 것인지 알 수 없다. 그 장치에 다른
/// 창이 남았어도 되돌리지 않는다. 그 토큰을 쓰고 있는 것이 남은 창일 수 있다.
fn forget_window(state: &AppState, label: &str, watch: u64) -> Option<ViewerState> {
    let closed = state.viewers().forget_closed(label, watch)?;
    if !closed.was_revealed && !closed.has_other_windows {
        state.restore_token(&closed.origin);
    }
    Some(closed.state)
}

/// 사용자가 OS 버튼으로 전체 화면을 켜고 끈 경우를 shim 에 알려 Viewer 의 표시를 맞춘다.
/// 보이면서 전체 화면으로 바꾼 창이 실제로 전체 화면이 됐는지도 이것으로 확인한다.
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

#[cfg(test)]
mod tests;
