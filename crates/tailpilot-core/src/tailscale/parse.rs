//! `tailscale status --json` 해석.
//!
//! Tailscale 은 이 JSON 형식이 바뀔 수 있다고 밝혀 두었다. 그래서 모든 필드를 「없을 수 있다」고 보고,
//! 필수인 `DNSName` 이 없는 노드만 버린다.

use serde_json::Value;

use super::{TailnetPeer, TailnetSnapshot, TailscaleError};
use crate::lenient::{bool_field, display_text_field, non_empty, string_array_field, string_field};

/// 정상 동작 중일 때의 `BackendState`.
const BACKEND_RUNNING: &str = "Running";
/// `BackendState` 가 없을 때 대신 알리는 값.
const BACKEND_UNKNOWN: &str = "Unknown";
/// Go 의 시간 영값. 온라인 노드의 `LastSeen` 에 들어 있다.
const GO_ZERO_TIME_PREFIX: &str = "0001-01-01";

/// CLI 출력을 해석한다. `BackendState` 가 `Running` 이 아니면 `NotRunning`.
pub fn parse_status(json: &[u8]) -> Result<TailnetSnapshot, TailscaleError> {
    let root: Value =
        serde_json::from_slice(json).map_err(|error| TailscaleError::Parse(error.to_string()))?;
    if !root.is_object() {
        return Err(TailscaleError::Parse(
            "최상위 값이 객체가 아닙니다".to_string(),
        ));
    }
    let backend_state =
        string_field(&root, "BackendState").unwrap_or_else(|| BACKEND_UNKNOWN.to_string());
    if backend_state != BACKEND_RUNNING {
        return Err(TailscaleError::NotRunning(backend_state));
    }
    let self_node = root.get("Self");
    Ok(TailnetSnapshot {
        backend_state,
        self_dns_name: self_node.and_then(|node| dns_name(node, "DNSName")),
        self_ips: self_node
            .map(|node| string_array_field(node, "TailscaleIPs"))
            .unwrap_or_default(),
        magic_dns_suffix: magic_dns_suffix(&root),
        https_enabled: !string_array_field(&root, "CertDomains").is_empty(),
        peers: parse_peers(&root),
    })
}

/// `CurrentTailnet.MagicDNSSuffix` 를 먼저 보고, 없으면 최상위(옛 필드)를 본다.
fn magic_dns_suffix(root: &Value) -> Option<String> {
    root.get("CurrentTailnet")
        .and_then(|tailnet| dns_name(tailnet, "MagicDNSSuffix"))
        .or_else(|| dns_name(root, "MagicDNSSuffix"))
}

fn parse_peers(root: &Value) -> Vec<TailnetPeer> {
    let Some(peer_map) = root.get("Peer").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut peers: Vec<TailnetPeer> = peer_map.values().filter_map(parse_peer).collect();
    peers.sort_by(|a, b| a.dns_name.cmp(&b.dns_name));
    peers
}

fn parse_peer(node: &Value) -> Option<TailnetPeer> {
    let dns_name = dns_name(node, "DNSName")?;
    Some(TailnetPeer {
        id: string_field(node, "ID").unwrap_or_default(),
        // 그 기기가 스스로 정한 이름이다. 다른 이름을 모를 때 목록에 보이므로 호스트가 알려 준 이름처럼 다듬는다.
        host_name: display_text_field(node, "HostName"),
        dns_name,
        os: string_field(node, "OS").unwrap_or_default(),
        online: bool_field(node, "Online").unwrap_or(false),
        last_seen: string_field(node, "LastSeen")
            .filter(|seen| !seen.starts_with(GO_ZERO_TIME_PREFIX)),
        ips: string_array_field(node, "TailscaleIPs"),
        cur_addr: string_field(node, "CurAddr"),
        relay: string_field(node, "Relay"),
        active: bool_field(node, "Active").unwrap_or(false),
        expired: bool_field(node, "Expired").unwrap_or(false),
        sharee_node: bool_field(node, "ShareeNode").unwrap_or(false),
    })
}

