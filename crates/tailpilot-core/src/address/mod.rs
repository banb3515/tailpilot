//! 호스트 주소. 사용자가 입력한 문자열을 해석하고, 장치 id 로 쓰는 origin 을 만든다.

mod parse;
mod token;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::contract;

pub use parse::parse_host_input;
pub use token::{normalize_token, pairing_path};

/// 주소 스킴. TailRemote 에는 공인 인증서 HTTPS 와 평문 HTTP 만 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    /// URL 에 쓰는 소문자 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            Scheme::Http => "http",
            Scheme::Https => "https",
        }
    }

    /// 포트를 적지 않았을 때 쓰는 포트.
    pub fn default_port(self) -> u16 {
        match self {
            Scheme::Http => contract::DIRECT_DEFAULT_PORT,
            Scheme::Https => contract::TAILNET_PORT,
        }
    }
}

/// 접속 방식. `https` 는 Tailscale 모드, `http` 는 LAN / VPN 모드다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HostKind {
    Tailnet,
    Direct,
}

/// 호스트 한 대의 주소.
///
/// `host` 는 소문자 이름 또는 IP 다. IPv6 는 대괄호 없이 담고, 문자열로 만들 때 대괄호를 붙인다.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostAddress {
    pub scheme: Scheme,
    pub host: String,
    pub port: u16,
}

impl HostAddress {
    /// 장치 id 로 쓰는 origin. 호스트는 소문자, 포트는 항상 적는다.
    pub fn origin(&self) -> String {
        format!(
            "{}://{}:{}",
            self.scheme.as_str(),
            self.authority_host(),
            self.port
        )
    }

    /// 접속 방식.
    pub fn kind(&self) -> HostKind {
        match self.scheme {
            Scheme::Https => HostKind::Tailnet,
            Scheme::Http => HostKind::Direct,
        }
    }

    /// 목록에 보여 줄 짧은 주소. Tailscale 모드는 호스트 이름만, LAN 모드는 `호스트:포트`.
    pub fn host_label(&self) -> String {
        match self.kind() {
            HostKind::Tailnet => self.authority_host(),
            HostKind::Direct => format!("{}:{}", self.authority_host(), self.port),
        }
    }

    /// origin 뒤에 경로를 붙인 주소. 경로가 `/` 로 시작하지 않으면 붙여 준다.
    pub fn url(&self, path: &str) -> String {
        let origin = self.origin();
        if path.is_empty() || path.starts_with('/') {
            format!("{origin}{path}")
        } else {
            format!("{origin}/{path}")
        }
    }

    /// origin 문자열(`스킴://호스트[:포트]`)을 해석한다. 경로·쿼리가 붙어 있으면 거절한다.
    pub fn parse_origin(origin: &str) -> Result<Self, AddressError> {
        let parts = parse::split_raw(origin)?;
        // 오류 문구에는 호스트까지만 싣는다. 경로·쿼리에는 토큰이 들어 있을 수 있다.
        let not_an_origin = || AddressError::NotAnOrigin(parse::error_excerpt(parts.head));
        let scheme = parts.scheme.ok_or_else(not_an_origin)?;
        let has_extra_path = !(parts.path.is_empty() || parts.path == "/");
        if has_extra_path || parts.query.is_some() || parts.has_fragment {
            return Err(not_an_origin());
        }
        Ok(Self {
            scheme,
            port: parts.port.unwrap_or_else(|| scheme.default_port()),
            host: parts.host,
        })
    }

    /// URL 의 호스트 자리에 들어갈 문자열. IPv6 는 대괄호로 감싼다.
    fn authority_host(&self) -> String {
        let host = self.host.to_ascii_lowercase();
        if host.contains(':') {
            format!("[{host}]")
        } else {
            host
        }
    }
}

impl fmt::Display for HostAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.origin())
    }
}

/// 입력을 해석한 결과. 토큰은 입력에 `/t/<토큰>` 이나 `token=` 이 붙어 있을 때만 있다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedInput {
    pub address: HostAddress,
    pub token: Option<String>,
}

