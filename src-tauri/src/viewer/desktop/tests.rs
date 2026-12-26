//! 데스크톱 Viewer 창의 판단을 확인한다. 창을 띄우는 일은 여기서 돌리지 못한다.

use std::cell::RefCell;
use std::time::SystemTime;

use tailpilot_core::Platform;
use tailpilot_core::model::{Device, DeviceSource, ProviderState};
use tailpilot_core::setup::{AppSettings, ViewerWindowMode};
use tailpilot_core::store::SavedHost;

use super::failure::{ListWindowStep, device_name, list_window_step, record_window_failure};
use super::page_watch::{finished_page_fault, time_between_ticks, unresponsive_page_fault};
use super::*;
use crate::hosts;
use crate::test_support::{TestApp, device, report};
use crate::viewer_registry::{FailureReason, ViewerReport, WindowFault};

/// 이 창을 만드는 코드. 한 줄이 빠지면 조용히 달라지는 것을 소스로 붙잡는다(`src/tests.rs` 와 같은 방법).
const THIS_WINDOW: &str = include_str!("../desktop.rs");
/// 목록 창을 만드는 코드.
const LIST_WINDOW: &str = include_str!("../../lib.rs");
/// 창의 페이지에 묻는 코드와 실패한 창을 없애는 코드.
const PAGE_WATCH: &str = include_str!("page_watch.rs");
const FAILURE: &str = include_str!("failure.rs");

const DESK: &str = "https://desk.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";
const WINDOW: &str = "viewer-a";
const EXTRA: &str = "viewer-a-1";
const TOKEN: &str = "ABC123";
const WINDOW_MODES: [ViewerWindowMode; 3] = [
    ViewerWindowMode::Fullscreen,
    ViewerWindowMode::Maximized,
    ViewerWindowMode::Window,
];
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
/// 페이지가 처음 보고할 수 있는 단계 가운데 실패가 아닌 것.
const LIVE_PHASES: [ViewerPhase; 3] = [
    ViewerPhase::Connecting,
    ViewerPhase::Auth,
    ViewerPhase::Connected,
];

fn url(text: &str) -> Url {
    Url::parse(text).expect("주소")
}

/// `text` 에서 `start` 부터 `end` 앞까지. 둘 중 하나라도 없으면 테스트를 멈춘다.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("{start} 없음"));
    let length = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{end} 없음"));
    &text[from..from + length]
}

/// LAN 장치에 토큰을 넣고 연결을 눌러, 그 토큰을 꺼내 쓴 숨은 창 하나가 만들어진 데까지 간다.
fn hidden_window_opened_with_a_token(app: &TestApp) -> u64 {
    app.state.remember_token(LAN, TOKEN.into());
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
    app.state.viewers().insert_watched(WINDOW, LAN, None)
}

/// 그 창의 페이지가 「연결 중」을 보고해서 창이 화면에 보였다. 보고는 토큰을 다 쓴 것으로 만든다(`bridge`).
fn page_reports_and_window_is_shown(app: &TestApp) {
    let connecting = ViewerReport {
        phase: ViewerPhase::Connecting,
        title: None,
        codec: None,
        width: None,
        height: None,
        fps: None,
    };
    app.state.viewers().apply_report(WINDOW, connecting);
    app.state.spend_token(LAN);
    app.state.viewers().reveal(WINDOW).expect("처음 보이는 창");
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
    assert!(!opens_fullscreen(ViewerWindowMode::Maximized));
    assert!(!opens_fullscreen(ViewerWindowMode::Window));
}

#[test]
fn new_window_opens_maximized_only_when_the_setting_says_so() {
    assert!(opens_maximized(ViewerWindowMode::Maximized));
    // 전체 화면으로 여는 창은 최대화하지 않는다. 전체 화면에서 나오면 평소 크기의 창이 된다.
    assert!(!opens_maximized(ViewerWindowMode::Fullscreen));
    assert!(!opens_maximized(ViewerWindowMode::Window));
}

