//! `process.rs` 의 테스트. 실제 프로세스는 `/bin/sh` 로 만든 무해한 것만 쓴다.

use super::*;

const KEEP_SMALL: StdoutMode = StdoutMode::Keep(1024);
const LONG_LIMIT: Duration = Duration::from_secs(8);

fn limits(limit: Duration, stdout: StdoutMode) -> RunLimits {
    RunLimits {
        limit,
        stdout,
        stop_on_stderr: &[],
    }
}

fn output(end: RunEnd, stdout: &str, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        end,
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

#[test]
fn command_spec_keeps_arguments_and_environment() {
    let spec = CommandSpec::new("/usr/bin/tool", &["one", "two words"]).with_env("KEY", "value");
    assert_eq!(spec.program, PathBuf::from("/usr/bin/tool"));
    assert_eq!(spec.args, ["one", "two words"]);
    assert_eq!(spec.envs, [("KEY", "value")]);
}

#[test]
fn only_exit_code_zero_counts_as_success() {
    assert!(output(RunEnd::Exited(Some(0)), "", "").succeeded());
    assert!(!output(RunEnd::Exited(Some(1)), "", "").succeeded());
    assert!(!output(RunEnd::Exited(None), "", "").succeeded());
    assert!(!output(RunEnd::TimedOut, "", "").succeeded());
    assert_eq!(output(RunEnd::Exited(Some(2)), "", "").exit_code(), Some(2));
    assert_eq!(output(RunEnd::StoppedOnStderr, "", "").exit_code(), None);
}

#[test]
fn message_prefers_stderr_and_is_truncated() {
    let both = output(RunEnd::Exited(Some(1)), "ignored", " boom \n");
    assert_eq!(both.message().as_deref(), Some("boom"));
    let stdout_only = output(RunEnd::Exited(Some(1)), "from stdout", "  \n");
    assert_eq!(stdout_only.message().as_deref(), Some("from stdout"));
    assert_eq!(output(RunEnd::Exited(Some(1)), "", "").message(), None);
    let long = output(
        RunEnd::Exited(Some(1)),
        "",
        &"x".repeat(MAX_DETAIL_CHARS * 2),
    );
    assert_eq!(
        long.message().expect("설명").chars().count(),
        MAX_DETAIL_CHARS
    );
}

#[test]
fn lowered_text_joins_both_streams() {
    let text = output(RunEnd::Exited(Some(1)), "On STDOUT", "Access Denied").lowered_text();
    assert!(text.contains("access denied"));
    assert!(text.contains("on stdout"));
}

#[tokio::test]
async fn missing_program_is_not_found() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let spec = CommandSpec::new(dir.path().join("no-such-program"), &[]);
    let result = SystemRunner
        .run(&spec, &limits(LONG_LIMIT, KEEP_SMALL))
        .await;
    assert_eq!(result, Err(ProcessError::NotFound));
    assert_eq!(SystemRunner.launch(&spec), Err(ProcessError::NotFound));
}

#[cfg(unix)]
mod unix {
    use std::time::Instant;

    use super::*;

    const SHORT_LIMIT: Duration = Duration::from_millis(300);
    /// 프로세스를 끝내고 거두는 데 걸려도 되는 여유.
    const STOP_GRACE: Duration = Duration::from_secs(3);

    fn shell(script: &str) -> CommandSpec {
        CommandSpec::new("/bin/sh", &["-c", script])
    }

    async fn run(script: &str, limit: Duration, stdout: StdoutMode) -> ProcessOutput {
        SystemRunner
            .run(&shell(script), &limits(limit, stdout))
            .await
            .expect("실행")
    }

    #[tokio::test]
    async fn returns_both_streams_and_the_exit_code() {
        let output = run("printf out; printf err >&2; exit 3", LONG_LIMIT, KEEP_SMALL).await;
        assert_eq!(output.end, RunEnd::Exited(Some(3)));
        assert_eq!(output.stdout, b"out");
        assert_eq!(output.stderr, b"err");
    }

    #[tokio::test]
    async fn environment_reaches_the_child() {
        let spec = shell("printf \"$TAILPILOT_TEST_VALUE\"").with_env("TAILPILOT_TEST_VALUE", "42");
        let output = SystemRunner
            .run(&spec, &limits(LONG_LIMIT, KEEP_SMALL))
            .await
            .expect("실행");
        assert_eq!(output.stdout, b"42");
    }

