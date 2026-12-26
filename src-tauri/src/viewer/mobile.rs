//! 모바일의 Viewer: `main` WebView 하나를 호스트 주소로 보냈다가 목록 화면으로 되돌린다.
//!
//! 호스트로 보낸 `main` 은 호스트의 문서가 스스로 알려 올 때까지 가려 둔다(6절의 「Android 의 가림 화면」).
//! 호스트는 연결 전 확인에 답했지만, 페이지를 받다가 실패하면 엔진이 스스로 그린 오류 화면이 뜬다. 가림 화면을
//! 언제 올리고 내릴지는 기록이 정하고(`viewer_registry/open_watch.rs`), 여기서는 기록이 바뀔 때마다 화면을
//! 거기에 맞춘다([`sync_cover`]).
//!
//! 열기가 끝나는 길과, 그때 가림 화면이 내려가는 자리:
//!
//! - 호스트의 문서를 다 읽은 뒤의 첫 보고가 왔다: 보고를 받아들이는 자리(`bridge.rs`)가 내려 둔다고 적고
//!   [`first_report`] 가 맞춘다. 문서가 시작될 때의 이른 보고에는 내리지 않는다.
//! - 호스트의 문서가 아닌 것이 떴다([`page_finished`]), 20초 안에 뜨지 않았다([`watch_open`]), 사용자가
//!   그만뒀다([`cancel_open`], [`close`]): 목록 화면을 다시 부르고, 그 화면이 다 떴을 때
//!   [`uncover_launcher`] 가 내린다.
//! - 가림 화면을 올리지 못했다, 호스트로 보내지 못했다: [`open`] 이 그 자리에서 내린다.
//! - 목록 화면을 다시 부르지 못했다: [`return_home`] 이 그 자리에서 내린다.
//! - 그래도 남았으면 화면 쪽이 25초 뒤에 그만둔다고 다시 알리고(`ScreenEvent::OpenCancelled`), 3초 뒤에
//!   스스로 내려간다.
//!
//! 가림 화면을 맞추는 일은 플러그인을 부르고 답을 기다린다. 화면(UI) 스레드에서 도는 곳(페이지 로드 알림,
//! 페이지에 물은 답, 화면이 보낸 알림)에서는 기다리지 않고 따로 돌린다([`sync_cover_detached`]).

use super::single_webview::Navigation;
use super::*;
use crate::viewer_registry::{
    CloseVerdict, FailureReason, HOST_DOCUMENT_TIMEOUT, PROBE_SCRIPT, is_shimless_answer,
};

/// 목록 화면으로 돌아가는 중이라 새 열기를 받지 않았을 때의 거절 문구. 첫 화면은 이 문구를 보이지 않고
/// 코드(`withheld`)에 맞는 화면 언어의 안내를 보인다.
pub(super) const RETURNING_HOME: &str = "목록 화면으로 돌아가는 중이라 열지 않았습니다";

/// `main` 을 호스트로 보낸다. 가림 화면이 올라온 뒤에 보내고, 보낸 뒤에는 호스트의 문서가 뜨는지 지켜본다.
///
/// 가림 화면을 올리지 못했으면 보내지 않고 실패 기록을 남긴다. 가리지 못한 채로 보내면 엔진의 오류 화면이
/// 그대로 보일 수 있다. 그때는 거절하지 않는다. 목록 화면이 실패 기록을 읽어 알린다.
pub async fn open(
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
    // 이동을 시작하기 전에 등록한다. 이때부터 목록 화면에 줄 답과 이벤트가 막히고, 가림 화면을 올려 둔다고 적힌다.
    // `main` 이 다른 장치로 가는 중이었으면 그 열기는 밀려나고, 그 열기가 꺼내 쓴 토큰은 되돌아간다.
    let begun = state.user_begins_open(MAIN_LABEL, &origin, Some(title.to_string()));
    let Some(serial) = begun else {
        // 실패했거나 닫아서 목록 화면을 다시 부른 참이다. 그 화면이 뜬 뒤에 다시 누르면 열린다.
        return Err(CommandError::new(ErrorCode::Withheld, RETURNING_HOME));
    };
    if let Err(reason) = sync_cover(app).await {
        log::warn!("가림 화면을 올리지 못해 호스트로 보내지 않음: {reason}");
        fail_uncovered(app, &origin, title, serial);
        return Ok(());
    }
    match send_to_host(&state, &main, url, serial) {
        // 가림 화면을 기다리는 사이에 사용자가 그만뒀거나 다른 열기가 `main` 을 차지했다. 뒷일은 그쪽이 한다.
        None => return Ok(()),
        Some(Err(err)) => {
            // 기록은 가림 화면을 내려 둔다고 적었다. 내린 다음에 알려야 안내가 가림 화면 밑에 뜨지 않는다.
            settle_cover(app).await;
            return Err(CommandError::internal(err));
        }
        Some(Ok(())) => {}
    }
    // 새로 여는 호스트의 문서는 아직 뜨지 않았다. 떴다는 것은 그 문서의 shim 이 보고할 때 안다.
    note_host_shown(app, false);
    watch_open(app, serial);
    Ok(())
}

