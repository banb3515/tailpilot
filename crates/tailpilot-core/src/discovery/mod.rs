//! 장치 탐색. 저장된 호스트, Tailscale, mDNS, 다른 호스트의 `/api/peers` 를 모아 프로브한다.
//!
//! 구성:
//! - `candidates`: 탐색 수단의 결과를 후보로 바꾼다(순수 함수).
//! - `table`: 후보와 프로브 결과를 origin 으로 합치고 정렬한다(순수 함수).
//! - `known`: 진행 중인 보고서와 끝난 보고서에서 「지금 아는 것」을 찾는다(순수 함수).
//! - `session`: 진행 상태. 결과를 받아 다음에 할 일을 정한다(순수 함수).
//! - 이 파일: 실제 입출력을 돌리고 결과가 바뀔 때마다 알린다.

mod candidates;
mod known;
mod session;
mod table;

#[cfg(test)]
mod tests;

use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::future::BoxFuture;
use futures::stream::{FuturesUnordered, StreamExt};
use tokio::sync::Semaphore;

use crate::address::HostAddress;
use crate::mdns::{self, MdnsError, MdnsHost};
use crate::model::DiscoveryReport;
use crate::probe::{PeerRow, ProbeError, ProbeOutcome, Prober};
use crate::store::SavedHost;
use crate::tailscale::{self, PollGate, TailnetSnapshot, TailscaleError};
use session::{Action, Event, Session};

pub(crate) use candidates::tailnet_address;
pub use candidates::{
    Candidate, mdns_candidates, network_path, peer_candidates, tailnet_candidates,
};
pub use known::{known_device, known_suffix};
pub use table::{device_from_probe, sort_devices};

/// 동시에 보내는 프로브 수의 기본값. 원본(Windows, Linux)과 같다.
pub const DEFAULT_PROBE_CONCURRENCY: usize = 16;
/// mDNS 를 찾는 시간의 기본값.
pub const DEFAULT_MDNS_DURATION: Duration = Duration::from_millis(1500);

/// 탐색 설정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryOptions {
    /// Tailscale CLI 로 tailnet 장치를 찾는다. 끄면 저장된 호스트의 `/api/peers` 로 대신한다.
    pub use_tailscale: bool,
    /// mDNS 로 같은 LAN 의 호스트를 찾는다. Android 에서는 켜도 쓰지 않는다.
    pub use_mdns: bool,
    pub mdns_duration: Duration,
    /// 동시에 보내는 프로브 수. 0 은 1 로 본다.
    pub concurrency: usize,
}

impl Default for DiscoveryOptions {
    fn default() -> Self {
        Self {
            use_tailscale: true,
            use_mdns: true,
            mdns_duration: DEFAULT_MDNS_DURATION,
            concurrency: DEFAULT_PROBE_CONCURRENCY,
        }
    }
}

/// 탐색을 한 번 돌린다.
///
/// 보이는 결과가 바뀔 때마다 `on_update` 를 부른다. 처음에는 저장된 호스트가 `probing` 으로 나가고,
/// 마지막에는 `complete: true` 인 보고서가 나간다. 돌려주는 값은 그 마지막 보고서다.
pub async fn discover(
    saved: &[SavedHost],
    options: &DiscoveryOptions,
    prober: &Prober,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport {
    let backend = LiveBackend { prober, gate: None };
    run(&backend, saved, options, unix_millis_now(), on_update).await
}

/// [`discover`] 와 같되 Tailscale 상태를 `gate` 를 거쳐 읽는다.
///
/// 앱은 탐색을 10초마다 돌린다. 문지기는 Windows 에서 트레이 앱이 꺼져 있을 때 그 읽기를 줄이고,
/// 첫 화면의 상태 줄과 CLI 실행 한 번을 같이 쓰게 한다. 다른 플랫폼에서는 [`discover`] 와 똑같이 돈다.
pub async fn discover_with_gate(
    saved: &[SavedHost],
    options: &DiscoveryOptions,
    prober: &Prober,
    gate: &PollGate,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport {
    let backend = LiveBackend {
        prober,
        gate: Some(gate),
    };
    run(&backend, saved, options, unix_millis_now(), on_update).await
}

fn unix_millis_now() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        // 시계가 1970년 이전이면 0 으로 둔다. 보고서의 표시용 값이라 탐색에는 영향이 없다.
        Err(_) => 0,
    }
}

