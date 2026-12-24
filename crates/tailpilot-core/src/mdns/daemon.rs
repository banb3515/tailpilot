//! `mdns-sd` 데몬으로 실제 탐색을 한다. Android 에서는 빌드하지 않는다.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::time::Duration;

use mdns_sd::{ResolvedService, ServiceDaemon, ServiceEvent};
use tokio::time::Instant;

use super::{MdnsError, MdnsHost, host_from_txt};
use crate::contract;

/// 데몬 명령 대기열이 가득 찼을 때 종료 요청을 다시 보내는 횟수.
const SHUTDOWN_ATTEMPTS: usize = 3;
/// 출발 주소를 알아볼 때 소켓에 적어 두는 목적지 포트(discard). 패킷은 보내지 않는다.
const ROUTE_CHECK_PORT: u16 = 9;

/// 데몬을 쥐고 있다가 버려질 때 내린다. 탐색이 중간에 취소되어도 스레드와 소켓이 남지 않는다.
struct DaemonGuard(ServiceDaemon);

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        for _ in 0..SHUTDOWN_ATTEMPTS {
            match self.0.shutdown() {
                Ok(_) => return,
                Err(mdns_sd::Error::Again) => std::thread::yield_now(),
                Err(error) => {
                    // 이미 내려간 데몬이면 여기로 온다. 더 할 일이 없다.
                    log::debug!("mDNS 데몬 종료 요청 실패: {error}");
                    return;
                }
            }
        }
        log::warn!("mDNS 데몬에 종료 요청을 보내지 못했습니다");
    }
}

pub(super) async fn browse(duration: Duration) -> Result<Vec<MdnsHost>, MdnsError> {
    let guard = DaemonGuard(ServiceDaemon::new().map_err(daemon_error)?);
    let events = guard
        .0
        .browse(contract::MDNS_SERVICE_TYPE)
        .map_err(daemon_error)?;
    let deadline = Instant::now() + duration;
    // 인스턴스 이름 → 호스트. 탐색 도중 사라진 인스턴스를 지울 수 있게 이름으로 들고 있는다.
    let mut found: BTreeMap<String, MdnsHost> = BTreeMap::new();
    // 시간이 다 되거나 데몬이 채널을 닫으면 끝난다.
    while let Ok(Ok(event)) = tokio::time::timeout_at(deadline, events.recv_async()).await {
        match event {
            ServiceEvent::ServiceResolved(service) => match host_from_service(&service) {
                // 같은 인스턴스가 주소를 더 알아낸 뒤 다시 올 수 있다. 그때 자기 자신으로 밝혀지면 지운다.
                Some(host) if is_own_service(service_ips(&service), &host, address_owner) => {
                    found.remove(&service.fullname);
                }
                Some(host) => {
                    found.insert(service.fullname.clone(), host);
                }
                None => {}
            },
            ServiceEvent::ServiceRemoved(_, fullname) => {
                found.remove(&fullname);
            }
            _ => {}
        }
    }
    drop(guard);
    Ok(unique_by_origin(found.into_values()))
}

fn daemon_error(error: mdns_sd::Error) -> MdnsError {
    MdnsError::Daemon(error.to_string())
}

fn service_ips(service: &ResolvedService) -> impl Iterator<Item = IpAddr> + '_ {
    service.addresses.iter().map(|address| address.to_ip_addr())
}

/// 주소 하나가 누구 것인지에 대한 판단.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AddressOwner {
    /// 이 기기의 인터페이스에 붙은 주소다.
    ThisMachine,
    /// 다른 기기의 주소다.
    OtherMachine,
    /// 판단할 수 없다(루프백, 링크 로컬 IPv6, 경로 없음).
    Unknown,
}

