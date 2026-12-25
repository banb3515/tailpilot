//! 모바일의 Viewer: `main` WebView 하나를 호스트 주소로 보냈다가 목록 화면으로 되돌린다.

use super::single_webview::Navigation;
use super::*;
use crate::viewer_registry::{CloseVerdict, HOST_DOCUMENT_TIMEOUT, WatchVerdict};

/// 목록 화면으로 돌아가는 중이라 새 열기를 받지 않았을 때의 거절 문구. 첫 화면은 이 문구를 보이지 않고
/// 코드(`withheld`)에 맞는 화면 언어의 안내를 보인다.
const RETURNING_HOME: &str = "목록 화면으로 돌아가는 중이라 열지 않았습니다";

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
    let state = app.state::<AppState>();
    // 이동을 시작하기 전에 등록한다. 이때부터 목록 화면에 줄 답과 이벤트가 막힌다.
    let begun = state
        .viewers()
        .begin_open(MAIN_LABEL, &origin, Some(title.to_string()));
    let Some(serial) = begun else {
        // 포기했거나 닫아서 목록 화면을 다시 부른 참이다. 그 화면이 뜬 뒤에 다시 누르면 열린다.
        return Err(CommandError::new(ErrorCode::Withheld, RETURNING_HOME));
    };
    if let Err(err) = main.navigate(url) {
        // 이동을 시작하지 못했으면 목록 화면이 그대로 떠 있다. 등록을 되돌려야
        // 목록 화면이 계속 답과 이벤트를 받는다.
        state.viewers().end_open(MAIN_LABEL);
        return Err(CommandError::internal(err));
    }
    // 새로 여는 호스트의 문서는 아직 뜨지 않았다. 떴다는 것은 그 문서의 shim 이 보고할 때 안다.
    note_host_shown(app, false);
    watch_open(app, serial);
    Ok(())
}

/// 방금 시작한 열기를 지켜본다. 호스트의 문서가 [`HOST_DOCUMENT_TIMEOUT`] 안에 뜨지 않으면 포기한다.
///
/// 호스트가 문서를 주지 않으면(내용 없는 답, 파일을 내려받게 하는 답, 다른 출처로 넘기는 답, 답 없음)
/// 목록 화면이 그대로 떠 있는데도 답과 이벤트는 계속 막혀 있다. 누가 풀어 주지 않으면 앱을 다시 켤 때까지
/// 목록 화면을 쓸 수 없다.
fn watch_open(app: &AppHandle, serial: u64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HOST_DOCUMENT_TIMEOUT).await;
        give_up_if_stuck(&app, serial);
    });
}

/// `serial` 번 열기가 아직 호스트의 문서를 보지 못했으면 목록 화면으로 되돌린다.
///
/// 등록은 여기서 지우지 않는다. 목록 화면 주소를 다시 불러, 그 화면이 실제로 뜰 때 [`forget_viewer`] 가
/// 지우게 한다. 지금 지우면 아직 진행 중인 이동이 늦게 끝나 호스트의 페이지가 떴을 때, 목록 화면에 줄
/// 답과 이벤트가 그 페이지로 들어간다. 목록 화면을 다시 부르면 진행 중인 이동도 함께 취소된다.
/// 포기한 장치는 「연결 실패」로 남아, 다시 뜬 목록 화면이 `list_viewers` 로 읽는다.
fn give_up_if_stuck(app: &AppHandle, serial: u64) {
    let state = app.state::<AppState>();
    let verdict = state.viewers().expire_open(MAIN_LABEL, serial);
    if verdict == WatchVerdict::Leave {
        return;
    }
    log::warn!(
        "호스트의 페이지가 {}초 안에 뜨지 않아 목록 화면으로 돌아감",
        HOST_DOCUMENT_TIMEOUT.as_secs()
    );
    if let Err(err) = return_home(app) {
        // 되돌리지 못했으면 등록도 그대로 둔다. 목록 화면을 못 쓰더라도 답이 호스트의 페이지로 새지는 않는다.
        log::error!("목록 화면으로 돌아가지 못함: {err}");
    }
}

/// 목록 화면이 떠 있을 수 있는 때(포기, 목록 화면의 닫기)에 그 주소를 다시 부른다.
///
/// 부르기 전에 기록이 새 열기를 막아 두었다(`ViewerRegistry::begin_open`). 그 사이에 등록된 열기는 곧 뜨는
/// 목록 화면이 등록을 지워 버려서, 뒤따라 뜬 호스트의 페이지에 목록 화면용 답과 이벤트가 들어갈 수 있다.
/// 부르지 못했으면 그 막음을 거둔다. 목록 화면이 다시 뜰 일이 없으므로, 남겨 두면 다른 장치를 여는 길까지 없어진다.
fn return_home(app: &AppHandle) -> CommandResult<()> {
    let moved = go_home(app);
    if moved.is_err() {
        app.state::<AppState>().viewers().abandon_return();
    }
    moved
}