/// `serial` 번 열기가 아직 호스트의 문서를 기다리는 중이면 `main` 을 `url` 로 보내고 그 결과를 돌려준다.
/// 그 사이에 끝난 열기면 보내지 않고 `None` 을 돌려준다.
///
/// 확인과 이동을 한 잠금 안에서 한다. 그 사이에 닫기가 끼어들면 닫기가 부른 목록 화면보다 이 이동이 늦게 닿아,
/// 돌아가는 중이라고 적힌 채로 호스트의 페이지가 뜬다. 이동은 요청을 넘기기만 하고 돌아오므로 잠금을 오래
/// 쥐지 않는다.
fn send_to_host(
    state: &AppState,
    main: &tauri::WebviewWindow,
    url: Url,
    serial: u64,
) -> Option<tauri::Result<()>> {
    let mut viewers = state.viewers();
    if !viewers.is_waiting(serial) {
        return None;
    }
    let moved = main.navigate(url);
    if moved.is_err() {
        // 이동을 시작하지 못했으면 목록 화면이 그대로 떠 있다. 등록을 되돌려야 목록 화면이 계속 답과 이벤트를
        // 받는다. 가림 화면도 내려 둔다고 적힌다.
        viewers.abort_open(MAIN_LABEL, serial);
    }
    Some(moved)
}

/// 가림 화면을 올리지 못한 열기를 되돌리고 그 장치에 실패 기록을 남긴다. `main` 은 목록 화면에 그대로 있다.
///
/// 올리기를 기다리는 사이에 끝난 열기(사용자가 닫았다, 다른 열기로 바뀌었다)면 손대지 않는다.
fn fail_uncovered(app: &AppHandle, origin: &str, title: &str, serial: u64) {
    let state = app.state::<AppState>();
    let undone = {
        let mut viewers = state.viewers();
        let undone = viewers.abort_open(MAIN_LABEL, serial);
        if undone {
            viewers.record_failure(origin, FailureReason::PageFailed, Some(title.to_string()));
        }
        undone
    };
    if !undone {
        return;
    }
    // 호스트로 가지도 못했다. 이 열기가 꺼낸 토큰을 다음 연결에 쓰게 되돌린다.
    state.restore_token(origin);
    // 올리지 못했다는 답이 왔어도 화면에 반쯤 남았을 수 있다. 내리라고 한 번 더 전한다.
    sync_cover_detached(app);
}

/// 방금 시작한 열기를 지켜본다. 호스트의 문서가 [`HOST_DOCUMENT_TIMEOUT`] 안에 뜨지 않으면 포기한다.
///
/// 호스트가 문서를 주지 않으면(내용 없는 답, 파일을 내려받게 하는 답, 다른 출처로 넘기는 답, 답 없음)
/// 가림 화면이 올라온 채로 답과 이벤트가 계속 막혀 있다. 누가 풀어 주지 않으면 사용자가 「취소」를 누를 때까지
/// 그대로다.
fn watch_open(app: &AppHandle, serial: u64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HOST_DOCUMENT_TIMEOUT).await;
        give_up_if_stuck(&app, serial).await;
    });
}

/// `serial` 번 열기가 아직 호스트의 문서를 보지 못했으면 실패로 끝내고 목록 화면으로 되돌린다.
async fn give_up_if_stuck(app: &AppHandle, serial: u64) {
    let state = app.state::<AppState>();
    let failed = state.viewers().expire_open(MAIN_LABEL, serial);
    let Some(origin) = failed else {
        return;
    };
    log::warn!(
        "호스트의 페이지가 {}초 안에 뜨지 않아 목록 화면으로 돌아감",
        HOST_DOCUMENT_TIMEOUT.as_secs()
    );
    leave_failed_host(app, &origin).await;
}

