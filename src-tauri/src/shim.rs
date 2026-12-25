//! 주입 스크립트 앞에 창별 설정을 붙인다 (`docs/ARCHITECTURE.md` 7절).

use serde_json::{Value, json};
#[cfg(any(desktop, test))]
use tailpilot_core::setup::AppSettings;

const SHIM_SOURCE: &str = include_str!("../../shim/viewer-shim.js");
/// Mac 의 입력 소스(한/영) 전환 키. 본체 뒤에 붙여 넣는다([`has_input_source_key`]).
#[cfg(any(desktop, test))]
const KEY_REMAP_SOURCE: &str = include_str!("../../shim/key-remap.js");
/// 전체 화면 단축키(Ctrl+Alt+Enter)와 그 안내. 본체 뒤에 붙여 넣는다([`has_fullscreen_shortcut`]).
#[cfg(any(desktop, test))]
const SHORTCUT_SOURCE: &str = include_str!("../../shim/fullscreen-shortcut.js");

/// Viewer 창을 만들 때 스크립트에 구워 넣는 키 설정(12절). 창을 만든 뒤에 설정을 바꿔도 그 창은 그대로다.
#[cfg(any(desktop, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySettings {
    /// Mac 과 Windows·Linux 사이에서 Ctrl 과 Cmd 를 맞바꿔 보낼지. 바꾸는 일은 원본의 페이지가 한다.
    pub swap_ctrl_cmd: bool,
    /// Mac 을 조종할 때 Caps Lock 과 한/영 키로 Mac 의 입력 소스를 바꿀지.
    pub input_source_key: bool,
}

#[cfg(any(desktop, test))]
impl From<AppSettings> for KeySettings {
    fn from(settings: AppSettings) -> Self {
        Self {
            swap_ctrl_cmd: settings.swap_ctrl_cmd,
            input_source_key: settings.input_source_key,
        }
    }
}

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else {
        "linux"
    }
}

/// WebView2 와 Android WebView 는 Chromium, 나머지(WKWebView, WebKitGTK)는 WebKit 이다.
fn engine() -> &'static str {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        "chromium"
    } else {
        "webkit"
    }
}

fn base_config() -> Value {
    json!({
        "platform": platform(),
        "engine": engine(),
        "debug": cfg!(debug_assertions),
        "features": {
            "clipboard": true,
            "fullscreen": true,
            "webkitPatches": engine() == "webkit",
            // macOS WKWebView 는 WebRTC H.265 에 smooth:true 를 돌려주는 것을 실측으로 확인했다.
            "hevcSmoothPatch": false,
            "stats": true,
        },
    })
}

/// 전체 화면 단축키와 안내를 넣는 플랫폼인가(7절의 「전체 화면에서 나오기」).
///
/// Windows 의 전체 화면 창에는 제목 막대도 닫기 단추도 없어서, 페이지와 상관없이 듣는 단축키가 있어야 한다.
/// Linux 도 창 관리자에 따라 같다. macOS 에는 넣지 않는다. 포인터를 화면 위로 올리면 제목 막대와 메뉴가 나오고,
/// Control+Option+Return 은 널리 쓰는 창 정리 앱들이 「최대화」에 쓰는 키라 원격 Mac 으로 가야 한다.
/// 모바일에는 창의 전체 화면이 없다.
#[cfg(any(desktop, test))]
fn has_fullscreen_shortcut(platform: &str) -> bool {
    matches!(platform, "windows" | "linux")
}

/// Mac 의 입력 소스 전환 키를 넣는 플랫폼인가(7절의 「키 설정」).
///
/// Windows 키보드의 Caps Lock 과 한/영 키로는 원격 Mac 의 입력 소스가 바뀌지 않는다. macOS 에서 보는 쪽은
/// 오른쪽 Option 이 Windows 의 한/영으로 이미 듣고, Linux 에서 보는 쪽은 키가 어떻게 오는지 재 보지 못했다.
#[cfg(any(desktop, test))]
fn has_input_source_key(platform: &str) -> bool {
    platform == "windows"
}

