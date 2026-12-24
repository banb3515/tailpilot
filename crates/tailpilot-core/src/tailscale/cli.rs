//! Tailscale CLI 를 찾고 실행한다.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};

use super::TailscaleError;

/// CLI 실행 제한 시간. 원본에는 제한이 없어서 멈추면 계속 기다린다.
pub(super) const CLI_TIMEOUT: Duration = Duration::from_secs(8);
/// 받아들이는 표준 출력의 최대 크기.
pub(super) const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
/// 오류 설명용으로 남겨 두는 표준 오류의 최대 크기.
const MAX_STDERR_BYTES: usize = 64 * 1024;
/// 오류 설명에 싣는 최대 글자 수.
const MAX_DETAIL_CHARS: usize = 300;
/// 표준 오류를 버릴 때 쓰는 버퍼 크기.
const DRAIN_BUFFER_BYTES: usize = 8 * 1024;
/// `PATH` 에서 찾을 실행 파일 이름.
const CLI_FILE_NAME: &str = if cfg!(windows) {
    "tailscale.exe"
} else {
    "tailscale"
};
/// Windows 에서 콘솔 창을 띄우지 않는 프로세스 생성 플래그.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// 데몬이 꺼져 있을 때 CLI 가 내는 문구(소문자).
const NOT_RUNNING_HINTS: [&str; 3] = [
    "failed to connect to local tailscale",
    "is tailscale running",
    "doesn't appear to be running",
];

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

/// `status --json` 을 실행해 표준 출력을 돌려준다.
pub(super) async fn run_status(
    path: &Path,
    limit: Duration,
    max_output: usize,
) -> Result<Vec<u8>, TailscaleError> {
    run(status_command(path), limit, max_output).await
}

fn status_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .args(["status", "--json"])
        // macOS 의 Tailscale 앱 바이너리는 환경을 보고 GUI 로 뜰지 CLI 로 뜰지 정한다.
        .env("TAILSCALE_BE_CLI", "1")
        .env("TERM", "dumb");
    command
}

async fn run(
    mut command: Command,
    limit: Duration,
    max_output: usize,
) -> Result<Vec<u8>, TailscaleError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let mut child = command.spawn().map_err(spawn_error)?;
    let outcome = tokio::time::timeout(limit, collect(&mut child, max_output)).await;
    match outcome {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) => {
            stop(&mut child).await;
            Err(error)
        }
        Err(_) => {
            stop(&mut child).await;
            Err(TailscaleError::Timeout)
        }
    }
}

fn spawn_error(error: io::Error) -> TailscaleError {
    match error.kind() {
        io::ErrorKind::NotFound => TailscaleError::NotInstalled,
        _ => TailscaleError::Failed(error.to_string()),
    }
}

/// 출력을 끝까지 읽고 종료를 기다린다.
async fn collect(child: &mut Child, max_output: usize) -> Result<Vec<u8>, TailscaleError> {
    let stdout = child.stdout.take().ok_or_else(|| pipe_error("표준 출력"))?;
    let stderr = child.stderr.take().ok_or_else(|| pipe_error("표준 오류"))?;
    // 한쪽 파이프만 읽으면 다른 쪽이 가득 차서 자식이 멈출 수 있다. 둘을 같이 읽는다.
    let (output, error_output) = tokio::try_join!(
        read_limited(stdout, max_output),
        read_and_discard_rest(stderr, MAX_STDERR_BYTES)
    )?;
    let status = child.wait().await.map_err(io_error)?;
    if status.success() {
        Ok(output)
    } else {
        Err(classify_failure(status.code(), &error_output, &output))
    }
}

fn pipe_error(name: &str) -> TailscaleError {
    TailscaleError::Failed(format!("{name}을 열지 못했습니다"))
}

fn io_error(error: io::Error) -> TailscaleError {
    TailscaleError::Failed(error.to_string())
}

