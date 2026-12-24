use std::ffi::OsStr;
use std::sync::Mutex;

use super::*;

const PLATFORMS: [Platform; 5] = [
    Platform::Macos,
    Platform::Windows,
    Platform::Linux,
    Platform::Android,
    Platform::Ios,
];
const TARGETS: [SettingsTarget; 6] = [
    SettingsTarget::LocalNetwork,
    SettingsTarget::FilesAndFolders,
    SettingsTarget::Paste,
    SettingsTarget::FirewallApps,
    SettingsTarget::AppDetails,
    SettingsTarget::Vpn,
];

const FIRST: Step = Step::MacosUrl("first");
const SECOND: Step = Step::MacosUrl("second");

/// 정해 둔 방법만 실패시키고, 불린 순서를 적어 두는 가짜 실행기.
struct FakeLauncher {
    failing: Vec<Step>,
    launched: Mutex<Vec<Step>>,
}

impl FakeLauncher {
    fn failing(failing: &[Step]) -> Self {
        Self {
            failing: failing.to_vec(),
            launched: Mutex::new(Vec::new()),
        }
    }

    fn launched(&self) -> Vec<Step> {
        self.launched.lock().expect("기록").clone()
    }
}

impl Launcher for FakeLauncher {
    async fn launch(&self, step: Step) -> Result<(), String> {
        self.launched.lock().expect("기록").push(step);
        if self.failing.contains(&step) {
            Err(format!("{step:?} 실패"))
        } else {
            Ok(())
        }
    }
}

fn is_bare_file_name(name: &str) -> bool {
    Path::new(name).file_name() == Some(OsStr::new(name))
}

#[test]
fn macos_opens_the_privacy_pane_and_falls_back_to_privacy_and_security() {
    let fallback =
        Step::MacosUrl("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension");
    let panes = [
        (
            SettingsTarget::LocalNetwork,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork",
        ),
        (
            SettingsTarget::FilesAndFolders,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
        ),
        (
            SettingsTarget::Paste,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard",
        ),
    ];
    for (target, url) in panes {
        assert_eq!(
            plan(Platform::Macos, target),
            Some(&[Step::MacosUrl(url), fallback][..]),
            "{target:?}"
        );
    }
}

#[test]
fn windows_opens_allowed_apps_and_falls_back_to_windows_security() {
    assert_eq!(
        plan(Platform::Windows, SettingsTarget::FirewallApps),
        Some(
            &[
                Step::WindowsTool {
                    file_name: "control.exe",
                    args: &[
                        "/name",
                        "Microsoft.WindowsFirewall",
                        "/page",
                        "pageConfigureApps"
                    ],
                },
                Step::WindowsUri("ms-settings:windowsdefender"),
            ][..]
        )
    );
}

#[test]
fn targets_of_another_platform_have_no_plan() {
    let applicable = |platform: Platform, target: SettingsTarget| match platform {
        Platform::Macos => matches!(
            target,
            SettingsTarget::LocalNetwork | SettingsTarget::FilesAndFolders | SettingsTarget::Paste
        ),
        Platform::Windows => target == SettingsTarget::FirewallApps,
        Platform::Linux | Platform::Android | Platform::Ios => false,
    };
    for platform in PLATFORMS {
        for target in TARGETS {
            assert_eq!(
                plan(platform, target).is_some(),
                applicable(platform, target),
                "{platform:?} {target:?}"
            );
        }
    }
}

#[test]
fn every_step_is_a_fixed_settings_address_or_a_system_tool() {
    for platform in PLATFORMS {
        for target in TARGETS {
            for step in plan(platform, target).unwrap_or_default() {
                match *step {
                    Step::MacosUrl(url) => {
                        assert_eq!(platform, Platform::Macos);
                        assert!(url.starts_with("x-apple.systempreferences:com.apple."));
                    }
                    Step::WindowsUri(uri) => {
                        assert_eq!(platform, Platform::Windows);
                        assert!(uri.starts_with("ms-settings:"));
                    }
                    Step::WindowsTool { file_name, args } => {
                        assert_eq!(platform, Platform::Windows);
                        assert!(is_bare_file_name(file_name) && file_name.ends_with(".exe"));
                        assert!(!args.is_empty());
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn first_working_step_is_used_and_the_rest_are_not_tried() {
    let launcher = FakeLauncher::failing(&[]);
    assert_eq!(try_steps(&launcher, &[FIRST, SECOND]).await, Ok(()));
    assert_eq!(launcher.launched(), vec![FIRST]);
}

#[tokio::test]
async fn next_step_is_tried_when_one_fails() {
    let launcher = FakeLauncher::failing(&[FIRST]);
    assert_eq!(try_steps(&launcher, &[FIRST, SECOND]).await, Ok(()));
    assert_eq!(launcher.launched(), vec![FIRST, SECOND]);
}

#[tokio::test]
async fn last_reason_is_reported_when_every_step_fails() {
    let launcher = FakeLauncher::failing(&[FIRST, SECOND]);
    let reason = try_steps(&launcher, &[FIRST, SECOND])
        .await
        .expect_err("모두 실패");
    assert!(reason.contains("second"), "{reason}");
    assert!(try_steps(&launcher, &[]).await.is_err());
}

#[test]
fn windows_tools_are_taken_from_system32_not_from_path() {
    let system32 = |root: &str| PathBuf::from(root).join("System32").join("control.exe");
    assert_eq!(
        windows_tool(Some(OsString::from(r"D:\WinNT")), "control.exe"),
        system32(r"D:\WinNT")
    );
    assert_eq!(windows_tool(None, "control.exe"), system32(r"C:\Windows"));
    assert_eq!(
        windows_tool(Some(OsString::new()), "control.exe"),
        system32(r"C:\Windows")
    );
}

#[test]
fn failure_reasons_are_trimmed_and_limited() {
    assert_eq!(shorten("  no handler \n"), "no handler");
    let long = "x".repeat(MAX_REASON_CHARS + 50);
    assert_eq!(shorten(&long).chars().count(), MAX_REASON_CHARS);
}

// 아래는 아무것도 바꾸지 않는 프로그램(`true`, `false`)으로 실행 경로만 확인한다.
// 실제 설정 화면은 테스트에서 열지 않는다.

#[cfg(unix)]
#[tokio::test]
async fn run_to_end_reports_the_exit_status() {
    assert_eq!(run_to_end(Path::new("/usr/bin/true"), &[]).await, Ok(()));
    assert!(run_to_end(Path::new("/usr/bin/false"), &[]).await.is_err());
}

#[tokio::test]
async fn missing_program_is_a_failure_not_a_panic() {
    let missing = Path::new("/nonexistent/tailpilot-test-tool");
    assert!(run_to_end(missing, &["x"]).await.is_err());
    assert!(start(missing, &["x"]).is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn start_does_not_wait_for_the_program() {
    assert_eq!(start(Path::new("/usr/bin/true"), &[]), Ok(()));
}