#[test]
fn new_window_opens_maximized_on_every_desktop_when_the_user_never_chose() {
    // 설정 파일이 없거나 이 설정이 생기기 전의 파일이면 플랫폼의 기본값을 쓴다(12절). 이 빌드가 도는 플랫폼의
    // 값(`AppSettings::default()`)만 보면 다른 데스크톱의 기본값이 달라져도 알아채지 못한다.
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        let never_chosen = AppSettings::defaults_for(platform).viewer_window;
        assert!(opens_maximized(never_chosen), "{platform:?}");
        assert!(!opens_fullscreen(never_chosen), "{platform:?}");
    }
}

#[test]
fn window_shown_at_its_first_report_enters_fullscreen_as_the_setting_says() {
    for phase in LIVE_PHASES {
        assert!(
            enters_fullscreen_when_shown(ViewerWindowMode::Fullscreen, phase),
            "{phase:?}"
        );
        for mode in [ViewerWindowMode::Maximized, ViewerWindowMode::Window] {
            assert!(
                !enters_fullscreen_when_shown(mode, phase),
                "{mode:?} {phase:?}"
            );
        }
    }
}

#[test]
fn window_whose_page_came_up_reporting_a_failure_is_shown_but_not_in_fullscreen() {
    // 호스트의 페이지가 자기 안내(권한 없음, 같은 장치 등)를 실패로 띄우며 떴다. 전체 화면인 창의 페이지가
    // 실패하면 평소 창으로 꺼내는 규칙(7절)과 같은 까닭으로, 처음부터 전체 화면에 넣지 않는다.
    for mode in WINDOW_MODES {
        assert!(
            !enters_fullscreen_when_shown(mode, ViewerPhase::Failed),
            "{mode:?}"
        );
    }
}

#[test]
fn open_for_a_window_that_is_still_hidden_does_nothing() {
    // 그 창의 페이지가 아직 보고하지 않았다. 앞으로 가져오면 빈 창이나 엔진의 화면이 보인다.
    assert_eq!(
        existing_window_step(false, false),
        ExistingWindowStep::Leave
    );
}

#[test]
fn open_with_a_token_for_a_hidden_window_leaves_it_alone_and_keeps_the_token() {
    // 토큰이 있어도 숨은 창을 옮기지 않는다. 쓰지 않은 토큰은 다음 연결에 쓰게 되돌린다.
    assert_eq!(
        existing_window_step(false, true),
        ExistingWindowStep::ReturnToken
    );
    // 토큰을 받지 않은 열기는 되돌릴 것이 없다. 되돌리면 그 창을 만든 열기가 쓰고 있는 토큰이 다시 쓰인다.
    for is_revealed in [false, true] {
        assert_ne!(
            existing_window_step(is_revealed, false),
            ExistingWindowStep::ReturnToken,
            "보인 창: {is_revealed}"
        );
    }
}

#[test]
fn open_for_a_shown_window_brings_it_forward_without_loading_anything() {
    // 「창 보기」다. 이동하지 않으므로 호스트가 지금 답하는지와 상관없이 된다.
    assert_eq!(existing_window_step(true, false), ExistingWindowStep::Focus);
}

#[test]
fn open_with_a_token_moves_only_a_shown_window_to_the_token_address() {
    // 길목이 호스트가 답하는지 확인한 뒤에만 토큰을 넘긴다.
    assert_eq!(
        existing_window_step(true, true),
        ExistingWindowStep::Navigate
    );
}

#[test]
fn list_window_takes_focus_only_when_the_failed_window_was_visible() {
    for list_is_on_screen in [false, true] {
        // 사용자가 보던 창이 사라진다. 목록 창이 그 자리를 잇는다.
        assert_eq!(
            list_window_step(list_is_on_screen, true),
            ListWindowStep::ShowAndFocus,
            "목록 창: {list_is_on_screen}"
        );
        // 한 번도 보인 적 없는 창이 사라질 때는 사용자가 하던 일에서 포커스를 가져오지 않는다.
        assert_ne!(
            list_window_step(list_is_on_screen, false),
            ListWindowStep::ShowAndFocus,
            "목록 창: {list_is_on_screen}"
        );
    }
}

