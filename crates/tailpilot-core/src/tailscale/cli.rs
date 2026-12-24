//! Tailscale CLI 를 찾고 실행한다.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::TailscaleError;
use crate::process::{
    CommandSpec, ProcessError, ProcessOutput, ProcessRunner, RunEnd, RunLimits, StdoutMode,
};

/// CLI 실행 제한 시간. 원본에는 제한이 없어서 멈추면 계속 기다린다.
pub(super) const CLI_TIMEOUT: Duration = Duration::from_secs(8);
/// 받아들이는 표준 출력의 최대 크기.
pub(super) const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
/// `PATH` 에서 찾을 실행 파일 이름.
const CLI_FILE_NAME: &str = if cfg!(windows) {
    "tailscale.exe"
} else {
    "tailscale"
};
/// 데몬이 꺼져 있을 때 CLI 가 내는 문구(소문자).
pub(super) const NOT_RUNNING_HINTS: [&str; 3] = [
    "failed to connect to local tailscale",
    "is tailscale running",
    "doesn't appear to be running",
];
/// 상태를 읽을 때의 한도.
pub(super) const STATUS_LIMITS: RunLimits = RunLimits {
    limit: CLI_TIMEOUT,
    stdout: StdoutMode::Keep(MAX_OUTPUT_BYTES),
    stop_on_stderr: &[],
};
/// 상태를 읽는 인자.
pub(super) const STATUS_ARGS: [&str; 2] = ["status", "--json"];

/// CLI 위치를 찾는다. 정해진 경로를 먼저 보고, 없으면 `PATH` 를 본다.
pub(super) fn locate() -> Option<PathBuf> {
    super::candidate_paths()
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| {
            let path_var = std::env::var_os("PATH")?;
            find_in_dirs(std::env::split_paths(&path_var), CLI_FILE_NAME)
        })
}

/// 절대 경로인 폴더만 본다. 현재 폴더 기준의 실행 파일을 잘못 고르지 않기 위해서다.
fn find_in_dirs(dirs: impl IntoIterator<Item = PathBuf>, file_name: &str) -> Option<PathBuf> {
    dirs.into_iter()
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(file_name))
        .find(|path| path.is_file())
}

/// CLI 명령을 만든다.
pub(super) fn command(path: &Path, args: &[&str]) -> CommandSpec {
    CommandSpec::new(path, args)
        // macOS 의 Tailscale 앱 바이너리는 환경을 보고 GUI 로 뜰지 CLI 로 뜰지 정한다.
        .with_env("TAILSCALE_BE_CLI", "1")
        .with_env("TERM", "dumb")
}

/// `status --json` 을 실행해 표준 출력을 돌려준다.
pub(super) async fn run_status(
    runner: &impl ProcessRunner,
    path: &Path,
) -> Result<Vec<u8>, TailscaleError> {
    let result = runner
        .run(&command(path, &STATUS_ARGS), &STATUS_LIMITS)
        .await;
    status_output(result)
}

fn status_output(result: Result<ProcessOutput, ProcessError>) -> Result<Vec<u8>, TailscaleError> {
    let output = result.map_err(|error| match error {
        ProcessError::NotFound => TailscaleError::NotInstalled,
        ProcessError::Failed(reason) => TailscaleError::Failed(reason),
    })?;
    match output.end {
        RunEnd::Exited(Some(0)) => Ok(output.stdout),
        RunEnd::Exited(code) => Err(classify_failure(code, &output)),
        RunEnd::TimedOut | RunEnd::StoppedOnStderr => Err(TailscaleError::Timeout),
    }
}

