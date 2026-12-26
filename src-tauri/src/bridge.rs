//! shim 이 부르는 명령 (`docs/ARCHITECTURE.md` 7절).
//!
//! 호출하는 쪽은 호스트가 내려준 페이지다. 우리가 만든 페이지가 아니므로 모든 인자를
//! 신뢰하지 않는 입력으로 다루고, 매번 호출한 창이 등록된 Viewer 인지 확인한다.

use serde::Deserialize;
use tailpilot_core::text::clean_display_text;
use tauri::ipc::{InvokeBody, Request};
use tauri::{Manager, Webview};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::hosts;
use crate::state::AppState;
use crate::viewer;
use crate::viewer_registry::{MAX_TITLE_CHARS, ReportOutcome, ViewerPhase, ViewerReport};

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

/// shim 이 `viewer_report` 에 싣는 것 (`shim/README.md` 의 「네이티브 다리」).
#[derive(Debug, Deserialize)]
struct ReportPayload {
    phase: ViewerPhase,
    title: Option<String>,
    codec: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    fps: Option<f64>,
    /// 보고한 문서 자신의 `location.origin`.
    origin: Option<String>,
    /// 문서가 시작될 때 한 번만 보내는 이른 보고인가. 다른 보고에는 이 칸이 없다.
    #[serde(default)]
    early: bool,
}

impl ReportPayload {
    /// 읽을 수 없는 보고면 거절한다. 실려 온 내용은 기록에 남기지 않는다.
    fn parse(body: &InvokeBody) -> CommandResult<Self> {
        let parsed = match body {
            InvokeBody::Json(payload) => Self::deserialize(payload).ok(),
            InvokeBody::Raw(_) => None,
        };
        parsed.ok_or_else(|| CommandError::new(ErrorCode::Internal, "읽을 수 없는 보고입니다"))
    }

    fn into_report(self) -> ViewerReport {
        ViewerReport {
            phase: self.phase,
            title: clean_text(self.title, MAX_TITLE_CHARS),
            codec: clean_text(self.codec, MAX_CODEC_CHARS),
            width: clean_number(self.width, MAX_DIMENSION),
            height: clean_number(self.height, MAX_DIMENSION),
            fps: clean_number(self.fps, MAX_FPS),
        }
    }
}

/// 받아들여 기록에 반영한 보고.
struct Accepted {
    /// 보고한 문서의 장치. 그 WebView 의 열기에 등록된 출처다.
    origin: String,
    outcome: ReportOutcome,
    /// 이제 호스트의 문서가 떠 있다고 쳐도 되는가. 모바일이 작은 창(PIP)으로 남길지를 정하는 데 쓴다.
    #[cfg(any(mobile, test))]
    host_shown: bool,
}

/// 보고를 받아들여 기록에 반영한다. 그 WebView(`label`)의 열기에 등록된 호스트의 문서가 보낸 것이 아니면
/// 버리고 `None` 을 돌려준다.
///
/// WebView 의 지금 주소([`viewer::caller_origin`])만으로는 모자란다. 앞선 장치의 문서가 떠나면서 보낸 마지막
/// 보고는 WebView 가 이미 새 장치의 주소를 알려 줄 때 닿을 수 있다. 그것을 새 열기의 첫 보고로 치면, 모바일은 새
/// 문서가 뜨기도 전에 가림 화면을 내린다. 그래서 문서가 스스로 밝힌 출처도 본다.
///
/// 출처를 견주는 일과 반영하는 일을 한 잠금 안에서 한다. 그 사이에 다른 장치의 열기가 등록되면 이 보고가 그 열기의
/// 것이 된다.
fn accept_report(state: &AppState, label: &str, payload: ReportPayload) -> Option<Accepted> {
    let accepted = {
        let mut viewers = state.viewers();
        let origin = viewers.origin_of(label)?.to_string();
        if !viewer::is_same_origin(&origin, payload.origin.as_deref()) {
            let stated = payload.origin.map_or("밝히지 않음", |_| "다름");
            log::warn!("등록된 호스트의 문서가 보낸 보고가 아니라서 버림(출처: {stated})");
            return None;
        }
        let early = payload.early;
        // 모바일은 이 보고로 호스트의 문서가 떴음을 안다. 오지 않으면 그 열기를 포기한다.
        #[cfg(any(mobile, test))]
        let host_shown = viewers.host_document_reported(early);
        let report = payload.into_report();
        let outcome = if early {
            viewers.apply_early_report(label, report)
        } else {
            viewers.apply_report(label, report)
        }?;
        Accepted {
            origin,
            outcome,
            #[cfg(any(mobile, test))]
            host_shown,
        }
    };
    // 그 장치의 페이지가 보고했다. 이 열기가 꺼내 쓴 토큰은 다 쓴 것이라, 뒤에 실패해도 되돌리지 않는다.
    // 이른 보고도 같다. 문서가 시작됐으면 호스트는 토큰이 든 주소에 이미 답했다.
    state.spend_token(&accepted.origin);
    Some(accepted)
}