#[test]
fn list_window_that_is_on_screen_is_left_alone_when_a_hidden_window_fails() {
    // 알림은 그 목록 화면에 뜬다. 창을 건드릴 까닭이 없다.
    assert_eq!(list_window_step(true, false), ListWindowStep::Leave);
}

#[test]
fn list_window_that_is_not_on_screen_is_brought_up_when_a_hidden_window_fails() {
    // 목록 창을 닫아 두고 Dock 이나 트레이에서 연결했다. 실패를 알릴 화면이 없으면 아무 일도 없었던 것처럼 보인다.
    assert_eq!(list_window_step(false, false), ListWindowStep::Show);
}

#[test]
fn failure_record_carries_the_name_the_list_shows_for_the_device() {
    let app = TestApp::new();
    // 탐색으로 본 장치는 목록에 보이는 이름을, 저장만 된 장치는 별칭을 쓴다. 창의 제목은 보지 않는다.
    let listed = Device {
        name: "책상".into(),
        ..device(DESK, vec![DeviceSource::Tailscale])
    };
    app.state
        .set_report(report(vec![listed], ProviderState::Ok, true));
    let saved = SavedHost {
        alias: Some("거실".into()),
        ..hosts::saved_from_device(&device(LAN, vec![DeviceSource::Saved]))
    };
    app.state.store().upsert(saved).expect("저장");

    assert_eq!(device_name(&app.state, DESK).as_deref(), Some("책상"));
    assert_eq!(device_name(&app.state, LAN).as_deref(), Some("거실"));
}

#[test]
fn failure_record_of_a_device_that_left_the_list_carries_no_name() {
    let app = TestApp::new();

    // 목록에서 사라졌고 저장도 안 된 장치다. 이름을 지어내지 않는다. 첫 화면이 주소로 부른다.
    assert_eq!(device_name(&app.state, DESK), None);
    assert_eq!(device_name(&app.state, "desk"), None);
}

#[test]
fn viewer_window_is_built_hidden_unfocused_and_at_its_normal_size() {
    // 창을 띄워야 보이는 동작이라 단위 테스트로는 볼 수 없다. 창을 만드는 줄이 그대로 있는지를 본다.
    let builder = between(THIS_WINDOW, "fn build_window(", "\nfn listen_to_window(");

    // 호스트의 문서가 떴다고 그 페이지가 보고하기 전에는 화면에 내지 않고, 포커스도 주지 않는다.
    assert_eq!(builder.matches(".visible(false)").count(), 1);
    assert_eq!(builder.matches(".focused(false)").count(), 1);
    // 전체 화면은 창을 보인 다음에 건다. 만들 때 걸면 전체 화면에서 나왔을 때 화면을 가득 채운 창이 남는다.
    assert!(!builder.contains(".fullscreen("));
    assert!(builder.contains(".inner_size(DEFAULT_WIDTH, DEFAULT_HEIGHT)"));
}

#[test]
fn window_is_maximized_while_it_is_still_hidden() {
    // 만들 때 최대화를 건다. 보인 다음에 걸면 macOS 에서 1280×800 창이 먼저 보이고 커진다. 최대화를 풀었을 때의
    // 크기는 위의 `inner_size` 다.
    let builder = between(THIS_WINDOW, "fn build_window(", "\nfn listen_to_window(");
    assert_eq!(
        builder
            .matches(".maximized(opens_maximized(settings.viewer_window))")
            .count(),
        1
    );
    // 보이는 순간과 이미 있는 창을 앞으로 가져올 때는 최대화를 건드리지 않는다.
    assert!(!THIS_WINDOW.contains(".maximize()"));
    assert!(!THIS_WINDOW.contains(".unmaximize()"));
}

#[test]
fn only_a_document_without_the_shim_ends_the_window_when_its_load_finishes() {
    assert_eq!(
        finished_page_fault("0"),
        Some(WindowFault::ShimlessDocument)
    );
    // 호스트의 문서가 그대로 떠 있다(받지 않은 드롭, 내려받기로 바뀐 이동, 밖으로 넘긴 링크), 답이 없다,
    // 엔진이 답하지 못했다. 어느 것도 창을 끝낼 까닭이 아니다.
    for other in ["1", "", "null", "undefined", "false", "\"0\""] {
        assert_eq!(finished_page_fault(other), None, "{other:?}");
    }
}

