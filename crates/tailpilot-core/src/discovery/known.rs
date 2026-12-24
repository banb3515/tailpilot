//! 「지금 아는 것」을 보고서 두 개에서 찾는다(순수 함수).
//!
//! 탐색은 시작하자마자 저장된 호스트만 담은 보고서를 내보내고, Tailscale 과 mDNS 의 답은 그 뒤에 온다.
//! 그 사이에 진행 중인 보고서만 보면, 방금까지 목록에 있던 장치와 tailnet 이름을 모른다고 답하게 된다.
//! 그래서 진행 중인 보고서에 답이 없으면 마지막으로 끝까지 돈 탐색의 보고서를 본다.
//! 끝까지 돈 탐색에도 없으면 정말 없는 것이다.

use crate::model::{Device, DiscoveryReport};

/// 그 id(origin)의 장치를 찾는다.
///
/// `latest` 는 가장 최근 보고서(진행 중일 수 있다), `finished` 는 마지막으로 끝까지 돈 탐색의 보고서다.
/// `latest` 가 끝난 탐색이면 거기에 없는 장치는 사라진 것으로 보고 `finished` 를 보지 않는다.
pub fn known_device<'a>(
    latest: Option<&'a DiscoveryReport>,
    finished: Option<&'a DiscoveryReport>,
    origin: &str,
) -> Option<&'a Device> {
    let latest = latest?;
    find_device(latest, origin).or_else(|| {
        let still_running = !latest.complete;
        finished
            .filter(|_| still_running)
            .and_then(|report| find_device(report, origin))
    })
}

/// 지금 tailnet 의 MagicDNS 접미사(예: `tail1234.ts.net`).
///
/// 진행 중인 보고서가 아직 Tailscale 의 답을 듣지 못했을 때만 `finished` 의 값을 쓴다.
/// Tailscale 이 「꺼져 있다」고 답했으면 예전 값을 쓰지 않는다.
pub fn known_suffix<'a>(
    latest: Option<&'a DiscoveryReport>,
    finished: Option<&'a DiscoveryReport>,
) -> Option<&'a str> {
    let latest = latest?;
    let source = if latest.heard_from_tailscale() {
        latest
    } else {
        finished?
    };
    source.tailnet.suffix.as_deref()
}

fn find_device<'a>(report: &'a DiscoveryReport, origin: &str) -> Option<&'a Device> {
    report.devices.iter().find(|device| device.id == origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::HostAddress;
    use crate::model::{DeviceSource, DeviceStatus, ProviderState, TailnetInfo};

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const SUFFIX: &str = "tail1234.ts.net";

    fn device(origin: &str, status: DeviceStatus) -> Device {
        let address = HostAddress::parse_origin(origin).expect("주소");
        Device {
            id: origin.to_string(),
            origin: origin.to_string(),
            kind: address.kind(),
            name: address.host_label(),
            alias: None,
            host_label: address.host_label(),
            os: None,
            device_type: None,
            status,
            latency_ms: None,
            network_path: None,
            viewing: false,
            last_seen: None,
            sources: vec![DeviceSource::Tailscale],
            saved: false,
        }
    }

    /// Tailscale 의 답을 아직 듣지 못한 보고서.
    fn report(devices: Vec<Device>, complete: bool) -> DiscoveryReport {
        DiscoveryReport {
            devices,
            tailnet: TailnetInfo::without_snapshot(ProviderState::Ok),
            mdns: ProviderState::Ok,
            complete,
            started_at: 0,
        }
    }

    /// Tailscale 이 답한 보고서.
    fn answered(suffix: Option<&str>, complete: bool) -> DiscoveryReport {
        DiscoveryReport {
            tailnet: TailnetInfo {
                suffix: suffix.map(str::to_string),
                https_enabled: Some(true),
                ..TailnetInfo::without_snapshot(ProviderState::Ok)
            },
            ..report(Vec::new(), complete)
        }
    }

    #[test]
    fn device_missing_from_a_running_discovery_is_found_in_the_last_finished_one() {
        let finished = report(vec![device(DESK, DeviceStatus::Online)], true);
        // 다음 탐색이 막 시작됐다. 저장되지 않은 장치는 아직 목록에 없다.
        let running = report(Vec::new(), false);

        let found = known_device(Some(&running), Some(&finished), DESK).expect("장치");
        assert_eq!(found.status, DeviceStatus::Online);
    }

    #[test]
    fn device_in_the_running_discovery_wins_over_the_finished_one() {
        let finished = report(vec![device(DESK, DeviceStatus::Online)], true);
        let running = report(vec![device(DESK, DeviceStatus::Probing)], false);

        let found = known_device(Some(&running), Some(&finished), DESK).expect("장치");
        assert_eq!(found.status, DeviceStatus::Probing);
    }

    #[test]
    fn device_missing_from_a_finished_discovery_is_gone() {
        let earlier = report(vec![device(DESK, DeviceStatus::Online)], true);
        // 탐색이 끝까지 돌았는데 그 장치가 없다. 예전 보고서를 뒤져 되살리지 않는다.
        let latest = report(Vec::new(), true);

        assert_eq!(known_device(Some(&latest), Some(&earlier), DESK), None);
        assert_eq!(known_device(Some(&latest), Some(&latest), DESK), None);
    }

    #[test]
    fn nothing_is_known_before_the_first_report_or_the_first_finished_discovery() {
        let running = report(Vec::new(), false);
        assert_eq!(known_device(None, None, DESK), None);
        assert_eq!(known_device(Some(&running), None, DESK), None);
        assert_eq!(known_suffix(None, None), None);
        assert_eq!(known_suffix(Some(&running), None), None);
    }

    #[test]
    fn suffix_comes_from_the_finished_discovery_until_tailscale_answers() {
        let finished = answered(Some(SUFFIX), true);
        let running = report(Vec::new(), false);
        assert_eq!(known_suffix(Some(&running), Some(&finished)), Some(SUFFIX));
    }

    #[test]
    fn suffix_follows_the_running_discovery_once_tailscale_answered() {
        let finished = answered(Some(SUFFIX), true);
        let switched = answered(Some("tail5678.ts.net"), false);
        assert_eq!(
            known_suffix(Some(&switched), Some(&finished)),
            Some("tail5678.ts.net")
        );
    }

    #[test]
    fn old_suffix_is_not_used_after_tailscale_said_it_is_not_running() {
        let finished = answered(Some(SUFFIX), true);
        let stopped = DiscoveryReport {
            tailnet: TailnetInfo::without_snapshot(ProviderState::NotRunning {
                detail: "Stopped".to_string(),
            }),
            ..report(Vec::new(), false)
        };
        assert_eq!(known_suffix(Some(&stopped), Some(&finished)), None);
        // 끝난 탐색이 접미사를 얻지 못했으면 그 전 것도 쓰지 않는다.
        let ended_without = report(Vec::new(), true);
        assert_eq!(known_suffix(Some(&ended_without), Some(&finished)), None);
    }
}
