//! 트레이 앱이 꺼져 있을 때의 규칙(순수 함수): 지금 CLI 를 실행해도 되는가, 그동안 무엇을 내주는가.

use std::time::Duration;

use crate::platform::Platform;
use crate::tailscale::TailscaleError;
use crate::tailscale::control::{TailscalePhase, TailscaleStatus};

/// 트레이 앱이 꺼져 있고 연결돼 있지 않을 때 Tailscale CLI 를 실행하는 최소 간격.
pub const TRAY_CLOSED_READ_INTERVAL: Duration = Duration::from_secs(60);
/// 그동안 내주는 상태와 탐색 결과에 싣는 설명.
const TRAY_CLOSED_DETAIL: &str = "Tailscale 트레이 앱이 떠 있지 않습니다";

/// 주기적인 읽기를 어떻게 할지.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollDecision {
    /// Tailscale CLI 를 실행해 새로 읽는다.
    ReadCli,
    /// CLI 를 실행하지 않고 마지막으로 안 것을 내준다.
    ServeLast,
}

/// 주기적인 읽기가 지금 Tailscale CLI 를 실행해도 되는지 정한다.
///
/// - `tray_running`: Windows 트레이 앱이 떠 있는가. 해당 없거나 알 수 없으면 `None`.
/// - `backend_running`: 마지막 CLI 읽기가 「연결됨」을 알렸는가.
/// - `since_cli_read`: 마지막으로 CLI 를 실행한 뒤 지난 시간. 실행한 적이 없으면 `None`.
///
/// 읽기를 아끼는 것은 트레이 앱이 꺼져 있는 것이 확실하고 연결돼 있지도 않을 때뿐이다.
/// 연결돼 있으면(무인 모드) 프로필이 내려가지 않으므로 평소처럼 읽는다.
pub fn poll_decision(
    tray_running: Option<bool>,
    backend_running: bool,
    since_cli_read: Option<Duration>,
) -> PollDecision {
    let limited = tray_running == Some(false) && !backend_running;
    match since_cli_read {
        Some(elapsed) if limited && elapsed < TRAY_CLOSED_READ_INTERVAL => PollDecision::ServeLast,
        _ => PollDecision::ReadCli,
    }
}

/// 트레이 앱이 꺼져 있고 연결돼 있지 않을 때 화면에 내는 상태. `last` 는 마지막으로 읽은 상태다.
///
/// 단계는 `unreachable`, 할 수 있는 일은 「Tailscale 열기」 하나다. 트레이 앱이 없으면 백엔드가
/// 프로필을 내려놓아서, CLI 가 본 `starting`·`needsLogin`·`stopped` 는 사용자의 실제 상태가 아니다.
/// 다른 사용자가 쓰는 중이거나 권한이 없다는 상태는 그대로 둔다. 그쪽이 더 정확하고 버튼도 같다.
pub fn tray_closed_status(last: Option<TailscaleStatus>) -> TailscaleStatus {
    let open_tailscale = TailscaleStatus {
        phase: TailscalePhase::Unreachable,
        detail: Some(TRAY_CLOSED_DETAIL.to_string()),
        installed: true,
        can_open_app: true,
        ..TailscaleStatus::unknown(Platform::Windows)
    };
    match last {
        None => open_tailscale,
        Some(status) if !status.installed || keeps_its_own_guidance(&status) => status,
        Some(status) => TailscaleStatus {
            detail: status.detail.or(open_tailscale.detail),
            ..open_tailscale
        },
    }
}

fn keeps_its_own_guidance(status: &TailscaleStatus) -> bool {
    let specific = matches!(
        status.phase,
        TailscalePhase::InUseOtherUser | TailscalePhase::AccessDenied
    );
    specific && status.can_open_app
}