/// `max` 바이트까지 읽는다. 더 길면 오류로 끝낸다.
async fn read_limited(
    reader: impl AsyncRead + Unpin,
    max: usize,
) -> Result<Vec<u8>, TailscaleError> {
    let mut buffer = Vec::new();
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    reader
        .take(limit)
        .read_to_end(&mut buffer)
        .await
        .map_err(io_error)?;
    if buffer.len() > max {
        return Err(TailscaleError::Failed(format!(
            "출력이 너무 큽니다({max}바이트 초과)"
        )));
    }
    Ok(buffer)
}

/// 앞의 `keep` 바이트만 남기고 나머지는 읽어서 버린다. 자식이 쓰다가 멈추지 않게 끝까지 읽는다.
async fn read_and_discard_rest(
    mut reader: impl AsyncRead + Unpin,
    keep: usize,
) -> Result<Vec<u8>, TailscaleError> {
    let mut kept = Vec::new();
    let mut chunk = [0_u8; DRAIN_BUFFER_BYTES];
    loop {
        let read = reader.read(&mut chunk).await.map_err(io_error)?;
        if read == 0 {
            return Ok(kept);
        }
        let room = keep.saturating_sub(kept.len());
        kept.extend_from_slice(&chunk[..read.min(room)]);
    }
}

