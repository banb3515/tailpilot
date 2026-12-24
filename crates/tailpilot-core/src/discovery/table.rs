//! 후보와 프로브 결과를 origin 기준으로 합쳐 장치 목록을 만든다. 네트워크를 쓰지 않는다.

use std::collections::{BTreeMap, BTreeSet};

use super::candidates::{Candidate, network_path, tailnet_address};
use crate::address::{AddressError, HostAddress, HostKind};
use crate::lenient::non_empty;
use crate::model::{Device, DeviceSource, DeviceStatus, normalize_device_type, normalize_os};
use crate::probe::ProbeOutcome;
use crate::store::SavedHost;
use crate::tailscale::TailnetSnapshot;

/// 장치 한 대에 대해 지금까지 모은 정보.
#[derive(Debug, Clone)]
struct Entry {
    address: HostAddress,
    saved: Option<SavedHost>,
    sources: BTreeSet<DeviceSource>,
    host_name: Option<String>,
    reported_name: Option<String>,
    os: Option<String>,
    device_type: Option<String>,
    network_path: Option<String>,
    last_seen: Option<String>,
    /// 탐색 수단이 「지금 꺼져 있다」고 알려 줬다. 프로브 결과가 나오기 전에 오프라인으로 보여 준다.
    known_offline: bool,
    /// 프로브 결과. 아직이면 `None`.
    outcome: Option<ProbeOutcome>,
}

impl Entry {
    fn from_saved(address: HostAddress, saved: &SavedHost) -> Self {
        Self {
            address,
            saved: Some(saved.clone()),
            sources: BTreeSet::from([DeviceSource::Saved]),
            host_name: None,
            reported_name: None,
            os: None,
            device_type: None,
            network_path: None,
            last_seen: None,
            known_offline: false,
            outcome: None,
        }
    }

    fn from_candidate(candidate: Candidate) -> Self {
        Self {
            address: candidate.address,
            saved: None,
            sources: BTreeSet::from([candidate.source]),
            host_name: candidate.host_name,
            reported_name: candidate.reported_name,
            os: candidate.os,
            device_type: candidate.device_type,
            network_path: candidate.network_path,
            last_seen: candidate.last_seen,
            known_offline: !candidate.reachable,
            outcome: None,
        }
    }

    /// 같은 장치를 다른 탐색 수단이 또 찾았을 때 정보를 합친다. Tailscale 이 알려 준 값을 먼저 믿는다.
    fn merged(&self, candidate: Candidate) -> Self {
        let from_tailscale = candidate.source == DeviceSource::Tailscale;
        let prefer_new = |new: Option<String>, old: &Option<String>| {
            if from_tailscale {
                new.or_else(|| old.clone())
            } else {
                old.clone().or(new)
            }
        };
        let mut sources = self.sources.clone();
        sources.insert(candidate.source);
        Self {
            sources,
            host_name: prefer_new(candidate.host_name, &self.host_name),
            reported_name: self.reported_name.clone().or(candidate.reported_name),
            os: prefer_new(candidate.os, &self.os),
            device_type: self.device_type.clone().or(candidate.device_type),
            network_path: prefer_new(candidate.network_path, &self.network_path),
            last_seen: prefer_new(candidate.last_seen, &self.last_seen),
            known_offline: if from_tailscale {
                !candidate.reachable
            } else {
                self.known_offline || !candidate.reachable
            },
            ..self.clone()
        }
    }

    /// 목록에 보일 상태. 저장되지 않은 장치는 TailRemote 호스트로 확인된 뒤에만 보인다.
    fn status(&self) -> Option<DeviceStatus> {
        let is_saved = self.saved.is_some();
        match &self.outcome {
            Some(ProbeOutcome::Host { .. }) => Some(DeviceStatus::Online),
            Some(ProbeOutcome::NeedsPairing { .. }) => Some(DeviceStatus::NeedsPairing),
            Some(ProbeOutcome::NotTailRemote | ProbeOutcome::Unreachable) => {
                is_saved.then_some(DeviceStatus::Offline)
            }
            None if !is_saved => None,
            None if self.known_offline => Some(DeviceStatus::Offline),
            None => Some(DeviceStatus::Probing),
        }
    }

