// 가짜 셸이 장치 목록을 다듬는 순수 함수.

import type { DeviceSource } from '../types';
import { lanHost, tailnetHost } from './fixtures';
import type { MockHost } from './fixtures';
import type { MockParsedInput } from './parseInput';

const MDNS_SOURCE: DeviceSource = 'mdns';

/** 직접 추가한 새 장치. 탐색으로 찾은 것이 아니므로 출처는 `saved` 뿐이다. */
export function hostFromInput(parsed: MockParsedInput, now: number): MockHost {
  const label = parsed.host.split('.')[0];
  const host =
    parsed.kind === 'tailnet'
      ? tailnetHost(label, label, now, { deviceType: 'desktop', latencyMs: 28, networkPath: 'direct' })
      : lanHost(parsed.host, parsed.host, now, {
          deviceType: 'desktop',
          latencyMs: 5,
          status: parsed.token ? 'online' : 'needsPairing',
        });
  return {
    ...host,
    device: {
      ...host.device,
      id: parsed.origin,
      origin: parsed.origin,
      hostLabel: parsed.hostLabel,
      sources: ['saved'],
      saved: true,
    },
  };
}

export function withSavedSource(sources: readonly DeviceSource[]): DeviceSource[] {
  return sources.includes('saved') ? [...sources] : [...sources, 'saved'];
}

/** 같은 네트워크 검색이 돌지 않을 때의 모습: 검색으로만 알던 장치는 사라지고, 나머지는 그 출처만 잃는다. */
export function withoutMdns(host: MockHost): MockHost[] {
  if (!host.device.sources.includes(MDNS_SOURCE)) return [host];
  const sources = host.device.sources.filter((source) => source !== MDNS_SOURCE);
  return sources.length === 0 ? [] : [{ ...host, device: { ...host.device, sources } }];
}
