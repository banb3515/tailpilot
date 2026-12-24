//! 탐색 수단의 결과를 「프로브할 후보」로 바꾼다. 네트워크를 쓰지 않는 순수 함수다.

use crate::address::{HostAddress, HostKind, Scheme};
use crate::contract;
use crate::lenient::non_empty;
use crate::mdns::MdnsHost;
use crate::model::{DeviceSource, normalize_device_type, normalize_os};
use crate::probe::PeerRow;
use crate::tailscale::{TailnetPeer, TailnetSnapshot};

/// 호스트 한 대의 `/api/peers` 에서 받아들이는 최대 줄 수. 잘못된 호스트가 프로브를 끝없이 늘리지 못하게 한다.
const MAX_PEER_ROWS: usize = 256;
/// mDNS 에서 받아들이는 최대 후보 수. 같은 LAN 의 누구나 광고를 낼 수 있어서,
/// 가짜 광고가 프로브를 끝없이 늘려 탐색이 끝나지 않게 하는 일을 막는다.
const MAX_MDNS_CANDIDATES: usize = 128;
/// 직접 연결일 때의 `networkPath` 값.
const NETWORK_PATH_DIRECT: &str = "direct";
/// 중계 연결일 때 `networkPath` 앞에 붙는 말. 뒤에 DERP 지역이 온다.
const NETWORK_PATH_RELAY_PREFIX: &str = "relay:";

/// 프로브할 후보 한 대와, 그 탐색 수단이 알려 준 정보.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub address: HostAddress,
    pub source: DeviceSource,
    /// 지금 프로브해 볼 만한가. 탐색 수단이 꺼져 있다고 알린 장치는 `false`.
    pub reachable: bool,
    /// 호스트가 스스로 알린 이름(피어 목록, mDNS TXT).
    pub reported_name: Option<String>,
    /// Tailscale HostName.
    pub host_name: Option<String>,
    pub os: Option<String>,
    pub device_type: Option<String>,
    pub network_path: Option<String>,
    pub last_seen: Option<String>,
}

/// Tailscale 스냅숏에서 후보를 만든다.
///
/// 데스크톱 OS(macOS, Windows, Linux)인 피어만 남기고 자기 자신, 만료 노드, Mullvad 출구 노드는 뺀다.
/// 주소는 항상 `https://<DNSName>:7443` 이다.
pub fn tailnet_candidates(snapshot: &TailnetSnapshot) -> Vec<Candidate> {
    let self_dns_name = snapshot.self_dns_name.as_deref();
    snapshot
        .peers
        .iter()
        .filter(|peer| !peer.expired)
        .filter(|peer| !is_self_host(&peer.dns_name, self_dns_name, &[]))
        .filter(|peer| !is_mullvad(&peer.dns_name))
        .filter_map(tailnet_candidate)
        .collect()
}

fn tailnet_candidate(peer: &TailnetPeer) -> Option<Candidate> {
    let os = normalize_os(&peer.os)?;
    let address = tailnet_address(&peer.dns_name)?;
    Some(Candidate {
        address,
        source: DeviceSource::Tailscale,
        reachable: peer.online,
        reported_name: None,
        host_name: peer.host_name.as_deref().and_then(non_empty),
        os: Some(os),
        device_type: None,
        network_path: network_path(peer),
        last_seen: peer.last_seen.clone(),
    })
}

/// MagicDNS 이름으로 Tailscale 모드 주소를 만든다. 이름이 올바르지 않으면 `None`.
pub(crate) fn tailnet_address(dns_name: &str) -> Option<HostAddress> {
    let origin = format!(
        "{}://{}:{}",
        Scheme::Https.as_str(),
        dns_name.trim_matches('.'),
        contract::TAILNET_PORT
    );
    HostAddress::parse_origin(&origin).ok()
}

/// 이 기기에서 그 피어까지의 경로. 직접 연결이면 `direct`, 중계면 `relay:<지역>`.
pub fn network_path(peer: &TailnetPeer) -> Option<String> {
    let has_text =
        |value: &Option<String>| value.as_deref().is_some_and(|text| !text.trim().is_empty());
    if has_text(&peer.cur_addr) {
        return Some(NETWORK_PATH_DIRECT.to_string());
    }
    match &peer.relay {
        Some(relay) if peer.active && has_text(&peer.relay) => {
            Some(format!("{NETWORK_PATH_RELAY_PREFIX}{}", relay.trim()))
        }
        _ => None,
    }
}