/// 이 기기가 광고한 서비스인가.
///
/// 이 기기에서 TailRemote 호스트도 돌고 있으면 mDNS 에 자기 자신이 보인다.
/// 자기 자신에게는 접속할 수 없으므로(호스트가 거절한다) 목록에 올리지 않는다.
///
/// 서비스의 주소와 TXT 의 호스트 가운데 이 기기의 주소가 있고, 다른 기기의 주소는 하나도 없을 때만 그렇다.
/// 가상 머신용 어댑터처럼 여러 기기가 같은 사설 주소를 갖는 일이 있어서, 하나만 맞는 것으로는 부족하다.
fn is_own_service(
    service_ips: impl IntoIterator<Item = IpAddr>,
    host: &MdnsHost,
    owner_of: impl Fn(IpAddr) -> AddressOwner,
) -> bool {
    let advertised_ip = host.address.host.parse::<IpAddr>().ok();
    let mut has_own_address = false;
    for ip in service_ips.into_iter().chain(advertised_ip) {
        match owner_of(ip) {
            AddressOwner::ThisMachine => has_own_address = true,
            AddressOwner::OtherMachine => return false,
            AddressOwner::Unknown => {}
        }
    }
    has_own_address
}

/// 주소가 이 기기의 네트워크 인터페이스에 붙어 있는지 알아본다.
///
/// UDP 소켓에 목적지를 적어 두면(`connect`) 커널이 고른 출발 주소를 읽을 수 있다. 패킷은 나가지 않는다.
/// 자기 주소로 가는 경로의 출발 주소는 그 주소 자신이고, 다른 기기로 가는 경로의 출발 주소는 다르다.
fn address_owner(ip: IpAddr) -> AddressOwner {
    // 루프백은 근거로 쓰지 않는다. 잘못 설정된 다른 기기도 127.0.0.1 을 광고할 수 있다.
    // 링크 로컬 IPv6 는 인터페이스 범위 없이는 경로를 정할 수 없다.
    let is_scoped_v6 = matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local());
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || is_scoped_v6 {
        return AddressOwner::Unknown;
    }
    let any: IpAddr = match ip {
        IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let source = UdpSocket::bind((any, 0)).and_then(|socket| {
        socket.connect((ip, ROUTE_CHECK_PORT))?;
        socket.local_addr()
    });
    match source {
        Ok(local) if local.ip() == ip => AddressOwner::ThisMachine,
        Ok(_) => AddressOwner::OtherMachine,
        // 경로가 없거나 소켓을 못 열었다. 탐색을 막을 일은 아니므로 모르는 것으로 둔다.
        Err(_) => AddressOwner::Unknown,
    }
}

fn host_from_service(service: &ResolvedService) -> Option<MdnsHost> {
    let txt: Vec<(String, String)> = service
        .txt_properties
        .iter()
        .map(|property| (property.key().to_string(), property.val_str().to_string()))
        .collect();
    // IPv6 링크 로컬 주소는 URL 에 쓸 수 없어서 IPv4 만 대체 주소로 쓴다. 가장 작은 것을 골라 결과를 고정한다.
    let fallback_host = service
        .addresses
        .iter()
        .map(|address| address.to_ip_addr())
        .filter(|ip| ip.is_ipv4() && !ip.is_loopback())
        .min()
        .map(|ip| ip.to_string());
    host_from_txt(&txt, fallback_host.as_deref(), Some(service.port))
}