/// 주소 해석 실패.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("주소가 비어 있습니다")]
    Empty,
    #[error("http 또는 https 주소만 쓸 수 있습니다: {0}")]
    UnsupportedScheme(String),
    #[error("사용자 정보가 들어 있는 주소는 쓸 수 없습니다")]
    UserInfo,
    #[error("호스트 이름이 올바르지 않습니다: {0}")]
    InvalidHost(String),
    #[error("포트가 올바르지 않습니다: {0}")]
    InvalidPort(String),
    #[error("토큰 형식이 올바르지 않습니다")]
    InvalidToken,
    #[error("origin 형식이 아닙니다: {0}")]
    NotAnOrigin(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tailnet() -> HostAddress {
        HostAddress {
            scheme: Scheme::Https,
            host: "Desk.Tail1234.ts.net".to_string(),
            port: 7443,
        }
    }

    fn direct() -> HostAddress {
        HostAddress {
            scheme: Scheme::Http,
            host: "192.168.0.10".to_string(),
            port: 7444,
        }
    }

    #[test]
    fn origin_lowercases_host_and_always_shows_port() {
        assert_eq!(tailnet().origin(), "https://desk.tail1234.ts.net:7443");
        assert_eq!(direct().origin(), "http://192.168.0.10:7444");
    }

    #[test]
    fn kind_follows_scheme() {
        assert_eq!(tailnet().kind(), HostKind::Tailnet);
        assert_eq!(direct().kind(), HostKind::Direct);
    }

    #[test]
    fn host_label_hides_port_only_for_tailnet() {
        assert_eq!(tailnet().host_label(), "desk.tail1234.ts.net");
        assert_eq!(direct().host_label(), "192.168.0.10:7444");
    }

    #[test]
    fn url_appends_path_to_origin() {
        assert_eq!(
            direct().url("/api/device"),
            "http://192.168.0.10:7444/api/device"
        );
        assert_eq!(
            direct().url("t/ABC123"),
            "http://192.168.0.10:7444/t/ABC123"
        );
        assert_eq!(direct().url(""), "http://192.168.0.10:7444");
    }

    #[test]
    fn ipv6_host_is_bracketed_in_text_forms() {
        let address = HostAddress {
            scheme: Scheme::Http,
            host: "::1".to_string(),
            port: 7444,
        };
        assert_eq!(address.origin(), "http://[::1]:7444");
        assert_eq!(address.host_label(), "[::1]:7444");
        assert_eq!(HostAddress::parse_origin("http://[::1]:7444"), Ok(address));
    }

    #[test]
    fn parse_origin_round_trips() {
        for address in [tailnet(), direct()] {
            let parsed = HostAddress::parse_origin(&address.origin()).expect("origin 해석");
            assert_eq!(parsed.origin(), address.origin());
        }
    }

    #[test]
    fn parse_origin_fills_default_port_and_accepts_trailing_slash() {
        let parsed = HostAddress::parse_origin("HTTPS://Desk.Tail1234.ts.net/").expect("해석");
        assert_eq!(parsed.origin(), "https://desk.tail1234.ts.net:7443");
        let parsed = HostAddress::parse_origin("http://192.168.0.10").expect("해석");
        assert_eq!(parsed.port, 7444);
    }

    #[test]
    fn parse_origin_keeps_explicit_well_known_ports() {
        let parsed = HostAddress::parse_origin("https://desk.tail1234.ts.net:443").expect("해석");
        assert_eq!(parsed.port, 443);
        let parsed = HostAddress::parse_origin("http://192.168.0.10:80").expect("해석");
        assert_eq!(parsed.port, 80);
    }

    #[test]
    fn parse_origin_rejects_non_origins() {
        for input in [
            "desk.tail1234.ts.net:7443",
            "https://desk.tail1234.ts.net:7443/display/1",
            "https://desk.tail1234.ts.net:7443/?token=ABC123",
            "https://desk.tail1234.ts.net:7443/#x",
        ] {
            assert!(
                matches!(
                    HostAddress::parse_origin(input),
                    Err(AddressError::NotAnOrigin(_))
                ),
                "{input}"
            );
        }
        assert_eq!(HostAddress::parse_origin("  "), Err(AddressError::Empty));
        assert!(matches!(
            HostAddress::parse_origin("ftp://192.168.0.10"),
            Err(AddressError::UnsupportedScheme(_))
        ));
    }

    #[test]
    fn parse_origin_error_shows_the_host_but_not_the_token() {
        for input in [
            "http://192.168.0.10:7444/t/ABC123",
            "http://192.168.0.10:7444/?token=ABC123",
            "http://192.168.0.10:7444/#ABC123",
        ] {
            assert_eq!(
                HostAddress::parse_origin(input),
                Err(AddressError::NotAnOrigin(
                    "http://192.168.0.10:7444".to_string()
                )),
                "{input}"
            );
        }
        assert_eq!(
            HostAddress::parse_origin("192.168.0.10:7444/t/ABC123"),
            Err(AddressError::NotAnOrigin("192.168.0.10:7444".to_string()))
        );
    }

    #[test]
    fn serializes_with_lowercase_scheme_and_camel_case_kind() {
        let json = serde_json::to_value(direct()).expect("직렬화");
        assert_eq!(
            json,
            serde_json::json!({ "scheme": "http", "host": "192.168.0.10", "port": 7444 })
        );
        assert_eq!(
            serde_json::to_value(HostKind::Tailnet).expect("직렬화"),
            serde_json::json!("tailnet")
        );
        assert_eq!(
            serde_json::to_value(HostKind::Direct).expect("직렬화"),
            serde_json::json!("direct")
        );
    }
}