/// 상태 보고. 인자는 [`ReportPayload`] 로 한꺼번에 읽는다.
#[tauri::command]
pub fn viewer_report(webview: Webview, request: Request<'_>) -> CommandResult<()> {
    viewer::caller_origin(&webview)?;
    let payload = ReportPayload::parse(request.body())?;
    let state = webview.state::<AppState>();
    let Some(accepted) = accept_report(&state, webview.label(), payload) else {
        return Ok(());
    };
    #[cfg(mobile)]
    if accepted.host_shown {
        viewer::note_host_document(&webview);
    }
    let Accepted {
        origin, outcome, ..
    } = accepted;
    // 이 열기에서 처음 온 보고다. 단계는 묻지 않는다. 이른 보고가 처음이었으면, 다 읽은 문서의 첫 보고에 한 번 더
    // 불린다. 플랫폼 쪽은 두 번 불려도 할 일을 한 번만 한다.
    if outcome.first_report {
        viewer::first_report(&webview);
    }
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
    // 반영한 뒤로 다른 스레드가 그 창을 끝냈을 수 있다(기한이 다 된 숨은 창). 낡은 상태로 끝나지 않게 알린다.
    viewer::tell_state(webview.app_handle(), &outcome.state);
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

/// 페이지에 줄 클립보드 글. 파일을 복사해 둔 클립보드에는 글이 없는 것으로 친다.
///
/// macOS 의 Finder 는 파일을 복사할 때 그 이름을 글로도 넣는다. 그것을 내주면 원본 Viewer 가 파일 이름을 원격
/// 클립보드에 넣어, 바로 앞에 붙여넣기로 올려 둔 파일을 밀어낸다.
fn clipboard_text(holds_files: bool, read: impl FnOnce() -> String) -> String {
    if holds_files { String::new() } else { read() }
}

/// 이 기기의 클립보드에 복사한 파일이 있는가.
#[cfg(target_os = "macos")]
fn clipboard_holds_files() -> bool {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL};

    // SAFETY: AppKit 이 앱이 끝날 때까지 두는 상수다.
    let file_url = unsafe { NSPasteboardTypeFileURL };
    NSPasteboard::generalPasteboard()
        .types()
        .is_some_and(|types| types.containsObject(file_url))
}

/// Windows 의 탐색기와 다른 OS 는 복사한 파일에 글을 붙이지 않아 읽을 글이 원래 없다.
#[cfg(not(target_os = "macos"))]
fn clipboard_holds_files() -> bool {
    false
}

