//! 호스트 응답 해석. 네트워크 없이 테스트할 수 있게 순수 함수로 둔다.
//!
//! 호스트 JSON 은 버전과 플랫폼에 따라 필드가 다르다. `service`, `name` 말고는 전부 없을 수 있다고 본다.

use serde_json::Value;

use super::{PeerRow, ProbeError, ProbeOutcome};
use crate::address::parse_host_input;
use crate::contract::{self, device_fields, display_fields, peer_fields, status_fields};
use crate::lenient::{
    bool_field, display_text_field, f64_field, last_seen_field, non_empty, string_field,
    string_or_number_field, u32_field,
};
use crate::model::{DisplayInfo, HostDetails, normalize_device_type};
use crate::text::{MAX_HOST_TEXT_CHARS, clean_display_text};

const HTTP_OK: u16 = 200;

/// `GET /api/device` 응답을 분류한다.
pub(super) fn classify_device(status: u16, body: &[u8], latency_ms: u32) -> ProbeOutcome {
    let json = parse_json(body);
    if is_auth_required(status, json.as_ref()) {
        return ProbeOutcome::NeedsPairing { latency_ms };
    }
    let Some(json) = json.filter(|_| status == HTTP_OK) else {
        return ProbeOutcome::NotTailRemote;
    };
    if json.get(device_fields::SERVICE).and_then(Value::as_str) != Some(contract::SERVICE_NAME) {
        return ProbeOutcome::NotTailRemote;
    }
    ProbeOutcome::Host {
        name: display_text_field(&json, device_fields::NAME).unwrap_or_default(),
        device_type: string_field(&json, device_fields::DEVICE_TYPE)
            .and_then(|raw| normalize_device_type(&raw)),
        viewing: bool_field(&json, device_fields::VIEWING).unwrap_or(false),
        latency_ms,
    }
}

/// `GET /api/status` 응답을 `HostDetails` 로 바꾼다.
pub(super) fn parse_details(status: u16, body: &[u8]) -> Result<HostDetails, ProbeError> {
    let json = success_json(status, body)?;
    // `/api/status` 에는 `service` 가 없다. 이름이 없는 응답은 TailRemote 가 아니라고 본다.
    let name = display_text_field(&json, status_fields::NAME).ok_or(ProbeError::NotTailRemote)?;
    let displays = json
        .get(status_fields::DISPLAYS)
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(parse_display).collect())
        .unwrap_or_default();
    Ok(HostDetails {
        name,
        platform: display_text_field(&json, status_fields::PLATFORM)
            .map(|platform| platform.to_ascii_lowercase()),
        version: json
            .get(status_fields::UPDATE)
            .and_then(|update| display_text_field(update, status_fields::UPDATE_CURRENT)),
        displays,
        connections: u32_field(&json, status_fields::CONNECTIONS).unwrap_or(0),
        same_device: bool_field(&json, status_fields::SAME_DEVICE).unwrap_or(false),
    })
}

/// 모니터 한 줄. id 가 없는 줄은 버린다(Viewer 경로를 만들 수 없다).
///
/// id 는 Viewer 경로를 만드는 값이라 받은 그대로 둔다. 이름이 없어 id 를 대신 보일 때만 다듬는다.
fn parse_display(row: &Value) -> Option<DisplayInfo> {
    let id = string_or_number_field(row, display_fields::ID)?;
    Some(DisplayInfo {
        name: display_text_field(row, display_fields::NAME)
            .or_else(|| clean_display_text(&id, MAX_HOST_TEXT_CHARS))
            .unwrap_or_default(),
        id,
        width: u32_field(row, display_fields::WIDTH).unwrap_or(0),
        height: u32_field(row, display_fields::HEIGHT).unwrap_or(0),
        refresh_rate: f64_field(row, display_fields::REFRESH_RATE).filter(|rate| *rate > 0.0),
        primary: bool_field(row, display_fields::PRIMARY).unwrap_or(false),
        is_virtual: bool_field(row, display_fields::IS_VIRTUAL).unwrap_or(false),
    })
}

