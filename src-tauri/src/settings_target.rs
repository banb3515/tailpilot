//! OS 설정 화면 열기 (`docs/ARCHITECTURE.md` 12절의 `open_settings_target`).
//!
//! 여는 주소와 명령은 이 파일의 고정 목록에만 있다. 첫 화면(WebView)에서는 「어느 화면인가」만 받고
//! 주소는 받지 않는다. 화면마다 여는 방법을 순서대로 두고, 앞의 것이 실패하면 다음 것을 쓴다.
//!
//! macOS 의 세부 화면 주소는 Apple 이 문서로 보장한 것이 아니다. 그래서 그 주소가 열리지 않으면
//! 「개인정보 보호 및 보안」 화면으로 대신 간다. 첫 화면은 손으로 찾아가는 경로도 같이 보여 준다.

use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tailpilot_core::Platform;
use tailpilot_core::setup::SettingsTarget;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use tokio::process::Command;

use crate::error::{CommandError, CommandResult};

const MACOS_OPEN: &str = "/usr/bin/open";
/// 개인정보 보호 및 보안 > 로컬 네트워크.
const MACOS_LOCAL_NETWORK: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork";
/// 개인정보 보호 및 보안 > 파일 및 폴더.
const MACOS_FILES_AND_FOLDERS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";
/// 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기.
const MACOS_PASTE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard";
/// 개인정보 보호 및 보안. 세부 화면 주소가 열리지 않을 때 대신 간다.
const MACOS_PRIVACY: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension";

/// 제어판을 여는 Windows 기본 도구.
const WINDOWS_CONTROL: &str = "control.exe";
/// 방화벽의 「허용되는 앱」 화면.
const WINDOWS_FIREWALL_APPS: &[&str] = &[
    "/name",
    "Microsoft.WindowsFirewall",
    "/page",
    "pageConfigureApps",
];
/// Windows 보안. 제어판을 열지 못할 때 대신 간다.
const WINDOWS_SECURITY: &str = "ms-settings:windowsdefender";
/// `SystemRoot` 환경 변수가 없을 때 쓰는 Windows 폴더.
const DEFAULT_WINDOWS_ROOT: &str = r"C:\Windows";
const WINDOWS_TOOLS_DIR: &str = "System32";

/// `open` 이 끝나기를 기다리는 한도. 보통은 바로 끝난다.
const LAUNCH_LIMIT: Duration = Duration::from_secs(10);
/// 실패 이유로 남기는 글의 길이 한도.
const MAX_REASON_CHARS: usize = 200;

/// 설정 화면을 여는 방법 하나. 값은 모두 이 파일의 상수다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// macOS: `/usr/bin/open <주소>`.
    MacosUrl(&'static str),
    /// Windows: `%SystemRoot%\System32` 의 도구를 정해진 인자로 실행한다.
    WindowsTool {
        file_name: &'static str,
        args: &'static [&'static str],
    },
    /// Windows: `ms-settings:` 주소를 OS 에 맡겨 연다.
    WindowsUri(&'static str),
}

/// 이 플랫폼에서 그 설정 화면을 여는 방법. 해당하지 않는 화면이면 `None`.
pub fn plan(platform: Platform, target: SettingsTarget) -> Option<&'static [Step]> {
    match platform {
        Platform::Macos => macos_plan(target),
        Platform::Windows => windows_plan(target),
        // Linux 에는 정해 둔 화면이 없다. Android 의 `appDetails`·`vpn` 은 인텐트로 열어야 해서
        // Android 플러그인이 맡는다. `open` 이 이 표보다 먼저 처리한다.
        Platform::Linux | Platform::Android | Platform::Ios => None,
    }
}

fn macos_plan(target: SettingsTarget) -> Option<&'static [Step]> {
    match target {
        SettingsTarget::LocalNetwork => Some(&[
            Step::MacosUrl(MACOS_LOCAL_NETWORK),
            Step::MacosUrl(MACOS_PRIVACY),
        ]),
        SettingsTarget::FilesAndFolders => Some(&[
            Step::MacosUrl(MACOS_FILES_AND_FOLDERS),
            Step::MacosUrl(MACOS_PRIVACY),
        ]),
        SettingsTarget::Paste => {
            Some(&[Step::MacosUrl(MACOS_PASTE), Step::MacosUrl(MACOS_PRIVACY)])
        }
        SettingsTarget::FirewallApps | SettingsTarget::AppDetails | SettingsTarget::Vpn => None,
    }
}

