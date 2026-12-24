//! 저장된 호스트의 기록과, 그 기록으로 탐색 결과를 다듬는 일.

use std::time::{SystemTime, UNIX_EPOCH};

use tailpilot_core::address::{HostAddress, HostKind};
use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, DiscoveryReport};
use tailpilot_core::store::{SavedHost, Store};

use crate::state::AppState;

const MAX_ALIAS_CHARS: usize = 60;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// 앞뒤 공백을 지우고 길이를 제한한다. 비면 별칭이 없는 것으로 본다.
pub fn clean_alias(alias: Option<String>) -> Option<String> {
    let trimmed: String = alias?.trim().chars().take(MAX_ALIAS_CHARS).collect();
    (!trimmed.is_empty()).then_some(trimmed)
}

/// 표시 이름: 별칭 > 호스트가 알려준 이름 > 주소.
pub fn display_name(saved: &SavedHost, addr: &HostAddress) -> String {
    saved
        .alias
        .clone()
        .or_else(|| saved.last_name.clone())
        .unwrap_or_else(|| addr.host_label())
}

/// 탐색으로 본 장치를 저장 형식으로 옮긴다(아직 저장되지 않은 장치를 처음 기록할 때).
pub fn saved_from_device(device: &Device) -> SavedHost {
    SavedHost {
        origin: device.origin.clone(),
        alias: device.alias.clone(),
        // 별칭이 있으면 `name` 이 별칭이라 호스트가 알려준 이름을 알 수 없다.
        last_name: device.alias.is_none().then(|| device.name.clone()),
        os: device.os.clone(),
        device_type: device.device_type.clone(),
        added_manually: false,
        last_connected_at: None,
    }
}

/// LAN 모드 호스트는 쿠키 없는 확인 요청에 늘 「인증 필요」로 답한다. 이 앱으로 연결에
/// 성공한 적이 있으면 WebView 에 쿠키가 남아 있으므로 「연결 가능」으로 보여 준다.
/// 쿠키가 만료됐거나 호스트가 코드를 바꿨다면 Viewer 가 스스로 코드를 다시 묻는다.
pub fn present(store: &Store, mut report: DiscoveryReport) -> DiscoveryReport {
    for device in &mut report.devices {
        let paired_before = device.kind == HostKind::Direct
            && device.status == DeviceStatus::NeedsPairing
            && store
                .get(&device.origin)
                .is_some_and(|saved| saved.last_connected_at.is_some());
        if paired_before {
            device.status = DeviceStatus::Online;
        }
    }
    tailpilot_core::discovery::sort_devices(&mut report.devices);
    report
}

/// 온라인으로 확인된 저장 호스트의 이름·종류를 저장소에 반영해, 꺼져 있을 때도 알아볼 수 있게 한다.
pub fn remember_seen(state: &AppState, report: &DiscoveryReport) {
    let mut store = state.store();
    for device in report
        .devices
        .iter()
        .filter(|device| device.saved && device.status == DeviceStatus::Online)
    {
        let Some(saved) = store.get(&device.origin).cloned() else {
            continue;
        };
        // 별칭이 있거나 이름을 못 받아 주소가 대신 들어간 경우에는 알던 이름을 그대로 둔다.
        let name_is_from_host = device.alias.is_none() && device.name != device.host_label;
        let last_name = if name_is_from_host {
            Some(device.name.clone())
        } else {
            saved.last_name.clone()
        };
        let next = SavedHost {
            last_name,
            os: device.os.clone().or_else(|| saved.os.clone()),
            device_type: device
                .device_type
                .clone()
                .or_else(|| saved.device_type.clone()),
            ..saved.clone()
        };
        if next == saved {
            continue;
        }
        if let Err(err) = store.upsert(next) {
            log::warn!("저장된 호스트 정보를 갱신하지 못함: {err}");
        }
    }
}

/// Viewer 가 실제로 연결됐을 때 부른다. 처음 연결된 장치는 이때 저장되어, 꺼져 있어도
/// 목록에 남는다. 연결하지 못한 장치는 저장하지 않는다.
pub fn remember_connected(state: &AppState, origin: &str) {
    let known = state
        .report()
        .and_then(|report| report.devices.into_iter().find(|d| d.origin == origin));
    let mut store = state.store();
    let base = match (store.get(origin).cloned(), known) {
        (Some(saved), _) => saved,
        (None, Some(device)) => saved_from_device(&device),
        (None, None) => SavedHost {
            origin: origin.to_string(),
            alias: None,
            last_name: None,
            os: None,
            device_type: None,
            added_manually: false,
            last_connected_at: None,
        },
    };
    let next = SavedHost {
        last_connected_at: Some(now_unix()),
        ..base
    };
    if let Err(err) = store.upsert(next) {
        log::warn!("최근 연결 기록을 저장하지 못함: {err}");
    }
}