/// 데스크톱: 창 하나가 호스트 하나를 맡는다. `keys` 는 창을 만드는 때의 설정값이다.
#[cfg(any(desktop, test))]
pub fn script_for_origin(origin: &str, keys: KeySettings) -> String {
    desktop_script(origin, keys, platform())
}

/// 설정, 본체, (넣는 경우) 입력 소스 전환 키, (넣는 플랫폼이면) 전체 화면 단축키 순서로 잇는다.
/// 뒤의 둘은 본체가 만든 `window.__tailpilot` 을 보고 돌므로 본체 뒤에 와야 한다.
///
/// Ctrl 과 Cmd 맞바꾸기는 본체가 설정의 `keys.swapCtrlCmd` 를 읽어 원본의 저장 값으로 적는다. 입력 소스 전환 키는
/// 스크립트를 붙이느냐로 전하므로 설정에 싣지 않는다.
#[cfg(any(desktop, test))]
fn desktop_script(origin: &str, keys: KeySettings, platform: &str) -> String {
    let mut config = base_config();
    config["origin"] = json!(origin);
    config["deviceId"] = json!(origin);
    config["keys"] = json!({ "swapCtrlCmd": keys.swap_ctrl_cmd });
    let config_line = format!("window.__TAILPILOT_CONFIG__ = {config};");
    let mut parts = vec![config_line.as_str(), SHIM_SOURCE];
    if has_input_source_key(platform) && keys.input_source_key {
        parts.push(KEY_REMAP_SOURCE);
    }
    if has_fullscreen_shortcut(platform) {
        parts.push(SHORTCUT_SOURCE);
    }
    parts.join("\n")
}