fn windows_plan(target: SettingsTarget) -> Option<&'static [Step]> {
    match target {
        SettingsTarget::FirewallApps => Some(&[
            Step::WindowsTool {
                file_name: WINDOWS_CONTROL,
                args: WINDOWS_FIREWALL_APPS,
            },
            Step::WindowsUri(WINDOWS_SECURITY),
        ]),
        SettingsTarget::LocalNetwork
        | SettingsTarget::FilesAndFolders
        | SettingsTarget::Paste
        | SettingsTarget::AppDetails
        | SettingsTarget::Vpn => None,
    }
}

/// 방법 하나를 실제로 실행하는 곳. 테스트에서는 가짜로 바꾼다.
trait Launcher: Sync {
    fn launch(&self, step: Step) -> impl Future<Output = Result<(), String>> + Send;
}

/// 앞에서부터 하나씩 해 보고, 처음 성공한 데서 멈춘다. 모두 실패하면 마지막 이유를 돌려준다.
async fn try_steps(launcher: &impl Launcher, steps: &[Step]) -> Result<(), String> {
    let mut last_reason = "여는 방법이 없습니다".to_string();
    for &step in steps {
        match launcher.launch(step).await {
            Ok(()) => return Ok(()),
            Err(reason) => {
                log::warn!("설정 화면을 여는 방법 하나가 실패함: {reason}");
                last_reason = reason;
            }
        }
    }
    Err(last_reason)
}

/// 이 기기의 OS 로 실행한다.
struct SystemLauncher<'a> {
    app: &'a AppHandle,
}

impl Launcher for SystemLauncher<'_> {
    async fn launch(&self, step: Step) -> Result<(), String> {
        match step {
            Step::MacosUrl(url) => run_to_end(Path::new(MACOS_OPEN), &[url]).await,
            Step::WindowsTool { file_name, args } => {
                let tool = windows_tool(std::env::var_os("SystemRoot"), file_name);
                start(&tool, args)
            }
            Step::WindowsUri(uri) => self
                .app
                .opener()
                .open_url(uri, None::<&str>)
                .map_err(|err| err.to_string()),
        }
    }
}

/// Windows 기본 도구의 전체 경로. `PATH` 에서 찾지 않으려고 직접 만든다.
fn windows_tool(system_root: Option<OsString>, file_name: &str) -> PathBuf {
    system_root
        .filter(|root| !root.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_WINDOWS_ROOT), PathBuf::from)
        .join(WINDOWS_TOOLS_DIR)
        .join(file_name)
}

fn command(program: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    command
}

fn shorten(text: &str) -> String {
    text.trim().chars().take(MAX_REASON_CHARS).collect()
}

/// 프로그램이 끝나기를 기다려, 성공으로 끝났을 때만 `Ok` 다.
async fn run_to_end(program: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = command(program, args);
    command.stderr(Stdio::piped()).kill_on_drop(true);
    let output = tokio::time::timeout(LAUNCH_LIMIT, command.output())
        .await
        .map_err(|_| format!("{} 이 제한 시간 안에 끝나지 않았습니다", program.display()))?
        .map_err(|err| format!("{} 실행 실패: {err}", program.display()))?;
    if output.status.success() {
        return Ok(());
    }
    let said = shorten(&String::from_utf8_lossy(&output.stderr));
    Err(if said.is_empty() {
        format!(
            "{} 이 실패로 끝났습니다 ({})",
            program.display(),
            output.status
        )
    } else {
        said
    })
}

/// 프로그램을 띄우기만 하고 기다리지 않는다. 창을 여는 도구는 창이 닫힐 때까지 끝나지 않을 수 있다.
fn start(program: &Path, args: &[&str]) -> Result<(), String> {
    command(program, args)
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|err| format!("{} 실행 실패: {err}", program.display()))
}

fn open_failed(reason: String) -> CommandError {
    CommandError::internal(format!("설정 화면을 열지 못했습니다: {reason}"))
}

/// 그 설정 화면을 연다. 이 플랫폼에 해당하지 않는 화면이면 `notFound` 로 거절한다.
pub async fn open(app: &AppHandle, target: SettingsTarget) -> CommandResult<()> {
    // Android 의 화면(`appDetails`, `vpn`)은 주소가 아니라 인텐트로 연다. Kotlin 플러그인이 맡는다.
    #[cfg(target_os = "android")]
    if crate::android_bridge::opens(target) {
        return crate::android_bridge::open_settings(app, target)
            .await
            .map_err(open_failed);
    }
    let Some(steps) = plan(Platform::current(), target) else {
        return Err(CommandError::not_found("이 기기에 없는 설정 화면"));
    };
    try_steps(&SystemLauncher { app }, steps)
        .await
        .map_err(open_failed)
}

#[cfg(test)]
mod tests;
