//! `tailscale up` 과 `switch` 가 낸 글에서 알게 된 것을, 다시 읽은 상태에 보태는 규칙. 순수 함수만 둔다.
//!
//! 명령의 종료 코드로 결과를 판단하지는 않는다. 결과는 늘 상태를 다시 읽어 정하고, 여기서는
//! 그 상태가 말해 주지 않는 것(로그인이 필요하다, 권한이 없다, 왜 실패했다)만 덧붙인다.

use super::backend;
use super::types::{TailscalePhase, TailscaleStatus};
use crate::process::{ProcessError, ProcessOutput, RunEnd};

/// `up` 이 로그인을 기다리며 멈출 때 표준 오류에 내는 문구(소문자).
const LOGIN_PROMPT_HINT: &str = "to authenticate, visit";
/// `up` 이 기기 승인을 기다리며 멈출 때의 문구(소문자).
const APPROVAL_PROMPT_HINT: &str = "to approve your machine";
/// 확인과 실행 사이에 로그인이 풀렸을 때 `up` 이 내는 문구(소문자).
const FLAGS_REQUIRED_HINT: &str = "requires mentioning all";
/// 이 문구가 보이면 `up` 을 바로 끝낸다. 그대로 두면 끝없이 기다린다.
pub(super) const UP_STOP_ON: [&str; 3] =
    [LOGIN_PROMPT_HINT, APPROVAL_PROMPT_HINT, FLAGS_REQUIRED_HINT];

/// `up` 이 제한 시간에 걸렸는데도 꺼진 채로 남았을 때 설명에 싣는 글.
const UP_TIMEOUT_DETAIL: &str = "Tailscale 이 제한 시간 안에 연결하지 못했습니다";

/// `up` 의 출력에서 읽어 낸 것. 상태를 다시 읽은 결과보다 우선하지는 않고 보탠다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum UpHint {
    None,
    NeedsLogin,
    NeedsApproval,
    AccessDenied(Option<String>),
    /// 그 밖의 이유로 실패했다. 꺼진 채로 남으면 이 설명을 상태에 싣는다.
    /// 싣지 않으면 「연결」을 눌러도 아무 일도 없는 것처럼 보인다.
    Failed(Option<String>),
}

/// `up` 을 실행한 결과에서 알 수 있는 것을 읽는다.
pub(super) fn up_hint(result: &Result<ProcessOutput, ProcessError>) -> UpHint {
    let output = match result {
        Ok(output) => output,
        Err(error) => {
            log::warn!("Tailscale 연결 명령을 실행하지 못했습니다: {error}");
            return UpHint::Failed(Some(error.to_string()));
        }
    };
    let text = output.lowered_text();
    if text.contains(LOGIN_PROMPT_HINT) || text.contains(FLAGS_REQUIRED_HINT) {
        return UpHint::NeedsLogin;
    }
    if text.contains(APPROVAL_PROMPT_HINT) {
        return UpHint::NeedsApproval;
    }
    match output.end {
        // 성공으로 끝났으면 출력에 무슨 글이 있든 실패로 읽지 않는다.
        RunEnd::Exited(Some(0)) => UpHint::None,
        RunEnd::Exited(_) => {
            let detail = output.message().as_deref().and_then(backend::clean_detail);
            if backend::failure_phase(&text) == Some(TailscalePhase::AccessDenied) {
                UpHint::AccessDenied(detail)
            } else {
                UpHint::Failed(detail)
            }
        }
        RunEnd::TimedOut => UpHint::Failed(Some(UP_TIMEOUT_DETAIL.to_string())),
        // 지켜보는 문구는 위에서 모두 읽었다. 여기로 왔다면 왜 멈췄는지 모르는 것이다.
        RunEnd::StoppedOnStderr => UpHint::Failed(None),
    }
}

/// `up` 이 알려 준 것을 다시 읽은 상태에 보탠다. 다시 읽은 상태가 이미 더 분명하면 그대로 둔다.
pub(super) fn apply_up_hint(status: TailscaleStatus, hint: UpHint) -> TailscaleStatus {
    let undecided = matches!(
        status.phase,
        TailscalePhase::Stopped | TailscalePhase::Starting
    );
    match hint {
        UpHint::NeedsLogin if undecided => status.with_phase(TailscalePhase::NeedsLogin),
        UpHint::NeedsApproval if undecided => status.with_phase(TailscalePhase::NeedsApproval),
        UpHint::AccessDenied(detail) if status.phase == TailscalePhase::Stopped => status
            .with_phase(TailscalePhase::AccessDenied)
            .with_detail(detail),
        // 연결됐거나 연결 중이면 지나간 실패는 알릴 필요가 없다.
        UpHint::Failed(detail) if status.phase == TailscalePhase::Stopped => {
            with_failure_detail(status, detail)
        }
        _ => status,
    }
}