/// mDNS 결과에서 후보를 만든다. 이 기기가 광고한 항목은 빼고, 앞에서부터 정해 둔 수까지만 받는다.
pub fn mdns_candidates(
    hosts: &[MdnsHost],
    self_dns_name: Option<&str>,
    self_ips: &[String],
) -> Vec<Candidate> {
    hosts
        .iter()
        .filter(|host| !is_self_host(&host.address.host, self_dns_name, self_ips))
        .take(MAX_MDNS_CANDIDATES)
        .map(|host| Candidate {
            address: host.address.clone(),
            source: DeviceSource::Mdns,
            reachable: true,
            reported_name: host.name.as_deref().and_then(non_empty),
            host_name: None,
            os: host.os.as_deref().and_then(normalize_os),
            device_type: None,
            network_path: None,
            last_seen: None,
        })
        .collect()
}

/// 다른 호스트의 `/api/peers` 줄에서 후보를 만든다.
///
/// Tailscale 모드 주소만 받는다. 물어본 호스트 자신과 이 기기는 뺀다.
pub fn peer_candidates(
    rows: &[PeerRow],
    asked: &HostAddress,
    self_dns_name: Option<&str>,
) -> Vec<Candidate> {
    let asked_origin = asked.origin();
    rows.iter()
        .take(MAX_PEER_ROWS)
        .filter_map(|row| peer_candidate(row, &asked_origin, self_dns_name))
        .collect()
}

fn peer_candidate(
    row: &PeerRow,
    asked_origin: &str,
    self_dns_name: Option<&str>,
) -> Option<Candidate> {
    let address = HostAddress::parse_origin(&row.url).ok()?;
    let is_excluded = address.kind() != HostKind::Tailnet
        || address.origin() == asked_origin
        || is_self_host(&address.host, self_dns_name, &[])
        || is_mullvad(&address.host);
    if is_excluded {
        return None;
    }
    Some(Candidate {
        address,
        source: DeviceSource::Peers,
        reachable: row.available,
        reported_name: non_empty(&row.name),
        host_name: None,
        os: normalize_os(&row.os),
        device_type: row.device_type.as_deref().and_then(normalize_device_type),
        // 그 호스트에서 본 경로와 지연 시간은 우리 것이 아니라서 쓰지 않는다.
        network_path: None,
        last_seen: row.last_seen.clone(),
    })
}

/// 이 기기 자신인가. MagicDNS 이름(대소문자 무시) 또는 Tailscale IP 로 판단한다.
fn is_self_host(host: &str, self_dns_name: Option<&str>, self_ips: &[String]) -> bool {
    let host = host.trim_matches('.');
    let matches_name = self_dns_name
        .map(|name| name.trim_matches('.'))
        .is_some_and(|name| !name.is_empty() && name.eq_ignore_ascii_case(host));
    matches_name || self_ips.iter().any(|ip| ip.eq_ignore_ascii_case(host))
}

