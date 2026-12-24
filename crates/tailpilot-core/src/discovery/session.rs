//! 탐색 한 번의 진행 상태. 「무슨 일이 일어났다」를 받아 「다음에 할 일」을 돌려주는 순수한 상태 기계다.
//!
//! 실제 입출력은 `mod.rs` 의 실행부가 맡는다. 그래서 이 파일은 네트워크 없이 테스트할 수 있다.

use std::collections::BTreeSet;

use super::DiscoveryOptions;
use super::candidates::{mdns_candidates, peer_candidates, tailnet_candidates};
use super::table::DeviceTable;
use crate::address::HostAddress;
use crate::mdns::{MdnsError, MdnsHost};
use crate::model::{DiscoveryReport, ProviderState, TailnetInfo};
use crate::probe::{PeerRow, ProbeError, ProbeOutcome};
use crate::store::SavedHost;
use crate::tailscale::{TailnetSnapshot, TailscaleError};

/// `/api/peers` 를 물어볼 호스트 수의 상한. 옛 버전 호스트는 404 로 답하므로 몇 대까지는 차례로 물어본다.
const MAX_PEERS_ATTEMPTS: usize = 3;

/// 실행부가 해야 할 입출력.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    ReadTailnet,
    BrowseMdns,
    Probe(HostAddress),
    FetchPeers(HostAddress),
    /// 프로브가 끝난 뒤 Tailscale 상태를 다시 읽어 경로(직접·중계)를 갱신한다.
    RefreshPaths,
}

