//! shim 이 부르는 명령 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호출하는 쪽은 호스트가 내려준 페이지다. 우리가 만든 페이지가 아니므로 모든 인자를
//! 신뢰하지 않는 입력으로 다루고, 매번 호출한 창이 등록된 Viewer 인지 확인한다.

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

fn clean_text(value: Option<String>, max_chars: usize) -> Option<String> {
    let text: String = value?
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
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
    // 모바일은 새로 뜬 문서의 첫 보고를 보고, 시스템 막대가 숨겨진 채면 그 문서에 알려 준다.
    #[cfg(mobile)]
    viewer::announce_fullscreen(&webview);
    Ok(())
}

/// 이 기기의 클립보드 글을 Viewer 에 준다.
/// 창이 앞에 있을 때만 허용해, 뒤에 열어 둔 호스트가 클립보드를 계속 읽어 가지 못하게 한다.
#[tauri::command]
pub fn viewer_clipboard_read(webview: Webview) -> CommandResult<String> {
    viewer::caller_origin(&webview)?;
    if !viewer::is_focused(&webview) {
        return Err(CommandError::new(
            ErrorCode::NotFound,
            "창이 앞에 있을 때만 클립보드를 읽을 수 있습니다",
        ));
    }
    // 클립보드가 비었거나 글이 아닐 때도 읽기는 실패로 온다. 흔한 일이므로 빈 글로 돌려준다.
    // 여기서 거절하면 Viewer 가 붙여넣기 안내를 띄우는데, 빈 클립보드에는 맞지 않는 안내다.
    Ok(webview.clipboard().read_text().unwrap_or_else(|err| {
        log::debug!("클립보드에 읽을 글이 없음: {err}");
        String::new()
    }))
}

#[tauri::command]
pub fn viewer_clipboard_write(webview: Webview, text: String) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    if text.len() > MAX_CLIPBOARD_BYTES {
        return Err(CommandError::new(
            ErrorCode::Internal,
            "클립보드에 넣기에는 글이 너무 깁니다",
        ));
    }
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
    fn clean_number_rejects_out_of_range_values() {
        assert_eq!(clean_number(Some(59.6), MAX_FPS), Some(60));
        assert_eq!(clean_number(Some(-1.0), MAX_FPS), None);
        assert_eq!(clean_number(Some(f64::NAN), MAX_FPS), None);
        assert_eq!(clean_number(Some(f64::INFINITY), MAX_FPS), None);
        assert_eq!(clean_number(Some(1e12), MAX_DIMENSION), None);
        assert_eq!(clean_number(None, MAX_FPS), None);
    }
}
