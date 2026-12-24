//! 앱이 도는 플랫폼.
//!
//! 플랫폼별 분기는 되도록 컴파일 조건(`cfg`)이 아니라 이 값으로 실행 중에 고른다.
//! 그래야 Windows 용 경로도 macOS 에서 같이 컴파일되고 테스트된다.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// `SystemRoot` 환경 변수가 없을 때 쓰는 Windows 폴더.
const DEFAULT_WINDOWS_ROOT: &str = r"C:\Windows";
/// Windows 기본 도구(`reg.exe`, `sc.exe`, `tasklist.exe`)가 있는 폴더 이름.
const WINDOWS_TOOLS_DIR: &str = "System32";
/// `ProgramFiles` 환경 변수가 없을 때도 살펴보는 폴더.
const DEFAULT_PROGRAM_FILES: &str = r"C:\Program Files";

/// 앱이 도는 플랫폼. JSON 으로는 `macos` | `windows` | `linux` | `android` | `ios`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Macos,
    Windows,
    Linux,
    Android,
    Ios,
}

impl Platform {
    /// 이 빌드가 도는 플랫폼. 목록에 없는 운영체제는 Linux 로 본다.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Linux
        }
    }

    /// Android 나 iOS 인가.
    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Android | Self::Ios)
    }
}

/// 데스크톱 운영체제. 다른 프로그램을 실행하는 기능은 여기에 해당할 때만 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DesktopOs {
    Macos,
    Windows,
    Linux,
}

impl DesktopOs {
    /// 이 빌드의 데스크톱 운영체제. Android 와 iOS 에서는 `None`.
    pub(crate) const fn current() -> Option<Self> {
        match Platform::current() {
            Platform::Macos => Some(Self::Macos),
            Platform::Windows => Some(Self::Windows),
            Platform::Linux => Some(Self::Linux),
            Platform::Android | Platform::Ios => None,
        }
    }

    pub(crate) const fn platform(self) -> Platform {
        match self {
            Self::Macos => Platform::Macos,
            Self::Windows => Platform::Windows,
            Self::Linux => Platform::Linux,
        }
    }
}

/// Windows 폴더(`%SystemRoot%`). 변수가 없으면 기본 위치를 쓴다.
pub(crate) fn windows_system_root() -> PathBuf {
    system_root_from(std::env::var_os("SystemRoot"))
}

fn system_root_from(value: Option<OsString>) -> PathBuf {
    value
        .filter(|root| !root.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_WINDOWS_ROOT), PathBuf::from)
}

/// Windows 기본 도구의 전체 경로. `PATH` 에서 찾지 않으려고 직접 만든다.
pub(crate) fn windows_tool(system_root: &Path, file_name: &str) -> PathBuf {
    system_root.join(WINDOWS_TOOLS_DIR).join(file_name)
}

/// 프로그램이 설치되는 폴더(`%ProgramFiles%`) 후보. 앞에 있는 것부터 본다.
pub(crate) fn windows_program_files() -> Vec<PathBuf> {
    program_files_from(
        std::env::var_os("ProgramFiles"),
        std::env::var_os("ProgramW6432"),
    )
}

/// 32비트 프로세스에서는 `ProgramW6432` 가 64비트 쪽 폴더를 가리킨다. 겹치는 것은 한 번만 넣는다.
pub(crate) fn program_files_from(
    program_files: Option<OsString>,
    program_w6432: Option<OsString>,
) -> Vec<PathBuf> {
    let candidates = [
        program_files,
        program_w6432,
        Some(OsString::from(DEFAULT_PROGRAM_FILES)),
    ];
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in candidates
        .into_iter()
        .flatten()
        .filter(|root| !root.is_empty())
    {
        let root = PathBuf::from(root);
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn platform_json_matches_the_typescript_union() {
        let all = [
            Platform::Macos,
            Platform::Windows,
            Platform::Linux,
            Platform::Android,
            Platform::Ios,
        ];
        assert_eq!(
            serde_json::to_value(all).expect("직렬화"),
            json!(["macos", "windows", "linux", "android", "ios"])
        );
    }

    #[test]
    fn mobile_platforms_have_no_desktop_os() {
        assert!(Platform::Android.is_mobile());
        assert!(Platform::Ios.is_mobile());
        assert!(!Platform::Macos.is_mobile());
        let desktop = DesktopOs::current();
        assert_eq!(desktop.is_none(), Platform::current().is_mobile());
        if let Some(os) = desktop {
            assert_eq!(os.platform(), Platform::current());
        }
    }

    #[test]
    fn system_root_falls_back_to_the_default_folder() {
        assert_eq!(system_root_from(None), PathBuf::from(r"C:\Windows"));
        assert_eq!(
            system_root_from(Some(OsString::new())),
            PathBuf::from(r"C:\Windows")
        );
        assert_eq!(
            system_root_from(Some(OsString::from(r"D:\WinNT"))),
            PathBuf::from(r"D:\WinNT")
        );
    }

    #[test]
    fn program_files_candidates_are_ordered_and_deduplicated() {
        let custom = Some(OsString::from(r"D:\Apps"));
        assert_eq!(
            program_files_from(custom, Some(OsString::new())),
            vec![
                PathBuf::from(r"D:\Apps"),
                PathBuf::from(r"C:\Program Files")
            ]
        );
        let default = Some(OsString::from(r"C:\Program Files"));
        assert_eq!(
            program_files_from(default.clone(), default),
            vec![PathBuf::from(r"C:\Program Files")]
        );
    }

    #[test]
    fn tools_live_under_system32() {
        let root = PathBuf::from(r"C:\Windows");
        assert_eq!(
            windows_tool(&root, "reg.exe"),
            root.join("System32").join("reg.exe")
        );
    }
}