/// 입출력이 끝나서 돌아온 결과.
#[derive(Debug)]
pub(crate) enum Event {
    Tailnet(Result<TailnetSnapshot, TailscaleError>),
    Mdns(Result<Vec<MdnsHost>, MdnsError>),
    Probed {
        origin: String,
        outcome: ProbeOutcome,
    },
    Peers {
        asked: HostAddress,
        result: Result<Vec<PeerRow>, ProbeError>,
    },
    PathsRefreshed(Result<TailnetSnapshot, TailscaleError>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TailnetPhase {
    Pending,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    NotStarted,
    InFlight,
    Done,
}

/// 탐색 한 번의 상태.
#[derive(Debug)]
pub(crate) struct Session {
    table: DeviceTable,
    tailnet: TailnetInfo,
    mdns: ProviderState,
    started_at: u64,
    tailnet_phase: TailnetPhase,
    self_dns_name: Option<String>,
    self_ips: Vec<String>,
    /// mDNS 결과를 아직 표에 반영하지 않았다.
    mdns_pending: bool,
    /// Tailscale 결과보다 먼저 온 mDNS 결과. 자기 자신을 가려내려면 Tailscale 결과가 필요해서 잡아 둔다.
    held_mdns: Option<Result<Vec<MdnsHost>, MdnsError>>,
    probes_in_flight: usize,
    peers_step: Step,
    peers_asked: BTreeSet<String>,
    paths_step: Step,
}

impl Session {
    /// 저장된 호스트를 `probing` 으로 올리고 처음 할 일을 돌려준다.
    pub(crate) fn start(
        saved: &[SavedHost],
        options: &DiscoveryOptions,
        started_at: u64,
    ) -> (Self, Vec<Action>) {
        let (table, to_probe) = DeviceTable::with_saved(saved);
        let browse_mdns = options.use_mdns && cfg!(not(target_os = "android"));
        let session = Self {
            table,
            // 결과가 오기 전에는 경고할 것이 없으므로 `ok` 로 둔다.
            tailnet: TailnetInfo::without_snapshot(if options.use_tailscale {
                ProviderState::Ok
            } else {
                ProviderState::Unsupported
            }),
            mdns: if browse_mdns {
                ProviderState::Ok
            } else {
                ProviderState::Unsupported
            },
            started_at,
            tailnet_phase: if options.use_tailscale {
                TailnetPhase::Pending
            } else {
                TailnetPhase::Unavailable
            },
            self_dns_name: None,
            self_ips: Vec::new(),
            mdns_pending: browse_mdns,
            held_mdns: None,
            probes_in_flight: to_probe.len(),
            peers_step: Step::NotStarted,
            peers_asked: BTreeSet::new(),
            paths_step: Step::NotStarted,
        };
        let mut actions: Vec<Action> = to_probe.into_iter().map(Action::Probe).collect();
        if options.use_tailscale {
            actions.push(Action::ReadTailnet);
        }
        if browse_mdns {
            actions.push(Action::BrowseMdns);
        }
        (session, actions)
    }

    /// 결과 하나를 반영하고 이어서 할 일을 돌려준다.
    pub(crate) fn handle(&mut self, event: Event) -> Vec<Action> {
        let to_probe = match event {
            Event::Tailnet(Ok(snapshot)) => self.on_tailnet_ready(&snapshot),
            Event::Tailnet(Err(error)) => self.on_tailnet_unavailable(&error),
            Event::Mdns(result) => self.on_mdns(result),
            Event::Probed { origin, outcome } => {
                self.probes_in_flight = self.probes_in_flight.saturating_sub(1);
                self.table.record_outcome(&origin, outcome);
                Vec::new()
            }
            Event::Peers { asked, result } => self.on_peers(&asked, result),
            Event::PathsRefreshed(result) => self.on_paths_refreshed(result),
        };
        self.probes_in_flight += to_probe.len();
        let mut actions: Vec<Action> = to_probe.into_iter().map(Action::Probe).collect();
        actions.extend(self.next_peers_request());
        actions.extend(self.next_paths_refresh());
        actions
    }

    /// 지금 상태의 보고서.
    pub(crate) fn report(&self, complete: bool) -> DiscoveryReport {
        DiscoveryReport {
            devices: self.table.devices(),
            tailnet: self.tailnet.clone(),
            mdns: self.mdns.clone(),
            complete,
            started_at: self.started_at,
        }
    }

    fn on_tailnet_ready(&mut self, snapshot: &TailnetSnapshot) -> Vec<HostAddress> {
        self.tailnet = TailnetInfo::from_snapshot(snapshot);
        self.tailnet_phase = TailnetPhase::Ready;
        self.self_dns_name = snapshot.self_dns_name.clone();
        self.self_ips = snapshot.self_ips.clone();
        let mut to_probe = self.table.add_candidates(tailnet_candidates(snapshot));
        to_probe.extend(self.release_held_mdns());
        to_probe
    }

    fn on_tailnet_unavailable(&mut self, error: &TailscaleError) -> Vec<HostAddress> {
        self.tailnet = TailnetInfo::without_snapshot(ProviderState::from(error));
        self.tailnet_phase = TailnetPhase::Unavailable;
        self.release_held_mdns()
    }

    fn on_mdns(&mut self, result: Result<Vec<MdnsHost>, MdnsError>) -> Vec<HostAddress> {
        if self.tailnet_phase == TailnetPhase::Pending {
            self.held_mdns = Some(result);
            return Vec::new();
        }
        self.apply_mdns(result)
    }

    fn release_held_mdns(&mut self) -> Vec<HostAddress> {
        match self.held_mdns.take() {
            Some(result) => self.apply_mdns(result),
            None => Vec::new(),
        }
    }

    fn apply_mdns(&mut self, result: Result<Vec<MdnsHost>, MdnsError>) -> Vec<HostAddress> {
        self.mdns_pending = false;
        match result {
            Ok(hosts) => {
                self.mdns = ProviderState::Ok;
                let candidates =
                    mdns_candidates(&hosts, self.self_dns_name.as_deref(), &self.self_ips);
                self.table.add_candidates(candidates)
            }
            Err(MdnsError::Unsupported) => {
                self.mdns = ProviderState::Unsupported;
                Vec::new()
            }
            Err(error) => {
                self.mdns = ProviderState::Error {
                    detail: error.to_string(),
                };
                Vec::new()
            }
        }
    }

    fn on_peers(
        &mut self,
        asked: &HostAddress,
        result: Result<Vec<PeerRow>, ProbeError>,
    ) -> Vec<HostAddress> {
        match result {
            Ok(rows) => {
                self.peers_step = Step::Done;
                let candidates = peer_candidates(&rows, asked, self.self_dns_name.as_deref());
                self.table.add_candidates(candidates)
            }
            Err(error) => {
                // 다음 호스트에게 물어볼 수 있게 되돌린다.
                self.peers_step = Step::NotStarted;
                log::debug!("저장된 호스트에서 장치 목록을 얻지 못했습니다: {error}");
                Vec::new()
            }
        }
    }

    fn on_paths_refreshed(
        &mut self,
        result: Result<TailnetSnapshot, TailscaleError>,
    ) -> Vec<HostAddress> {
        self.paths_step = Step::Done;
        match result {
            Ok(snapshot) => self.table.refresh_network_paths(&snapshot),
            // 처음 읽은 경로 정보가 남아 있으므로 목록에는 영향이 없다.
            Err(error) => log::debug!("경로 정보를 갱신하지 못했습니다: {error}"),
        }
        Vec::new()
    }

    /// Tailscale 을 쓸 수 없을 때, 온라인인 저장된 Tailscale 모드 호스트에게 다른 장치를 물어본다.
    fn next_peers_request(&mut self) -> Option<Action> {
        let may_ask = self.tailnet_phase == TailnetPhase::Unavailable
            && self.peers_step == Step::NotStarted
            && self.peers_asked.len() < MAX_PEERS_ATTEMPTS;
        if !may_ask {
            return None;
        }
        let address = self
            .table
            .online_saved_tailnet_hosts()
            .into_iter()
            .find(|address| !self.peers_asked.contains(&address.origin()))?;
        self.peers_asked.insert(address.origin());
        self.peers_step = Step::InFlight;
        Some(Action::FetchPeers(address))
    }

    /// 프로브가 모두 끝나면 경로 정보를 한 번 갱신한다. 프로브가 오간 뒤에야 직접 연결이 잡힌다.
    fn next_paths_refresh(&mut self) -> Option<Action> {
        let ready = self.tailnet_phase == TailnetPhase::Ready
            && self.paths_step == Step::NotStarted
            && self.probes_in_flight == 0
            && !self.mdns_pending
            && self.table.has_online_tailnet_device();
        if !ready {
            return None;
        }
        self.paths_step = Step::InFlight;
        Some(Action::RefreshPaths)
    }
}

#[cfg(test)]
mod tests;