/// `GET /api/peers` 응답을 줄 목록으로 바꾼다. 주소를 쓸 수 없는 줄은 건너뛴다.
pub(super) fn parse_peers(status: u16, body: &[u8]) -> Result<Vec<PeerRow>, ProbeError> {
    let json = success_json(status, body)?;
    let rows = json
        .as_array()
        .ok_or_else(|| ProbeError::Parse("배열이 아닙니다".to_string()))?;
    Ok(rows.iter().filter_map(parse_peer_row).collect())
}

fn parse_peer_row(row: &Value) -> Option<PeerRow> {
    let raw_url = string_field(row, peer_fields::URL)?;
    let address = parse_host_input(&raw_url, None).ok()?.address;
    Some(PeerRow {
        id: string_or_number_field(row, peer_fields::ID).unwrap_or_default(),
        name: display_text_field(row, peer_fields::NAME).unwrap_or_default(),
        dns: string_field(row, peer_fields::DNS)
            .map(|dns| dns.trim_matches('.').to_ascii_lowercase())
            .unwrap_or_default(),
        os: display_text_field(row, peer_fields::OS).unwrap_or_default(),
        url: address.origin(),
        device_type: string_field(row, peer_fields::DEVICE_TYPE)
            .and_then(|raw| normalize_device_type(&raw)),
        available: bool_field(row, peer_fields::AVAILABLE).unwrap_or(false),
        viewing: bool_field(row, peer_fields::VIEWING).unwrap_or(false),
        latency_ms: u32_field(row, peer_fields::LATENCY_MS),
        network_path: display_text_field(row, peer_fields::NETWORK_PATH),
        last_seen: last_seen_field(row, peer_fields::LAST_SEEN),
    })
}

/// 200 응답의 JSON 을 돌려준다. 그 밖의 상태는 종류에 맞는 오류로 바꾼다.
pub(super) fn success_json(status: u16, body: &[u8]) -> Result<Value, ProbeError> {
    let json = parse_json(body);
    if is_auth_required(status, json.as_ref()) {
        return Err(ProbeError::NeedsPairing);
    }
    if status != HTTP_OK {
        return Err(ProbeError::Status(status));
    }
    json.ok_or_else(|| ProbeError::Parse("JSON 이 아닙니다".to_string()))
}

/// 401 이면서 본문에 `authRequired: true` 가 있을 때만 「페어링 필요」로 본다.
fn is_auth_required(status: u16, json: Option<&Value>) -> bool {
    status == contract::AUTH_REQUIRED_STATUS
        && json.and_then(|json| bool_field(json, contract::AUTH_REQUIRED_FIELD)) == Some(true)
}