    /// 목록의 한 줄. 보이지 않아야 하는 장치는 `None`.
    fn device(&self) -> Option<Device> {
        self.status().map(|status| self.device_with(status))
    }

    fn device_with(&self, status: DeviceStatus) -> Device {
        let origin = self.address.origin();
        let probed = Probed::from_outcome(self.outcome.as_ref());
        let saved_os = self.saved_text(|saved| &saved.os);
        let saved_type = self.saved_text(|saved| &saved.device_type);
        Device {
            id: origin.clone(),
            origin,
            kind: self.address.kind(),
            name: self.display_name(probed.name.clone()),
            alias: self.saved_text(|saved| &saved.alias),
            host_label: self.address.host_label(),
            os: self
                .os
                .clone()
                .or(saved_os)
                .and_then(|os| normalize_os(&os)),
            device_type: probed
                .device_type
                .or_else(|| self.device_type.clone())
                .or(saved_type)
                .and_then(|kind| normalize_device_type(&kind)),
            status,
            latency_ms: probed.latency_ms,
            network_path: (status == DeviceStatus::Online)
                .then(|| self.network_path.clone())
                .flatten(),
            viewing: probed.viewing,
            last_seen: (status == DeviceStatus::Offline)
                .then(|| self.last_seen.clone())
                .flatten(),
            sources: self.sources.iter().copied().collect(),
            saved: self.saved.is_some(),
        }
    }

    /// 표시 이름: 별칭 > 호스트가 알려준 이름(방금 > 다른 수단 > 지난번) > Tailscale HostName > 주소.
    fn display_name(&self, probed_name: Option<String>) -> String {
        self.saved_text(|saved| &saved.alias)
            .or(probed_name)
            .or_else(|| self.reported_name.clone())
            .or_else(|| self.saved_text(|saved| &saved.last_name))
            .or_else(|| self.host_name.clone())
            .unwrap_or_else(|| self.address.host_label())
    }

    fn saved_text(&self, pick: impl Fn(&SavedHost) -> &Option<String>) -> Option<String> {
        self.saved
            .as_ref()
            .and_then(|saved| pick(saved).as_deref())
            .and_then(non_empty)
    }
}

/// 프로브 응답에서 장치 표시에 쓰는 값.
#[derive(Debug, Default)]
struct Probed {
    name: Option<String>,
    device_type: Option<String>,
    viewing: bool,
    latency_ms: Option<u32>,
}

impl Probed {
    fn from_outcome(outcome: Option<&ProbeOutcome>) -> Self {
        match outcome {
            Some(ProbeOutcome::Host {
                name,
                device_type,
                viewing,
                latency_ms,
            }) => Self {
                name: non_empty(name),
                device_type: device_type.clone(),
                viewing: *viewing,
                latency_ms: Some(*latency_ms),
            },
            Some(ProbeOutcome::NeedsPairing { latency_ms }) => Self {
                latency_ms: Some(*latency_ms),
                ..Self::default()
            },
            Some(ProbeOutcome::NotTailRemote | ProbeOutcome::Unreachable) | None => Self::default(),
        }
    }
}

/// 저장된 호스트 한 대와 그 프로브 결과로 목록의 한 줄을 만든다.
///
/// 탐색을 돌리지 않고 호스트 하나만 확인할 때(주소를 직접 추가할 때) 쓴다.
/// 이름과 상태를 정하는 규칙은 탐색과 같다. TailRemote 가 아니거나 닿지 않으면 `offline` 이다.
pub fn device_from_probe(saved: &SavedHost, outcome: ProbeOutcome) -> Result<Device, AddressError> {
    let address = HostAddress::parse_origin(&saved.origin)?;
    let entry = Entry {
        outcome: Some(outcome),
        ..Entry::from_saved(address, saved)
    };
    // 저장된 호스트는 프로브가 끝나면 항상 보이는 상태를 가진다.
    let status = entry.status().unwrap_or(DeviceStatus::Offline);
    Ok(entry.device_with(status))
}

/// origin 으로 묶은 장치 표.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeviceTable {
    entries: BTreeMap<String, Entry>,
    /// 저장된 호스트의 origin. 저장한 순서다.
    saved_order: Vec<String>,
}

