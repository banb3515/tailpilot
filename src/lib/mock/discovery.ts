// 가짜 탐색 결과를 만드는 순수 함수들. 실제 탐색(crates/tailpilot-core 의 discovery)과 같은 순서로 내보낸다.

import type { Device, DeviceStatus, DiscoveryReport, ProviderState, TailnetInfo } from '../types';
import type { MockHost } from './fixtures';

const STATUS_RANK: Record<DeviceStatus, number> = {
  online: 0,
  needsPairing: 1,
  probing: 2,
  offline: 3,
};

export function sortDevices(devices: readonly Device[]): Device[] {
  return [...devices].sort(
    (a, b) => STATUS_RANK[a.status] - STATUS_RANK[b.status] || a.name.localeCompare(b.name),
  );
}

/** 프로브 결과가 아직 없는 저장된 호스트의 모습. */
function asProbing(device: Device): Device {
  return { ...device, status: 'probing', latencyMs: null, networkPath: null, viewing: false, lastSeen: null };
}

export interface ReportContext {
  tailnet: TailnetInfo;
  mdns: ProviderState;
  startedAt: number;
  /** 지금 연결된 Viewer 가 있는 장치 id. `viewing` 을 채우는 데 쓴다. */
  viewingIds: ReadonlySet<string>;
}

function withViewing(device: Device, viewingIds: ReadonlySet<string>): Device {
  return { ...device, viewing: device.status === 'online' && viewingIds.has(device.id) };
}

/**
 * `revealed` 단계까지의 중간 결과.
 * 0 단계는 저장된 호스트만 `probing` 으로 내보내고, 단계가 오를수록 프로브가 끝난 장치가 늘어난다.
 */
export function partialReport(
  hosts: readonly MockHost[],
  revealed: number,
  waves: number,
  context: ReportContext,
): DiscoveryReport {
  const devices: Device[] = [];
  hosts.forEach((host, index) => {
    const done = index % waves < revealed;
    if (done) devices.push(withViewing(host.device, context.viewingIds));
    else if (host.device.saved) devices.push(asProbing(host.device));
  });
  return {
    devices: sortDevices(devices),
    tailnet: context.tailnet,
    mdns: context.mdns,
    complete: false,
    startedAt: context.startedAt,
  };
}

export function finalReport(hosts: readonly MockHost[], context: ReportContext): DiscoveryReport {
  return {
    devices: sortDevices(hosts.map((host) => withViewing(host.device, context.viewingIds))),
    tailnet: context.tailnet,
    mdns: context.mdns,
    complete: true,
    startedAt: context.startedAt,
  };
}
