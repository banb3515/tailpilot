//! 확인 결과에서 목록 화면에 알릴 까닭을 고르는 표.

use super::*;

/// 닿지 못한 까닭 셋.
const CAUSES: [UnreachableCause; 3] = [
    UnreachableCause::NameNotFound,
    UnreachableCause::NoAnswer,
    UnreachableCause::Other,
];

#[test]
fn reason_follows_what_the_check_saw() {
    use FailureReason::{NameNotFound, NoAnswer, NotTailRemote, PageFailed};
    use HostKind::{Direct, Tailnet};
    let connected = Some(true);
    let rows = [
        (Preflight::NotTailRemote, Tailnet, NotTailRemote),
        (Preflight::NotTailRemote, Direct, NotTailRemote),
        (
            Preflight::Unreachable(UnreachableCause::NameNotFound),
            Tailnet,
            NameNotFound,
        ),
        // 직접(LAN) 호스트의 이름은 tailnet 과 상관이 없다. 「응답이 없다」로 알린다.
        (
            Preflight::Unreachable(UnreachableCause::NameNotFound),
            Direct,
            NoAnswer,
        ),
        (NO_ANSWER, Tailnet, NoAnswer),
        (NO_ANSWER, Direct, NoAnswer),
        (
            Preflight::Unreachable(UnreachableCause::Other),
            Tailnet,
            PageFailed,
        ),
        (
            Preflight::Unreachable(UnreachableCause::Other),
            Direct,
            PageFailed,
        ),
    ];

    for (outcome, kind, expected) in rows {
        assert_eq!(
            failure_reason(outcome, kind, connected),
            Some(expected),
            "{outcome:?} {kind:?}"
        );
    }
}

#[test]
fn unreachable_tailnet_host_is_blamed_on_tailscale_only_when_it_is_known_to_be_off() {
    for cause in CAUSES {
        let outcome = Preflight::Unreachable(cause);
        assert_eq!(
            failure_reason(outcome, HostKind::Tailnet, Some(false)),
            Some(FailureReason::TailscaleOff),
            "{cause:?}"
        );
        // 알 수 없거나 제때 읽지 못했으면 꺼져 있다고 하지 않는다. 연결돼 있을 때도 물론 아니다.
        for tailscale in [None, Some(true)] {
            assert_ne!(
                failure_reason(outcome, HostKind::Tailnet, tailscale),
                Some(FailureReason::TailscaleOff),
                "{cause:?} {tailscale:?}"
            );
        }
        // 직접(LAN) 호스트는 Tailscale 이 꺼져 있어도 그 탓이 아니다.
        assert_ne!(
            failure_reason(outcome, HostKind::Direct, Some(false)),
            Some(FailureReason::TailscaleOff),
            "{cause:?}"
        );
    }
    // 무엇인가 답했으면 Tailscale 탓이 아니다.
    assert_eq!(
        failure_reason(Preflight::NotTailRemote, HostKind::Tailnet, Some(false)),
        Some(FailureReason::NotTailRemote)
    );
}

#[test]
fn host_that_passed_the_check_has_no_failure_reason() {
    for kind in [HostKind::Tailnet, HostKind::Direct] {
        for tailscale in [None, Some(false), Some(true)] {
            assert_eq!(failure_reason(Preflight::Ready, kind, tailscale), None);
        }
    }
}

#[test]
fn tailscale_matters_only_for_a_tailnet_host_that_could_not_be_reached() {
    for cause in CAUSES {
        let outcome = Preflight::Unreachable(cause);
        assert!(asks_tailscale(outcome, HostKind::Tailnet), "{cause:?}");
        assert!(!asks_tailscale(outcome, HostKind::Direct), "{cause:?}");
    }
    for kind in [HostKind::Tailnet, HostKind::Direct] {
        assert!(!asks_tailscale(Preflight::Ready, kind));
        assert!(!asks_tailscale(Preflight::NotTailRemote, kind));
    }
}