/// 트레이 앱이 꺼져 있고 연결돼 있지 않을 때 탐색에 내주는 답. 이유가 무엇이든 「실행 중이 아님」이다.
///
/// 화면의 상태 줄([`tray_closed_status`])과 같은 말을 하게 하려는 것이다.
pub(super) fn tray_closed_error() -> TailscaleError {
    TailscaleError::NotRunning(TRAY_CLOSED_DETAIL.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::ProviderState;
    use crate::tailscale::control::TailscaleAccount;

    const JUST_UNDER: Duration = Duration::from_secs(59);

    fn account(id: &str, current: bool) -> TailscaleAccount {
        TailscaleAccount {
            id: id.to_string(),
            label: "user@example.com".to_string(),
            detail: Some("example.com".to_string()),
            current,
        }
    }

    /// Windows 에서 읽은 상태. 트레이 앱은 설치돼 있다.
    fn read(phase: TailscalePhase) -> TailscaleStatus {
        TailscaleStatus {
            phase,
            installed: true,
            can_open_app: true,
            can_connect: phase == TailscalePhase::Stopped,
            can_switch: true,
            accounts: vec![account("1a2b", true), account("3c4d", false)],
            tailnet: Some("example.com".to_string()),
            ..TailscaleStatus::unknown(Platform::Windows)
        }
    }

    #[test]
    fn open_or_unknown_tray_always_reads() {
        for tray_running in [None, Some(true)] {
            for backend_running in [false, true] {
                for since in [None, Some(Duration::ZERO), Some(JUST_UNDER)] {
                    assert_eq!(
                        poll_decision(tray_running, backend_running, since),
                        PollDecision::ReadCli,
                        "{tray_running:?} {backend_running} {since:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn closed_tray_reads_at_most_once_a_minute_while_not_connected() {
        let decide = |since| poll_decision(Some(false), false, since);
        // 읽은 적이 없으면 한 번은 읽는다.
        assert_eq!(decide(None), PollDecision::ReadCli);
        assert_eq!(decide(Some(Duration::ZERO)), PollDecision::ServeLast);
        assert_eq!(decide(Some(JUST_UNDER)), PollDecision::ServeLast);
        assert_eq!(
            decide(Some(TRAY_CLOSED_READ_INTERVAL)),
            PollDecision::ReadCli
        );
    }

    #[test]
    fn closed_tray_does_not_limit_a_connected_backend() {
        // 무인 모드: 트레이 앱 없이도 연결돼 있고 프로필이 내려가지 않는다.
        assert_eq!(
            poll_decision(Some(false), true, Some(Duration::ZERO)),
            PollDecision::ReadCli
        );
    }

    #[test]
    fn closed_tray_status_offers_to_open_tailscale_and_nothing_else() {
        for last in [
            None,
            Some(read(TailscalePhase::Starting)),
            Some(read(TailscalePhase::Stopped)),
            Some(read(TailscalePhase::NeedsLogin)),
            Some(read(TailscalePhase::NeedsApproval)),
            Some(read(TailscalePhase::Error)),
            // 그 뒤의 읽기가 「연결돼 있지 않다」고 했다면 예전의 「연결됨」도 믿지 않는다.
            Some(read(TailscalePhase::Running)),
        ] {
            let status = tray_closed_status(last.clone());
            assert_eq!(status.phase, TailscalePhase::Unreachable, "{last:?}");
            assert!(status.installed && status.can_open_app);
            assert!(!status.can_connect && !status.can_switch);
            assert!(status.accounts.is_empty());
            assert_eq!(status.tailnet, None);
            assert_eq!(
                status.download_url,
                "https://tailscale.com/download/windows"
            );
        }
    }

    #[test]
    fn closed_tray_status_is_what_the_first_screen_shows_with_an_open_button() {
        let json = serde_json::to_value(tray_closed_status(None)).expect("직렬화");
        assert_eq!(json["phase"], json!("unreachable"));
        assert_eq!(json["canOpenApp"], json!(true));
        assert_eq!(json["canConnect"], json!(false));
        assert_eq!(json["canSwitch"], json!(false));
        assert_eq!(json["authUrl"], json!(null));
        assert_eq!(json["detail"], json!(TRAY_CLOSED_DETAIL));
    }

    #[test]
    fn closed_tray_status_keeps_what_the_cli_said_as_the_detail() {
        let failed = TailscaleStatus {
            detail: Some("something unexpected".to_string()),
            ..read(TailscalePhase::Error)
        };
        let status = tray_closed_status(Some(failed));
        assert_eq!(status.phase, TailscalePhase::Unreachable);
        assert_eq!(status.detail.as_deref(), Some("something unexpected"));
    }

    #[test]
    fn more_specific_guidance_with_the_same_button_is_left_alone() {
        for phase in [TailscalePhase::InUseOtherUser, TailscalePhase::AccessDenied] {
            let last = TailscaleStatus {
                can_connect: false,
                can_switch: false,
                ..read(phase)
            };
            assert_eq!(tray_closed_status(Some(last.clone())), last);
        }
        // 열 수 있는 앱이 없다고 읽혔으면 그 상태로는 길을 낼 수 없다. 「Tailscale 열기」로 바꾼다.
        let no_button = TailscaleStatus {
            can_open_app: false,
            ..read(TailscalePhase::InUseOtherUser)
        };
        let status = tray_closed_status(Some(no_button));
        assert_eq!(status.phase, TailscalePhase::Unreachable);
        assert!(status.can_open_app);
    }

    #[test]
    fn not_installed_stays_not_installed() {
        let missing = TailscaleStatus {
            phase: TailscalePhase::NotInstalled,
            ..TailscaleStatus::unknown(Platform::Windows)
        };
        assert_eq!(tray_closed_status(Some(missing.clone())), missing);
    }

    #[test]
    fn discovery_is_told_that_tailscale_is_not_running() {
        assert_eq!(
            tray_closed_error(),
            TailscaleError::NotRunning(TRAY_CLOSED_DETAIL.to_string())
        );
        // 첫 화면은 이 답을 「실행 중이 아님」으로 받고, 상태 줄이 같은 말을 하고 있으면 따로 알리지 않는다.
        assert_eq!(
            ProviderState::from(&tray_closed_error()),
            ProviderState::NotRunning {
                detail: TRAY_CLOSED_DETAIL.to_string()
            }
        );
    }
}
