//! 같은 LAN 의 호스트를 mDNS(`_tailremote._tcp.local.`)로 찾는다.
//!
//! Android 에서는 탐색 부분을 빌드하지 않고 `browse` 가 `Unsupported` 를 돌려준다.
//! TXT 레코드를 주소로 바꾸는 부분은 모든 플랫폼에서 같은 순수 함수다.

#[cfg(not(target_os = "android"))]
mod daemon;

use std::time::Duration;

use crate::address::{HostAddress, parse_host_input};
use crate::contract;
use crate::lenient::non_empty;
use crate::model::normalize_os;
use crate::text::{MAX_HOST_TEXT_CHARS, clean_display_text};

/// LAN 모드 광고에 스킴이 없을 때 쓰는 값.
const DEFAULT_SCHEME: &str = "http";

/// mDNS 로 찾은 호스트 한 대.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdnsHost {
    /// 호스트가 광고한 표시 이름.
    pub name: Option<String>,
    /// `macos` | `windows` | `linux`.
    pub os: Option<String>,
    pub address: HostAddress,
}

/// mDNS 탐색 실패.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MdnsError {
    #[error("이 플랫폼에서는 mDNS 탐색을 지원하지 않습니다")]
    Unsupported,
    #[error("mDNS 탐색에 실패했습니다: {0}")]
    Daemon(String),
}

/// 지정한 시간 동안 호스트를 찾는다. 끝나면 탐색 데몬을 반드시 내린다.
///
/// 이 기기가 광고한 서비스(이 기기에서 도는 TailRemote 호스트)는 결과에서 뺀다.
#[cfg(not(target_os = "android"))]
pub async fn browse(duration: Duration) -> Result<Vec<MdnsHost>, MdnsError> {
    daemon::browse(duration).await
}

/// Android 에서는 아직 지원하지 않는다.
#[cfg(target_os = "android")]
pub async fn browse(_duration: Duration) -> Result<Vec<MdnsHost>, MdnsError> {
    Err(MdnsError::Unsupported)
}

/// TXT 레코드에서 호스트 주소를 만든다.
///
/// `url` 이 있으면 그것을 쓰고(Tailscale 모드), 없으면 `scheme`+`host`+`port` 를 쓴다(LAN 모드).
/// TXT 에 `host`·`port` 가 없으면 SRV·A 레코드에서 얻은 `fallback_host`·`fallback_port` 로 채운다.
pub fn host_from_txt(
    txt: &[(String, String)],
    fallback_host: Option<&str>,
    fallback_port: Option<u16>,
) -> Option<MdnsHost> {
    let address =
        address_from_url(txt).or_else(|| address_from_parts(txt, fallback_host, fallback_port))?;
    Some(MdnsHost {
        // 같은 LAN 의 누구나 광고를 낼 수 있다. 이름은 화면에 보이므로 다듬고 길이를 줄인다.
        name: txt_value(txt, contract::MDNS_TXT_NAME)
            .and_then(|name| clean_display_text(&name, MAX_HOST_TEXT_CHARS)),
        os: txt_value(txt, contract::MDNS_TXT_OS).and_then(|raw| normalize_os(&raw)),
        address,
    })
}

fn address_from_url(txt: &[(String, String)]) -> Option<HostAddress> {
    let url = txt_value(txt, contract::MDNS_TXT_URL)?;
    parse_host_input(&url, None)
        .ok()
        .map(|parsed| parsed.address)
}

fn address_from_parts(
    txt: &[(String, String)],
    fallback_host: Option<&str>,
    fallback_port: Option<u16>,
) -> Option<HostAddress> {
    let scheme =
        txt_value(txt, contract::MDNS_TXT_SCHEME).unwrap_or_else(|| DEFAULT_SCHEME.to_string());
    let host =
        txt_value(txt, contract::MDNS_TXT_HOST).or_else(|| fallback_host.and_then(non_empty))?;
    let port = txt_value(txt, contract::MDNS_TXT_PORT)
        .and_then(|port| port.parse::<u16>().ok())
        .or(fallback_port)
        .filter(|port| *port > 0)?;
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };
    parse_host_input(&format!("{scheme}://{host}:{port}"), None)
        .ok()
        .map(|parsed| parsed.address)
}

