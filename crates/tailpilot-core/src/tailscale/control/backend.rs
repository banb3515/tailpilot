//! `tailscale status --json` 한 번의 결과를 단계로 바꾼다. 순수 함수만 둔다.
//!
//! CLI 가 0 으로 끝나도 연결됐다는 뜻이 아니다. 단계는 `BackendState` 로 정하고,
//! CLI 가 실패했을 때는 표준 오류 문구로 이유를 가린다.

use serde_json::Value;

use super::types::TailscalePhase;
use crate::lenient::string_field;
use crate::process::{MAX_DETAIL_CHARS, ProcessError, ProcessOutput, RunEnd};
use crate::tailscale::cli::NOT_RUNNING_HINTS;

/// macOS 의 Tailscale 앱 바이너리가 CLI 로 뜨지 못했을 때의 문구(소문자).
const CLI_START_FAILED_HINT: &str = "the tailscale cli failed to start";
/// 이 사용자에게 권한이 없을 때의 문구(소문자).
const ACCESS_DENIED_HINTS: [&str; 2] = ["access denied", "permission denied"];
/// Windows 에서 다른 사용자가 쓰는 중일 때의 문구(소문자).
const IN_USE_HINTS: [&str; 2] = ["already in use", "running in server mode"];
/// 설명에서 빼는 줄의 표시. CLI 가 권하는 `sudo tailscale …` 은 우리 화면에서 쓸모가 없다.
const SUDO_HINT: &str = "sudo";
/// 받아들이는 로그인 주소의 앞부분.
const HTTPS_PREFIX: &str = "https://";
/// 받아들이는 로그인 주소의 최대 길이.
const MAX_AUTH_URL_CHARS: usize = 2048;

/// 백엔드가 알려 준 내용.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct BackendInfo {
    /// `BackendState`. 없으면 `None`.
    pub(super) state: Option<String>,
    /// `AuthURL`. 비어 있지 않은 https 주소일 때만.
    pub(super) auth_url: Option<String>,
    /// `CurrentTailnet.Name`.
    pub(super) tailnet: Option<String>,
}

/// 상태를 읽은 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BackendReading {
    /// 백엔드가 답했다.
    Answered(BackendInfo),
    /// 읽지 못했다.
    Failed {
        phase: TailscalePhase,
        detail: Option<String>,
    },
}

impl BackendReading {
    pub(super) fn phase(&self) -> TailscalePhase {
        match self {
            Self::Answered(info) => phase_of_state(info.state.as_deref()),
            Self::Failed { phase, .. } => *phase,
        }
    }
}

/// CLI 실행 결과를 해석한다.
pub(super) fn read(result: Result<ProcessOutput, ProcessError>) -> BackendReading {
    let output = match result {
        Ok(output) => output,
        Err(ProcessError::NotFound) => return failed(TailscalePhase::NotInstalled, None),
        Err(ProcessError::Failed(reason)) => return failed(TailscalePhase::Error, Some(reason)),
    };
    match output.end {
        RunEnd::Exited(Some(0)) => match parse_backend(&output.stdout) {
            Some(info) => BackendReading::Answered(info),
            None => failed(
                TailscalePhase::Error,
                Some("Tailscale 상태를 해석하지 못했습니다".to_string()),
            ),
        },
        RunEnd::Exited(_) => failure_from_output(&output),
        RunEnd::TimedOut | RunEnd::StoppedOnStderr => failed(
            TailscalePhase::Error,
            Some("Tailscale 이 제한 시간 안에 응답하지 않았습니다".to_string()),
        ),
    }
}

fn failed(phase: TailscalePhase, detail: Option<String>) -> BackendReading {
    BackendReading::Failed { phase, detail }
}

/// 실패한 CLI 의 출력에서 이유를 가린다. 어느 문구에도 맞지 않으면 `error`.
pub(super) fn failure_from_output(output: &ProcessOutput) -> BackendReading {
    let phase = failure_phase(&output.lowered_text()).unwrap_or(TailscalePhase::Error);
    failed(phase, output.message().as_deref().and_then(clean_detail))
}

