//! 모바일의 Viewer: `main` WebView 하나를 호스트 주소로 보냈다가 목록 화면으로 되돌린다.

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

/// shim 의 `viewer_set_fullscreen`: 시스템 막대(상태 막대, 내비게이션 막대)를 숨기거나 되돌린다.
///
/// 실제로 적용된 값이 요청과 다르면 거절한다. 그래야 shim 이 전체 화면이 됐다고 페이지에 알리지 않는다.
/// 목록 화면으로 돌아가는 사이에 도착한 요청이 그런 경우다. 목록 화면으로 돌아오면 Android 쪽
/// (`MainActivity`)이 막대를 스스로 되돌리므로, 여기서 따로 끄지 않아도 된다.
pub async fn set_fullscreen(webview: &Webview, on: bool) -> CommandResult<()> {
    let applied = hide_system_bars(webview.app_handle(), on).await?;
    let state = webview.state::<AppState>();
    state.viewers().set_fullscreen(webview.label(), applied);
    if applied == on {
        Ok(())
    } else {
        Err(CommandError::new(
            ErrorCode::NotFound,
            "호스트의 페이지가 떠 있지 않아 전체 화면을 바꿀 수 없습니다",
        ))
    }
}

/// 시스템 막대를 숨기거나(`hide` 가 참) 되돌리고, 실제로 숨겨졌는지를 돌려준다.
#[cfg(target_os = "android")]
async fn hide_system_bars(app: &AppHandle, hide: bool) -> CommandResult<bool> {
    crate::android_bridge::set_viewer_fullscreen(app, hide)
        .await
        .map_err(CommandError::internal)
}

/// iOS 는 대상 플랫폼이 아니라서 시스템 막대를 건드리지 않고 요청대로 됐다고 답한다.
#[cfg(not(target_os = "android"))]
async fn hide_system_bars(_app: &AppHandle, hide: bool) -> CommandResult<bool> {
    Ok(hide)
}

/// 시스템 막대가 숨겨진 채로 호스트의 페이지가 다시 떴으면 그 문서에 전체 화면이라고 알린다.
///
/// 데스크톱은 페이지가 다 떴을 때 알린다(`restore_fullscreen_state`). 모바일은 shim 이 상태를 보고할 때
/// 알린다. 새 문서의 shim 은 뜨자마자 한 번 보고하고, 이미 아는 상태면 아무것도 하지 않으므로 보고마다
/// 불러도 된다.
pub fn announce_fullscreen(webview: &Webview) {
    let state = webview.state::<AppState>();
    let is_fullscreen = state.viewers().fullscreen(webview.label()) == Some(true);
    if !is_fullscreen {
        return;
    }
    if let Err(err) = webview.eval(ANNOUNCE_FULLSCREEN) {
        log::debug!("전체 화면 상태 전달 실패: {err}");
    }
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
