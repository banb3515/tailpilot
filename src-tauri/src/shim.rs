//! 주입 스크립트 앞에 창별 설정을 붙인다 (`docs/ARCHITECTURE.md` 7절).

use serde_json::{Value, json};

const SHIM_SOURCE: &str = include_str!("../../shim/viewer-shim.js");
/// 전체 화면 단축키(Ctrl+Alt+Enter)와 그 안내. 본체 뒤에 붙여 넣는다([`has_fullscreen_shortcut`]).
#[cfg(any(desktop, test))]
const SHORTCUT_SOURCE: &str = include_str!("../../shim/fullscreen-shortcut.js");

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

/// 데스크톱: 창 하나가 호스트 하나를 맡는다.
#[cfg(any(desktop, test))]
pub fn script_for_origin(origin: &str) -> String {
    desktop_script(origin, has_fullscreen_shortcut(platform()))
}

/// 설정, 본체, (넣는 플랫폼이면) 전체 화면 단축키 순서로 잇는다. 단축키 스크립트는 본체가 만든
/// `window.__tailpilot` 을 보고 돌므로 본체 뒤에 와야 한다.
#[cfg(any(desktop, test))]
fn desktop_script(origin: &str, with_fullscreen_shortcut: bool) -> String {
    let mut config = base_config();
    config["origin"] = json!(origin);
    config["deviceId"] = json!(origin);
    let script = format!("window.__TAILPILOT_CONFIG__ = {config};\n{SHIM_SOURCE}");
    if with_fullscreen_shortcut {
        format!("{script}\n{SHORTCUT_SOURCE}")
    } else {
        script
    }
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
    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    /// 단축키 스크립트에만 있는 글.
    const SHORTCUT_MARK: &str = "tailpilotFullscreenShortcut";

    #[test]
    fn origin_script_sets_config_before_shim() {
        let script = script_for_origin(DESK);
        let config_at = script
            .find("window.__TAILPILOT_CONFIG__ = ")
            .expect("설정 대입문");
        assert_eq!(config_at, 0);
        assert!(script.contains(r#""origin":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.contains(r#""deviceId":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.len() > SHIM_SOURCE.len());
        assert!(script.contains(SHIM_SOURCE));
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
        let with = desktop_script(DESK, true);
        let without = desktop_script(DESK, false);

        // 단축키 스크립트는 본체가 만든 `window.__tailpilot` 을 보고 돈다. 본체 뒤에 와야 한다.
        assert!(with.ends_with(SHORTCUT_SOURCE));
        let shim_at = with.find(SHIM_SOURCE).expect("본체");
        let shortcut_at = with.rfind(SHORTCUT_SOURCE).expect("단축키");
        assert!(shim_at < shortcut_at);
        assert!(without.ends_with(SHIM_SOURCE));
        assert!(!without.contains(SHORTCUT_MARK));
        assert!(SHORTCUT_SOURCE.contains(SHORTCUT_MARK));
        assert!(!SHIM_SOURCE.contains(SHORTCUT_MARK));
    }

    #[test]
    fn script_of_this_platform_matches_the_platform_rule() {
        let script = script_for_origin(DESK);
        assert_eq!(
            script.contains(SHORTCUT_MARK),
            has_fullscreen_shortcut(platform())
        );
    }

    #[test]
    fn single_webview_script_never_carries_the_fullscreen_shortcut() {
        let script = script_for_single_webview(&["http://tauri.localhost".to_string()]);
        assert!(!script.contains(SHORTCUT_MARK));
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
