//! 이 기기에 설치된 호스트를 찾는다.
//!
//! 정해진 자리만 본다. `PATH` 는 찾지 않는다. 여기서 찾은 실행 파일만 나중에 실행한다.
//! - macOS: `/Applications/TailRemote.app`, 다음으로 `~/Applications`. 번들 id 가 맞아야 한다.
//! - Windows: `%ProgramFiles%\TailRemote\TailRemote.exe`, 다음으로 레지스트리의 `InstallLocation`
//!   (`HKLM`, 다음으로 `HKCU`). 설치하지 않고 쓰는 휴대용 복사본은 찾지 못한다.

use std::path::{Path, PathBuf};

use super::plist::plist_string;
use super::system::{HostEnv, HostOs, HostSystem};
use super::windows::{RegistryHive, is_windows_absolute, reg_value, registry_values};
use crate::contract::local_host as upstream;

/// macOS 에서 앱이 설치되는 폴더.
const MACOS_APPLICATIONS_DIR: &str = "/Applications";
/// 홈 폴더 아래의 앱 폴더 이름.
const MACOS_USER_APPLICATIONS_DIR: &str = "Applications";

/// 찾은 호스트.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Install {
    /// CLI 동사를 받는 실행 파일.
    pub(super) executable: PathBuf,
    /// 설치된 버전. 읽지 못하면 `None`.
    pub(super) version: Option<String>,
}

/// 설치된 호스트를 찾는다. 없으면 `None`.
pub(super) async fn find(system: &impl HostSystem, env: &HostEnv, os: HostOs) -> Option<Install> {
    match os {
        HostOs::Macos => find_macos(system, env.home_dir.as_deref()),
        HostOs::Windows => find_windows(system, env).await,
    }
}

fn find_macos(system: &impl HostSystem, home_dir: Option<&Path>) -> Option<Install> {
    macos_bundle_candidates(home_dir)
        .iter()
        .find_map(|bundle| macos_install(system, bundle))
}

fn macos_bundle_candidates(home_dir: Option<&Path>) -> Vec<PathBuf> {
    let system_wide = Path::new(MACOS_APPLICATIONS_DIR).join(upstream::MACOS_BUNDLE_NAME);
    let per_user = home_dir.map(|home| {
        home.join(MACOS_USER_APPLICATIONS_DIR)
            .join(upstream::MACOS_BUNDLE_NAME)
    });
    std::iter::once(system_wide).chain(per_user).collect()
}

/// 번들 id 가 호스트의 것이고 실행 파일이 있을 때만 받아들인다.
fn macos_install(system: &impl HostSystem, bundle: &Path) -> Option<Install> {
    let info = system.read_text(&bundle.join(upstream::MACOS_INFO_PLIST))?;
    let bundle_id = plist_string(&info, upstream::PLIST_BUNDLE_ID_KEY)?;
    if bundle_id != upstream::MACOS_BUNDLE_ID {
        return None;
    }
    let executable = bundle.join(upstream::MACOS_EXECUTABLE);
    system.is_file(&executable).then(|| Install {
        executable,
        version: plist_string(&info, upstream::PLIST_VERSION_KEY),
    })
}

async fn find_windows(system: &impl HostSystem, env: &HostEnv) -> Option<Install> {
    let machine = registry_values(system, &env.system_root, RegistryHive::LocalMachine).await;
    let machine_version = registered_version(&machine);
    let found = default_windows_executable(system, &env.program_files)
        .or_else(|| registered_executable(system, &machine));
    if let Some(executable) = found {
        return Some(Install {
            executable,
            version: machine_version,
        });
    }
    let user = registry_values(system, &env.system_root, RegistryHive::CurrentUser).await;
    let executable = registered_executable(system, &user)?;
    Some(Install {
        executable,
        version: machine_version.or_else(|| registered_version(&user)),
    })
}

fn default_windows_executable(
    system: &impl HostSystem,
    program_files: &[PathBuf],
) -> Option<PathBuf> {
    program_files
        .iter()
        .map(|root| {
            root.join(upstream::WINDOWS_INSTALL_DIR)
                .join(upstream::WINDOWS_EXECUTABLE)
        })
        .find(|executable| system.is_file(executable))
}

/// 레지스트리의 `InstallLocation` 아래 실행 파일. 절대 경로가 아니면 쓰지 않는다.
fn registered_executable(system: &impl HostSystem, values: &[(String, String)]) -> Option<PathBuf> {
    let location = reg_value(values, upstream::WINDOWS_REGISTRY_INSTALL_LOCATION)?;
    let location = location.trim_matches('"');
    if !is_windows_absolute(location) {
        return None;
    }
    let executable = PathBuf::from(location).join(upstream::WINDOWS_EXECUTABLE);
    system.is_file(&executable).then_some(executable)
}

fn registered_version(values: &[(String, String)]) -> Option<String> {
    reg_value(values, upstream::WINDOWS_REGISTRY_VERSION).map(str::to_string)
}
