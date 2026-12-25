//! 명령 등록이 세 곳에서 서로 맞는지 확인한다.
//!
//! 명령 하나는 `build.rs`(권한 만들기), `capabilities/default.json`(첫 화면에 허용),
//! `lib.rs` 의 처리기 목록 세 곳에 적어야 동작한다. 하나라도 빠지면 컴파일은 되고 실행 중에야 거절된다.

use std::collections::BTreeSet;

use serde_json::Value;

const BUILD_SCRIPT: &str = include_str!("../build.rs");
const DEFAULT_CAPABILITY: &str = include_str!("../capabilities/default.json");
const SHELL_ENTRY: &str = include_str!("lib.rs");

const CORE_PERMISSION: &str = "core:default";
const MAIN_WINDOW: &str = "main";

/// 첫 화면(main 창, 앱 자체 출처)에만 허용하는 명령.
const MAIN_COMMANDS: [&str; 26] = [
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