fn parse_json(body: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(body).ok().and_then(non_empty)?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn body(value: Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    #[test]
    fn device_response_is_a_host() {
        let json = body(json!({
            "service": "tailremote",
            "name": "Desk",
            "deviceType": "desktop",
            "viewing": true,
            "lan": [{ "mac": "AA:BB:CC:DD:EE:FF", "ip": "192.168.0.10" }]
        }));
        assert_eq!(
            classify_device(200, &json, 12),
            ProbeOutcome::Host {
                name: "Desk".to_string(),
                device_type: Some("desktop".to_string()),
                viewing: true,
                latency_ms: 12,
            }
        );
    }

    #[test]
    fn names_reported_by_a_host_are_cut_to_a_displayable_length() {
        // 이름은 저장 파일과 첫 화면으로 가는 알림에 그대로 실린다. 응답 크기 한도(수백 KB)만큼 길 수 있으면 안 된다.
        let long = "가".repeat(MAX_HOST_TEXT_CHARS * 20);
        let device = body(json!({ "service": "tailremote", "name": long }));
        let ProbeOutcome::Host { name, .. } = classify_device(200, &device, 1) else {
            panic!("호스트여야 한다");
        };
        assert_eq!(name.chars().count(), MAX_HOST_TEXT_CHARS);

        let status = body(json!({
            "name": long,
            "displays": [{ "id": "1", "name": long }]
        }));
        let details = parse_details(200, &status).expect("상세");
        assert_eq!(details.name.chars().count(), MAX_HOST_TEXT_CHARS);
        assert_eq!(
            details.displays[0].name.chars().count(),
            MAX_HOST_TEXT_CHARS
        );

        let peers = body(json!([{ "url": "https://desk.tail1234.ts.net:7443", "name": long }]));
        let rows = parse_peers(200, &peers).expect("피어");
        assert_eq!(rows[0].name.chars().count(), MAX_HOST_TEXT_CHARS);
    }

    /// 방향 덮어쓰기, 줄바꿈, 폭 없는 공백, NUL 이 섞인 이름. 다듬으면 `Desk Top` 이다.
    const DIRTY_NAME: &str = "De\u{202E}sk\n\u{200B}Top\u{0}";
    /// 눈에 보이는 글자가 하나도 없는 이름.
    const INVISIBLE_NAME: &str = " \u{200B}\u{202E}\u{0}\u{FEFF} ";

    #[test]
    fn text_reported_by_a_host_loses_control_and_direction_characters() {
        // 이 글은 목록과 확인 창의 문장에 들어간다. 줄바꿈이나 방향을 바꾸는 문자가 같이 가면 안 된다.
        let device = body(json!({ "service": "tailremote", "name": DIRTY_NAME }));
        let ProbeOutcome::Host { name, .. } = classify_device(200, &device, 1) else {
            panic!("호스트여야 한다");
        };
        assert_eq!(name, "Desk Top");

        let status = body(json!({
            "name": DIRTY_NAME,
            "platform": "mac\u{202E}OS\n",
            "update": { "current": "2.4.0\u{0}\u{200B}" },
            "displays": [
                { "id": "1", "name": DIRTY_NAME },
                { "id": "DISPLAY\u{202E}2" }
            ]
        }));
        let details = parse_details(200, &status).expect("상세");
        assert_eq!(details.name, "Desk Top");
        assert_eq!(details.platform.as_deref(), Some("macos"));
        assert_eq!(details.version.as_deref(), Some("2.4.0"));
        assert_eq!(details.displays[0].name, "Desk Top");
        // id 는 Viewer 경로를 만드는 값이라 그대로 두고, 이름 대신 보일 때만 다듬는다.
        assert_eq!(details.displays[1].id, "DISPLAY\u{202E}2");
        assert_eq!(details.displays[1].name, "DISPLAY2");

        let peers = body(json!([{
            "url": "https://desk.tail1234.ts.net:7443",
            "name": DIRTY_NAME,
            "os": "mac\u{202E}OS",
            "networkPath": "direct\u{0}",
            "lastSeen": "2026-12-20T10:00:00Z\u{202E}\n"
        }]));
        let rows = parse_peers(200, &peers).expect("피어");
        assert_eq!(rows[0].name, "Desk Top");
        assert_eq!(rows[0].os, "macOS");
        assert_eq!(rows[0].network_path.as_deref(), Some("direct"));
        assert_eq!(rows[0].last_seen.as_deref(), Some("2026-12-20T10:00:00Z"));
    }

    #[test]
    fn name_with_nothing_visible_is_treated_like_a_missing_name() {
        let device = body(json!({ "service": "tailremote", "name": INVISIBLE_NAME }));
        assert_eq!(
            classify_device(200, &device, 5),
            ProbeOutcome::Host {
                name: String::new(),
                device_type: None,
                viewing: false,
                latency_ms: 5,
            }
        );

        let status = body(json!({ "name": INVISIBLE_NAME }));
        assert!(matches!(
            parse_details(200, &status),
            Err(ProbeError::NotTailRemote)
        ));

        // 이름이 없는 모니터는 id 를 이름으로 쓴다.
        let status = body(json!({
            "name": "Desk",
            "platform": INVISIBLE_NAME,
            "update": { "current": INVISIBLE_NAME },
            "displays": [{ "id": 7, "name": INVISIBLE_NAME }]
        }));
        let details = parse_details(200, &status).expect("상세");
        assert_eq!(details.displays[0].name, "7");
        assert_eq!(details.platform, None);
        assert_eq!(details.version, None);

        let peers = body(json!([{
            "url": "https://desk.tail1234.ts.net:7443",
            "name": INVISIBLE_NAME,
            "lastSeen": INVISIBLE_NAME
        }]));
        let rows = parse_peers(200, &peers).expect("피어");
        assert_eq!(rows[0].name, "");
        assert_eq!(rows[0].last_seen, None);
    }

    #[test]
    fn peer_that_was_never_seen_has_no_last_seen() {
        // 호스트가 Tailscale 의 「모름」(Go 의 시간 영값)을 그대로 전해 줄 때가 있다.
        let peers = body(json!([{
            "url": "https://desk.tail1234.ts.net:7443",
            "name": "Desk",
            "lastSeen": "0001-01-01T00:00:00Z"
        }]));
        let rows = parse_peers(200, &peers).expect("피어");
        assert_eq!(rows[0].last_seen, None);
    }

    #[test]
    fn device_response_tolerates_missing_and_null_fields() {
        let json = body(json!({ "service": "tailremote", "name": "", "deviceType": null }));
        assert_eq!(
            classify_device(200, &json, 5),
            ProbeOutcome::Host {
                name: String::new(),
                device_type: None,
                viewing: false,
                latency_ms: 5,
            }
        );
    }

    #[test]
    fn unauthorized_with_auth_required_needs_pairing() {
        let json = body(json!({ "error": "Authentication required.", "authRequired": true }));
        assert_eq!(
            classify_device(401, &json, 7),
            ProbeOutcome::NeedsPairing { latency_ms: 7 }
        );
    }

    #[test]
    fn unauthorized_without_auth_required_is_not_tailremote() {
        for json in [
            body(json!({ "error": "nope" })),
            body(json!({ "authRequired": "true" })),
            body(json!({ "authRequired": false })),
            b"Unauthorized".to_vec(),
            Vec::new(),
        ] {
            assert_eq!(classify_device(401, &json, 1), ProbeOutcome::NotTailRemote);
        }
    }

    #[test]
    fn other_services_and_statuses_are_not_tailremote() {
        assert_eq!(
            classify_device(200, &body(json!({ "service": "other", "name": "x" })), 1),
            ProbeOutcome::NotTailRemote
        );
        assert_eq!(
            classify_device(200, b"<html></html>", 1),
            ProbeOutcome::NotTailRemote
        );
        assert_eq!(
            classify_device(200, &body(json!(["tailremote"])), 1),
            ProbeOutcome::NotTailRemote
        );
        let host = body(json!({ "service": "tailremote", "name": "Desk" }));
        for status in [204, 302, 403, 404, 500] {
            assert_eq!(
                classify_device(status, &host, 1),
                ProbeOutcome::NotTailRemote
            );
        }
    }

    #[test]
    fn status_response_maps_to_host_details() {
        let json = body(json!({
            "name": "Desk",
            "platform": "macos",
            "url": "https://desk.tail1234.ts.net:7443",
            "sameDevice": true,
            "connections": 2,
            "update": { "current": "2.4.0", "state": "idle" },
            "displays": [
                {
                    "id": "virtual", "name": "TailRemote Display", "width": 1920, "height": 1080,
                    "pixelWidth": 3840, "pixelHeight": 2160, "refreshRate": 59.94,
                    "primary": false, "isVirtual": true
                },
                { "id": 69734208, "name": "Built-in", "width": 1512, "height": 982, "primary": true }
            ]
        }));
        let details = parse_details(200, &json).expect("해석");
        assert_eq!(details.name, "Desk");
        assert_eq!(details.platform.as_deref(), Some("macos"));
        assert_eq!(details.version.as_deref(), Some("2.4.0"));
        assert_eq!(details.connections, 2);
        assert!(details.same_device);
        assert_eq!(
            details.displays,
            vec![
                DisplayInfo {
                    id: "virtual".to_string(),
                    name: "TailRemote Display".to_string(),
                    width: 1920,
                    height: 1080,
                    refresh_rate: Some(59.94),
                    primary: false,
                    is_virtual: true,
                },
                DisplayInfo {
                    id: "69734208".to_string(),
                    name: "Built-in".to_string(),
                    width: 1512,
                    height: 982,
                    refresh_rate: None,
                    primary: true,
                    is_virtual: false,
                },
            ]
        );
    }

    #[test]
    fn status_response_uses_defaults_for_missing_fields() {
        let details = parse_details(200, &body(json!({ "name": "Desk" }))).expect("해석");
        assert_eq!(
            details,
            HostDetails {
                name: "Desk".to_string(),
                platform: None,
                version: None,
                displays: Vec::new(),
                connections: 0,
                same_device: false,
            }
        );
    }

    #[test]
    fn status_response_treats_empty_strings_as_missing() {
        let json = body(json!({
            "name": "Desk", "platform": "", "update": { "current": "" }, "displays": null
        }));
        let details = parse_details(200, &json).expect("해석");
        assert_eq!(details.platform, None);
        assert_eq!(details.version, None);
        assert!(details.displays.is_empty());
    }

    #[test]
    fn status_errors_are_classified() {
        let auth = body(json!({ "authRequired": true }));
        assert!(matches!(
            parse_details(401, &auth),
            Err(ProbeError::NeedsPairing)
        ));
        assert!(matches!(
            parse_details(403, b"Unknown host."),
            Err(ProbeError::Status(403))
        ));
        assert!(matches!(
            parse_details(200, b"<html>"),
            Err(ProbeError::Parse(_))
        ));
        assert!(matches!(
            parse_details(200, &body(json!({ "platform": "macos" }))),
            Err(ProbeError::NotTailRemote)
        ));
    }

    #[test]
    fn peer_rows_are_parsed_and_urls_normalized() {
        let json = body(json!([
            {
                "id": "nDESK000002CNTRL", "name": "Desk", "dns": "Desk.Tail1234.ts.net.",
                "os": "macOS", "url": "https://Desk.Tail1234.ts.net:7443", "deviceType": "desktop",
                "available": true, "canWake": true, "viewing": false, "latencyMs": 18,
                "networkPath": "direct"
            },
            {
                "id": "nTUXB000004CNTRL", "name": "tux", "dns": "tux.tail1234.ts.net",
                "os": "linux", "url": "https://tux.tail1234.ts.net:7443/", "deviceType": "laptop",
                "available": false, "canWake": false, "viewing": false,
                "lastSeen": "2026-12-20T10:00:00Z"
            }
        ]));
        let rows = parse_peers(200, &json).expect("해석");
        assert_eq!(
            rows,
            vec![
                PeerRow {
                    id: "nDESK000002CNTRL".to_string(),
                    name: "Desk".to_string(),
                    dns: "desk.tail1234.ts.net".to_string(),
                    os: "macOS".to_string(),
                    url: "https://desk.tail1234.ts.net:7443".to_string(),
                    device_type: Some("desktop".to_string()),
                    available: true,
                    viewing: false,
                    latency_ms: Some(18),
                    network_path: Some("direct".to_string()),
                    last_seen: None,
                },
                PeerRow {
                    id: "nTUXB000004CNTRL".to_string(),
                    name: "tux".to_string(),
                    dns: "tux.tail1234.ts.net".to_string(),
                    os: "linux".to_string(),
                    url: "https://tux.tail1234.ts.net:7443".to_string(),
                    device_type: Some("laptop".to_string()),
                    available: false,
                    viewing: false,
                    latency_ms: None,
                    network_path: None,
                    last_seen: Some("2026-12-20T10:00:00Z".to_string()),
                },
            ]
        );
    }

    #[test]
    fn peer_rows_without_a_usable_url_are_skipped() {
        let json = body(json!([
            { "id": "a", "name": "no url" },
            { "id": "b", "name": "empty url", "url": "" },
            { "id": "c", "name": "bad url", "url": "ftp://desk.tail1234.ts.net" },
            "not an object",
            { "id": 7, "url": "https://desk.tail1234.ts.net:7443" }
        ]));
        let rows = parse_peers(200, &json).expect("해석");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "7");
        assert_eq!(rows[0].name, "");
        assert!(!rows[0].available);
    }

    #[test]
    fn peers_errors_are_classified() {
        assert!(matches!(
            parse_peers(403, b"Tailnet access required."),
            Err(ProbeError::Status(403))
        ));
        assert!(matches!(
            parse_peers(404, b""),
            Err(ProbeError::Status(404))
        ));
        assert!(matches!(
            parse_peers(200, &body(json!({ "peers": [] }))),
            Err(ProbeError::Parse(_))
        ));
        assert!(matches!(
            parse_peers(401, &body(json!({ "authRequired": true }))),
            Err(ProbeError::NeedsPairing)
        ));
    }
}