/// 0 이 아닌 종료 코드를 오류로 바꾼다. 데몬이 꺼져 있다는 문구면 `NotRunning`.
fn classify_failure(code: Option<i32>, stderr: &[u8], stdout: &[u8]) -> TailscaleError {
    let message = [stderr, stdout]
        .into_iter()
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_string())
        .find(|text| !text.is_empty())
        .map(|text| text.chars().take(MAX_DETAIL_CHARS).collect::<String>());
    let Some(message) = message else {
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

/// 자식을 죽이고 거둔다. `kill_on_drop` 은 거두기까지 보장하지 않아서 직접 기다린다.
async fn stop(child: &mut Child) {
    if let Err(error) = child.kill().await {
        log::debug!("Tailscale CLI 를 종료하지 못했습니다: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_command_sets_arguments_and_environment() {
        let command = status_command(Path::new("/usr/local/bin/tailscale"));
        let std_command = command.as_std();
        assert_eq!(std_command.get_program(), "/usr/local/bin/tailscale");
        let args: Vec<_> = std_command.get_args().collect();
        assert_eq!(args, ["status", "--json"]);
        let envs: Vec<_> = std_command
            .get_envs()
            .map(|(key, value)| (key.to_os_string(), value.map(|v| v.to_os_string())))
            .collect();
        assert!(envs.contains(&("TAILSCALE_BE_CLI".into(), Some("1".into()))));
        assert!(envs.contains(&("TERM".into(), Some("dumb".into()))));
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
    fn failure_without_output_reports_the_exit_code() {
        assert_eq!(
            classify_failure(Some(2), b"", b"  \n"),
            TailscaleError::Failed("종료 코드 2".to_string())
        );
    }

    #[test]
    fn failure_prefers_stderr_and_truncates_long_messages() {
        assert_eq!(
            classify_failure(Some(1), b"boom\n", b"ignored"),
            TailscaleError::Failed("boom".to_string())
        );
        let long = "x".repeat(MAX_DETAIL_CHARS * 2);
        let TailscaleError::Failed(detail) = classify_failure(Some(1), long.as_bytes(), b"") else {
            panic!("Failed 여야 한다");
        };
        assert_eq!(detail.chars().count(), MAX_DETAIL_CHARS);
    }

    #[test]
    fn daemon_down_message_is_not_running() {
        let stderr = b"failed to connect to local Tailscale service; is Tailscale running?\n";
        assert!(matches!(
            classify_failure(Some(1), stderr, b""),
            TailscaleError::NotRunning(_)
        ));
        let stderr = b"failed to connect to local tailscaled; it doesn't appear to be running";
        assert!(matches!(
            classify_failure(Some(1), stderr, b""),
            TailscaleError::NotRunning(_)
        ));
    }

    #[tokio::test]
    async fn missing_binary_is_not_installed() {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let result = run_status(
            &dir.path().join("no-such-tailscale"),
            CLI_TIMEOUT,
            MAX_OUTPUT_BYTES,
        )
        .await;
        assert_eq!(result, Err(TailscaleError::NotInstalled));
    }

    #[cfg(unix)]
    mod unix {
        use std::time::Instant;

        use super::*;

        const SHORT_LIMIT: Duration = Duration::from_millis(300);
        /// 제한 시간 뒤 자식을 거두는 데 걸려도 되는 여유.
        const STOP_GRACE: Duration = Duration::from_secs(3);

        fn shell(script: &str) -> Command {
            let mut command = Command::new("/bin/sh");
            command.arg("-c").arg(script);
            command
        }

        #[tokio::test]
        async fn returns_stdout_of_a_successful_run() {
            let output = run(
                shell("printf '{\"BackendState\":\"Running\"}'"),
                CLI_TIMEOUT,
                1024,
            )
            .await
            .expect("실행");
            assert_eq!(output, br#"{"BackendState":"Running"}"#);
        }

        #[tokio::test]
        async fn stdin_is_closed_for_the_child() {
            // 표준 입력이 열려 있으면 `cat` 이 끝나지 않아 제한 시간에 걸린다.
            let output = run(shell("cat; printf done"), SHORT_LIMIT, 1024)
                .await
                .expect("실행");
            assert_eq!(output, b"done");
        }

        #[tokio::test]
        async fn non_zero_exit_carries_stderr() {
            let result = run(shell("echo 'bad flag' >&2; exit 3"), CLI_TIMEOUT, 1024).await;
            assert_eq!(result, Err(TailscaleError::Failed("bad flag".to_string())));
        }

        #[tokio::test]
        async fn slow_child_times_out_and_is_stopped() {
            let started = Instant::now();
            let result = run(shell("exec sleep 30"), SHORT_LIMIT, 1024).await;
            assert_eq!(result, Err(TailscaleError::Timeout));
            assert!(started.elapsed() < SHORT_LIMIT + STOP_GRACE);
        }

        #[tokio::test]
        async fn oversized_output_is_rejected_without_waiting_for_the_child() {
            let started = Instant::now();
            let script = "head -c 200000 /dev/zero; exec sleep 30";
            let result = run(shell(script), CLI_TIMEOUT, 1024).await;
            assert!(
                matches!(result, Err(TailscaleError::Failed(_))),
                "{result:?}"
            );
            assert!(started.elapsed() < STOP_GRACE);
        }

        #[tokio::test]
        async fn large_stderr_does_not_block_the_child() {
            let script = "head -c 300000 /dev/zero >&2; printf ok";
            let output = run(shell(script), CLI_TIMEOUT, 1024).await.expect("실행");
            assert_eq!(output, b"ok");
        }

        /// 큰 tailnet 의 상태는 파이프 버퍼(보통 64 KiB)보다 크다.
        /// 종료를 기다리기만 하고 읽지 않으면 자식이 쓰다가 멈춰서 제한 시간에 걸린다.
        #[tokio::test]
        async fn output_larger_than_the_pipe_buffer_is_read_in_full() {
            const OUTPUT_BYTES: usize = 1_000_000;
            let script = format!(
                "head -c {OUTPUT_BYTES} /dev/zero; head -c {OUTPUT_BYTES} /dev/zero >&2; printf end"
            );
            let started = Instant::now();
            let output = run(shell(&script), CLI_TIMEOUT, MAX_OUTPUT_BYTES)
                .await
                .expect("실행");
            assert_eq!(output.len(), OUTPUT_BYTES + "end".len());
            assert!(output.ends_with(b"end"));
            assert!(started.elapsed() < CLI_TIMEOUT);
        }

        #[tokio::test]
        async fn output_of_exactly_the_limit_is_accepted() {
            const LIMIT: usize = 100_000;
            let script = format!("head -c {LIMIT} /dev/zero");
            let output = run(shell(&script), CLI_TIMEOUT, LIMIT).await.expect("실행");
            assert_eq!(output.len(), LIMIT);
        }
    }
}
