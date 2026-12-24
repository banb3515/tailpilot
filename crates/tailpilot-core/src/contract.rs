//! 원본(TailRemote)에 기대는 값.
//!
//! `docs/ARCHITECTURE.md` 4절과 `upstream/contract.json` 에 대응한다.
//! 원본이 바뀌면 고칠 곳을 이 파일로 모아 둔다.

/// 이 계약을 검증한 원본 버전.
pub const TESTED_UPSTREAM: &str = "v2.4.0";

/// Tailscale 모드(HTTPS) 포트.
pub const TAILNET_PORT: u16 = 7443;
/// LAN / VPN 모드(평문 HTTP) 기본 포트.
pub const DIRECT_DEFAULT_PORT: u16 = 7444;

/// 장치 확인 경로.
pub const DEVICE_PATH: &str = "/api/device";
/// 장치 상세 경로.
pub const STATUS_PATH: &str = "/api/status";
/// 다른 장치 목록 경로(Tailscale 모드, v2.4.0 이상).
pub const PEERS_PATH: &str = "/api/peers";

/// `/api/device` 응답의 `service` 값.
pub const SERVICE_NAME: &str = "tailremote";

/// `/api/device` 응답에서 읽는 필드.
pub mod device_fields {
    pub const SERVICE: &str = "service";
    pub const NAME: &str = "name";
    pub const DEVICE_TYPE: &str = "deviceType";
    pub const VIEWING: &str = "viewing";
}

/// `/api/status` 응답에서 읽는 필드.
pub mod status_fields {
    pub const NAME: &str = "name";
    pub const PLATFORM: &str = "platform";
    pub const DISPLAYS: &str = "displays";
    /// 버전은 `update.current` 에 있다.
    pub const UPDATE: &str = "update";
    pub const UPDATE_CURRENT: &str = "current";
    pub const CONNECTIONS: &str = "connections";
    pub const SAME_DEVICE: &str = "sameDevice";
}

/// `/api/status` 의 `displays[]` 한 줄에서 읽는 필드.
pub mod display_fields {
    pub const ID: &str = "id";
    pub const NAME: &str = "name";
    pub const WIDTH: &str = "width";
    pub const HEIGHT: &str = "height";
    pub const REFRESH_RATE: &str = "refreshRate";
    pub const PRIMARY: &str = "primary";
    pub const IS_VIRTUAL: &str = "isVirtual";
}

/// `/api/peers` 한 줄에서 읽는 필드.
pub mod peer_fields {
    pub const ID: &str = "id";
    pub const NAME: &str = "name";
    pub const DNS: &str = "dns";
    pub const OS: &str = "os";
    pub const URL: &str = "url";
    pub const DEVICE_TYPE: &str = "deviceType";
    pub const AVAILABLE: &str = "available";
    pub const VIEWING: &str = "viewing";
    pub const LATENCY_MS: &str = "latencyMs";
    pub const NETWORK_PATH: &str = "networkPath";
    pub const LAST_SEEN: &str = "lastSeen";
}

/// LAN 모드에서 인증하지 않은 `/api/*` 요청이 받는 상태 코드.
pub const AUTH_REQUIRED_STATUS: u16 = 401;
/// 그 응답 본문에 `true` 로 들어 있는 필드.
pub const AUTH_REQUIRED_FIELD: &str = "authRequired";
/// 호스트가 WebView 에 심는 인증 쿠키 이름. macOS·Windows 는 `tr_direct`, Linux 는 `tr_auth` 다.
pub const DIRECT_AUTH_COOKIE_NAMES: [&str; 2] = ["tr_direct", "tr_auth"];
/// 인증 쿠키의 수명(초). 1년이다.
pub const DIRECT_AUTH_COOKIE_MAX_AGE_SECS: u64 = 31_536_000;

/// LAN 모드 인증 경로 앞부분. 뒤에 토큰이 붙는다. QR 은 대문자 `HTTP://IP:PORT/T/TOKEN` 이다.
pub const PAIRING_PATH_PREFIX: &str = "/t/";
/// 토큰을 쿼리로 넘길 때의 키.
pub const TOKEN_QUERY_KEY: &str = "token";
/// LAN 모드 토큰 길이.
pub const TOKEN_LENGTH: usize = 6;
/// LAN 모드 토큰 문자표(Crockford base32).
pub const TOKEN_ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 옛 형식 토큰의 최소 길이.
pub const LEGACY_TOKEN_MIN_LENGTH: usize = 8;
/// 옛 형식 토큰의 최대 길이.
pub const LEGACY_TOKEN_MAX_LENGTH: usize = 64;