#[test]
fn window_that_failed_before_its_page_reported_gives_the_pairing_token_back() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);

    let failed = record_window_failure(&app.state, WINDOW, watch, WindowFault::NeverReported)
        .expect("끝낸 창");

    assert_eq!(failed.state.reason, Some(FailureReason::PageFailed));
    // 「다시 시도」가 코드를 또 묻지 않게, 그 열기가 꺼내 쓴 토큰이 다음 연결을 기다린다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn window_that_failed_after_its_page_reported_gives_no_token_back() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);
    page_reports_and_window_is_shown(&app);

    // 보이던 창이 새로 고침 끝에 엔진의 화면이 됐다. 토큰은 호스트가 이미 받았다.
    let failed = record_window_failure(&app.state, WINDOW, watch, WindowFault::ShimlessDocument)
        .expect("끝낸 창");

    assert!(failed.plan.was_revealed);
    assert!(!app.state.has_token(LAN));
}

#[test]
fn failed_window_leaves_the_token_alone_while_another_window_may_be_using_it() {
    let app = TestApp::new();
    hidden_window_opened_with_a_token(&app);
    // 같은 장치의 추가 창이 먼저 실패했다. 토큰 주소를 불러오는 것은 남은 창이다.
    let extra = app.state.viewers().insert_watched(EXTRA, LAN, None);
    record_window_failure(&app.state, EXTRA, extra, WindowFault::ShimlessDocument)
        .expect("끝낸 창");
    assert!(!app.state.has_token(LAN));

    // 남은 창이 보고했다. 토큰은 다 쓴 것이라, 다음에 누를 때 보이는 창을 토큰 주소로 다시 보내지 않는다.
    page_reports_and_window_is_shown(&app);

    assert!(!app.state.has_token(LAN));
}

#[test]
fn last_window_of_the_device_to_fail_gives_the_pairing_token_back() {
    let app = TestApp::new();
    let first = hidden_window_opened_with_a_token(&app);
    let extra = app.state.viewers().insert_watched(EXTRA, LAN, None);

    record_window_failure(&app.state, WINDOW, first, WindowFault::NeverReported).expect("끝낸 창");
    assert!(!app.state.has_token(LAN));
    record_window_failure(&app.state, EXTRA, extra, WindowFault::NeverReported).expect("끝낸 창");

    // 어느 창도 호스트의 문서를 보지 못했다. 마지막 창이 끝나면서 되돌린다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn window_that_is_already_gone_is_not_failed_again() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);
    record_window_failure(&app.state, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");
    // 「다시 시도」가 되돌려 받은 토큰을 꺼내 새 창을 열었다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));

    // 앞선 창을 다른 길(로드가 끝났을 때의 물음)이 늦게 또 끝내려 한다.
    let again = record_window_failure(&app.state, WINDOW, watch, WindowFault::ShimlessDocument);

    assert_eq!(again, None);
    // 새 열기가 쓰고 있는 토큰을 되돌려 놓지 않는다.
    assert!(!app.state.has_token(LAN));
}

#[test]
fn window_closed_before_it_was_shown_gives_the_pairing_token_back() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);

    // 페이지가 뜨기를 기다리다 「연결 끊기」를 눌렀다.
    let left = forget_window(&app.state, WINDOW, watch);

    assert_eq!(left, Some(ViewerState::closed(LAN)));
    // 그 열기는 호스트의 문서를 보지 못했다. 다시 연결할 때 코드를 또 묻지 않는다.
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn hidden_window_that_closes_leaves_the_token_alone_while_another_window_is_open() {
    let app = TestApp::new();
    let first = hidden_window_opened_with_a_token(&app);
    let extra = app.state.viewers().insert_watched(EXTRA, LAN, None);

    forget_window(&app.state, EXTRA, extra);
    assert!(!app.state.has_token(LAN));

    // 마지막 창이 닫혔다. 이제 그 토큰을 쓰는 창이 없다.
    forget_window(&app.state, WINDOW, first);
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));
}