/// `serial` 번 열기의 `main` 에 호스트의 문서가 아닌 것이 떠 있다. 실패로 끝내고 목록 화면으로 되돌린다.
/// 이미 돌아가는 중이거나 그 열기가 끝났으면 아무것도 하지 않는다.
async fn fail_shimless(app: &AppHandle, serial: u64) {
    let state = app.state::<AppState>();
    let failed = state
        .viewers()
        .fail_open(MAIN_LABEL, serial, FailureReason::PageFailed);
    let Some(origin) = failed else {
        return;
    };
    // 장치의 이름과 주소는 기록에 남기지 않는다.
    log::warn!("호스트의 주소에 호스트의 문서가 아닌 것이 떠서 목록 화면으로 돌아감");
    leave_failed_host(app, &origin).await;
}

/// 실패로 끝낸 열기의 뒷일. 가림 화면이 올라온 뒤에 목록 화면을 다시 부른다.
///
/// 등록은 여기서 지우지 않는다. 목록 화면 주소를 다시 불러, 그 화면이 실제로 뜰 때 [`forget_viewer`] 가
/// 지우게 한다. 지금 지우면 아직 진행 중인 이동이 늦게 끝나 호스트의 페이지가 떴을 때, 목록 화면에 줄
/// 답과 이벤트가 그 페이지로 들어간다. 목록 화면을 다시 부르면 진행 중인 이동도 함께 취소된다.
/// 실패한 장치는 까닭이 실린 기록으로 남아, 다시 뜬 목록 화면이 `list_viewers` 로 읽는다.
async fn leave_failed_host(app: &AppHandle, origin: &str) {
    // 호스트의 문서를 보기 전에 실패했으면, 이 열기가 꺼낸 토큰을 다음 연결에 쓰게 되돌린다.
    // 그 장치의 페이지가 한 번이라도 보고했으면 이미 쓴 토큰이라 아무것도 하지 않는다.
    app.state::<AppState>().restore_token(origin);
    // 떠 있는 것은 호스트의 문서가 아니다. 작은 창(PIP)으로 남기지 않는다.
    note_host_shown(app, false);
    // 호스트의 문서가 뜬 뒤의 실패면 가림 화면이 내려가 있다. 다시 올린 다음에 돌아가야 목록 화면이 뜰 때까지
    // 엔진의 오류 화면이 보이지 않는다. 올리지 못했어도 돌아가는 일은 한다.
    settle_cover(app).await;
    if let Err(err) = return_home(app) {
        // 되돌리지 못했으면 등록도 그대로 둔다. 목록 화면을 못 쓰더라도 답이 호스트의 페이지로 새지는 않는다.
        log::error!("목록 화면으로 돌아가지 못함: {err}");
    }
}

/// 목록 화면이 떠 있을 수 있는 때(실패, 목록 화면의 닫기, 가림 화면의 「취소」)에 그 주소를 다시 부른다.
///
/// 부르기 전에 기록이 새 열기를 막아 두었다(`ViewerRegistry::begin_open`). 그 사이에 등록된 열기는 곧 뜨는
/// 목록 화면이 등록을 지워 버려서, 뒤따라 뜬 호스트의 페이지에 목록 화면용 답과 이벤트가 들어갈 수 있다.
/// 부르지 못했으면 그 막음을 거둔다. 목록 화면이 다시 뜰 일이 없으므로, 남겨 두면 다른 장치를 여는 길까지
/// 없어진다. 같은 까닭으로 가림 화면도 내린다. 내려 줄 목록 화면이 오지 않는다.
fn return_home(app: &AppHandle) -> CommandResult<()> {
    let moved = go_home(app);
    if moved.is_err() {
        app.state::<AppState>().viewers().abandon_return();
        sync_cover_detached(app);
    }
    moved
}