/// mDNS 서비스 이름.
pub const MDNS_SERVICE_TYPE: &str = "_tailremote._tcp.local.";
/// mDNS TXT 키: 표시 이름.
pub const MDNS_TXT_NAME: &str = "name";
/// mDNS TXT 키: 운영체제.
pub const MDNS_TXT_OS: &str = "os";
/// mDNS TXT 키: 전체 주소(Tailscale 모드).
pub const MDNS_TXT_URL: &str = "url";
/// mDNS TXT 키: 스킴(LAN 모드).
pub const MDNS_TXT_SCHEME: &str = "scheme";
/// mDNS TXT 키: 호스트(LAN 모드).
pub const MDNS_TXT_HOST: &str = "host";
/// mDNS TXT 키: 포트(LAN 모드).
pub const MDNS_TXT_PORT: &str = "port";

/// Tailscale MagicDNS 이름의 끝부분.
pub const TAILNET_DOMAIN_SUFFIX: &str = ".ts.net";
/// Mullvad 출구 노드 이름의 끝부분. 장치 목록에서 뺀다.
pub const MULLVAD_DOMAIN_SUFFIX: &str = "mullvad.ts.net";

/// 호스트가 될 수 있는 운영체제(소문자).
pub const HOST_OS_NAMES: [&str; 3] = ["macos", "windows", "linux"];
/// 호스트가 알려 주는 장치 종류.
pub const DEVICE_TYPES: [&str; 2] = ["laptop", "desktop"];

/// Viewer 기본 경로.
pub const VIEWER_ROOT_PATH: &str = "/";
/// 모니터를 지정한 Viewer 경로 앞부분. 뒤에 모니터 id 가 붙는다.
pub const VIEWER_DISPLAY_PATH_PREFIX: &str = "/display/";
/// Viewer 창 제목의 마지막 조각.
pub const VIEWER_TITLE_SUFFIX: &str = "TailRemote";
/// Viewer 창 제목 조각 사이의 구분자.
pub const VIEWER_TITLE_SEPARATOR: &str = " · ";

/// Viewer 가 「같은 기기」를 가리는 데 쓰는 `localStorage` 키.
/// Viewer 창들이 저장소를 같이 써야 하는 이유다.
pub const VIEWER_CLIENT_ID_STORAGE_KEY: &str = "tailremote.clientId";

/// shim 이 찾는 DOM id.
pub const SHIM_DOM_IDS: [&str; 5] = ["stage", "connection", "authForm", "softKeyboard", "screen"];

/// Viewer 경로를 만든다. 모니터 id 가 없으면 `/`, 있으면 `/display/<id>`.
pub fn viewer_path(display_id: Option<&str>) -> String {
    match display_id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => format!("{VIEWER_DISPLAY_PATH_PREFIX}{}", encode_path_segment(id)),
        None => VIEWER_ROOT_PATH.to_string(),
    }
}

/// 경로 한 조각을 퍼센트 인코딩한다. 원본 Viewer 의 `encodeURIComponent` 와 같은 문자를 남긴다.
pub fn encode_path_segment(segment: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if is_unreserved(byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    encoded
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_alphabet_is_crockford_base32() {
        assert_eq!(TOKEN_ALPHABET.len(), 32);
        for excluded in ['I', 'L', 'O', 'U'] {
            assert!(!TOKEN_ALPHABET.contains(excluded));
        }
    }

    #[test]
    fn auth_cookie_lives_for_a_year() {
        assert_eq!(DIRECT_AUTH_COOKIE_MAX_AGE_SECS, 365 * 24 * 60 * 60);
        assert!(DIRECT_AUTH_COOKIE_NAMES.contains(&"tr_direct"));
        assert!(DIRECT_AUTH_COOKIE_NAMES.contains(&"tr_auth"));
    }

    #[test]
    fn viewer_path_without_display_is_root() {
        assert_eq!(viewer_path(None), "/");
        assert_eq!(viewer_path(Some("  ")), "/");
    }

    #[test]
    fn viewer_path_encodes_display_id_like_encode_uri_component() {
        assert_eq!(viewer_path(Some("virtual")), "/display/virtual");
        assert_eq!(
            viewer_path(Some(r"\\.\DISPLAY1")),
            "/display/%5C%5C.%5CDISPLAY1"
        );
        assert_eq!(viewer_path(Some("a b/c?d")), "/display/a%20b%2Fc%3Fd");
        assert_eq!(
            viewer_path(Some("모니터")),
            "/display/%EB%AA%A8%EB%8B%88%ED%84%B0"
        );
    }
}
