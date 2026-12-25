//! shim 이 부르는 명령 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호출하는 쪽은 호스트가 내려준 페이지다. 우리가 만든 페이지가 아니므로 모든 인자를
//! 신뢰하지 않는 입력으로 다루고, 매번 호출한 창이 등록된 Viewer 인지 확인한다.

use tailpilot_core::text::clean_display_text;
use tauri::{Manager, Webview};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::hosts;
use crate::state::AppState;
use crate::viewer;
use crate::viewer_registry::{MAX_TITLE_CHARS, ViewerPhase, ViewerReport};

const MAX_CODEC_CHARS: usize = 16;
/// 원격으로 보내는 클립보드 글의 상한. 이보다 크면 거절한다.
const MAX_CLIPBOARD_BYTES: usize = 1024 * 1024;
const MAX_DIMENSION: f64 = 32_768.0;
const MAX_FPS: f64 = 1_000.0;

/// shim 이 보고한 글. 호스트가 알려 준 이름과 같은 규칙으로 다듬는다(제어·방향 문자를 빼고 길이를 줄인다).
fn clean_text(value: Option<String>, max_chars: usize) -> Option<String> {
    clean_display_text(&value?, max_chars)
}

fn clean_number(value: Option<f64>, max: f64) -> Option<u32> {
    let number = value?;
    // 반올림한 값이 범위 안이므로 변환에서 잘리거나 넘치지 않는다.
    (number.is_finite() && number >= 0.0 && number <= max).then(|| number.round() as u32)
}

#[tauri::command]
pub fn viewer_report(
    webview: Webview,
    phase: ViewerPhase,
    title: Option<String>,
    codec: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    fps: Option<f64>,
) -> CommandResult<()> {
    let origin = viewer::caller_origin(&webview)?;
    // 모바일은 이 보고로 호스트의 문서가 떴음을 안다. 오지 않으면 그 열기를 포기한다.
    #[cfg(mobile)]
    viewer::note_host_document(&webview);
    let report = ViewerReport {
        phase,
        title: clean_text(title, MAX_TITLE_CHARS),
        codec: clean_text(codec, MAX_CODEC_CHARS),
        width: clean_number(width, MAX_DIMENSION),
        height: clean_number(height, MAX_DIMENSION),
        fps: clean_number(fps, MAX_FPS),
    };
    let state = webview.state::<AppState>();
    let outcome = state.viewers().apply_report(webview.label(), report);
    let Some(outcome) = outcome else {
        return Ok(());
    };
    if outcome.became_connected {
        hosts::remember_connected(&state, &origin);
    }
    log::debug!(
        "Viewer 상태: {:?} {} {}x{} {}fps",
        outcome.state.phase,
        outcome.state.codec.as_deref().unwrap_or("-"),
        outcome.state.width.unwrap_or(0),
        outcome.state.height.unwrap_or(0),
        outcome.state.fps.unwrap_or(0)
    );
    viewer::emit_state(webview.app_handle(), &outcome.state);
    // 전체 화면인 창의 페이지가 방금 실패를 보고했으면 평소 창으로 되돌린다(7절의 「전체 화면에서 나오기」).
    #[cfg(desktop)]
    if outcome.leave_fullscreen {
        viewer::leave_fullscreen(&webview);
    }
    // 모바일은 새로 뜬 문서의 첫 보고를 보고, 시스템 막대가 숨겨진 채면 그 문서에 알려 준다.
    #[cfg(mobile)]
    viewer::announce_fullscreen(&webview);
    Ok(())
}

/// 클립보드에 닿는 방향. 거절할 때의 안내 글만 다르다.
#[derive(Debug, Clone, Copy)]
enum ClipboardAccess {
    Read,
    Write,
}

/// 창이 앞에 있을 때만 클립보드를 내준다. 읽기와 쓰기에 같은 규칙을 쓴다.
///
/// 뒤에 열어 둔 호스트의 페이지가 이 기기의 클립보드를 계속 읽어 가거나 아무 때나 바꿔 놓지 못하게 한다.
/// 브라우저도 앞에 있지 않은 문서의 클립보드 접근을 거절한다.
fn require_focus(focused: bool, access: ClipboardAccess) -> CommandResult<()> {
    if focused {
        return Ok(());
    }
    let message = match access {
        ClipboardAccess::Read => "창이 앞에 있을 때만 클립보드를 읽을 수 있습니다",
        ClipboardAccess::Write => "창이 앞에 있을 때만 클립보드에 쓸 수 있습니다",
    };
    Err(CommandError::new(ErrorCode::NotFound, message))
}

/// 클립보드에 써도 되는가. 창이 앞에 있어야 하고 글이 상한([`MAX_CLIPBOARD_BYTES`])을 넘지 않아야 한다.
fn check_clipboard_write(focused: bool, text: &str) -> CommandResult<()> {
    require_focus(focused, ClipboardAccess::Write)?;
    if text.len() > MAX_CLIPBOARD_BYTES {
        return Err(CommandError::new(
            ErrorCode::Internal,
            "클립보드에 넣기에는 글이 너무 깁니다",
        ));
    }
    Ok(())
}