/// 명령이 실패했다고 알린 글을 설명에 싣는다. 상태에 이미 설명이 있으면 그대로 둔다.
pub(super) fn with_failure_detail(
    status: TailscaleStatus,
    failure: Option<String>,
) -> TailscaleStatus {
    if status.detail.is_some() || failure.is_none() {
        return status;
    }
    status.with_detail(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::Platform;

    fn ended(end: RunEnd, stdout: &str, stderr: &str) -> Result<ProcessOutput, ProcessError> {
        Ok(ProcessOutput {
            end,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        })
    }

    fn exited(code: i32, stdout: &str, stderr: &str) -> Result<ProcessOutput, ProcessError> {
        ended(RunEnd::Exited(Some(code)), stdout, stderr)
    }

    fn status(phase: TailscalePhase) -> TailscaleStatus {
        TailscaleStatus::unknown(Platform::Macos).with_phase(phase)
    }

    #[test]
    fn prompts_are_read_whether_the_run_was_stopped_or_ended_by_itself() {
        let stopped = ended(
            RunEnd::StoppedOnStderr,
            "",
            "\nTo authenticate, visit:\n\n\thttps://login.tailscale.com/a/abc123\n",
        );
        assert_eq!(up_hint(&stopped), UpHint::NeedsLogin);
        let flags = exited(
            1,
            "",
            "Error: changing settings via 'tailscale up' requires mentioning all\nnon-default flags.\n",
        );
        assert_eq!(up_hint(&flags), UpHint::NeedsLogin);
        let approval = ended(
            RunEnd::StoppedOnStderr,
            "",
            "\nTo approve your machine, visit (as admin):\n\n\thttps://login.tailscale.com/admin\n",
        );
        assert_eq!(up_hint(&approval), UpHint::NeedsApproval);
    }

    #[test]
    fn failures_are_read_only_from_a_failed_run() {
        assert_eq!(up_hint(&exited(0, "", "")), UpHint::None);
        // 성공한 `up` 이 건강 경고에 비슷한 글을 내도 권한 문제로 읽지 않는다.
        let noisy = exited(0, "# Health check: dns: permission denied\n", "");
        assert_eq!(up_hint(&noisy), UpHint::None);
        let denied = exited(
            1,
            "",
            "Access denied: prefs write access denied\n\nUse 'sudo tailscale up' to not require root.\n",
        );
        assert_eq!(
            up_hint(&denied),
            UpHint::AccessDenied(Some("Access denied: prefs write access denied".to_string()))
        );
        assert_eq!(
            up_hint(&exited(1, "", "boom\n")),
            UpHint::Failed(Some("boom".to_string()))
        );
        assert_eq!(up_hint(&exited(1, "", "")), UpHint::Failed(None));
        assert_eq!(
            up_hint(&Err(ProcessError::NotFound)),
            UpHint::Failed(Some(ProcessError::NotFound.to_string()))
        );
    }

    #[test]
    fn timed_out_run_that_changed_nothing_says_so() {
        let hint = up_hint(&ended(RunEnd::TimedOut, "", ""));
        let after = apply_up_hint(status(TailscalePhase::Stopped), hint);
        assert_eq!(after.phase, TailscalePhase::Stopped);
        assert_eq!(after.detail.as_deref(), Some(UP_TIMEOUT_DETAIL));
        assert!(after.can_connect);
    }

    #[test]
    fn past_failure_is_not_shown_once_tailscale_is_connected_or_connecting() {
        for phase in [TailscalePhase::Running, TailscalePhase::Starting] {
            let before = status(phase);
            let hint = UpHint::Failed(Some("boom".to_string()));
            assert_eq!(apply_up_hint(before.clone(), hint), before, "{phase:?}");
        }
    }

    #[test]
    fn prompt_hints_do_not_override_a_clearer_state() {
        let running = status(TailscalePhase::Running);
        assert_eq!(apply_up_hint(running.clone(), UpHint::NeedsLogin), running);
        let stopped = apply_up_hint(status(TailscalePhase::Stopped), UpHint::NeedsLogin);
        assert_eq!(stopped.phase, TailscalePhase::NeedsLogin);
        assert!(!stopped.can_connect);
        let approval = apply_up_hint(status(TailscalePhase::Starting), UpHint::NeedsApproval);
        assert_eq!(approval.phase, TailscalePhase::NeedsApproval);
    }

    #[test]
    fn failure_detail_does_not_replace_an_existing_one() {
        let described = status(TailscalePhase::Stopped).with_detail(Some("first".to_string()));
        let kept = with_failure_detail(described.clone(), Some("second".to_string()));
        assert_eq!(kept, described);
        let untouched = with_failure_detail(status(TailscalePhase::Stopped), None);
        assert_eq!(untouched.detail, None);
    }
}
