//! 이 기기를 들여다보는 창구: 프로세스 실행, 파일 읽기, 호스트 포트 확인.
//!
//! 호스트를 살피고 켜는 순서(`manager.rs`)는 이 트레이트만 쓴다. 테스트는 가짜를 끼운다.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};

use super::loopback::LoopbackProbe;
use crate::platform::{DesktopOs, windows_program_files, windows_system_root};
use crate::probe::ProbeError;
use crate::process::{
    CommandSpec, ProcessError, ProcessOutput, ProcessRunner, RunLimits, SystemRunner,
};

/// 읽어 들이는 글 파일의 최대 크기. `Info.plist` 는 몇 KB 다.
const MAX_TEXT_FILE_BYTES: u64 = 1024 * 1024;

/// TailRemote 호스트가 있는 운영체제. Linux 호스트는 아직 다루지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostOs {
    Macos,
    Windows,
}

impl HostOs {
    /// 이 빌드에서 호스트를 다룰 수 있으면 그 운영체제. Android·iOS·Linux 는 `None`.
    pub(super) const fn current() -> Option<Self> {
        match DesktopOs::current() {
            Some(DesktopOs::Macos) => Some(Self::Macos),
            Some(DesktopOs::Windows) => Some(Self::Windows),
            Some(DesktopOs::Linux) | None => None,
        }
    }
}

/// 호스트를 찾는 데 쓰는 이 기기의 경로들.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HostEnv {
    pub(super) os: Option<HostOs>,
    /// 사용자 홈 폴더. macOS 의 `~/Applications` 를 보는 데 쓴다.
    pub(super) home_dir: Option<PathBuf>,
    /// Windows 의 `%ProgramFiles%` 후보.
    pub(super) program_files: Vec<PathBuf>,
    /// Windows 폴더. `reg.exe`, `sc.exe` 를 찾는 데 쓴다.
    pub(super) system_root: PathBuf,
}

impl HostEnv {
    /// 환경 변수만 읽는다.
    pub(super) fn detect() -> Self {
        Self {
            os: HostOs::current(),
            home_dir: std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from),
            program_files: windows_program_files(),
            system_root: windows_system_root(),
        }
    }
}

/// 이 기기를 들여다보는 창구.
pub(super) trait HostSystem: ProcessRunner {
    /// 작은 글 파일을 읽는다. 없거나 읽을 수 없으면 `None`.
    fn read_text(&self, path: &Path) -> Option<String>;

    /// 그 경로에 파일이 있는가.
    fn is_file(&self, path: &Path) -> bool;

    /// 호스트의 포트가 HTTP 로 답하는가.
    fn is_listening(&self) -> impl Future<Output = bool> + Send;
}

/// 실제 운영체제를 쓰는 창구.
#[derive(Debug, Clone)]
pub(super) struct RealSystem {
    loopback: LoopbackProbe,
}

impl RealSystem {
    pub(super) fn new(user_agent: &str) -> Result<Self, ProbeError> {
        Ok(Self {
            loopback: LoopbackProbe::new(user_agent)?,
        })
    }
}

impl ProcessRunner for RealSystem {
    async fn run(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> Result<ProcessOutput, ProcessError> {
        SystemRunner.run(spec, limits).await
    }

    fn launch(&self, spec: &CommandSpec) -> Result<(), ProcessError> {
        SystemRunner.launch(spec)
    }
}

impl HostSystem for RealSystem {
    fn read_text(&self, path: &Path) -> Option<String> {
        let size = fs::metadata(path).ok()?.len();
        if size > MAX_TEXT_FILE_BYTES {
            return None;
        }
        fs::read_to_string(path).ok()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    async fn is_listening(&self) -> bool {
        self.loopback.is_listening().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_AGENT: &str = "TailPilot-test/0.0";

    #[test]
    fn host_os_exists_only_on_macos_and_windows() {
        let expected = if cfg!(target_os = "macos") {
            Some(HostOs::Macos)
        } else if cfg!(target_os = "windows") {
            Some(HostOs::Windows)
        } else {
            None
        };
        assert_eq!(HostOs::current(), expected);
        assert_eq!(HostEnv::detect().os, expected);
    }

    #[test]
    fn real_system_reads_small_text_files_only() {
        let system = RealSystem::new(USER_AGENT).expect("창구");
        let dir = tempfile::tempdir().expect("임시 폴더");
        let small = dir.path().join("Info.plist");
        fs::write(&small, "<plist/>").expect("쓰기");
        assert_eq!(system.read_text(&small).as_deref(), Some("<plist/>"));
        assert!(system.is_file(&small));

        let missing = dir.path().join("missing");
        assert_eq!(system.read_text(&missing), None);
        assert!(!system.is_file(&missing));
        assert!(!system.is_file(dir.path()));

        let large = dir.path().join("large");
        let file = fs::File::create(&large).expect("만들기");
        file.set_len(MAX_TEXT_FILE_BYTES + 1).expect("크기");
        assert_eq!(system.read_text(&large), None);

        let binary = dir.path().join("binary");
        fs::write(&binary, [0xff_u8, 0xfe, 0x00]).expect("쓰기");
        assert_eq!(system.read_text(&binary), None);
    }
}