/// 0 이 아닌 종료 코드를 오류로 바꾼다. 데몬이 꺼져 있다는 문구면 `NotRunning`.
fn classify_failure(code: Option<i32>, output: &ProcessOutput) -> TailscaleError {
    let Some(message) = output.message() else {
        return TailscaleError::Failed(match code {
            Some(code) => format!("종료 코드 {code}"),
            None => "신호로 종료되었습니다".to_string(),
        });
    };
    let lowered = message.to_ascii_lowercase();
    if NOT_RUNNING_HINTS.iter().any(|hint| lowered.contains(hint)) {
        TailscaleError::NotRunning(message)
    } else {
        TailscaleError::Failed(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::{MAX_DETAIL_CHARS, SystemRunner};

    fn exited(code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> ProcessOutput {
        ProcessOutput {
            end: RunEnd::Exited(code),
            stdout: stdout.to_vec(),
            stderr: stderr.to_vec(),
        }
    }

    #[test]
    fn command_sets_arguments_and_environment() {
        let spec = command(Path::new("/usr/local/bin/tailscale"), &STATUS_ARGS);
        assert_eq!(spec.program, PathBuf::from("/usr/local/bin/tailscale"));
        assert_eq!(spec.args, ["status", "--json"]);
        assert!(spec.envs.contains(&("TAILSCALE_BE_CLI", "1")));
        assert!(spec.envs.contains(&("TERM", "dumb")));
    }

    #[test]
    fn status_limits_follow_the_spec() {
        assert_eq!(STATUS_LIMITS.limit, Duration::from_secs(8));
        assert_eq!(STATUS_LIMITS.stdout, StdoutMode::Keep(4 * 1024 * 1024));
        assert!(STATUS_LIMITS.stop_on_stderr.is_empty());
    }

    #[test]
    fn find_in_dirs_returns_the_first_existing_file() {
        let empty = tempfile::tempdir().expect("임시 폴더");
        let with_cli = tempfile::tempdir().expect("임시 폴더");
        std::fs::write(with_cli.path().join("tailscale"), b"").expect("파일 쓰기");
        let dirs = vec![empty.path().to_path_buf(), with_cli.path().to_path_buf()];
        assert_eq!(
            find_in_dirs(dirs, "tailscale"),
            Some(with_cli.path().join("tailscale"))
        );
    }

    #[test]
    fn find_in_dirs_skips_relative_and_missing_dirs() {
        let dirs = vec![PathBuf::from("."), PathBuf::from("relative/bin")];
        assert_eq!(find_in_dirs(dirs, "Cargo.toml"), None);
    }

    #[test]
    fn successful_run_returns_stdout() {
        let output = exited(Some(0), br#"{"BackendState":"Running"}"#, b"warning");
        assert_eq!(
            status_output(Ok(output)),
            Ok(br#"{"BackendState":"Running"}"#.to_vec())
        );
    }

    #[test]
    fn failure_without_output_reports_the_exit_code() {
        assert_eq!(
            status_output(Ok(exited(Some(2), b"  \n", b""))),
            Err(TailscaleError::Failed("종료 코드 2".to_string()))
        );
        assert_eq!(
            status_output(Ok(exited(None, b"", b""))),
            Err(TailscaleError::Failed("신호로 종료되었습니다".to_string()))
        );
    }

    #[test]
    fn failure_prefers_stderr_and_truncates_long_messages() {
        assert_eq!(
            status_output(Ok(exited(Some(1), b"ignored", b"boom\n"))),
            Err(TailscaleError::Failed("boom".to_string()))
        );
        let long = "x".repeat(MAX_DETAIL_CHARS * 2);
        let Err(TailscaleError::Failed(detail)) =
            status_output(Ok(exited(Some(1), b"", long.as_bytes())))
        else {
            panic!("Failed 여야 한다");
        };
        assert_eq!(detail.chars().count(), MAX_DETAIL_CHARS);
    }

    #[test]
    fn daemon_down_message_is_not_running() {
        for stderr in [
            "failed to connect to local Tailscale service; is Tailscale running?\n",
            "failed to connect to local tailscaled; it doesn't appear to be running",
        ] {
            let result = status_output(Ok(exited(Some(1), b"", stderr.as_bytes())));
            assert!(
                matches!(result, Err(TailscaleError::NotRunning(_))),
                "{result:?}"
            );
        }
    }

    #[test]
    fn runner_errors_and_timeouts_are_mapped() {
        assert_eq!(
            status_output(Err(ProcessError::NotFound)),
            Err(TailscaleError::NotInstalled)
        );
        assert_eq!(
            status_output(Err(ProcessError::Failed("출력이 너무 큽니다".to_string()))),
            Err(TailscaleError::Failed("출력이 너무 큽니다".to_string()))
        );
        let timed_out = ProcessOutput {
            end: RunEnd::TimedOut,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        assert_eq!(status_output(Ok(timed_out)), Err(TailscaleError::Timeout));
    }

    #[tokio::test]
    async fn missing_binary_is_not_installed() {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let result = run_status(&SystemRunner, &dir.path().join("no-such-tailscale")).await;
        assert_eq!(result, Err(TailscaleError::NotInstalled));
    }
}