/// 저장소 변경을 마지막 탐색 결과에도 반영한다(다음 탐색 전까지 화면이 맞게 보이도록).
pub fn mark_saved(device: &mut Device, saved: &SavedHost, addr: &HostAddress) {
    device.alias = saved.alias.clone();
    device.name = display_name(saved, addr);
    device.saved = true;
    if !device.sources.contains(&DeviceSource::Saved) {
        device.sources.push(DeviceSource::Saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tailpilot_core::model::{ProviderState, TailnetInfo};

    const LAN: &str = "http://192.168.0.10:7444";

    fn saved(origin: &str) -> SavedHost {
        SavedHost {
            origin: origin.to_string(),
            alias: None,
            last_name: None,
            os: None,
            device_type: None,
            added_manually: true,
            last_connected_at: None,
        }
    }

    fn device(origin: &str, status: DeviceStatus) -> Device {
        let addr = HostAddress::parse_origin(origin).expect("주소");
        Device {
            id: origin.to_string(),
            origin: origin.to_string(),
            kind: addr.kind(),
            name: addr.host_label(),
            alias: None,
            host_label: addr.host_label(),
            os: None,
            device_type: None,
            status,
            latency_ms: None,
            network_path: None,
            viewing: false,
            last_seen: None,
            sources: vec![DeviceSource::Mdns],
            saved: false,
        }
    }

    fn report(devices: Vec<Device>) -> DiscoveryReport {
        DiscoveryReport {
            devices,
            tailnet: TailnetInfo::without_snapshot(ProviderState::Ok),
            mdns: ProviderState::Ok,
            complete: true,
            started_at: 0,
        }
    }

    fn store_with(hosts: Vec<SavedHost>) -> (tempdir::Dir, Store) {
        let dir = tempdir::Dir::new();
        let mut store = Store::load(dir.path.join("hosts.json")).expect("저장소");
        for host in hosts {
            store.upsert(host).expect("저장");
        }
        (dir, store)
    }

    /// 의존성을 늘리지 않으려고 둔 최소한의 임시 폴더.
    mod tempdir {
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU32, Ordering};

        static NEXT: AtomicU32 = AtomicU32::new(0);

        pub struct Dir {
            pub path: PathBuf,
        }

        impl Dir {
            pub fn new() -> Self {
                let path = std::env::temp_dir().join(format!(
                    "tailpilot-hosts-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&path).expect("임시 폴더");
                Self { path }
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                // 정리 실패는 테스트 결과와 무관하다.
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }
    }

    #[test]
    fn alias_is_trimmed_limited_and_empty_means_none() {
        assert_eq!(
            clean_alias(Some("  책상  ".into())).as_deref(),
            Some("책상")
        );
        assert_eq!(clean_alias(Some("   ".into())), None);
        assert_eq!(clean_alias(None), None);
        let long = "가".repeat(MAX_ALIAS_CHARS + 10);
        assert_eq!(
            clean_alias(Some(long)).map(|a| a.chars().count()),
            Some(MAX_ALIAS_CHARS)
        );
    }

    #[test]
    fn display_name_prefers_alias_then_host_name_then_label() {
        let addr = HostAddress::parse_origin(LAN).expect("주소");
        let base = saved(LAN);
        assert_eq!(display_name(&base, &addr), "192.168.0.10:7444");
        let named = SavedHost {
            last_name: Some("DESK".into()),
            ..base.clone()
        };
        assert_eq!(display_name(&named, &addr), "DESK");
        let aliased = SavedHost {
            alias: Some("책상".into()),
            ..named
        };
        assert_eq!(display_name(&aliased, &addr), "책상");
    }

    #[test]
    fn lan_host_connected_before_is_presented_as_online() {
        let (_dir, store) = store_with(vec![SavedHost {
            last_connected_at: Some(1),
            ..saved(LAN)
        }]);
        let shown = present(
            &store,
            report(vec![device(LAN, DeviceStatus::NeedsPairing)]),
        );
        assert_eq!(shown.devices[0].status, DeviceStatus::Online);
    }

    #[test]
    fn lan_host_never_connected_keeps_needs_pairing() {
        let (_dir, store) = store_with(vec![saved(LAN)]);
        let shown = present(
            &store,
            report(vec![device(LAN, DeviceStatus::NeedsPairing)]),
        );
        assert_eq!(shown.devices[0].status, DeviceStatus::NeedsPairing);
        let (_dir, empty) = store_with(vec![]);
        let shown = present(
            &empty,
            report(vec![device(LAN, DeviceStatus::NeedsPairing)]),
        );
        assert_eq!(shown.devices[0].status, DeviceStatus::NeedsPairing);
    }

    #[test]
    fn offline_lan_host_is_not_promoted() {
        let (_dir, store) = store_with(vec![SavedHost {
            last_connected_at: Some(1),
            ..saved(LAN)
        }]);
        let shown = present(&store, report(vec![device(LAN, DeviceStatus::Offline)]));
        assert_eq!(shown.devices[0].status, DeviceStatus::Offline);
    }

    #[test]
    fn saved_from_device_keeps_host_name_only_without_alias() {
        let mut seen = device(LAN, DeviceStatus::Online);
        seen.name = "DESK".into();
        assert_eq!(saved_from_device(&seen).last_name.as_deref(), Some("DESK"));
        seen.alias = Some("책상".into());
        seen.name = "책상".into();
        let saved = saved_from_device(&seen);
        assert_eq!(saved.last_name, None);
        assert_eq!(saved.alias.as_deref(), Some("책상"));
        assert!(!saved.added_manually);
    }

    #[test]
    fn mark_saved_updates_name_and_sources_once() {
        let addr = HostAddress::parse_origin(LAN).expect("주소");
        let mut seen = device(LAN, DeviceStatus::Online);
        let host = SavedHost {
            alias: Some("책상".into()),
            ..saved(LAN)
        };
        mark_saved(&mut seen, &host, &addr);
        mark_saved(&mut seen, &host, &addr);
        assert_eq!(seen.name, "책상");
        assert!(seen.saved);
        assert_eq!(seen.sources, vec![DeviceSource::Mdns, DeviceSource::Saved]);
    }
}
