//! 원본(TailRemote)에 기대는 값.
//!
//! `docs/ARCHITECTURE.md` 4절과 `upstream/contract.json` 에 대응한다.
//! 원본이 바뀌면 고칠 곳을 이 파일로 모아 둔다.

/// 이 계약을 검증한 원본 버전.
pub const TESTED_UPSTREAM: &str = "v2.5.0";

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
    /// macOS: 화면 기록 권한이 있는가. Windows: 모니터가 하나라도 있는가.
    pub const SCREEN_RECORDING: &str = "screenRecording";
    /// macOS: 손쉬운 사용 권한이 있는가. Windows 는 늘 `true` 다.
    pub const ACCESSIBILITY: &str = "accessibility";
    /// Tailscale 쪽 문제가 있을 때의 설명. 없으면 `null` 이거나 빈 문자열이다.
    pub const NETWORK_ERROR: &str = "networkError";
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

/// 이 기기에 설치된 호스트를 찾고 켜는 데 쓰는 값(`docs/ARCHITECTURE.md` 11절).
pub mod local_host {
    /// 호스트가 이 기기 안에서만 여는 포트(macOS·Windows). Linux 는 7442 다.
    pub const LOOPBACK_PORT: u16 = 17581;
    /// 그 포트를 여는 주소. `localhost` 가 아니라 숫자 주소를 쓴다.
    pub const LOOPBACK_HOST: &str = "127.0.0.1";

    /// macOS 번들 id.
    pub const MACOS_BUNDLE_ID: &str = "com.reddawn.tailremote";
    /// macOS 번들 폴더 이름. `/Applications`, 다음으로 `~/Applications` 에 있다.
    pub const MACOS_BUNDLE_NAME: &str = "TailRemote.app";
    /// 번들 안의 실행 파일.
    pub const MACOS_EXECUTABLE: &str = "Contents/MacOS/TailRemote";
    /// 번들 안의 정보 파일. 원본은 XML 형식으로 넣는다.
    pub const MACOS_INFO_PLIST: &str = "Contents/Info.plist";
    /// 정보 파일에서 번들 id 가 든 키.
    pub const PLIST_BUNDLE_ID_KEY: &str = "CFBundleIdentifier";
    /// 정보 파일에서 버전이 든 키.
    pub const PLIST_VERSION_KEY: &str = "CFBundleShortVersionString";

    /// macOS 호스트가 보는 사람이 하나라도 있는 동안 쥐는 전원 확인(power assertion)의 이름. 권한 없이 읽을 수 있어
    /// 이 Mac 이 조종받는 중인지를 이것으로 안다.
    pub const MACOS_SESSION_ASSERTION: &str = "Active TailRemote remote desktop session";

    /// Windows 설치 폴더 이름(`%ProgramFiles%` 아래).
    pub const WINDOWS_INSTALL_DIR: &str = "TailRemote";
    /// Windows 실행 파일. 호스트, 트레이, 패널, CLI 가 이 하나다.
    pub const WINDOWS_EXECUTABLE: &str = "TailRemote.exe";
    /// 설치 프로그램이 쓰는 레지스트리 키. `HKLM` 을 먼저, 다음으로 `HKCU` 를 본다.
    pub const WINDOWS_REGISTRY_KEY: &str = r"Software\TailRemote";
    /// 그 키에서 설치 폴더가 든 값.
    pub const WINDOWS_REGISTRY_INSTALL_LOCATION: &str = "InstallLocation";
    /// 그 키에서 버전이 든 값.
    pub const WINDOWS_REGISTRY_VERSION: &str = "Version";
    /// 원격 잠금 해제 서비스 이름. 이 서비스가 멈춰 있으면 켤 때 관리자 승인 창이 뜰 수 있다.
    pub const WINDOWS_SERVICE_NAME: &str = "TailRemote";

    /// 호스트를 켜는 CLI 동사. 실행 파일에는 이것만 넘긴다.
    /// 인자가 없거나 모르는 인자면 그 프로세스가 호스트 앱이 되어 버린다.
    pub const CLI_START: &str = "start";
    /// CLI 가 실패 이유 앞에 붙이는 말(표준 오류).
    pub const CLI_ERROR_PREFIX: &str = "Error:";
    /// Windows 에서 관리자 승인 창을 취소했을 때 CLI 가 내는 문구(소문자).
    pub const ADMIN_APPROVAL_CANCELLED_HINT: &str = "administrator approval was cancelled";

    /// 설치 안내 주소. 원본 README 가 거는 릴리스 페이지다.
    pub const DOWNLOAD_URL: &str = "https://github.com/LewisOrton/tailremote/releases/latest";
}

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
    fn local_host_values_match_upstream() {
        assert_eq!(local_host::LOOPBACK_PORT, 17581);
        assert_eq!(local_host::LOOPBACK_HOST, "127.0.0.1");
        assert_eq!(local_host::MACOS_BUNDLE_ID, "com.reddawn.tailremote");
        assert_eq!(
            local_host::MACOS_SESSION_ASSERTION,
            "Active TailRemote remote desktop session"
        );
        assert_eq!(local_host::WINDOWS_REGISTRY_KEY, "Software\\TailRemote");
        assert_eq!(local_host::CLI_START, "start");
        assert!(local_host::DOWNLOAD_URL.starts_with("https://"));
        assert_eq!(
            local_host::ADMIN_APPROVAL_CANCELLED_HINT,
            local_host::ADMIN_APPROVAL_CANCELLED_HINT.to_ascii_lowercase()
        );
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