/// 소문자로 바꾼 CLI 출력에서 실패 이유를 찾는다.
pub(super) fn failure_phase(lowered: &str) -> Option<TailscalePhase> {
    let has = |hints: &[&str]| hints.iter().any(|hint| lowered.contains(hint));
    if has(&IN_USE_HINTS) {
        Some(TailscalePhase::InUseOtherUser)
    } else if has(&ACCESS_DENIED_HINTS) {
        Some(TailscalePhase::AccessDenied)
    } else if has(&NOT_RUNNING_HINTS) || lowered.contains(CLI_START_FAILED_HINT) {
        Some(TailscalePhase::Unreachable)
    } else {
        None
    }
}

/// `BackendState` 를 단계로 바꾼다. 모르는 값과 없는 값은 `starting` 이다.
pub(super) fn phase_of_state(state: Option<&str>) -> TailscalePhase {
    match state {
        Some("Running") => TailscalePhase::Running,
        Some("Stopped") => TailscalePhase::Stopped,
        Some("NeedsLogin") => TailscalePhase::NeedsLogin,
        Some("NeedsMachineAuth") => TailscalePhase::NeedsApproval,
        Some("InUseOtherUser") => TailscalePhase::InUseOtherUser,
        // `Starting`, `NoState`, 그리고 앞으로 생길 수 있는 값.
        _ => TailscalePhase::Starting,
    }
}

/// `status --json` 의 출력에서 필요한 값만 꺼낸다. 객체가 아니면 `None`.
pub(super) fn parse_backend(json: &[u8]) -> Option<BackendInfo> {
    let root: Value = serde_json::from_slice(json).ok()?;
    if !root.is_object() {
        return None;
    }
    Some(BackendInfo {
        state: string_field(&root, "BackendState"),
        auth_url: string_field(&root, "AuthURL").filter(|url| is_https_url(url)),
        tailnet: root
            .get("CurrentTailnet")
            .and_then(|tailnet| string_field(tailnet, "Name")),
    })
}

