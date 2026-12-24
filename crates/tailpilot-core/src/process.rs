//! 다른 프로그램을 실행하는 창구.
//!
//! Tailscale CLI, TailRemote 호스트, OS 도구(`open`, `reg.exe`, `sc.exe`, `tasklist.exe`)를
//! 모두 [`ProcessRunner`] 를 거쳐 실행한다. 시스템 상태를 바꾸는 명령(`tailscale up`,
//! `tailscale switch <id>`, 호스트 `start`)은 테스트에서 가짜 실행기로 바꿔 끼운다.

use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};

/// 설명용으로 남겨 두는 표준 오류의 최대 크기.
const MAX_STDERR_BYTES: usize = 64 * 1024;
/// 설명에 싣는 최대 글자 수.
pub(crate) const MAX_DETAIL_CHARS: usize = 300;
/// 출력을 읽어서 버릴 때 쓰는 버퍼 크기.
const DRAIN_BUFFER_BYTES: usize = 8 * 1024;
/// Windows 에서 콘솔 창을 띄우지 않는 프로세스 생성 플래그.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 실행할 명령 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandSpec {
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) envs: Vec<(&'static str, &'static str)>,
}

impl CommandSpec {
    pub(crate) fn new(program: impl Into<PathBuf>, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_string()).collect(),
            envs: Vec::new(),
        }
    }

    /// 환경 변수를 하나 더한 명령을 돌려준다.
    pub(crate) fn with_env(mut self, key: &'static str, value: &'static str) -> Self {
        self.envs.push((key, value));
        self
    }
}

/// 표준 출력을 다루는 방법.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StdoutMode {
    /// 이 크기까지 받는다. 넘으면 실행을 오류로 끝낸다.
    Keep(usize),
    /// 읽어서 버린다. 출력에 비밀값이 섞일 수 있는 명령에 쓴다.
    Discard,
}

/// 실행 한 번의 한도.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RunLimits {
    /// 이 시간을 넘기면 프로세스를 끝낸다.
    pub(crate) limit: Duration,
    pub(crate) stdout: StdoutMode,
    /// 표준 오류에 이 문구(소문자) 중 하나가 보이면 바로 프로세스를 끝낸다.
    pub(crate) stop_on_stderr: &'static [&'static str],
}

/// 실행이 끝난 방식.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunEnd {
    /// 스스로 끝났다. 신호로 끝났으면 종료 코드가 없다.
    Exited(Option<i32>),
    /// 제한 시간을 넘겨서 끝냈다.
    TimedOut,
    /// 표준 오류에 지켜보던 문구가 나와서 끝냈다.
    StoppedOnStderr,
}

/// 실행 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProcessOutput {
    pub(crate) end: RunEnd,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

impl ProcessOutput {
    /// 종료 코드 0 으로 스스로 끝났는가.
    pub(crate) fn succeeded(&self) -> bool {
        self.end == RunEnd::Exited(Some(0))
    }

    /// 스스로 끝났을 때의 종료 코드.
    pub(crate) fn exit_code(&self) -> Option<i32> {
        match self.end {
            RunEnd::Exited(code) => code,
            RunEnd::TimedOut | RunEnd::StoppedOnStderr => None,
        }
    }

    /// 표준 오류와 표준 출력을 이어 소문자로 바꾼 글. 정해진 문구를 찾을 때 쓴다.
    pub(crate) fn lowered_text(&self) -> String {
        let mut text = String::from_utf8_lossy(&self.stderr).to_ascii_lowercase();
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(&self.stdout).to_ascii_lowercase());
        text
    }

    /// 설명으로 쓸 글: 표준 오류, 비어 있으면 표준 출력의 앞부분.
    pub(crate) fn message(&self) -> Option<String> {
        [&self.stderr, &self.stdout]
            .into_iter()
            .map(|bytes| String::from_utf8_lossy(bytes).trim().to_string())
            .find(|text| !text.is_empty())
            .map(|text| text.chars().take(MAX_DETAIL_CHARS).collect())
    }
}

/// 실행하지 못한 이유.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ProcessError {
    #[error("실행 파일을 찾지 못했습니다")]
    NotFound,
    #[error("{0}")]
    Failed(String),
}