    #[tokio::test]
    async fn stdin_is_closed_for_the_child() {
        // 표준 입력이 열려 있으면 `cat` 이 끝나지 않아 제한 시간에 걸린다.
        let output = run("cat; printf done", SHORT_LIMIT, KEEP_SMALL).await;
        assert_eq!(output.stdout, b"done");
    }

    #[tokio::test]
    async fn slow_child_times_out_and_is_stopped() {
        let started = Instant::now();
        let output = run("exec sleep 30", SHORT_LIMIT, KEEP_SMALL).await;
        assert_eq!(output.end, RunEnd::TimedOut);
        assert!(started.elapsed() < SHORT_LIMIT + STOP_GRACE);
    }

    #[tokio::test]
    async fn oversized_output_is_rejected_without_waiting_for_the_child() {
        let started = Instant::now();
        let script = "head -c 200000 /dev/zero; exec sleep 30";
        let result = SystemRunner
            .run(&shell(script), &limits(LONG_LIMIT, KEEP_SMALL))
            .await;
        assert!(matches!(result, Err(ProcessError::Failed(_))), "{result:?}");
        assert!(started.elapsed() < STOP_GRACE);
    }

    #[tokio::test]
    async fn output_of_exactly_the_limit_is_accepted() {
        const LIMIT: usize = 100_000;
        let script = format!("head -c {LIMIT} /dev/zero");
        let output = run(&script, LONG_LIMIT, StdoutMode::Keep(LIMIT)).await;
        assert_eq!(output.stdout.len(), LIMIT);
    }

    /// 큰 tailnet 의 상태는 파이프 버퍼(보통 64 KiB)보다 크다.
    /// 종료를 기다리기만 하고 읽지 않으면 자식이 쓰다가 멈춰서 제한 시간에 걸린다.
    #[tokio::test]
    async fn output_larger_than_the_pipe_buffer_is_read_in_full() {
        const OUTPUT_BYTES: usize = 1_000_000;
        let script = format!(
            "head -c {OUTPUT_BYTES} /dev/zero; head -c {OUTPUT_BYTES} /dev/zero >&2; printf end"
        );
        let output = run(&script, LONG_LIMIT, StdoutMode::Keep(4 * 1024 * 1024)).await;
        assert_eq!(output.end, RunEnd::Exited(Some(0)));
        assert_eq!(output.stdout.len(), OUTPUT_BYTES + "end".len());
        assert!(output.stdout.ends_with(b"end"));
        assert_eq!(output.stderr.len(), MAX_STDERR_BYTES);
    }

    #[tokio::test]
    async fn discard_mode_drops_stdout_of_any_size() {
        let script = "head -c 500000 /dev/zero; printf problem >&2; exit 1";
        let output = run(script, LONG_LIMIT, StdoutMode::Discard).await;
        assert_eq!(output.end, RunEnd::Exited(Some(1)));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, b"problem");
    }

    #[tokio::test]
    async fn watched_stderr_phrase_stops_the_child_at_once() {
        let started = Instant::now();
        let limits = RunLimits {
            limit: LONG_LIMIT,
            stdout: KEEP_SMALL,
            stop_on_stderr: &["to authenticate, visit"],
        };
        let script = "printf 'To authenticate, visit:\\n' >&2; exec sleep 30";
        let output = SystemRunner
            .run(&shell(script), &limits)
            .await
            .expect("실행");
        assert_eq!(output.end, RunEnd::StoppedOnStderr);
        assert!(output.lowered_text().contains("to authenticate, visit"));
        assert!(started.elapsed() < STOP_GRACE);
    }

    #[tokio::test]
    async fn unwatched_stderr_does_not_stop_the_child() {
        let limits = RunLimits {
            limit: LONG_LIMIT,
            stdout: KEEP_SMALL,
            stop_on_stderr: &["to authenticate, visit"],
        };
        let script = "printf 'some warning\\n' >&2; printf ok";
        let output = SystemRunner
            .run(&shell(script), &limits)
            .await
            .expect("실행");
        assert_eq!(output.end, RunEnd::Exited(Some(0)));
        assert_eq!(output.stdout, b"ok");
    }

    #[tokio::test]
    async fn launch_returns_without_waiting() {
        let started = Instant::now();
        SystemRunner.launch(&shell("sleep 2")).expect("띄우기");
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
