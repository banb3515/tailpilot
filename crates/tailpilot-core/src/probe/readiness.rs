//! `/api/status` 에서 「호스트가 쓸 준비가 됐는가」를 알려 주는 값만 읽는다.
//!
//! 이 기기에서 도는 호스트를 살필 때 쓴다(`docs/ARCHITECTURE.md` 11절).
//! 화면으로 나가는 `HostDetails` 와는 따로 둔다. 그 모양은 6절에 고정돼 있다.

use serde_json::Value;

use super::ProbeError;
use super::parse::success_json;
use crate::contract::status_fields;
use crate::lenient::{bool_field, string_field};

/// 설명으로 남기는 오류 글의 최대 글자 수.
const MAX_ERROR_CHARS: usize = 300;

/// 호스트가 스스로 알린 준비 상태. 응답에 없는 값은 `None` 이고, 없는 값으로는 아무것도 단정하지 않는다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HostReadiness {
    /// `macos` | `windows` | `linux` (소문자).
    pub(crate) platform: Option<String>,
    /// 호스트 버전(`update.current`).
    pub(crate) version: Option<String>,
    pub(crate) screen_recording: Option<bool>,
    pub(crate) accessibility: Option<bool>,
    /// 모니터 수. 응답에 `displays` 배열이 없으면 `None`.
    pub(crate) display_count: Option<usize>,
    pub(crate) network_error: Option<String>,
}

/// `GET /api/status` 응답을 준비 상태로 바꾼다.
pub(super) fn parse_readiness(status: u16, body: &[u8]) -> Result<HostReadiness, ProbeError> {
    let json = success_json(status, body)?;
    // `/api/status` 에는 `service` 가 없다. 이름이 없는 응답은 TailRemote 가 아니라고 본다.
    string_field(&json, status_fields::NAME).ok_or(ProbeError::NotTailRemote)?;
    Ok(HostReadiness {
        platform: string_field(&json, status_fields::PLATFORM)
            .map(|platform| platform.to_ascii_lowercase()),
        version: json
            .get(status_fields::UPDATE)
            .and_then(|update| string_field(update, status_fields::UPDATE_CURRENT)),
        screen_recording: bool_field(&json, status_fields::SCREEN_RECORDING),
        accessibility: bool_field(&json, status_fields::ACCESSIBILITY),
        display_count: json
            .get(status_fields::DISPLAYS)
            .and_then(Value::as_array)
            .map(Vec::len),
        network_error: string_field(&json, status_fields::NETWORK_ERROR)
            .map(|error| error.chars().take(MAX_ERROR_CHARS).collect()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn body(value: Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    #[test]
    fn ready_mac_host_is_read() {
        let json = body(json!({
            "name": "Desk",
            "platform": "macOS",
            "url": "https://desk.tail1234.ts.net:7443",
            "sameDevice": true,
            "networkError": null,
            "displayError": null,
            "screenRecording": true,
            "accessibility": true,
            "connections": 0,
            "displays": [{ "id": 1, "name": "Built-in" }, { "id": "virtual" }],
            "update": { "current": "2.4.0" }
        }));
        assert_eq!(
            parse_readiness(200, &json),
            Ok(HostReadiness {
                platform: Some("macos".to_string()),
                version: Some("2.4.0".to_string()),
                screen_recording: Some(true),
                accessibility: Some(true),
                display_count: Some(2),
                network_error: None,
            })
        );
    }

    #[test]
    fn problems_are_read_as_reported() {
        let json = body(json!({
            "name": "Desk",
            "platform": "macos",
            "screenRecording": false,
            "accessibility": false,
            "networkError": "Tailscale is reconnecting.",
            "displays": []
        }));
        let readiness = parse_readiness(200, &json).expect("해석");
        assert_eq!(readiness.screen_recording, Some(false));
        assert_eq!(readiness.accessibility, Some(false));
        assert_eq!(readiness.display_count, Some(0));
        assert_eq!(
            readiness.network_error.as_deref(),
            Some("Tailscale is reconnecting.")
        );
    }

    #[test]
    fn missing_and_mistyped_fields_stay_unknown() {
        let json = body(json!({
            "name": "Desk",
            "screenRecording": "yes",
            "accessibility": 1,
            "networkError": "",
            "displays": null,
            "update": { "current": "" }
        }));
        assert_eq!(parse_readiness(200, &json), Ok(HostReadiness::default()));
    }

    #[test]
    fn long_network_error_is_truncated() {
        let json = body(json!({ "name": "Desk", "networkError": "x".repeat(1000) }));
        let readiness = parse_readiness(200, &json).expect("해석");
        assert_eq!(
            readiness.network_error.expect("오류 글").chars().count(),
            MAX_ERROR_CHARS
        );
    }

    #[test]
    fn errors_are_classified_like_details() {
        assert_eq!(
            parse_readiness(403, br#"{"error":"Unknown host."}"#),
            Err(ProbeError::Status(403))
        );
        assert_eq!(
            parse_readiness(401, &body(json!({ "authRequired": true }))),
            Err(ProbeError::NeedsPairing)
        );
        assert!(matches!(
            parse_readiness(200, b"<html>"),
            Err(ProbeError::Parse(_))
        ));
        assert_eq!(
            parse_readiness(200, &body(json!({ "platform": "macos" }))),
            Err(ProbeError::NotTailRemote)
        );
    }
}