/// 프로그램 실행기. 실제 구현은 [`SystemRunner`] 하나이고, 테스트는 가짜를 쓴다.
pub(crate) trait ProcessRunner: Send + Sync {
    /// 실행하고 끝날 때까지 기다린다. 한도를 넘기면 프로세스를 끝내고 그 사실을 결과에 담는다.
    fn run(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> impl Future<Output = Result<ProcessOutput, ProcessError>> + Send;

    /// 띄우기만 하고 기다리지 않는다(창이 있는 앱용). tokio 런타임 안에서 불러야 한다.
    fn launch(&self, spec: &CommandSpec) -> Result<(), ProcessError>;
}

/// 운영체제에 실제로 프로세스를 만드는 실행기.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SystemRunner;

impl ProcessRunner for SystemRunner {
    async fn run(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> Result<ProcessOutput, ProcessError> {
        let mut command = build_command(spec);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(spawn_error)?;
        let collected = tokio::time::timeout(limits.limit, collect(&mut child, limits)).await;
        let (end, stderr) = match collected {
            Ok(Ok(Collected::Finished(output))) => return Ok(output),
            Ok(Ok(Collected::Matched(stderr))) => (RunEnd::StoppedOnStderr, stderr),
            Ok(Err(error)) => {
                stop(&mut child).await;
                return Err(error);
            }
            Err(_) => (RunEnd::TimedOut, Vec::new()),
        };
        stop(&mut child).await;
        Ok(ProcessOutput {
            end,
            stdout: Vec::new(),
            stderr,
        })
    }

    fn launch(&self, spec: &CommandSpec) -> Result<(), ProcessError> {
        let mut command = build_command(spec);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // `kill_on_drop` 을 켜지 않았으므로 자식 핸들을 버려도 프로세스는 계속 돈다.
        command.spawn().map(drop).map_err(spawn_error)
    }
}

fn build_command(spec: &CommandSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
    for (key, value) in &spec.envs {
        command.env(key, value);
    }
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn spawn_error(error: io::Error) -> ProcessError {
    match error.kind() {
        io::ErrorKind::NotFound => ProcessError::NotFound,
        _ => ProcessError::Failed(error.to_string()),
    }
}

fn io_error(error: io::Error) -> ProcessError {
    ProcessError::Failed(error.to_string())
}

fn pipe_error(name: &str) -> ProcessError {
    ProcessError::Failed(format!("{name}을 열지 못했습니다"))
}

/// 출력 읽기가 끝난 방식.
enum Collected {
    Finished(ProcessOutput),
    /// 표준 오류에 지켜보던 문구가 나왔다. 그때까지의 표준 오류를 담는다.
    Matched(Vec<u8>),
}

/// 출력 읽기를 도중에 멈춘 이유.
enum Interrupt {
    Matched(Vec<u8>),
    Failed(ProcessError),
}

/// 출력을 끝까지 읽고 종료를 기다린다.
async fn collect(child: &mut Child, limits: &RunLimits) -> Result<Collected, ProcessError> {
    let stdout = child.stdout.take().ok_or_else(|| pipe_error("표준 출력"))?;
    let stderr = child.stderr.take().ok_or_else(|| pipe_error("표준 오류"))?;
    // 한쪽 파이프만 읽으면 다른 쪽이 가득 차서 자식이 멈출 수 있다. 둘을 같이 읽는다.
    let read = tokio::try_join!(
        async {
            read_stdout(stdout, limits.stdout)
                .await
                .map_err(Interrupt::Failed)
        },
        watch_stderr(stderr, limits.stop_on_stderr),
    );
    let (stdout, stderr) = match read {
        Ok(pair) => pair,
        Err(Interrupt::Matched(stderr)) => return Ok(Collected::Matched(stderr)),
        Err(Interrupt::Failed(error)) => return Err(error),
    };
    let status = child.wait().await.map_err(io_error)?;
    Ok(Collected::Finished(ProcessOutput {
        end: RunEnd::Exited(status.code()),
        stdout,
        stderr,
    }))
}

async fn read_stdout(
    reader: impl AsyncRead + Unpin,
    mode: StdoutMode,
) -> Result<Vec<u8>, ProcessError> {
    match mode {
        StdoutMode::Keep(max) => read_limited(reader, max).await,
        StdoutMode::Discard => discard(reader).await.map(|()| Vec::new()),
    }
}

/// `max` 바이트까지 읽는다. 더 길면 오류로 끝낸다.
async fn read_limited(reader: impl AsyncRead + Unpin, max: usize) -> Result<Vec<u8>, ProcessError> {
    let mut buffer = Vec::new();
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    reader
        .take(limit)
        .read_to_end(&mut buffer)
        .await
        .map_err(io_error)?;
    if buffer.len() > max {
        return Err(ProcessError::Failed(format!(
            "출력이 너무 큽니다({max}바이트 초과)"
        )));
    }
    Ok(buffer)
}

/// 끝까지 읽어서 버린다. 자식이 쓰다가 멈추지 않게 하려는 것이다.
async fn discard(mut reader: impl AsyncRead + Unpin) -> Result<(), ProcessError> {
    let mut chunk = [0_u8; DRAIN_BUFFER_BYTES];
    while reader.read(&mut chunk).await.map_err(io_error)? > 0 {}
    Ok(())
}

/// 표준 오류를 끝까지 읽되 앞의 [`MAX_STDERR_BYTES`] 만 남긴다.
/// 남긴 부분에 `stop_on` 문구가 보이면 바로 멈춘다.
async fn watch_stderr(
    mut reader: impl AsyncRead + Unpin,
    stop_on: &[&str],
) -> Result<Vec<u8>, Interrupt> {
    let mut kept = Vec::new();
    let mut chunk = [0_u8; DRAIN_BUFFER_BYTES];
    loop {
        let read = reader
            .read(&mut chunk)
            .await
            .map_err(|error| Interrupt::Failed(io_error(error)))?;
        if read == 0 {
            return Ok(kept);
        }
        let room = MAX_STDERR_BYTES.saturating_sub(kept.len());
        kept.extend_from_slice(&chunk[..read.min(room)]);
        // 문구가 읽기 단위 사이에 걸칠 수 있어서 남긴 부분 전체에서 찾는다.
        if room > 0 && contains_any(&kept, stop_on) {
            return Err(Interrupt::Matched(kept));
        }
    }
}

fn contains_any(bytes: &[u8], needles: &[&str]) -> bool {
    if needles.is_empty() {
        return false;
    }
    let lowered = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    needles.iter().any(|needle| lowered.contains(needle))
}

/// 자식을 죽이고 거둔다. `kill_on_drop` 은 거두기까지 보장하지 않아서 직접 기다린다.
async fn stop(child: &mut Child) {
    if let Err(error) = child.kill().await {
        log::debug!("프로세스를 종료하지 못했습니다: {error}");
    }
}

#[cfg(test)]
mod tests;
