//! 명령 등록이 세 곳에서 서로 맞는지 확인한다.
//!
//! 명령 하나는 `build.rs`(권한 만들기), `capabilities/default.json`(첫 화면에 허용),
//! `lib.rs` 의 처리기 목록 세 곳에 적어야 동작한다. 하나라도 빠지면 컴파일은 되고 실행 중에야 거절된다.
//!
//! 창을 만드는 코드에서 한 줄이 빠지면 조용히 달라지는 것도 여기서 소스로 붙잡는다: Viewer 창의 드래그 앤 드롭과
//! macOS 의 기본 메뉴(붙여넣기)다. 둘 다 창을 띄워야 보이는 동작이라 단위 테스트로는 볼 수 없다.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

const BUILD_SCRIPT: &str = include_str!("../build.rs");
const DEFAULT_CAPABILITY: &str = include_str!("../capabilities/default.json");
const SHELL_ENTRY: &str = include_str!("lib.rs");
const VIEWER_WINDOW: &str = include_str!("viewer/desktop.rs");

const CORE_PERMISSION: &str = "core:default";
const MAIN_WINDOW: &str = "main";

/// 첫 화면(main 창, 앱 자체 출처)에만 허용하는 명령.
const MAIN_COMMANDS: [&str; 28] = [
    "app_info",
    "get_devices",
    "refresh_devices",
    "add_host",
    "remove_host",
    "rename_host",
    "host_details",
    "open_viewer",
    "close_viewer",
    "list_viewers",
    "open_external",
    "tailscale_status",
    "tailscale_connect",
    "tailscale_switch_account",
    "tailscale_open_app",
    "local_host_status",
    "local_host_start",
    "local_host_open",
    "get_setup_status",
    "set_lan_discovery",
    "set_viewer_window",
    "set_picture_in_picture",
    "set_swap_ctrl_cmd",
    "set_input_source_key",
    "mark_onboarding_seen",
    "open_settings_target",
    "home_widget_status",
    "add_home_widget",
];

/// shim 이 부르는 명령. Viewer 창을 만들 때 그 창의 호스트 출처에만 허용한다.
const VIEWER_COMMANDS: [&str; 5] = [
    "viewer_report",
    "viewer_clipboard_read",
    "viewer_clipboard_write",
    "viewer_set_fullscreen",
    "viewer_exit",
];

fn permission(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

fn capability() -> Value {
    serde_json::from_str(DEFAULT_CAPABILITY).expect("capabilities/default.json")
}

#[test]
fn first_screen_capability_grants_exactly_the_first_screen_commands() {
    let granted: BTreeSet<String> = capability()["permissions"]
        .as_array()
        .expect("permissions 배열")
        .iter()
        .map(|entry| entry.as_str().expect("권한 이름").to_string())
        .collect();
    let expected: BTreeSet<String> = MAIN_COMMANDS
        .iter()
        .map(|command| permission(command))
        .chain([CORE_PERMISSION.to_string()])
        .collect();
    assert_eq!(granted, expected);
}

#[test]
fn first_screen_capability_reaches_only_the_main_window_and_the_app_origin() {
    let capability = capability();
    assert_eq!(capability["windows"], serde_json::json!([MAIN_WINDOW]));
    // 원격 출처를 적지 않으면 앱 자체 출처에만 적용된다. 호스트가 내려준 페이지는 부를 수 없다.
    assert!(capability.get("remote").is_none());
    assert!(capability.get("webviews").is_none());
    assert_ne!(capability.get("local"), Some(&Value::Bool(false)));
}

#[test]
fn every_command_has_a_permission_and_a_handler() {
    for command in MAIN_COMMANDS.iter().chain(&VIEWER_COMMANDS) {
        assert!(
            BUILD_SCRIPT.contains(&format!("\"{command}\",")),
            "build.rs 에 {command} 가 없음"
        );
        assert!(
            SHELL_ENTRY.contains(&format!("::{command},")),
            "lib.rs 의 처리기 목록에 {command} 가 없음"
        );
    }
}

/// opener 플러그인은 기본값으로 모든 WebView 에 클릭 가로채기 스크립트를 넣는다. 그 스크립트는
/// `target=_blank` 링크의 기본 동작을 막고 `plugin:opener|open_url` 을 부르는데, 그 명령은 어느 창에도
/// 허용하지 않았으므로 링크가 아무 일도 하지 않게 된다. 원본 Viewer 의 「새 창으로 모니터 열기」가 그 링크다.
/// 새 창 요청은 셸의 `on_new_window` 가 받아야 하므로 스크립트를 끈 채로 등록한다.
#[test]
fn opener_plugin_does_not_take_over_link_clicks_in_webviews() {
    assert!(
        !SHELL_ENTRY.contains("tauri_plugin_opener::init()"),
        "기본값(init)은 클릭 가로채기 스크립트를 넣는다"
    );
    let registered_without_script = SHELL_ENTRY
        .split("tauri_plugin_opener::Builder::new()")
        .nth(1)
        .is_some_and(|after| {
            after
                .trim_start()
                .starts_with(".open_js_links_on_click(false)")
        });
    assert!(registered_without_script);
}

/// 설정을 바꾸는 명령은 첫 화면만 부른다. 호스트가 내려준 페이지가 이 기기의 설정을 바꾸지 못한다.
#[test]
fn settings_commands_are_not_among_the_commands_given_to_viewer_windows() {
    for command in [
        "set_viewer_window",
        "set_lan_discovery",
        "set_picture_in_picture",
        // 키를 바꿔 보낼지도 마찬가지다. 호스트의 페이지가 스스로 켜거나 끌 수 없다.
        "set_swap_ctrl_cmd",
        "set_input_source_key",
        // 홈 화면에 위젯을 놓는 요청도 첫 화면만 한다.
        "add_home_widget",
    ] {
        assert!(MAIN_COMMANDS.contains(&command), "{command}");
        assert!(!VIEWER_COMMANDS.contains(&command), "{command}");
    }
}

#[test]
fn shim_commands_are_not_granted_to_the_first_screen_by_default() {
    for command in VIEWER_COMMANDS {
        assert!(!DEFAULT_CAPABILITY.contains(&permission(command)));
    }
}

/// `text` 에서 `start` 부터 `end` 앞까지. 둘 중 하나라도 없으면 테스트를 멈춘다.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("{start} 없음"));
    let length = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{end} 없음"));
    &text[from..from + length]
}