#[test]
fn window_closed_after_it_was_shown_gives_no_token_back() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);
    page_reports_and_window_is_shown(&app);
    // 보인 창을 새 토큰의 주소로 옮기는 중에 사용자가 그 창을 닫았다.
    app.state.remember_token(LAN, TOKEN.into());
    app.state.take_token(LAN);

    let left = forget_window(&app.state, WINDOW, watch);

    assert_eq!(left, Some(ViewerState::closed(LAN)));
    // 보인 적 있는 창이 닫힌 것으로는 어느 열기가 꺼낸 토큰인지 알 수 없다. 되돌리지 않는다.
    assert!(!app.state.has_token(LAN));
}

#[test]
fn closing_of_a_window_that_was_already_forgotten_changes_nothing() {
    let app = TestApp::new();
    let watch = hidden_window_opened_with_a_token(&app);
    record_window_failure(&app.state, WINDOW, watch, WindowFault::NeverReported).expect("끝낸 창");
    assert_eq!(app.state.take_token(LAN).as_deref(), Some(TOKEN));

    // 실패로 끝내면서 이미 지운 창이 닫혔다는 알림이 뒤따라 왔다.
    assert_eq!(forget_window(&app.state, WINDOW, watch), None);

    assert!(!app.state.has_token(LAN));
    assert_eq!(
        app.state.viewers().list()[0].reason,
        Some(FailureReason::PageFailed)
    );
}

#[test]
fn window_whose_page_died_is_ended_only_where_the_engine_draws_its_own_crash_page() {
    // Windows 의 WebView2 는 죽은 페이지의 자리에 자기 화면을 그린다. 그 화면을 사용자 앞에 두지 않는다.
    assert_eq!(
        unresponsive_page_fault(true),
        Some(WindowFault::Unresponsive)
    );
    // macOS 의 WKWebView 는 아무것도 그리지 않고, 멈춰 있던 페이지는 되돌아올 수 있다. 창을 그대로 둔다.
    assert_eq!(unresponsive_page_fault(false), None);
}

#[test]
fn time_between_ticks_includes_the_time_the_machine_slept() {
    let before = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);

    let after_a_night = before + Duration::from_secs(8 * 60 * 60);

    assert_eq!(
        time_between_ticks(before, after_a_night),
        Duration::from_secs(8 * 60 * 60)
    );
    // 그 사이에 시계가 뒤로 갔으면 얼마나 지났는지 알 수 없다. 센 것으로 치지 않을 만큼 길게 답한다.
    assert_eq!(time_between_ticks(after_a_night, before), Duration::MAX);
}

/// 장치의 상태를 알리고, 첫 화면에 나간 단계를 차례대로 돌려준다. 알림이 나갈 때마다 `cut_in` 을 먼저 부른다.
fn phases_told(
    app: &TestApp,
    told: &ViewerState,
    cut_in: impl Fn(usize, &AppState),
) -> Vec<ViewerPhase> {
    let sent = RefCell::new(Vec::new());
    tell_until_current(&app.state, told, |state| {
        let count = sent.borrow().len();
        // 다른 스레드가 이 알림보다 먼저 기록을 바꾸고 알렸다. 기록의 잠금을 쥔 채로 알리면 여기서 멈춘다.
        cut_in(count, &app.state);
        sent.borrow_mut().push(state.phase);
    });
    sent.into_inner()
}

#[test]
fn state_that_did_not_change_is_told_once() {
    let app = TestApp::new();
    app.state.viewers().insert_watched(WINDOW, LAN, None);
    let opening = app.state.viewers().aggregate(LAN).expect("열린 창");

    let told = phases_told(&app, &opening, |_, _| {});

    assert_eq!(told, [ViewerPhase::Opening]);
}