/// TXT 값. 키는 대소문자를 가리지 않고, 빈 값은 없는 것으로 본다.
fn txt_value(txt: &[(String, String)], key: &str) -> Option<String> {
    txt.iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .and_then(|(_, value)| non_empty(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::MAX_HOST_TEXT_CHARS;

    fn txt(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn url_record_gives_a_tailnet_address() {
        let record = txt(&[
            ("name", "Desk"),
            ("os", "macOS"),
            ("url", "https://Desk.Tail1234.ts.net:7443"),
        ]);
        let host = host_from_txt(&record, Some("192.168.0.10"), Some(7443)).expect("호스트");
        assert_eq!(host.address.origin(), "https://desk.tail1234.ts.net:7443");
        assert_eq!(host.name.as_deref(), Some("Desk"));
        assert_eq!(host.os.as_deref(), Some("macos"));
    }

    #[test]
    fn scheme_host_port_record_gives_a_direct_address() {
        let record = txt(&[
            ("name", "WINBOX"),
            ("os", "Windows"),
            ("port", "7444"),
            ("scheme", "http"),
            ("host", "192.168.0.10"),
        ]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.address.origin(), "http://192.168.0.10:7444");
        assert_eq!(host.os.as_deref(), Some("windows"));
    }

    #[test]
    fn url_wins_over_scheme_host_port() {
        let record = txt(&[
            ("url", "https://desk.tail1234.ts.net:7443"),
            ("scheme", "http"),
            ("host", "192.168.0.10"),
            ("port", "7444"),
        ]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.address.origin(), "https://desk.tail1234.ts.net:7443");
    }

    #[test]
    fn missing_host_and_port_fall_back_to_the_resolved_endpoint() {
        let record = txt(&[("name", "tux"), ("os", "linux")]);
        let host = host_from_txt(&record, Some("192.168.0.11"), Some(8000)).expect("호스트");
        assert_eq!(host.address.origin(), "http://192.168.0.11:8000");
    }

    #[test]
    fn txt_port_wins_over_the_srv_port() {
        let record = txt(&[("host", "192.168.0.10"), ("port", "7555")]);
        let host = host_from_txt(&record, Some("192.168.0.99"), Some(7444)).expect("호스트");
        assert_eq!(host.address.origin(), "http://192.168.0.10:7555");
    }

    #[test]
    fn keys_are_case_insensitive_and_empty_values_are_ignored() {
        let record = txt(&[
            ("Name", "  "),
            ("OS", "Linux"),
            ("URL", ""),
            ("Host", "192.168.0.10"),
            ("Port", "7444"),
        ]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.name, None);
        assert_eq!(host.os.as_deref(), Some("linux"));
        assert_eq!(host.address.origin(), "http://192.168.0.10:7444");
    }

    #[test]
    fn advertised_name_is_cleaned_and_limited() {
        // 같은 LAN 의 누구나 광고를 낼 수 있다. 이름은 「처음 보는 장치」 확인 창의 문장에 들어간다.
        let endpoint = [("host", "192.168.0.10"), ("port", "7444")];
        let named = |name: &str| {
            let record = txt(&[("name", name), endpoint[0], endpoint[1]]);
            host_from_txt(&record, None, None).expect("호스트").name
        };
        assert_eq!(
            named("De\u{202E}sk\u{0}\t\u{200B}Top").as_deref(),
            Some("Desk Top")
        );
        assert_eq!(
            named(&"가".repeat(MAX_HOST_TEXT_CHARS * 3)).map(|name| name.chars().count()),
            Some(MAX_HOST_TEXT_CHARS)
        );
        // 보이는 글자가 없는 이름은 이름이 없는 광고와 같다.
        assert_eq!(named("\u{200B}\u{202E}\u{FEFF}"), None);
    }

    #[test]
    fn ipv6_host_is_bracketed() {
        let record = txt(&[("host", "fd7a:115c:a1e0::2"), ("port", "7444")]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.address.origin(), "http://[fd7a:115c:a1e0::2]:7444");
    }

    #[test]
    fn unusable_records_give_nothing() {
        assert_eq!(host_from_txt(&txt(&[("name", "Desk")]), None, None), None);
        assert_eq!(
            host_from_txt(&txt(&[("host", "192.168.0.10")]), None, Some(0)),
            None
        );
        assert_eq!(
            host_from_txt(&txt(&[("host", "bad host"), ("port", "7444")]), None, None),
            None
        );
        let unsupported_scheme =
            txt(&[("scheme", "ftp"), ("host", "192.168.0.10"), ("port", "21")]);
        assert_eq!(host_from_txt(&unsupported_scheme, None, None), None);
    }

    #[test]
    fn broken_url_falls_back_to_the_other_keys() {
        let record = txt(&[
            ("url", "not a url"),
            ("host", "192.168.0.10"),
            ("port", "7444"),
        ]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.address.origin(), "http://192.168.0.10:7444");
    }

    #[test]
    fn unknown_os_becomes_none() {
        let record = txt(&[
            ("os", "SteamOS"),
            ("host", "192.168.0.10"),
            ("port", "7444"),
        ]);
        let host = host_from_txt(&record, None, None).expect("호스트");
        assert_eq!(host.os, None);
    }
}