/// 탐색이 쓰는 입출력. 테스트에서는 가짜로 바꾼다.
trait Backend: Sync {
    fn tailnet(&self) -> impl Future<Output = Result<TailnetSnapshot, TailscaleError>> + Send;
    fn mdns(
        &self,
        duration: Duration,
    ) -> impl Future<Output = Result<Vec<MdnsHost>, MdnsError>> + Send;
    fn probe(&self, address: &HostAddress) -> impl Future<Output = ProbeOutcome> + Send;
    fn peers(
        &self,
        address: &HostAddress,
    ) -> impl Future<Output = Result<Vec<PeerRow>, ProbeError>> + Send;
}

/// 실제 Tailscale CLI, mDNS, HTTP 를 쓰는 입출력.
struct LiveBackend<'a> {
    prober: &'a Prober,
    /// 있으면 Tailscale 상태를 이 문지기를 거쳐 읽는다.
    gate: Option<&'a PollGate>,
}

impl Backend for LiveBackend<'_> {
    async fn tailnet(&self) -> Result<TailnetSnapshot, TailscaleError> {
        match self.gate {
            Some(gate) => gate.snapshot().await,
            None => tailscale::snapshot().await,
        }
    }

    async fn mdns(&self, duration: Duration) -> Result<Vec<MdnsHost>, MdnsError> {
        mdns::browse(duration).await
    }

    async fn probe(&self, address: &HostAddress) -> ProbeOutcome {
        self.prober.probe(address).await
    }

    async fn peers(&self, address: &HostAddress) -> Result<Vec<PeerRow>, ProbeError> {
        self.prober.peers(address).await
    }
}

/// 바뀐 보고서만 내보낸다.
struct Publisher<'a> {
    on_update: &'a (dyn Fn(&DiscoveryReport) + Send + Sync),
    last: Option<DiscoveryReport>,
}

impl Publisher<'_> {
    fn publish(&mut self, report: DiscoveryReport) {
        if self.last.as_ref() != Some(&report) {
            (self.on_update)(&report);
            self.last = Some(report);
        }
    }
}

async fn run<B: Backend>(
    backend: &B,
    saved: &[SavedHost],
    options: &DiscoveryOptions,
    started_at: u64,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport {
    let limiter = Semaphore::new(options.concurrency.max(1));
    let mut publisher = Publisher {
        on_update,
        last: None,
    };
    let (mut session, first_actions) = Session::start(saved, options, started_at);
    let mut running: FuturesUnordered<BoxFuture<'_, Event>> = FuturesUnordered::new();
    for action in first_actions {
        running.push(perform(backend, &limiter, options.mdns_duration, action));
    }
    publisher.publish(session.report(false));

    // 모든 상태 변경이 이 루프 한 곳에서 일어나므로 내보내는 보고서는 항상 앞뒤가 맞는다.
    while let Some(event) = running.next().await {
        for action in session.handle(event) {
            running.push(perform(backend, &limiter, options.mdns_duration, action));
        }
        publisher.publish(session.report(false));
    }

    let report = session.report(true);
    publisher.publish(report.clone());
    report
}

/// 할 일 하나를 실행하는 future 를 만든다. 프로브만 동시 실행 수를 제한한다.
fn perform<'a, B: Backend>(
    backend: &'a B,
    limiter: &'a Semaphore,
    mdns_duration: Duration,
    action: Action,
) -> BoxFuture<'a, Event> {
    Box::pin(async move {
        match action {
            Action::ReadTailnet => Event::Tailnet(backend.tailnet().await),
            Action::BrowseMdns => Event::Mdns(backend.mdns(mdns_duration).await),
            Action::Probe(address) => {
                // 세마포어를 닫는 코드가 없어서 실패하지 않는다. 실패해도 허가 없이 프로브할 뿐이다.
                let _permit = limiter.acquire().await;
                let outcome = backend.probe(&address).await;
                Event::Probed {
                    origin: address.origin(),
                    outcome,
                }
            }
            Action::FetchPeers(address) => {
                let result = backend.peers(&address).await;
                Event::Peers {
                    asked: address,
                    result,
                }
            }
            Action::RefreshPaths => Event::PathsRefreshed(backend.tailnet().await),
        }
    })
}