/// `main` 에 뜬 호스트의 페이지가 이 열기에서 처음 보고했다(`bridge::viewer_report`). 보고의 단계는 묻지 않는다.
/// 호스트가 자기 안내를 `failed` 로 띄운 페이지도 호스트의 문서다. 가림 화면을 기록이 바라는 대로 맞춘다.
///
/// 내려 둔다고 적는 일은 그 보고를 받아들인 자리가 했다(`ViewerRegistry::host_document_reported`). 문서가
/// 시작될 때의 이른 보고와 목록 화면으로 돌아가는 중에 온 보고에는 적지 않으므로, 그때는 여기서 화면에 전할 것이
/// 없다. 이른 보고가 처음이었으면 문서를 다 읽은 뒤의 첫 보고에 한 번 더 불리고, 가림 화면은 그때 내려간다.
/// 명령이 화면(UI) 스레드에서 돌 수 있어 기다리지 않는다.
pub fn first_report(webview: &Webview) {
    sync_cover_detached(webview.app_handle());
}

/// `main` 에 등록된 호스트의 페이지가 다 떴다(`host_page_finished`). 뜬 것이 호스트의 문서인지 묻는다.
///
/// 호스트의 주소로 로드가 끝났어도 문서는 호스트의 것이 아닐 수 있다. 엔진이 스스로 그린 오류 화면, HTML 이
/// 아닌 답, 문서가 바뀌지 않는 답(204)이 그렇고, 그런 문서에는 shim 이 없다. 답이 정확히 0 이면 그 열기를
/// 실패로 끝내고 목록 화면으로 돌아간다. 그 밖의 답(shim 이 있다, 답이 없다)은 무시한다. 호스트의 문서가 뜬
/// 뒤에 페이지가 다시 불려 온 경우에도 같다.
///
/// 화면(UI) 스레드에서 불리고 답도 그 스레드로 온다. 플러그인을 부르거나 기다리는 일은 따로 돌린다.
pub fn page_finished(webview: &Webview) {
    let app = webview.app_handle().clone();
    // 답이 올 때는 `main` 이 다른 열기의 것일 수 있다. 물을 때의 열기를 적어 둔다.
    let asked_of = app.state::<AppState>().viewers().open_serial(MAIN_LABEL);
    let Some(serial) = asked_of else {
        return;
    };
    let asked = webview.eval_with_callback(PROBE_SCRIPT, move |answer| {
        if !is_shimless_answer(&answer) {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move { fail_shimless(&app, serial).await });
    });
    if let Err(err) = asked {
        log::debug!("`main` 의 페이지에 묻지 못함: {err}");
    }
}

/// 호스트의 문서를 다 읽었다고 shim 이 보고했다. 그 문서가 떠 있다고 적어, 앱을 벗어날 때 작은 창(PIP)으로 남길
/// 수 있게 한다. 이 열기의 감시를 끝내고 가림 화면을 내려 둔다고 적는 일은 보고를 받아들인 자리가 이미 했다
/// (`ViewerRegistry::host_document_reported`). 이른 보고와 목록 화면으로 돌아가는 중에 온 보고에는 불리지 않는다.
///
/// 페이지 로드 알림(`on_page_load`)만으로는 알 수 없다. API 36 에뮬레이터의 WebView 133 에서 재 보니 시작 알림은
/// 문서가 바뀔 때 오지만 호스트에 닿지 못해 뜬 오류 화면에도 오고, 끝 알림은 내용 없는 답(204)처럼 문서가
/// 바뀌지 않았을 때도 호스트 주소로 온다. Android 문서는 시작 알림이 문서가 바뀌기 전에 올 수 있다고도 한다.
/// 부르는 쪽(`viewer_report`)이 먼저 [`caller_origin`] 과 보고에 실린 출처로 등록된 호스트의 문서인지 확인한다.
pub fn note_host_document(webview: &Webview) {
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

/// 가림 화면을 기록이 바라는 지금 상태로 맞춘다. 이미 그 상태면 아무것도 보내지 않는다.
///
/// 올리는 경우에는 가림 화면이 화면에 붙은 뒤에 돌아온다. 플러그인을 부르고 답을 기다리므로 화면(UI)
/// 스레드에서는 부르지 않는다([`sync_cover_detached`]).
#[cfg(target_os = "android")]
async fn sync_cover(app: &AppHandle) -> Result<(), String> {
    let read = || {
        let wish = app.state::<AppState>().viewers().cover();
        crate::android_bridge::OpenCover {
            turn: wish.turn,
            shown: wish.shown,
            name: wish.name,
        }
    };
    crate::android_bridge::sync_open_cover(app, read).await
}

/// iOS 는 대상 플랫폼이 아니라서 가림 화면이 없다.
#[cfg(not(target_os = "android"))]
async fn sync_cover(_app: &AppHandle) -> Result<(), String> {
    Ok(())
}

/// 가림 화면을 맞추고, 맞추지 못했으면 적어 둔다. 다음에 맞출 때 다시 보낸다.
async fn settle_cover(app: &AppHandle) {
    if let Err(reason) = sync_cover(app).await {
        log::warn!("가림 화면을 맞추지 못함: {reason}");
    }
}

/// 부른 스레드를 붙잡지 않고 가림 화면을 맞춘다. 화면(UI) 스레드에서 도는 곳에서 쓴다.
fn sync_cover_detached(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { settle_cover(&app).await });
}