/// 이 기기의 클립보드 글을 Viewer 에 준다. 창이 앞에 있을 때만 허용한다([`require_focus`]).
#[tauri::command]
pub fn viewer_clipboard_read(webview: Webview) -> CommandResult<String> {
    viewer::caller_origin(&webview)?;
    require_focus(viewer::is_focused(&webview), ClipboardAccess::Read)?;
    // 클립보드가 비었거나 글이 아닐 때도 읽기는 실패로 온다. 흔한 일이므로 빈 글로 돌려준다.
    // 여기서 거절하면 Viewer 가 붙여넣기 안내를 띄우는데, 빈 클립보드에는 맞지 않는 안내다.
    Ok(webview.clipboard().read_text().unwrap_or_else(|err| {
        log::debug!("클립보드에 읽을 글이 없음: {err}");
        String::new()
    }))
}

/// Viewer 가 준 글을 이 기기의 클립보드에 넣는다. 읽기와 같이 창이 앞에 있을 때만 허용한다.
#[tauri::command]
pub fn viewer_clipboard_write(webview: Webview, text: String) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    check_clipboard_write(viewer::is_focused(&webview), &text)?;
    webview
        .clipboard()
        .write_text(text)
        .map_err(CommandError::internal)
}

#[cfg(desktop)]
#[tauri::command]
pub fn viewer_set_fullscreen(webview: Webview, on: bool) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    viewer::set_fullscreen(&webview, on)
}

/// 모바일은 화면(UI) 스레드에 일을 맡기고 답을 기다린다. 그 스레드를 막지 않게 비동기 명령으로 둔다.
#[cfg(mobile)]
#[tauri::command]
pub async fn viewer_set_fullscreen(webview: Webview, on: bool) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    viewer::set_fullscreen(&webview, on).await
}

#[tauri::command]
pub fn viewer_exit(webview: Webview) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    viewer::exit(&webview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_strips_control_characters_and_limits_length() {
        assert_eq!(
            clean_text(Some(" a\u{0}b\n ".into()), 10).as_deref(),
            Some("ab")
        );
        assert_eq!(clean_text(Some("abcdef".into()), 3).as_deref(), Some("abc"));
        assert_eq!(clean_text(Some("   ".into()), 10), None);
        assert_eq!(clean_text(None, 10), None);
    }

    #[test]
    fn clean_text_uses_the_same_rules_as_names_reported_by_hosts() {
        // 제목은 호스트가 내려준 페이지가 정하고, 첫 화면의 목록에 보인다.
        assert_eq!(
            clean_text(Some("DE\u{202E}SK\n\u{200B}· Tail\u{0}Remote".into()), 50).as_deref(),
            Some("DESK · TailRemote")
        );
        assert_eq!(clean_text(Some("\u{200B}\u{202E}".into()), 50), None);
    }

    #[test]
    fn clipboard_is_refused_in_both_directions_while_the_window_is_in_the_background() {
        // 뒤에 열어 둔 호스트의 페이지가 이 기기의 클립보드를 읽어 가거나 바꿔 놓으면 안 된다.
        let read = require_focus(false, ClipboardAccess::Read).expect_err("읽기 거절");
        let write = check_clipboard_write(false, "copied").expect_err("쓰기 거절");
        assert_eq!(read.code, ErrorCode::NotFound);
        assert_eq!(write.code, read.code, "쓰기도 읽기와 같은 종류로 거절한다");
        assert_ne!(write.message, read.message);
    }

    #[test]
    fn clipboard_is_allowed_while_the_window_is_in_front() {
        assert!(require_focus(true, ClipboardAccess::Read).is_ok());
        assert!(check_clipboard_write(true, "copied").is_ok());
        assert!(check_clipboard_write(true, "").is_ok());
    }

    #[test]
    fn oversized_clipboard_text_is_refused_even_in_front() {
        let at_limit = "x".repeat(MAX_CLIPBOARD_BYTES);
        assert!(check_clipboard_write(true, &at_limit).is_ok());
        let too_long = "x".repeat(MAX_CLIPBOARD_BYTES + 1);
        let refused = check_clipboard_write(true, &too_long).expect_err("거절");
        assert_eq!(refused.code, ErrorCode::Internal);
        // 뒤에 있는 창이면 길이를 보기 전에 거절한다.
        let background = check_clipboard_write(false, &too_long).expect_err("거절");
        assert_eq!(background.code, ErrorCode::NotFound);
    }

    #[test]
    fn clean_number_rejects_out_of_range_values() {
        assert_eq!(clean_number(Some(59.6), MAX_FPS), Some(60));
        assert_eq!(clean_number(Some(-1.0), MAX_FPS), None);
        assert_eq!(clean_number(Some(f64::NAN), MAX_FPS), None);
        assert_eq!(clean_number(Some(f64::INFINITY), MAX_FPS), None);
        assert_eq!(clean_number(Some(1e12), MAX_DIMENSION), None);
        assert_eq!(clean_number(None, MAX_FPS), None);
    }
}