#[test]
fn stale_state_of_a_window_is_never_the_last_one_told() {
    let app = TestApp::new();
    let watch = app.state.viewers().insert_watched(WINDOW, LAN, None);
    let opening = app.state.viewers().aggregate(LAN).expect("열린 창");

    // 창을 만든 쪽이 「여는 중」을 알리기 전에 그 창이 실패로 끝났고, 실패가 먼저 나갔다.
    let told = phases_told(&app, &opening, |count, state| {
        if count == 0 {
            record_window_failure(state, WINDOW, watch, WindowFault::ShimlessDocument)
                .expect("끝낸 창");
        }
    });

    // 「여는 중」이 마지막이면 그 뒤에 알릴 일이 없어서 그 줄이 「연결 중」에 멈춘다.
    assert_eq!(told, [ViewerPhase::Opening, ViewerPhase::Failed]);
}

#[test]
fn state_that_changes_again_while_it_is_being_corrected_is_told_again() {
    let app = TestApp::new();
    let watch = app.state.viewers().insert_watched(WINDOW, LAN, None);
    let opening = app.state.viewers().aggregate(LAN).expect("열린 창");

    let told = phases_told(&app, &opening, |count, state| match count {
        0 => {
            record_window_failure(state, WINDOW, watch, WindowFault::ShimlessDocument)
                .expect("끝낸 창");
        }
        // 고쳐 알리는 사이에 사용자가 그 안내를 닫았다.
        1 => {
            state.viewers().dismiss_failure(LAN);
        }
        _ => {}
    });

    assert_eq!(
        told,
        [
            ViewerPhase::Opening,
            ViewerPhase::Failed,
            ViewerPhase::Closed
        ]
    );
}

#[test]
fn verdicts_of_the_page_watch_reach_the_window() {
    // 판정은 모두 위와 `liveness` 의 테스트가 본다. 창에 옮기는 줄은 창 없이 부를 수 없어서 소스로 붙잡는다.
    // 답이 없는 창을 끝내는 것은 Windows 뿐이다. 여기가 달라지면 macOS 에서 잠깐 멈춘 창까지 사라진다.
    let turn = between(PAGE_WATCH, "fn probe_page(", "\n}");
    assert!(turn.contains("match unresponsive_page_fault(cfg!(windows))"));
    // 0 이라는 답은 두 번 잇달았는지를 기록에 물은 다음에만 창을 끝낸다.
    let answer = between(PAGE_WATCH, "fn hear_answer(", "\n}");
    let (asked, ended) = answer.split_once("if is_over {").expect("판정");
    assert!(asked.contains(".probe_found_no_shim(label, watch, number)"));
    assert!(!asked.contains("end_window("));
    assert!(ended.contains("end_window(app, label, watch, WindowFault::ShimlessDocument)"));
    // 보인 적 없는 창의 실패는 목록 창을 포커스 없이 보인다.
    let list = between(FAILURE, "fn prepare_list_window(", "\n}");
    assert!(list.contains("ListWindowStep::Show => crate::show_main_window_unfocused(app)"));
}

#[test]
fn list_window_is_built_without_focus_only_on_the_path_that_asks_for_it() {
    // 창을 띄워야 보이는 동작이라 만드는 줄이 그대로 있는지를 본다.
    let usual = between(LIST_WINDOW, "fn create_main_window(", "\n}");
    let unfocused = between(LIST_WINDOW, "fn create_main_window_unfocused(", "\n}");
    let shared = between(LIST_WINDOW, "fn main_window_builder(", "\n}\n");

    assert!(unfocused.contains(".focused(false)"));
    // 평소에 여는 목록 창은 전과 같이 앞에 뜬다.
    assert!(!usual.contains("focused"));
    assert!(!shared.contains("focused"));
    // 포커스 없이 만드는 것은 실패를 알릴 목록 창을 포커스 없이 보일 때뿐이다.
    let shown_unfocused = between(LIST_WINDOW, "fn show_main_window_unfocused(", "\n}");
    assert!(shown_unfocused.contains("create_main_window_unfocused(app)"));
    assert!(!shown_unfocused.contains("set_focus"));
    assert_eq!(
        LIST_WINDOW.matches("create_main_window_unfocused(").count(),
        2
    );
}