/// shim 이 보고했다. 호스트의 문서가 떴다는 뜻이므로 이 열기의 감시를 끝낸다.
///
/// 페이지 로드 알림(`on_page_load`)은 쓰지 않는다. API 36 에뮬레이터의 WebView 133 에서 재 보니 시작 알림은
/// 문서가 바뀔 때 오지만 호스트에 닿지 못해 뜬 오류 화면에도 오고, 끝 알림은 내용 없는 답(204)처럼 문서가
/// 바뀌지 않았을 때도 호스트 주소로 온다. Android 문서는 시작 알림이 문서가 바뀌기 전에 올 수 있다고도 한다.
/// 부르는 쪽(`viewer_report`)이 먼저 [`caller_origin`] 으로 보고한 문서가 등록된 호스트의 것인지 확인한다.
pub fn note_host_document(webview: &Webview) {
    webview.state::<AppState>().viewers().host_document_seen();
    note_host_shown(webview.app_handle(), true);
}

/// `main` WebView 에 호스트의 문서가 떠 있는지를 Android 쪽에 맞춘다. 원격 화면을 보다가 앱을 벗어났을 때
/// 작은 창(PIP)으로 남길지가 여기에 달렸다(8절). 목록 화면은 작은 창으로 남기지 않는다.
#[cfg(target_os = "android")]
fn note_host_shown(app: &AppHandle, shown: bool) {
    if crate::android_bridge::set_host_shown(app, shown) {
        sync_picture_in_picture(app);
    }
}

/// iOS 는 대상 플랫폼이 아니라서 작은 창을 다루지 않는다.
#[cfg(not(target_os = "android"))]
fn note_host_shown(_app: &AppHandle, _shown: bool) {}

/// 작은 창(PIP)에 쓰는 지금 상태를 Android 쪽에 알린다. 달라진 것이 없으면 아무것도 보내지 않는다.
///
/// 플러그인 호출은 화면(UI) 스레드에 일을 맡기고 답을 기다리므로, 부른 스레드를 붙잡지 않게 따로 돌린다.
#[cfg(target_os = "android")]
fn sync_picture_in_picture(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let read = |host_shown| picture_in_picture_state(&app, host_shown);
        crate::android_bridge::sync_picture_in_picture(&app, read).await;
    });
}

/// 설정(12절 `pictureInPicture`)과 `main` 이 맡은 장치의 원격 화면 크기를 읽어 상태를 만든다.
#[cfg(target_os = "android")]
fn picture_in_picture_state(app: &AppHandle, host_shown: bool) -> crate::android_bridge::PipState {
    let state = app.state::<AppState>();
    let viewer = {
        let viewers = state.viewers();
        viewers
            .origin_of(MAIN_LABEL)
            .and_then(|origin| viewers.aggregate(origin))
    };
    let enabled = state.app_settings().picture_in_picture;
    crate::android_bridge::PipState::of(host_shown, enabled, viewer.as_ref())
}

/// 목록 화면의 `close_viewer`. `main` 이 그 장치로 가 있으면(가는 중 포함) 목록 화면으로 되돌린다.
///
/// 포기한 열기가 남긴 「연결 실패」 표시뿐이면 표시만 지우고 닫혔다고 알린다. 목록 화면이 이미 떠 있으므로
/// 다시 부르지 않는다(다시 부르면 목록이 처음부터 다시 그려진다). 다른 장치를 여는 중에 온 것이면 그 열기를
/// 건드리지 않는다. 그때는 알림도 막혀 있어서, 목록 화면은 다음에 다시 뜰 때 표시가 없어진 것을 안다.
pub fn close(app: &AppHandle, origin: &str) -> CommandResult<()> {
    let verdict = app
        .state::<AppState>()
        .viewers()
        .close_open(MAIN_LABEL, origin);
    match verdict {
        CloseVerdict::GoHome => return_home(app),
        CloseVerdict::AlreadyHome => {
            emit_state(app, &ViewerState::closed(origin));
            Ok(())
        }
    }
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
///
/// shim 의 보고가 기록에 반영된 바로 뒤에 불리는 자리이므로, Android 에서는 방금 반영된 원격 화면의 크기도
/// 여기서 작은 창(PIP) 쪽에 맞춘다. 크기가 그대로면 아무것도 보내지 않는다.
pub fn announce_fullscreen(webview: &Webview) {
    #[cfg(target_os = "android")]
    sync_picture_in_picture(webview.app_handle());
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

/// 목록 화면이 다시 떴을 때 남아 있는 Viewer 기록을 지우고, 진행 중이던 열기의 감시도 끝낸다.
pub fn forget_viewer(app: &AppHandle) {
    note_host_shown(app, false);
    let next = app.state::<AppState>().viewers().end_open(MAIN_LABEL);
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
