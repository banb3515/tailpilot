//! 이 기기의 Tailscale 상태. 원본과 같이 Tailscale CLI 의 `status --json` 을 읽는다.
//!
//! LocalAPI 는 쓰지 않는다. Android 와 iOS 에는 CLI 가 없어서 `snapshot()` 이 `Unsupported` 를 돌려준다.

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod cli;
mod parse;

use std::path::PathBuf;

pub use parse::parse_status;

/// `tailscale status --json` 에서 탐색에 쓰는 부분.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TailnetSnapshot {
    pub backend_state: String,
    /// 이 기기의 MagicDNS 전체 이름(끝의 점 없음).
    pub self_dns_name: Option<String>,
    pub self_ips: Vec<String>,
    /// 예: `tail1234.ts.net`.
    pub magic_dns_suffix: Option<String>,
    /// HTTPS 인증서를 쓸 수 있는가(`CertDomains` 가 비어 있지 않음).
    pub https_enabled: bool,
    pub peers: Vec<TailnetPeer>,
}

/// tailnet 의 다른 노드 한 대.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TailnetPeer {
    pub id: String,
    pub host_name: Option<String>,
    /// MagicDNS 전체 이름(소문자, 끝의 점 없음).
    pub dns_name: String,
    pub os: String,
    pub online: bool,
    /// RFC 3339. 온라인일 때는 `None`.
    pub last_seen: Option<String>,
    pub ips: Vec<String>,
    /// 직접 연결 중인 상대 주소.
    pub cur_addr: Option<String>,
    /// DERP 중계 지역.
    pub relay: Option<String>,
    pub active: bool,
    pub expired: bool,
    pub sharee_node: bool,
}

/// Tailscale 상태를 얻지 못한 이유.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TailscaleError {
    #[error("이 플랫폼에서는 Tailscale 상태를 읽을 수 없습니다")]
    Unsupported,
    #[error("Tailscale 이 설치되어 있지 않습니다")]
    NotInstalled,
    #[error("Tailscale 이 실행 중이 아닙니다: {0}")]
    NotRunning(String),
    #[error("Tailscale 이 제한 시간 안에 응답하지 않았습니다")]
    Timeout,
    #[error("Tailscale 실행에 실패했습니다: {0}")]
    Failed(String),
    #[error("Tailscale 상태를 해석하지 못했습니다: {0}")]
    Parse(String),
}

/// Tailscale CLI 가 있을 만한 경로. 앞에 있는 것부터 쓴다.
///
/// 여기에 없으면 `snapshot()` 이 `PATH` 에서 `tailscale` 을 찾는다.
pub fn candidate_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        [
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
            "/Applications/Tailscale.localized/Tailscale.app/Contents/MacOS/Tailscale",
            "/opt/homebrew/bin/tailscale",
            "/usr/local/bin/tailscale",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect()
    }
    #[cfg(target_os = "windows")]
    {
        windows_candidate_paths(
            std::env::var_os("ProgramFiles"),
            std::env::var_os("ProgramW6432"),
        )
    }
    #[cfg(target_os = "linux")]
    {
        ["/usr/bin/tailscale", "/usr/local/bin/tailscale"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        Vec::new()
    }
}

/// `%ProgramFiles%\Tailscale\tailscale.exe`. 32비트 프로세스에서는 `ProgramW6432` 도 본다.
#[cfg(any(target_os = "windows", test))]
fn windows_candidate_paths(
    program_files: Option<std::ffi::OsString>,
    program_w6432: Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    const DEFAULT_PROGRAM_FILES: &str = r"C:\Program Files";
    let roots = [
        program_files,
        program_w6432,
        Some(std::ffi::OsString::from(DEFAULT_PROGRAM_FILES)),
    ];
    let mut paths: Vec<PathBuf> = Vec::new();
    for root in roots.into_iter().flatten().filter(|root| !root.is_empty()) {
        let path = PathBuf::from(root).join("Tailscale").join("tailscale.exe");
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// Tailscale CLI 를 실행해 현재 상태를 읽는다.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub async fn snapshot() -> Result<TailnetSnapshot, TailscaleError> {
    let path = cli::locate().ok_or(TailscaleError::NotInstalled)?;
    let output = cli::run_status(&path, cli::CLI_TIMEOUT, cli::MAX_OUTPUT_BYTES).await?;
    parse_status(&output)
}

/// Android 와 iOS 에는 다른 앱이 쓸 수 있는 Tailscale CLI 가 없다.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub async fn snapshot() -> Result<TailnetSnapshot, TailscaleError> {
    Err(TailscaleError::Unsupported)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_candidates_start_with_the_app_bundle() {
        let paths = candidate_paths();
        assert_eq!(paths.len(), 4);
        assert_eq!(
            paths[0],
            PathBuf::from("/Applications/Tailscale.app/Contents/MacOS/Tailscale")
        );
        assert_eq!(paths[3], PathBuf::from("/usr/local/bin/tailscale"));
    }

    #[test]
    fn candidates_are_absolute_paths() {
        assert!(candidate_paths().iter().all(|path| path.is_absolute()));
    }

    #[test]
    fn windows_candidates_follow_program_files() {
        let paths = windows_candidate_paths(Some(OsString::from(r"D:\Apps")), None);
        assert_eq!(
            paths[0],
            PathBuf::from(r"D:\Apps")
                .join("Tailscale")
                .join("tailscale.exe")
        );
        assert_eq!(paths.len(), 2);
    }

    #[test]
    fn windows_candidates_are_deduplicated() {
        let program_files = Some(OsString::from(r"C:\Program Files"));
        let paths = windows_candidate_paths(program_files.clone(), program_files);
        assert_eq!(paths.len(), 1);
    }
}