/// 같은 주소를 여러 인스턴스가 광고하면 하나만 남긴다. origin 순으로 돌려준다.
fn unique_by_origin(hosts: impl IntoIterator<Item = MdnsHost>) -> Vec<MdnsHost> {
    let mut by_origin: BTreeMap<String, MdnsHost> = BTreeMap::new();
    for host in hosts {
        by_origin.entry(host.address.origin()).or_insert(host);
    }
    by_origin.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::{HostAddress, Scheme};

    fn host(name: &str, ip: &str) -> MdnsHost {
        MdnsHost {
            name: Some(name.to_string()),
            os: None,
            address: HostAddress {
                scheme: Scheme::Http,
                host: ip.to_string(),
                port: 7444,
            },
        }
    }

    #[test]
    fn duplicate_origins_are_collapsed_and_sorted() {
        let hosts = vec![
            host("b", "192.168.0.11"),
            host("a", "192.168.0.10"),
            host("a-again", "192.168.0.10"),
        ];
        let unique = unique_by_origin(hosts);
        assert_eq!(unique.len(), 2);
        assert_eq!(unique[0].name.as_deref(), Some("a"));
        assert_eq!(unique[1].name.as_deref(), Some("b"));
    }

    const OWN_IP: &str = "192.168.0.5";
    const OWN_VM_BRIDGE_IP: &str = "192.168.56.1";
    const OTHER_IP: &str = "192.168.0.10";

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("IP")
    }

    /// `OWN_IP`, `OWN_VM_BRIDGE_IP` 만 이 기기의 것으로 아는 가짜 판단.
    fn fake_owner(address: IpAddr) -> AddressOwner {
        if address == ip(OWN_IP) || address == ip(OWN_VM_BRIDGE_IP) {
            AddressOwner::ThisMachine
        } else if address.is_loopback() || matches!(address, IpAddr::V6(_)) {
            AddressOwner::Unknown
        } else {
            AddressOwner::OtherMachine
        }
    }

    fn tailnet_host() -> MdnsHost {
        MdnsHost {
            name: Some("My Mac".to_string()),
            os: None,
            address: HostAddress {
                scheme: Scheme::Https,
                host: "my-mac.tail1234.ts.net".to_string(),
                port: 7443,
            },
        }
    }

    #[test]
    fn service_on_this_machines_addresses_is_its_own() {
        // Tailscale 모드 광고: TXT 에는 이름만 있고 주소 레코드가 이 기기의 것이다.
        let ips = vec![ip(OWN_IP), ip("fe80::1"), ip("127.0.0.1")];
        assert!(is_own_service(ips, &tailnet_host(), fake_owner));
        // LAN 모드 광고: TXT 의 host 가 이 기기의 주소다. 주소 레코드가 아직 없어도 알아본다.
        assert!(is_own_service(
            Vec::new(),
            &host("My Mac", OWN_IP),
            fake_owner
        ));
    }

    #[test]
    fn service_with_any_foreign_address_is_another_machine() {
        assert!(!is_own_service(
            vec![ip(OTHER_IP)],
            &host("WINBOX", OTHER_IP),
            fake_owner
        ));
        // 두 기기에 같은 가상 어댑터 주소가 있어도 다른 기기를 자기 자신으로 보지 않는다.
        let ips = vec![ip(OWN_VM_BRIDGE_IP), ip(OTHER_IP)];
        assert!(!is_own_service(ips, &tailnet_host(), fake_owner));
        assert!(!is_own_service(
            vec![ip(OWN_VM_BRIDGE_IP)],
            &host("WINBOX", OTHER_IP),
            fake_owner
        ));
    }

    #[test]
    fn addresses_that_cannot_be_judged_prove_nothing() {
        let ips = vec![ip("127.0.0.1"), ip("fe80::1")];
        assert!(!is_own_service(ips, &tailnet_host(), fake_owner));
        assert!(!is_own_service(Vec::new(), &tailnet_host(), fake_owner));
    }

    #[test]
    fn address_owner_does_not_judge_special_addresses() {
        for text in ["127.0.0.1", "::1", "0.0.0.0", "224.0.0.251", "fe80::1"] {
            assert_eq!(address_owner(ip(text)), AddressOwner::Unknown, "{text}");
        }
    }

    #[test]
    fn address_owner_never_claims_a_documentation_address() {
        // TEST-NET-1 은 어떤 인터페이스에도 붙지 않는다. 경로가 있으면 남의 것, 없으면 모름이다.
        assert_ne!(address_owner(ip("192.0.2.1")), AddressOwner::ThisMachine);
    }

    /// 이 기기의 실제 주소로 확인한다. 네트워크가 없어 주소를 알 수 없으면 건너뛴다.
    #[test]
    fn address_owner_recognizes_an_address_of_this_machine() {
        let own = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
            socket.connect((Ipv4Addr::new(192, 0, 2, 1), ROUTE_CHECK_PORT))?;
            socket.local_addr()
        });
        let Ok(own) = own else {
            return;
        };
        if own.ip().is_loopback() || own.ip().is_unspecified() {
            return;
        }
        assert_eq!(address_owner(own.ip()), AddressOwner::ThisMachine);
    }

    /// 실제 소켓을 여는 가벼운 확인. 멀티캐스트를 못 쓰는 환경에서는 오류로 끝나도 된다.
    #[tokio::test]
    async fn browse_returns_within_the_requested_duration() {
        let duration = Duration::from_millis(200);
        let started = std::time::Instant::now();
        let result = browse(duration).await;
        assert!(started.elapsed() < duration + Duration::from_secs(3));
        if let Err(error) = result {
            assert!(matches!(error, MdnsError::Daemon(_)));
        }
    }
}