/// 이 기기의 클립보드 글을 Viewer 에 준다. 창이 앞에 있을 때만 허용한다([`require_focus`]).
#[tauri::command]
pub fn viewer_clipboard_read(webview: Webview) -> CommandResult<String> {
    viewer::caller_origin(&webview)?;
    require_focus(viewer::is_focused(&webview), ClipboardAccess::Read)?;
    // 클립보드가 비었거나 글이 아닐 때도 읽기는 실패로 온다. 흔한 일이므로 빈 글로 돌려준다.
    // 여기서 거절하면 Viewer 가 붙여넣기 안내를 띄우는데, 빈 클립보드에는 맞지 않는 안내다.
    Ok(clipboard_text(clipboard_holds_files(), || {
        webview.clipboard().read_text().unwrap_or_else(|err| {
            log::debug!("클립보드에 읽을 글이 없음: {err}");
            String::new()
        })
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
    use serde_json::{Value, json};

    use super::*;
    use crate::test_support::TestApp;

    const MAIN: &str = "main";
    const DESK: &str = "https://desk.tail1234.ts.net:443";
    const LAN: &str = "http://192.168.0.10:7444";
    const TOKEN: &str = "ABC123";

    fn payload(body: Value) -> ReportPayload {
        ReportPayload::parse(&InvokeBody::Json(body)).expect("보고")
    }

    /// 문서를 다 읽은 뒤의 보고. shim 은 `early` 를 싣지 않는다.
    fn report_from(origin: Option<&str>) -> ReportPayload {
        let stream = json!({ "codec": "H265", "width": 2560, "height": 1440, "fps": 59.6 });
        let mut body = json!({ "phase": "connected", "title": "DESK", "origin": origin });
        for (field, value) in stream.as_object().expect("객체") {
            body[field] = value.clone();
        }
        payload(body)
    }

    /// 문서가 시작될 때의 이른 보고.
    fn early_report_from(origin: &str) -> ReportPayload {
        payload(json!({
            "phase": "connecting", "title": null, "codec": null, "width": null, "height": null,
            "fps": null, "origin": origin, "early": true,
        }))
    }

    /// 받아 둔 토큰을 꺼내 `main` 을 `origin` 으로 보낸 앱과 그 열기의 번호.
    fn app_sent_to(origin: &str) -> (TestApp, u64) {
        let app = TestApp::new();
        app.state.remember_token(origin, TOKEN.into());
        app.state.take_token(origin).expect("토큰");
        let serial = app.state.user_begins_open(MAIN, origin, None);
        (app, serial.expect("열기"))
    }

    #[test]
    fn report_is_read_in_the_shape_the_shim_sends() {
        let parsed = report_from(Some(LAN));

        assert_eq!(parsed.origin.as_deref(), Some(LAN));
        assert!(!parsed.early, "이른 보고가 아니면 그 칸이 없다");
        let report = parsed.into_report();
        assert_eq!(report.phase, ViewerPhase::Connected);
        assert_eq!(report.title.as_deref(), Some("DESK"));
        assert_eq!(report.codec.as_deref(), Some("H265"));
        assert_eq!((report.width, report.height), (Some(2560), Some(1440)));
        assert_eq!(report.fps, Some(60));

        let early = early_report_from(LAN);
        assert!(early.early);
        assert_eq!(early.into_report().phase, ViewerPhase::Connecting);
    }

    #[test]
    fn report_that_cannot_be_read_is_refused() {
        for body in [
            json!({}),
            json!({ "phase": "unheard-of", "origin": LAN }),
            json!({ "phase": "connected", "origin": LAN, "width": "wide" }),
            json!(null),
        ] {
            let refused = ReportPayload::parse(&InvokeBody::Json(body.clone()));
            assert!(refused.is_err(), "{body}");
        }
        assert!(ReportPayload::parse(&InvokeBody::Raw(Vec::new())).is_err());
    }

    #[test]
    fn report_from_a_document_of_another_origin_changes_nothing() {
        // 앞선 장치의 문서가 떠나며 보낸 것, 엔진의 오류 화면(출처가 「null」), 출처를 밝히지 않은 것.
        for stated in [Some(LAN), Some("null"), Some(""), None] {
            let (app, serial) = app_sent_to(DESK);
            let raised = app.state.viewers().cover();

            let accepted = accept_report(&app.state, MAIN, report_from(stated));

            assert!(accepted.is_none(), "{stated:?}");
            let shown = app.state.viewers().aggregate(DESK).expect("등록된 열기");
            assert_eq!(shown.phase, ViewerPhase::Opening, "{stated:?}");
            // 가림 화면과 감시가 그대로다.
            assert_eq!(app.state.viewers().cover(), raised, "{stated:?}");
            assert!(app.state.viewers().is_waiting(serial), "{stated:?}");
            // 토큰도 아직 쓰지 않은 것이다. 이 열기가 실패하면 되돌아간다.
            app.state.restore_token(DESK);
            assert!(app.state.has_token(DESK), "{stated:?}");
            // 등록된 호스트의 문서가 보낸 첫 보고는 여전히 첫 보고다.
            let first = accept_report(&app.state, MAIN, report_from(Some(DESK)));
            assert!(first.expect("보고").outcome.first_report, "{stated:?}");
        }
    }

    #[test]
    fn report_whose_origin_leaves_out_the_default_port_is_taken() {
        // 셸은 포트를 늘 적고, 문서의 `location.origin` 은 기본 포트를 적지 않는다.
        let (app, _) = app_sent_to(DESK);

        let stated = report_from(Some("https://desk.tail1234.ts.net"));
        let accepted = accept_report(&app.state, MAIN, stated).expect("같은 출처의 보고");

        // 다른 기록(토큰, 저장된 호스트)은 등록된 글 그대로의 출처로 찾는다.
        assert_eq!(accepted.origin, DESK);
        assert_eq!(accepted.outcome.state.phase, ViewerPhase::Connected);
    }

    #[test]
    fn early_report_leaves_the_android_cover_and_watch_to_the_report_that_follows() {
        let (app, serial) = app_sent_to(LAN);
        let raised = app.state.viewers().cover();

        let early = accept_report(&app.state, MAIN, early_report_from(LAN)).expect("이른 보고");

        // 데스크톱은 이때 창을 보인다. 모바일은 아직 아무것도 드러내지 않는다.
        assert!(early.outcome.first_report);
        assert!(!early.host_shown);
        assert_eq!(app.state.viewers().cover(), raised);
        assert!(app.state.viewers().is_waiting(serial));

        let parsed = accept_report(&app.state, MAIN, report_from(Some(LAN))).expect("보고");

        assert!(parsed.outcome.first_report);
        assert!(parsed.host_shown);
        assert!(!app.state.viewers().cover().shown);
        assert!(!app.state.viewers().is_waiting(serial));
    }

    #[test]
    fn token_is_spent_by_the_first_accepted_report_early_or_not() {
        for report in [early_report_from(LAN), report_from(Some(LAN))] {
            let (app, _) = app_sent_to(LAN);

            accept_report(&app.state, MAIN, report).expect("보고");

            // 그 뒤에 열기가 실패해도 되돌리지 않는다. 호스트가 이미 받은 토큰이다.
            app.state.restore_token(LAN);
            assert!(!app.state.has_token(LAN));
        }
    }

    #[test]
    fn report_to_a_webview_that_holds_no_host_is_dropped() {
        let app = TestApp::new();

        // 목록 화면으로 돌아와 등록이 지워진 뒤에 늦게 온 보고다.
        assert!(accept_report(&app.state, MAIN, report_from(Some(LAN))).is_none());
        assert!(app.state.viewers().list().is_empty());
    }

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
    fn copied_file_gives_the_page_no_text() {
        let text = clipboard_text(true, || "report.pdf".to_string());
        assert_eq!(text, "", "파일 이름을 글로 내주지 않는다");
    }

    #[test]
    fn copied_text_is_given_to_the_page_as_it_is() {
        assert_eq!(clipboard_text(false, || "copied".to_string()), "copied");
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