fn is_https_url(url: &str) -> bool {
    url.starts_with(HTTPS_PREFIX)
        && url.len() > HTTPS_PREFIX.len()
        && url.chars().count() <= MAX_AUTH_URL_CHARS
        && !url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

/// CLI 가 낸 글을 화면의 「자세히」에 실을 모양으로 다듬는다. `sudo` 를 권하는 줄은 뺀다.
pub(super) fn clean_detail(message: &str) -> Option<String> {
    let kept: Vec<&str> = message
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.to_ascii_lowercase().contains(SUDO_HINT))
        .collect();
    let joined: String = kept.join("\n").chars().take(MAX_DETAIL_CHARS).collect();
    (!joined.is_empty()).then_some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exited(code: i32, stdout: &str, stderr: &str) -> Result<ProcessOutput, ProcessError> {
        Ok(ProcessOutput {
            end: RunEnd::Exited(Some(code)),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        })
    }

    fn failed_phase(stderr: &str) -> TailscalePhase {
        read(exited(1, "", stderr)).phase()
    }

    #[test]
    fn backend_states_map_to_phases() {
        let cases = [
            ("Running", TailscalePhase::Running),
            ("Stopped", TailscalePhase::Stopped),
            ("NeedsLogin", TailscalePhase::NeedsLogin),
            ("NeedsMachineAuth", TailscalePhase::NeedsApproval),
            ("InUseOtherUser", TailscalePhase::InUseOtherUser),
            ("Starting", TailscalePhase::Starting),
            ("NoState", TailscalePhase::Starting),
            ("SomethingNew", TailscalePhase::Starting),
        ];
        for (state, phase) in cases {
            assert_eq!(phase_of_state(Some(state)), phase, "{state}");
        }
        assert_eq!(phase_of_state(None), TailscalePhase::Starting);
    }

    #[test]
    fn exit_code_zero_is_judged_by_the_backend_state() {
        let json =
            r#"{"BackendState":"Stopped","AuthURL":"","CurrentTailnet":{"Name":"example.com"}}"#;
        let reading = read(exited(0, json, ""));
        assert_eq!(reading.phase(), TailscalePhase::Stopped);
        assert_eq!(
            reading,
            BackendReading::Answered(BackendInfo {
                state: Some("Stopped".to_string()),
                auth_url: None,
                tailnet: Some("example.com".to_string()),
            })
        );
    }

    #[test]
    fn auth_url_must_be_a_plain_https_address() {
        let url_of = |raw: &str| {
            let json = serde_json::json!({ "BackendState": "NeedsLogin", "AuthURL": raw });
            parse_backend(json.to_string().as_bytes())
                .expect("해석")
                .auth_url
        };
        assert_eq!(
            url_of("https://login.tailscale.com/a/abc123").as_deref(),
            Some("https://login.tailscale.com/a/abc123")
        );
        assert_eq!(url_of(""), None);
        assert_eq!(url_of("https://"), None);
        assert_eq!(url_of("http://login.tailscale.com/a/abc123"), None);
        assert_eq!(url_of("javascript:alert(1)"), None);
        assert_eq!(url_of("https://login.tailscale.com/a b"), None);
        assert_eq!(url_of(&format!("https://x/{}", "a".repeat(3000))), None);
    }

    #[test]
    fn missing_fields_are_tolerated() {
        assert_eq!(parse_backend(b"{}"), Some(BackendInfo::default()));
        let info = parse_backend(br#"{"BackendState":5,"CurrentTailnet":null}"#).expect("해석");
        assert_eq!(info, BackendInfo::default());
    }

    #[test]
    fn output_that_is_not_a_json_object_is_an_error() {
        for stdout in ["", "not json", "[]", "\"Running\""] {
            let reading = read(exited(0, stdout, ""));
            assert_eq!(reading.phase(), TailscalePhase::Error, "{stdout}");
        }
    }

    #[test]
    fn unreachable_messages_of_every_platform_are_recognized() {
        for stderr in [
            "failed to connect to local Tailscale service; is Tailscale running?",
            "failed to connect to local tailscaled process; is the Tailscale service running?",
            "failed to connect to local tailscaled; it doesn't appear to be running (sudo systemctl start tailscaled ?)",
            "2026/12/25 10:00:00 Failed to connect to local Tailscale daemon for /localapi/v0/profiles/current; not running?",
            "The Tailscale CLI failed to start: Failed to load preferences.",
        ] {
            assert_eq!(
                failed_phase(stderr),
                TailscalePhase::Unreachable,
                "{stderr}"
            );
        }
    }

    #[test]
    fn access_denied_messages_are_recognized() {
        for stderr in [
            "Access denied: profiles access denied\n\nUse 'sudo tailscale switch --list', or 'tailscale up --operator=$USER' to not require root.",
            "The Tailscale CLI failed to start: Permission denied: the Tailscale CLI is only available to users in the \"admin\" group.",
        ] {
            assert_eq!(
                failed_phase(stderr),
                TailscalePhase::AccessDenied,
                "{stderr}"
            );
        }
    }

    #[test]
    fn another_windows_user_is_recognized() {
        for stderr in [
            "Tailscale already in use by OTHER\\user, pid 1234",
            "Tailscale running in server mode (\"OTHER\\user\"); connection from \"ME\\user\" not allowed",
        ] {
            assert_eq!(
                failed_phase(stderr),
                TailscalePhase::InUseOtherUser,
                "{stderr}"
            );
        }
    }

    #[test]
    fn unknown_failures_are_errors_with_the_cli_text() {
        let reading = read(exited(1, "", "something unexpected\n"));
        assert_eq!(
            reading,
            BackendReading::Failed {
                phase: TailscalePhase::Error,
                detail: Some("something unexpected".to_string()),
            }
        );
    }

    #[test]
    fn runner_failures_are_mapped() {
        assert_eq!(
            read(Err(ProcessError::NotFound)).phase(),
            TailscalePhase::NotInstalled
        );
        assert_eq!(
            read(Err(ProcessError::Failed("boom".to_string()))),
            BackendReading::Failed {
                phase: TailscalePhase::Error,
                detail: Some("boom".to_string()),
            }
        );
        let timed_out = Ok(ProcessOutput {
            end: RunEnd::TimedOut,
            stdout: Vec::new(),
            stderr: Vec::new(),
        });
        assert_eq!(read(timed_out).phase(), TailscalePhase::Error);
    }

    #[test]
    fn detail_drops_the_sudo_hint_and_blank_lines() {
        let message = "Access denied: profiles access denied\n\nUse 'sudo tailscale switch --list' to not require root.";
        assert_eq!(
            clean_detail(message).as_deref(),
            Some("Access denied: profiles access denied")
        );
        assert_eq!(clean_detail("  \n "), None);
        assert_eq!(clean_detail("sudo tailscale up"), None);
        let long = "x".repeat(MAX_DETAIL_CHARS * 2);
        assert_eq!(
            clean_detail(&long).expect("설명").chars().count(),
            MAX_DETAIL_CHARS
        );
    }
}
