//! 주입 스크립트 앞에 창별 설정을 붙인다 (`docs/ARCHITECTURE.md` 7절).

use serde_json::{Value, json};

const SHIM_SOURCE: &str = include_str!("../../shim/viewer-shim.js");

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

/// 데스크톱: 창 하나가 호스트 하나를 맡는다.
#[cfg(any(desktop, test))]
pub fn script_for_origin(origin: &str) -> String {
    let mut config = base_config();
    config["origin"] = json!(origin);
    config["deviceId"] = json!(origin);
    format!("window.__TAILPILOT_CONFIG__ = {config};\n{SHIM_SOURCE}")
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

    #[test]
    fn origin_script_sets_config_before_shim() {
        let script = script_for_origin("https://desk.tail1234.ts.net:7443");
        let config_at = script
            .find("window.__TAILPILOT_CONFIG__ = ")
            .expect("설정 대입문");
        assert_eq!(config_at, 0);
        assert!(script.contains(r#""origin":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.contains(r#""deviceId":"https://desk.tail1234.ts.net:7443""#));
        assert!(script.len() > SHIM_SOURCE.len());
        assert!(script.ends_with(SHIM_SOURCE));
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
