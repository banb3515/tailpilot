//! 이 기기에서 Tailscale CLI 와 앱이 어디 있는지, 앱을 어떤 명령으로 여는지.

use std::path::{Path, PathBuf};

use crate::platform::{DesktopOs, windows_system_root, windows_tool};
use crate::process::CommandSpec;
use crate::tailscale::cli;

/// macOS 에서 앱을 여는 도구.
const MACOS_OPEN: &str = "/usr/bin/open";
/// macOS 의 Tailscale 앱 번들 id. Standalone, App Store 순이다.
const MACOS_BUNDLE_IDS: [&str; 2] = ["io.tailscale.ipn.macsys", "io.tailscale.ipn.macos"];
/// 번들 id 로 열지 못했을 때 쓰는 앱 이름.
const MACOS_APP_NAME: &str = "Tailscale";
/// macOS 의 Tailscale 앱이 설치되는 위치.
const MACOS_APP_BUNDLES: [&str; 2] = [
    "/Applications/Tailscale.app",
    "/Applications/Tailscale.localized/Tailscale.app",
];
/// Windows 트레이 앱의 파일 이름. `tailscale.exe` 와 같은 폴더에 있다. 뒤의 것은 Windows 10 ARM64 용이다.
const WINDOWS_TRAY_NAMES: [&str; 2] = ["tailscale-ipn.exe", "tailscale-gui-386.exe"];
/// Windows 에서 떠 있는 프로그램을 보는 도구.
const WINDOWS_TASKLIST: &str = "tasklist.exe";

/// Tailscale 앱(메뉴 막대·트레이 앱)을 여는 방법.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AppLauncher {
    /// macOS: 번들 id 로 `open` 을 실행한다.
    MacBundle,
    /// Windows: 트레이 앱 실행 파일을 띄운다.
    WindowsTray { exe: PathBuf },
}

/// 이 기기의 Tailscale 설치 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TailscaleEnv {
    pub(super) os: DesktopOs,
    /// CLI 위치. 없으면 설치되지 않은 것으로 본다.
    pub(super) cli: Option<PathBuf>,
    /// 열 수 있는 앱. 오픈소스 `tailscaled` 만 있으면 `None`.
    pub(super) app: Option<AppLauncher>,
    /// Windows 폴더. Windows 기본 도구를 찾는 데 쓴다.
    pub(super) system_root: PathBuf,
}

impl TailscaleEnv {
    /// 파일이 있는지만 보고 알아낸다. 아무것도 실행하지 않는다.
    pub(super) fn detect(os: DesktopOs) -> Self {
        let cli = cli::locate();
        let app = find_app(os, cli.as_deref(), &|path| path.exists());
        Self {
            os,
            cli,
            app,
            system_root: windows_system_root(),
        }
    }
}