/// 모바일: WebView 하나가 목록 화면과 Viewer 를 오간다. 목록 화면(앱 자체 출처)에서는
/// 설정을 만들지 않아 shim 이 아무것도 하지 않는다.
#[cfg(any(mobile, test))]
pub fn script_for_single_webview(home_origins: &[String]) -> String {
    let config = base_config();
    let home = json!(home_origins);
    format!(
        "(function () {{\n  var home = {home};\n  var origin = location.origin;\n  if (!/^https?:$/.test(location.protocol) || home.indexOf(origin) >= 0) return;\n  var config = {config};\n  config.origin = origin;\n  config.deviceId = origin;\n  window.__TAILPILOT_CONFIG__ = config;\n}})();\n{SHIM_SOURCE}"
    )
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    /// 단축키 스크립트에만 있는 글.
    const SHORTCUT_MARK: &str = "tailpilotFullscreenShortcut";
    /// 입력 소스 전환 키 스크립트에만 있는 글.
    const KEY_REMAP_MARK: &str = "tailpilotKeyRemap";
    const CONFIG_PREFIX: &str = "window.__TAILPILOT_CONFIG__ = ";
    const DESKTOP_PLATFORMS: [&str; 3] = ["macos", "windows", "linux"];
    const KEYS_ON: KeySettings = KeySettings {
        swap_ctrl_cmd: true,
        input_source_key: true,
    };
    const KEYS_OFF: KeySettings = KeySettings {
        swap_ctrl_cmd: false,
        input_source_key: false,
    };

    /// 스크립트 맨 앞의 설정 대입문에서 설정을 읽는다.
    fn config_of(script: &str) -> Value {
        let line = script.lines().next().expect("첫 줄");
        let json = line
            .strip_prefix(CONFIG_PREFIX)
            .and_then(|rest| rest.strip_suffix(';'))
            .expect("설정 대입문");
        serde_json::from_str(json).expect("설정 JSON")
    }

    #[test]
    fn origin_script_sets_config_before_shim() {
        let script = script_for_origin(DESK, KEYS_ON);
        let config_at = script.find(CONFIG_PREFIX).expect("설정 대입문");
        assert_eq!(config_at, 0);
        assert!(script.contains(r#""origin":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.contains(r#""deviceId":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.len() > SHIM_SOURCE.len());
        assert!(script.contains(SHIM_SOURCE));
    }

    #[test]
    fn desktop_config_carries_the_swap_setting_as_a_boolean_on_every_desktop_platform() {
        for platform in DESKTOP_PLATFORMS {
            for swap_ctrl_cmd in [true, false] {
                let keys = KeySettings {
                    swap_ctrl_cmd,
                    ..KEYS_ON
                };
                let config = config_of(&desktop_script(DESK, keys, platform));
                // shim 이 읽는 것은 이 값 하나다. 입력 소스 키는 스크립트를 붙이느냐로 전한다.
                assert_eq!(
                    config["keys"],
                    serde_json::json!({ "swapCtrlCmd": swap_ctrl_cmd }),
                    "{platform}"
                );
            }
        }
    }

    #[test]
    fn key_settings_come_from_the_app_settings() {
        use tailpilot_core::Platform;
        use tailpilot_core::setup::AppSettings;

        let defaults = AppSettings::defaults_for(Platform::Windows);
        // 끄기 전까지 둘 다 켜져 있다(12절).
        assert_eq!(KeySettings::from(defaults), KEYS_ON);
        let turned_off = AppSettings {
            swap_ctrl_cmd: false,
            input_source_key: false,
            ..defaults
        };
        assert_eq!(KeySettings::from(turned_off), KEYS_OFF);
        let swap_only = AppSettings {
            input_source_key: false,
            ..defaults
        };
        assert_eq!(
            KeySettings::from(swap_only),
            KeySettings {
                swap_ctrl_cmd: true,
                input_source_key: false,
            }
        );
    }

    #[test]
    fn input_source_key_goes_only_to_windows() {
        // Mac 의 한/영을 Caps Lock 으로 바꾸지 못하는 것은 Windows 키보드로 Mac 을 조종할 때다.
        assert!(has_input_source_key("windows"));
        assert!(!has_input_source_key("macos"));
        assert!(!has_input_source_key("linux"));
        assert!(!has_input_source_key("android"));
        assert!(!has_input_source_key("ios"));
    }

    #[test]
    fn input_source_script_is_appended_only_on_windows_and_only_when_the_setting_is_on() {
        for platform in DESKTOP_PLATFORMS {
            for input_source_key in [true, false] {
                for swap_ctrl_cmd in [true, false] {
                    let keys = KeySettings {
                        swap_ctrl_cmd,
                        input_source_key,
                    };
                    let script = desktop_script(DESK, keys, platform);
                    assert_eq!(
                        script.contains(KEY_REMAP_MARK),
                        platform == "windows" && input_source_key,
                        "{platform} {keys:?}"
                    );
                }
            }
        }
        assert!(KEY_REMAP_SOURCE.contains(KEY_REMAP_MARK));
        assert!(!SHIM_SOURCE.contains(KEY_REMAP_MARK));
        assert!(!SHORTCUT_SOURCE.contains(KEY_REMAP_MARK));
    }

    #[test]
    fn scripts_follow_the_shim_they_depend_on_in_a_fixed_order() {
        // 설정, 본체, 입력 소스 키, 전체 화면 단축키. 뒤의 둘은 본체가 만든 `window.__tailpilot` 을 보고 돈다.
        let script = desktop_script(DESK, KEYS_ON, "windows");
        let shim_at = script.find(SHIM_SOURCE).expect("본체");
        let key_remap_at = script.find(KEY_REMAP_SOURCE).expect("입력 소스 키");
        let shortcut_at = script.rfind(SHORTCUT_SOURCE).expect("단축키");
        assert_eq!(script.find(CONFIG_PREFIX), Some(0));
        assert!(shim_at < key_remap_at);
        assert!(key_remap_at < shortcut_at);
        assert!(script.ends_with(SHORTCUT_SOURCE));
        // 스크립트마다 한 번씩만 든다.
        for mark in [KEY_REMAP_MARK, SHORTCUT_MARK] {
            let declared = format!("(function {mark}()");
            assert_eq!(script.matches(&declared).count(), 1, "{mark}");
        }
    }

    #[test]
    fn fullscreen_shortcut_goes_only_where_the_system_offers_no_way_out() {
        // Windows 의 전체 화면 창에는 제목 막대가 없다. macOS 는 포인터를 위로 올리면 제목 막대가 나온다.
        assert!(has_fullscreen_shortcut("windows"));
        assert!(has_fullscreen_shortcut("linux"));
        assert!(!has_fullscreen_shortcut("macos"));
        // 모바일에는 단축키도 안내도 넣지 않는다.
        assert!(!has_fullscreen_shortcut("android"));
        assert!(!has_fullscreen_shortcut("ios"));
    }

    #[test]
    fn fullscreen_shortcut_follows_the_shim_it_depends_on() {
        // 키 설정은 단축키 스크립트를 넣을지에 영향을 주지 않는다.
        for keys in [KEYS_ON, KEYS_OFF] {
            let with = desktop_script(DESK, keys, "linux");
            let without = desktop_script(DESK, keys, "macos");

            // 단축키 스크립트는 본체가 만든 `window.__tailpilot` 을 보고 돈다. 본체 뒤에 와야 한다.
            assert!(with.ends_with(SHORTCUT_SOURCE));
            let shim_at = with.find(SHIM_SOURCE).expect("본체");
            let shortcut_at = with.rfind(SHORTCUT_SOURCE).expect("단축키");
            assert!(shim_at < shortcut_at);
            assert!(without.ends_with(SHIM_SOURCE));
            assert!(!without.contains(SHORTCUT_MARK));
        }
        assert!(SHORTCUT_SOURCE.contains(SHORTCUT_MARK));
        assert!(!SHIM_SOURCE.contains(SHORTCUT_MARK));
    }

    #[test]
    fn script_of_this_platform_matches_the_platform_rules() {
        for keys in [KEYS_ON, KEYS_OFF] {
            let script = script_for_origin(DESK, keys);
            assert_eq!(
                script.contains(SHORTCUT_MARK),
                has_fullscreen_shortcut(platform())
            );
            assert_eq!(
                script.contains(KEY_REMAP_MARK),
                has_input_source_key(platform()) && keys.input_source_key
            );
            assert_eq!(
                config_of(&script)["keys"]["swapCtrlCmd"],
                keys.swap_ctrl_cmd
            );
        }
    }

    #[test]
    fn single_webview_script_never_carries_the_fullscreen_shortcut() {
        let script = script_for_single_webview(&["http://tauri.localhost".to_string()]);
        assert!(!script.contains(SHORTCUT_MARK));
    }

    #[test]
    fn single_webview_script_carries_no_key_settings() {
        // 원본은 Android 와 터치 Viewer 에서 Ctrl 과 Cmd 를 바꾸지 않는다. 값을 주지 않으면 shim 도 원본의 값을 건드리지 않는다.
        let script = script_for_single_webview(&["http://tauri.localhost".to_string()]);
        assert!(!script.contains(KEY_REMAP_MARK));
        assert!(!script.contains(r#""keys""#));
        assert!(!script.contains("swapCtrlCmd\":"));
        assert!(base_config().get("keys").is_none());
    }

    #[test]
    fn single_webview_script_skips_home_origins() {
        let script = script_for_single_webview(&["http://tauri.localhost".to_string()]);
        assert!(script.contains(r#"var home = ["http://tauri.localhost"];"#));
        assert!(script.contains("home.indexOf(origin) >= 0"));
        assert!(script.ends_with(SHIM_SOURCE));
    }

    #[test]
    fn config_declares_every_feature_flag() {
        let config = base_config();
        for flag in [
            "clipboard",
            "fullscreen",
            "webkitPatches",
            "hevcSmoothPatch",
            "stats",
        ] {
            assert!(config["features"][flag].is_boolean(), "{flag}");
        }
    }
}