/// `main` 이 호스트로 가 있지 않으면 가림 화면을 내린다. 목록 화면이 다 떴을 때 부른다(`lib.rs` 의
/// `on_page_load`). 그 화면을 기다리던 연결 요청을 다시 열기(`android_shortcuts::launcher_loaded`) 전에 부른다.
/// 그래야 그 요청이 올리는 가림 화면보다 이 내리기가 먼저 적힌다.
///
/// 그 사이에 새 열기가 등록됐으면 내리지 않는다. 화면(UI) 스레드에서 불러도 된다.
pub fn uncover_launcher(app: &AppHandle) {
    app.state::<AppState>()
        .viewers()
        .uncover_launcher(MAIN_LABEL);
    sync_cover_detached(app);
}

/// 가림 화면에서 그만둔다는 알림이 왔다(`android_bridge.rs` 의 `ScreenEvent::OpenCancelled`).
///
/// 가려 둔 열기가 있으면 닫고 목록 화면으로 되돌린다. 첫 화면의 「연결 끊기」와 같은 길이고, 실패 기록은
/// 남기지 않는다. 그 열기가 꺼내 쓴 토큰은 다음 연결에 쓰게 되돌린다. 닫을 것이 없으면(호스트의 문서가 이미
/// 떴다, `main` 이 목록 화면이다) 가림 화면만 내린다. 목록 화면이 뜨는 중이면 그것도 그 화면이 다 뜬 뒤로 미룬다.
/// 한 열기에 두 번 와도, 열기가 없을 때 와도 된다.
pub fn cancel_open(app: &AppHandle) -> CommandResult<()> {
    let verdict = app.state::<AppState>().user_cancels_open(MAIN_LABEL);
    match verdict {
        CloseVerdict::GoHome => return_home(app),
        CloseVerdict::AlreadyHome => {
            sync_cover_detached(app);
            Ok(())
        }
    }
}

/// 그 장치의 페이지를 닫는다. `main` 이 그 장치로 가 있으면(가는 중 포함) 목록 화면으로 되돌린다.
///
/// 그 장치에 남은 것이 기록(확인 중인 열기, 실패 기록)뿐이면 할 일이 없다. 목록 화면이 이미 떠 있으므로
/// 다시 부르지 않는다(다시 부르면 목록이 처음부터 다시 그려진다). 다른 장치를 여는 중에 온 것이면 그 열기를
/// 건드리지 않는다. 기록을 지우고 닫혔다고 알리는 일은 `close_viewer` 의 길(`connect::close`)이 한다.
///
/// 가림 화면이 올라와 있었으면(호스트의 문서를 기다리던 중) 그대로 둔다. 목록 화면이 다 뜬 뒤에 내려간다.
/// 호스트의 문서를 보기 전에 닫았으면 그 열기가 꺼내 쓴 토큰을 다음 연결에 쓰게 되돌린다.
pub fn close(app: &AppHandle, origin: &str) -> CommandResult<()> {
    let verdict = app.state::<AppState>().user_closes_open(MAIN_LABEL, origin);
    match verdict {
        CloseVerdict::GoHome => return_home(app),
        CloseVerdict::AlreadyHome => Ok(()),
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

/// 목록 화면이 다시 뜨기 시작했을 때 남아 있는 Viewer 기록을 지우고, 진행 중이던 열기의 감시도 끝낸다.
/// 가림 화면은 그 화면이 다 뜬 뒤에 내린다([`uncover_launcher`]).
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