/// 열 수 있는 Tailscale 앱을 찾는다. `exists` 는 그 경로가 있는지 알려 준다.
pub(super) fn find_app(
    os: DesktopOs,
    cli: Option<&Path>,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<AppLauncher> {
    match os {
        DesktopOs::Macos => MACOS_APP_BUNDLES
            .iter()
            .any(|bundle| exists(Path::new(bundle)))
            .then_some(AppLauncher::MacBundle),
        DesktopOs::Windows => windows_tray_candidates(cli?)
            .into_iter()
            .find(|exe| exists(exe))
            .map(|exe| AppLauncher::WindowsTray { exe }),
        DesktopOs::Linux => None,
    }
}

/// `tailscale.exe` 옆의 트레이 앱 후보.
fn windows_tray_candidates(cli: &Path) -> Vec<PathBuf> {
    let Some(dir) = cli.parent() else {
        return Vec::new();
    };
    WINDOWS_TRAY_NAMES
        .iter()
        .map(|name| dir.join(name))
        .collect()
}

/// macOS 에서 Tailscale 앱을 여는 명령. 앞의 것이 실패하면 다음 것을 쓴다.
///
/// `-g` 는 앱을 앞으로 가져오지 않는다. Tailscale 은 메뉴 막대 앱이라 창이 없다.
pub(super) fn mac_open_commands() -> Vec<CommandSpec> {
    let by_bundle_id = MACOS_BUNDLE_IDS
        .iter()
        .map(|bundle_id| CommandSpec::new(MACOS_OPEN, &["-g", "-b", bundle_id]));
    let by_name = CommandSpec::new(MACOS_OPEN, &["-g", "-a", MACOS_APP_NAME]);
    by_bundle_id.chain(std::iter::once(by_name)).collect()
}

/// 그 이름의 프로그램이 떠 있는지 묻는 `tasklist` 명령.
pub(super) fn tasklist_command(system_root: &Path, image_name: &str) -> CommandSpec {
    let filter = format!("IMAGENAME eq {image_name}");
    CommandSpec::new(
        windows_tool(system_root, WINDOWS_TASKLIST),
        &["/FI", &filter, "/FO", "CSV", "/NH"],
    )
}

/// `tasklist /FO CSV /NH` 의 출력에 그 프로그램이 있는가.
///
/// 없을 때 나오는 안내문은 Windows 언어마다 달라서 보지 않고, `"이름",` 으로 시작하는 줄만 찾는다.
pub(super) fn tasklist_lists(stdout: &str, image_name: &str) -> bool {
    let wanted = format!("\"{}\",", image_name.to_ascii_lowercase());
    stdout
        .lines()
        .any(|line| line.trim_start().to_ascii_lowercase().starts_with(&wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS_CLI: &str = "/fake/Tailscale/tailscale.exe";

    #[test]
    fn mac_app_is_found_in_either_install_location() {
        for bundle in MACOS_APP_BUNDLES {
            let app = find_app(DesktopOs::Macos, None, &|path| path == Path::new(bundle));
            assert_eq!(app, Some(AppLauncher::MacBundle), "{bundle}");
        }
        assert_eq!(find_app(DesktopOs::Macos, None, &|_| false), None);
    }

    #[test]
    fn windows_tray_app_is_looked_up_beside_the_cli() {
        let cli = Path::new(WINDOWS_CLI);
        let tray = Path::new("/fake/Tailscale/tailscale-ipn.exe");
        let found = find_app(DesktopOs::Windows, Some(cli), &|path| path == tray);
        assert_eq!(
            found,
            Some(AppLauncher::WindowsTray {
                exe: tray.to_path_buf()
            })
        );
    }

    #[test]
    fn windows_falls_back_to_the_arm64_tray_name() {
        let cli = Path::new(WINDOWS_CLI);
        let fallback = Path::new("/fake/Tailscale/tailscale-gui-386.exe");
        let found = find_app(DesktopOs::Windows, Some(cli), &|path| path == fallback);
        assert_eq!(
            found,
            Some(AppLauncher::WindowsTray {
                exe: fallback.to_path_buf()
            })
        );
    }

    #[test]
    fn windows_without_cli_or_tray_has_no_app() {
        assert_eq!(find_app(DesktopOs::Windows, None, &|_| true), None);
        let cli = Path::new(WINDOWS_CLI);
        assert_eq!(find_app(DesktopOs::Windows, Some(cli), &|_| false), None);
    }

    #[test]
    fn linux_has_no_app_to_open() {
        let cli = Path::new("/usr/bin/tailscale");
        assert_eq!(find_app(DesktopOs::Linux, Some(cli), &|_| true), None);
    }

    #[test]
    fn mac_open_tries_both_bundle_ids_then_the_name() {
        let commands = mac_open_commands();
        let args: Vec<Vec<&str>> = commands
            .iter()
            .map(|spec| spec.args.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(
            args,
            vec![
                vec!["-g", "-b", "io.tailscale.ipn.macsys"],
                vec!["-g", "-b", "io.tailscale.ipn.macos"],
                vec!["-g", "-a", "Tailscale"],
            ]
        );
        assert!(
            commands
                .iter()
                .all(|spec| spec.program == Path::new("/usr/bin/open"))
        );
    }

    #[test]
    fn tasklist_command_filters_by_image_name() {
        let root = PathBuf::from("/fake/Windows");
        let spec = tasklist_command(&root, "tailscale-ipn.exe");
        assert_eq!(spec.program, root.join("System32").join("tasklist.exe"));
        assert_eq!(
            spec.args,
            ["/FI", "IMAGENAME eq tailscale-ipn.exe", "/FO", "CSV", "/NH"]
        );
    }

    #[test]
    fn tasklist_output_is_read_without_relying_on_the_language() {
        let running = "\"tailscale-ipn.exe\",\"1234\",\"Console\",\"1\",\"12,345 K\"\r\n";
        assert!(tasklist_lists(running, "tailscale-ipn.exe"));
        assert!(tasklist_lists(
            "\"Tailscale-IPN.exe\",\"1234\",\"Console\",\"1\",\"12,345 K\"",
            "tailscale-ipn.exe"
        ));
        let english = "INFO: No tasks are running which match the specified criteria.\r\n";
        assert!(!tasklist_lists(english, "tailscale-ipn.exe"));
        let korean = "정보: 지정된 조건과 일치하는 작업이 없습니다.\r\n";
        assert!(!tasklist_lists(korean, "tailscale-ipn.exe"));
        assert!(!tasklist_lists("", "tailscale-ipn.exe"));
        let other = "\"tailscaled.exe\",\"99\",\"Services\",\"0\",\"30,000 K\"";
        assert!(!tasklist_lists(other, "tailscale-ipn.exe"));
    }
}