fn is_mullvad(dns_name: &str) -> bool {
    let name = dns_name.trim_matches('.').to_ascii_lowercase();
    name == contract::MULLVAD_DOMAIN_SUFFIX
        || name.ends_with(&format!(".{}", contract::MULLVAD_DOMAIN_SUFFIX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tailscale::parse_status;

    const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/tailscale_status.json");

    fn fixture() -> TailnetSnapshot {
        parse_status(FIXTURE).expect("fixture 해석")
    }

    fn origins(candidates: &[Candidate]) -> Vec<String> {
        candidates.iter().map(|c| c.address.origin()).collect()
    }

    fn direct(host: &str) -> HostAddress {
        HostAddress {
            scheme: Scheme::Http,
            host: host.to_string(),
            port: 7444,
        }
    }

    fn row(url: &str, available: bool) -> PeerRow {
        PeerRow {
            id: "n1".to_string(),
            name: "Desk".to_string(),
            dns: String::new(),
            os: "macOS".to_string(),
            url: url.to_string(),
            device_type: Some("desktop".to_string()),
            available,
            viewing: false,
            latency_ms: Some(40),
            network_path: Some("direct".to_string()),
            last_seen: None,
        }
    }

    #[test]
    fn tailnet_candidates_keep_only_desktop_peers() {
        let candidates = tailnet_candidates(&fixture());
        assert_eq!(
            origins(&candidates),
            vec![
                "https://desk.tail1234.ts.net:7443",
                "https://friend-pc.tail5678.ts.net:7443",
                "https://tux.tail1234.ts.net:7443",
                "https://winbox.tail1234.ts.net:7443",
            ]
        );
    }

    #[test]
    fn tailnet_candidates_carry_peer_details() {
        let candidates = tailnet_candidates(&fixture());
        let desk = &candidates[0];
        assert_eq!(desk.source, DeviceSource::Tailscale);
        assert!(desk.reachable);
        assert_eq!(desk.host_name.as_deref(), Some("Desk"));
        assert_eq!(desk.os.as_deref(), Some("macos"));
        assert_eq!(desk.network_path.as_deref(), Some("direct"));
        assert_eq!(desk.last_seen, None);

        let tux = &candidates[2];
        assert!(!tux.reachable);
        assert_eq!(tux.os.as_deref(), Some("linux"));
        assert_eq!(tux.last_seen.as_deref(), Some("2026-12-20T10:00:00Z"));
        assert_eq!(tux.network_path, None);

        let winbox = &candidates[3];
        assert_eq!(winbox.os.as_deref(), Some("windows"));
        assert_eq!(winbox.network_path.as_deref(), Some("relay:tok"));
    }

    #[test]
    fn tailnet_candidates_exclude_self_case_insensitively() {
        let mut snapshot = fixture();
        snapshot.self_dns_name = Some("DESK.tail1234.ts.net.".to_string());
        let candidates = tailnet_candidates(&snapshot);
        assert!(!origins(&candidates).contains(&"https://desk.tail1234.ts.net:7443".to_string()));
        assert_eq!(candidates.len(), 3);
    }

    #[test]
    fn tailnet_candidates_skip_invalid_dns_names() {
        let snapshot = TailnetSnapshot {
            peers: vec![TailnetPeer {
                dns_name: "bad name*.ts.net".to_string(),
                os: "linux".to_string(),
                online: true,
                ..TailnetPeer::default()
            }],
            ..TailnetSnapshot::default()
        };
        assert!(tailnet_candidates(&snapshot).is_empty());
    }

    #[test]
    fn network_path_prefers_direct_then_active_relay() {
        let peer = |cur_addr: &str, relay: &str, active: bool| TailnetPeer {
            cur_addr: non_empty(cur_addr),
            relay: non_empty(relay),
            active,
            ..TailnetPeer::default()
        };
        assert_eq!(
            network_path(&peer("203.0.113.10:41641", "tok", true)).as_deref(),
            Some("direct")
        );
        assert_eq!(
            network_path(&peer("", "tok", true)).as_deref(),
            Some("relay:tok")
        );
        assert_eq!(network_path(&peer("", "tok", false)), None);
        assert_eq!(network_path(&peer("", "", true)), None);
        let blank = TailnetPeer {
            cur_addr: Some("  ".to_string()),
            relay: Some(" ".to_string()),
            active: true,
            ..TailnetPeer::default()
        };
        assert_eq!(network_path(&blank), None);
    }

    #[test]
    fn mdns_candidates_exclude_this_machine() {
        let hosts = vec![
            MdnsHost {
                name: Some("My Mac".to_string()),
                os: Some("macos".to_string()),
                address: tailnet_address("my-mac.tail1234.ts.net").expect("주소"),
            },
            MdnsHost {
                name: Some("Self over tailnet IP".to_string()),
                os: None,
                address: direct("100.64.0.1"),
            },
            MdnsHost {
                name: Some("WINBOX".to_string()),
                os: Some("Windows".to_string()),
                address: direct("192.168.0.10"),
            },
        ];
        let self_ips = vec!["100.64.0.1".to_string()];
        let candidates = mdns_candidates(&hosts, Some("My-Mac.Tail1234.ts.net"), &self_ips);
        assert_eq!(origins(&candidates), vec!["http://192.168.0.10:7444"]);
        assert_eq!(candidates[0].source, DeviceSource::Mdns);
        assert!(candidates[0].reachable);
        assert_eq!(candidates[0].reported_name.as_deref(), Some("WINBOX"));
        assert_eq!(candidates[0].os.as_deref(), Some("windows"));
    }

    #[test]
    fn mdns_candidates_are_capped() {
        let hosts: Vec<MdnsHost> = (0..MAX_MDNS_CANDIDATES + 50)
            .map(|index| MdnsHost {
                name: None,
                os: None,
                address: direct(&format!("10.0.{}.{}", index / 250, index % 250 + 1)),
            })
            .collect();
        let candidates = mdns_candidates(&hosts, None, &[]);
        assert_eq!(candidates.len(), MAX_MDNS_CANDIDATES);
        assert_eq!(candidates[0].address, hosts[0].address);
    }

    #[test]
    fn mdns_candidates_keep_everything_when_self_is_unknown() {
        let hosts = vec![MdnsHost {
            name: None,
            os: None,
            address: direct("192.168.0.10"),
        }];
        assert_eq!(mdns_candidates(&hosts, None, &[]).len(), 1);
    }

    #[test]
    fn peer_candidates_use_rows_from_another_host() {
        let asked = tailnet_address("desk.tail1234.ts.net").expect("주소");
        let offline = PeerRow {
            last_seen: Some("2026-12-20T10:00:00Z".to_string()),
            ..row("https://tux.tail1234.ts.net:7443", false)
        };
        let rows = vec![row("https://winbox.tail1234.ts.net:7443", true), offline];
        let candidates = peer_candidates(&rows, &asked, None);
        assert_eq!(
            origins(&candidates),
            vec![
                "https://winbox.tail1234.ts.net:7443",
                "https://tux.tail1234.ts.net:7443"
            ]
        );
        assert_eq!(candidates[0].source, DeviceSource::Peers);
        assert!(candidates[0].reachable);
        assert_eq!(candidates[0].reported_name.as_deref(), Some("Desk"));
        assert_eq!(candidates[0].os.as_deref(), Some("macos"));
        assert_eq!(candidates[0].device_type.as_deref(), Some("desktop"));
        assert_eq!(candidates[0].network_path, None);
        assert!(!candidates[1].reachable);
        assert_eq!(
            candidates[1].last_seen.as_deref(),
            Some("2026-12-20T10:00:00Z")
        );
    }

    #[test]
    fn peer_candidates_drop_unusable_rows() {
        let asked = tailnet_address("desk.tail1234.ts.net").expect("주소");
        let rows = vec![
            row("https://desk.tail1234.ts.net:7443", true),
            row("https://my-mac.tail1234.ts.net:7443", true),
            row("http://192.168.0.10:7444", true),
            row("https://us-nyc-wg-301.mullvad.ts.net:7443", true),
            row("not a url", true),
        ];
        let candidates = peer_candidates(&rows, &asked, Some("my-mac.tail1234.ts.net"));
        assert!(candidates.is_empty(), "{candidates:?}");
    }

    #[test]
    fn peer_candidates_are_capped() {
        let asked = tailnet_address("desk.tail1234.ts.net").expect("주소");
        let rows: Vec<PeerRow> = (0..MAX_PEER_ROWS + 50)
            .map(|index| row(&format!("https://host{index}.tail1234.ts.net:7443"), true))
            .collect();
        assert_eq!(peer_candidates(&rows, &asked, None).len(), MAX_PEER_ROWS);
    }

    #[test]
    fn mullvad_names_are_recognized() {
        assert!(is_mullvad("us-nyc-wg-301.mullvad.ts.net"));
        assert!(is_mullvad("US-NYC-WG-301.Mullvad.ts.net."));
        assert!(!is_mullvad("notmullvad.ts.net"));
        assert!(!is_mullvad("desk.tail1234.ts.net"));
    }
}