impl DeviceTable {
    /// 저장된 호스트로 표를 만든다. 프로브를 시작할 주소를 같이 돌려준다.
    pub(crate) fn with_saved(saved: &[SavedHost]) -> (Self, Vec<HostAddress>) {
        let mut table = Self::default();
        let mut to_probe = Vec::new();
        for host in saved {
            let address = match HostAddress::parse_origin(&host.origin) {
                Ok(address) => address,
                Err(error) => {
                    log::warn!("저장된 호스트의 주소를 해석하지 못해 건너뜁니다: {error}");
                    continue;
                }
            };
            let origin = address.origin();
            if table.entries.contains_key(&origin) {
                continue;
            }
            table
                .entries
                .insert(origin.clone(), Entry::from_saved(address.clone(), host));
            table.saved_order.push(origin);
            to_probe.push(address);
        }
        (table, to_probe)
    }

    /// 후보를 합친다. 새로 프로브를 시작할 주소를 돌려준다.
    ///
    /// 이미 있는 장치는 정보만 합치고, 꺼져 있다고 알려진 새 장치는 표에 올리지 않는다.
    pub(crate) fn add_candidates(&mut self, candidates: Vec<Candidate>) -> Vec<HostAddress> {
        let mut to_probe = Vec::new();
        for candidate in candidates {
            let origin = candidate.address.origin();
            if let Some(entry) = self.entries.get(&origin) {
                let merged = entry.merged(candidate);
                self.entries.insert(origin, merged);
            } else if candidate.reachable {
                to_probe.push(candidate.address.clone());
                self.entries
                    .insert(origin, Entry::from_candidate(candidate));
            }
        }
        to_probe
    }

    /// 프로브 결과를 적는다. 표에 없는 주소는 무시한다.
    pub(crate) fn record_outcome(&mut self, origin: &str, outcome: ProbeOutcome) {
        if let Some(entry) = self.entries.get_mut(origin) {
            entry.outcome = Some(outcome);
        }
    }

    /// 새 스냅숏으로 경로 정보만 갱신한다. 프로브가 오간 뒤에야 직접 연결이 잡히기 때문이다.
    pub(crate) fn refresh_network_paths(&mut self, snapshot: &TailnetSnapshot) {
        for peer in &snapshot.peers {
            let Some(origin) = tailnet_address(&peer.dns_name).map(|address| address.origin())
            else {
                continue;
            };
            if let Some(entry) = self.entries.get_mut(&origin) {
                entry.network_path = network_path(peer);
            }
        }
    }

    /// 온라인으로 확인된, 저장된 Tailscale 모드 호스트. 저장한 순서다.
    pub(crate) fn online_saved_tailnet_hosts(&self) -> Vec<HostAddress> {
        self.saved_order
            .iter()
            .filter_map(|origin| self.entries.get(origin))
            .filter(|entry| entry.address.kind() == HostKind::Tailnet)
            .filter(|entry| entry.status() == Some(DeviceStatus::Online))
            .map(|entry| entry.address.clone())
            .collect()
    }

    /// 온라인으로 확인된 Tailscale 모드 장치가 있는가.
    pub(crate) fn has_online_tailnet_device(&self) -> bool {
        self.entries.values().any(|entry| {
            entry.address.kind() == HostKind::Tailnet
                && entry.status() == Some(DeviceStatus::Online)
        })
    }

    /// 지금 보여 줄 장치 목록. 정렬되어 있다.
    pub(crate) fn devices(&self) -> Vec<Device> {
        let mut devices: Vec<Device> = self.entries.values().filter_map(Entry::device).collect();
        sort_devices(&mut devices);
        devices
    }
}

/// 장치 목록을 제자리에서 정렬한다. `online`, `needsPairing`, `probing`, `offline` 순이고 그 안에서는 이름순이다.
pub fn sort_devices(devices: &mut [Device]) {
    devices.sort_by_cached_key(|device| {
        (
            status_rank(device.status),
            device.name.to_lowercase(),
            device.origin.clone(),
        )
    });
}

fn status_rank(status: DeviceStatus) -> u8 {
    match status {
        DeviceStatus::Online => 0,
        DeviceStatus::NeedsPairing => 1,
        DeviceStatus::Probing => 2,
        DeviceStatus::Offline => 3,
    }
}

#[cfg(test)]
mod tests;
