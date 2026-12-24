// 장치 목록을 화면에 맞게 다듬는 순수 함수: 상태별 묶기, 탐색 중간 결과 합치기, 화면에서 먼저 반영하는 수정.

import type { Device, DeviceStatus } from './types';

/** 화면에 나오는 묶음 순서. */
export const STATUS_ORDER: readonly DeviceStatus[] = ['online', 'needsPairing', 'probing', 'offline'];

export interface DeviceGroup {
  status: DeviceStatus;
  devices: Device[];
}

function byName(a: Device, b: Device): number {
  return (
    a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }) ||
    a.id.localeCompare(b.id)
  );
}

/** 상태별로 묶고 그 안에서는 이름순으로 둔다. 빈 묶음은 내보내지 않는다. */
export function groupDevices(devices: readonly Device[]): DeviceGroup[] {
  return STATUS_ORDER.map((status) => ({
    status,
    devices: devices.filter((device) => device.status === status).sort(byName),
  })).filter((group) => group.devices.length > 0);
}

/**
 * 진행 중인 탐색의 중간 결과를 지금 보이는 목록에 합친다.
 *
 * 탐색은 저장된 호스트를 먼저 `probing` 으로 내보내고 결과가 나오는 대로 채운다.
 * 그대로 그리면 10초마다 줄이 「확인 중」으로 갔다 돌아오므로,
 * 이미 결과를 아는 장치는 새 결과가 올 때까지 원래 자리에 둔다.
 * 사라진 장치는 탐색이 끝난 결과에서만 지운다.
 */
export function mergePartial(current: readonly Device[], incoming: readonly Device[]): Device[] {
  const incomingById = new Map(incoming.map((device) => [device.id, device]));
  const currentIds = new Set(current.map((device) => device.id));

  const kept = current.map((known) => {
    const next = incomingById.get(known.id);
    if (!next) return known;
    const stillProbing = next.status === 'probing' && known.status !== 'probing';
    return stillProbing ? known : next;
  });
  const added = incoming.filter((device) => !currentIds.has(device.id));
  return [...kept, ...added];
}

export type DeviceEdit = (devices: readonly Device[]) => Device[];

/** 방금 추가한 장치를 다음 탐색 결과를 기다리지 않고 목록에 넣는다. */
export function upsertDeviceEdit(device: Device): DeviceEdit {
  return (devices) =>
    devices.some((known) => known.id === device.id)
      ? devices.map((known) => (known.id === device.id ? device : known))
      : [...devices, device];
}

/** 별칭을 바꾼다. 별칭을 지우면 원래 이름은 다음 탐색 결과가 알려준다. */
export function renameDeviceEdit(id: string, alias: string | null): DeviceEdit {
  return (devices) =>
    devices.map((device) =>
      device.id === id ? { ...device, alias, name: alias ?? device.name } : device,
    );
}

/** 저장 목록에서 지운다. 탐색으로도 보이는 장치는 줄을 남기고 저장 표시만 뗀다. */
export function removeDeviceEdit(id: string): DeviceEdit {
  return (devices) =>
    devices.flatMap((device) => {
      if (device.id !== id) return [device];
      const sources = device.sources.filter((source) => source !== 'saved');
      return sources.length === 0 ? [] : [{ ...device, saved: false, alias: null, sources }];
    });
}

export function countByStatus(devices: readonly Device[], status: DeviceStatus): number {
  return devices.filter((device) => device.status === status).length;
}