/// 셸의 Rust 소스 전부(경로, 내용). 이 파일은 찾는 글을 스스로 담고 있어서 뺀다.
fn shell_sources() -> Vec<(PathBuf, String)> {
    fn collect(dir: &Path, found: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).expect("폴더 읽기") {
            let path = entry.expect("항목").path();
            if path.is_dir() {
                collect(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).expect("소스 읽기");
                found.push((path, source));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    collect(&root, &mut found);
    found.retain(|(path, _)| path != &root.join("tests.rs"));
    assert!(found.len() > 1, "셸의 소스를 찾지 못함");
    found
}

/// tauri 의 드래그 앤 드롭 처리기는 드롭을 가로채서 페이지에 주지 않는다(wry 0.58.2: WKWebView 의 끌어 놓기
/// 메서드를 엔진에 넘기지 않고, WebView2 에는 `SetAllowExternalDrop(false)` 를 건다). 원본의 파일 끌어 놓기가
/// 들으려면 Viewer 창에서 그 처리기를 꺼야 한다. 목록 창은 기본값으로 둔다.
#[test]
fn only_viewer_windows_leave_drag_and_drop_to_the_page() {
    let viewer_builder = between(VIEWER_WINDOW, "fn build_window(", "\nfn allow_navigation(");
    assert_eq!(
        viewer_builder
            .matches(".disable_drag_drop_handler()")
            .count(),
        1
    );
    assert!(!SHELL_ENTRY.contains("disable_drag_drop_handler"));
    // 페이지가 받지 않은 드롭은 엔진의 기본 동작(그 파일의 주소로 옮기기, 새 창으로 열기)으로 간다.
    // 그것을 거르는 두 처리기가 같은 창에 걸려 있어야 한다(판단은 `viewer/desktop.rs` 의 테스트가 본다).
    assert!(viewer_builder.contains(".on_navigation(move |target| allow_navigation("));
    assert!(viewer_builder.contains(".on_new_window("));
    assert!(viewer_builder.contains("NewWindowResponse::Deny"));
}

/// macOS 의 ⌘V 는 tauri 가 넣는 기본 메뉴의 「Edit > Paste」를 거쳐 WKWebView 에 닿고, 그때 엔진이 붙여넣기
/// 이벤트를 낸다. 원본은 복사한 파일과 이미지를 그 이벤트로만 받는다(7절의 「파일 보내기」).
/// 앱이 메뉴를 따로 주면 기본 메뉴가 통째로 빠진다. 메뉴를 넣게 되면 Paste 항목을 같이 넣고 이 테스트를 고친다.
#[test]
fn default_macos_menu_with_paste_is_neither_turned_off_nor_replaced() {
    let app_builder = between(
        SHELL_ENTRY,
        "tauri::Builder::default()",
        ".build(tauri::generate_context!())",
    );
    assert!(!app_builder.contains(".menu("), "앱 빌더에 메뉴를 따로 줌");
    for (path, source) in shell_sources() {
        let name = path.display();
        for call in [
            "enable_macos_default_menu",
            ".remove_menu(",
            ".hide_menu(",
            "setMainMenu",
        ] {
            assert!(!source.contains(call), "{name}: {call}");
        }
        // 메뉴를 만들어 다는 곳은 Windows 의 트레이 아이콘뿐이다(macOS 의 Dock 메뉴는 앱 메뉴가 아니다).
        let is_tray = path.ends_with("desktop_menu/tray.rs");
        for call in [".menu(", ".set_menu("] {
            assert!(is_tray || !source.contains(call), "{name}: {call}");
        }
    }
}