/// DNS 이름 필드. 소문자로 바꾸고 앞뒤의 점을 지운다.
fn dns_name(value: &Value, key: &str) -> Option<String> {
    let raw = string_field(value, key)?;
    non_empty(raw.trim_matches('.')).map(|name| name.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/tailscale_status.json");

    fn fixture() -> TailnetSnapshot {
        parse_status(FIXTURE).expect("fixture 해석")
    }

    fn peer<'a>(snapshot: &'a TailnetSnapshot, dns_name: &str) -> &'a TailnetPeer {
        snapshot
            .peers
            .iter()
            .find(|peer| peer.dns_name == dns_name)
            .unwrap_or_else(|| panic!("{dns_name} 없음"))
    }

    #[test]
    fn reads_top_level_fields() {
        let snapshot = fixture();
        assert_eq!(snapshot.backend_state, "Running");
        assert_eq!(
            snapshot.self_dns_name.as_deref(),
            Some("my-mac.tail1234.ts.net")
        );
        assert_eq!(snapshot.self_ips, vec!["100.64.0.1", "fd7a:115c:a1e0::1"]);
        assert_eq!(
            snapshot.magic_dns_suffix.as_deref(),
            Some("tail1234.ts.net")
        );
        assert!(snapshot.https_enabled);
    }

    #[test]
    fn drops_only_nodes_without_dns_name() {
        let snapshot = fixture();
        let names: Vec<&str> = snapshot
            .peers
            .iter()
            .map(|peer| peer.dns_name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "desk.tail1234.ts.net",
                "friend-pc.tail5678.ts.net",
                "odd.tail1234.ts.net",
                "old-mac.tail1234.ts.net",
                "pocket-phone.tail1234.ts.net",
                "tux.tail1234.ts.net",
                "us-nyc-wg-301.mullvad.ts.net",
                "winbox.tail1234.ts.net",
            ]
        );
    }

    #[test]
    fn reads_an_online_peer_with_a_direct_path() {
        let snapshot = fixture();
        let desk = peer(&snapshot, "desk.tail1234.ts.net");
        assert_eq!(desk.id, "nDESK000002CNTRL");
        assert_eq!(desk.host_name.as_deref(), Some("Desk"));
        assert_eq!(desk.os, "macOS");
        assert!(desk.online);
        assert_eq!(desk.last_seen, None);
        assert_eq!(desk.ips, vec!["100.64.0.2", "fd7a:115c:a1e0::2"]);
        assert_eq!(desk.cur_addr.as_deref(), Some("203.0.113.10:41641"));
        assert_eq!(desk.relay.as_deref(), Some("tok"));
        assert!(desk.active);
        assert!(!desk.expired);
        assert!(!desk.sharee_node);
    }

    #[test]
    fn reads_an_offline_peer_with_last_seen() {
        let snapshot = fixture();
        let tux = peer(&snapshot, "tux.tail1234.ts.net");
        assert!(!tux.online);
        assert_eq!(tux.last_seen.as_deref(), Some("2026-12-20T10:00:00Z"));
        assert_eq!(tux.cur_addr, None);
    }

    #[test]
    fn reads_expired_and_sharee_flags() {
        let snapshot = fixture();
        assert!(peer(&snapshot, "old-mac.tail1234.ts.net").expired);
        assert!(peer(&snapshot, "friend-pc.tail5678.ts.net").sharee_node);
    }

    #[test]
    fn tolerates_wrong_types_and_nulls() {
        let snapshot = fixture();
        let odd = peer(&snapshot, "odd.tail1234.ts.net");
        assert_eq!(odd.id, "");
        assert_eq!(odd.host_name, None);
        assert_eq!(odd.os, "");
        assert!(!odd.online);
        assert!(!odd.active);
        assert!(!odd.expired);
        assert!(odd.ips.is_empty());
        assert_eq!(odd.relay, None);
        assert_eq!(odd.last_seen, None);
    }

    #[test]
    fn host_name_set_by_another_device_is_cleaned() {
        // HostName 은 그 기기가 스스로 정한 이름이고, 다른 이름을 모를 때 목록에 그대로 보인다.
        let json = br#"{"BackendState":"Running","Peer":{
            "a":{"DNSName":"desk.tail1234.ts.net.","HostName":"De\u202Esk\n\u200BTop\u0000"},
            "b":{"DNSName":"tux.tail1234.ts.net.","HostName":" \u200B\u202E "}
        }}"#;
        let snapshot = parse_status(json).expect("해석");
        assert_eq!(
            peer(&snapshot, "desk.tail1234.ts.net").host_name.as_deref(),
            Some("Desk Top")
        );
        assert_eq!(peer(&snapshot, "tux.tail1234.ts.net").host_name, None);
    }

    #[test]
    fn missing_sections_give_an_empty_snapshot() {
        let snapshot = parse_status(br#"{"BackendState":"Running"}"#).expect("해석");
        assert_eq!(snapshot.self_dns_name, None);
        assert!(snapshot.self_ips.is_empty());
        assert_eq!(snapshot.magic_dns_suffix, None);
        assert!(!snapshot.https_enabled);
        assert!(snapshot.peers.is_empty());
    }

    #[test]
    fn falls_back_to_top_level_magic_dns_suffix() {
        let json =
            br#"{"BackendState":"Running","MagicDNSSuffix":"Tail1234.ts.net.","CertDomains":[]}"#;
        let snapshot = parse_status(json).expect("해석");
        assert_eq!(
            snapshot.magic_dns_suffix.as_deref(),
            Some("tail1234.ts.net")
        );
        assert!(!snapshot.https_enabled);
    }

    #[test]
    fn non_running_backend_is_reported_with_its_state() {
        for state in ["Stopped", "NeedsLogin", "NoState", "Starting"] {
            let json = format!(r#"{{"BackendState":"{state}","Peer":{{}}}}"#);
            assert_eq!(
                parse_status(json.as_bytes()),
                Err(TailscaleError::NotRunning(state.to_string()))
            );
        }
        assert_eq!(
            parse_status(b"{}"),
            Err(TailscaleError::NotRunning("Unknown".to_string()))
        );
    }

    #[test]
    fn invalid_json_is_a_parse_error() {
        assert!(matches!(
            parse_status(b"not json"),
            Err(TailscaleError::Parse(_))
        ));
        assert!(matches!(parse_status(b"[]"), Err(TailscaleError::Parse(_))));
        assert!(matches!(parse_status(b""), Err(TailscaleError::Parse(_))));
    }
}
