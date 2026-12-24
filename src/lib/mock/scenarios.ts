// `?mock=<이름>` 으로 고르는 가짜 셸 시나리오.

import type { AppInfo, CommandError, ProviderState, TailnetInfo } from '../types';
import {
  MOCK_TAILNET_SUFFIX,
  androidHosts,
  androidPeerHosts,
  defaultHosts,
  manyHosts,
  tailscaleOffHosts,
} from './fixtures';
import type { MockHost } from './fixtures';

export const MOCK_SCENARIOS = [
  'default',
  'empty',
  'tailscale-off',
  'android',
  'many',
  'error',
  // 아래는 나머지 상태를 브라우저에서 보기 위한 덤이다.
  'not-installed',
  'android-empty',
  'https-off',
  'fail',
] as const;

export type MockScenarioName = (typeof MOCK_SCENARIOS)[number];

export const DEFAULT_SCENARIO: MockScenarioName = 'default';

export interface MockScenario {
  appInfo: AppInfo;
  tailnet: TailnetInfo;
  mdns: ProviderState;
  hosts: MockHost[];
  /** 시작할 때 이미 연결돼 있는 Viewer 의 장치 id. */
  connectedViewerIds: string[];
  /** 있으면 `refresh_devices` 가 이 오류로 거절한다. */
  refreshError: CommandError | null;
  /** Tailscale 장치를 하나 추가하면 그 장치의 /api/peers 로 나타나는 나머지 장치. */
  peersAfterAdd: MockHost[];
}

const MOCK_VERSION = '0.1.0';
const MOCK_TESTED_UPSTREAM = 'v2.4.0';

const DESKTOP_APP: AppInfo = {
  version: MOCK_VERSION,
  platform: 'macos',
  mobile: false,
  testedUpstream: MOCK_TESTED_UPSTREAM,
};

const ANDROID_APP: AppInfo = {
  version: MOCK_VERSION,
  platform: 'android',
  mobile: true,
  testedUpstream: MOCK_TESTED_UPSTREAM,
};

const TAILNET_OK: TailnetInfo = {
  provider: { state: 'ok' },
  suffix: MOCK_TAILNET_SUFFIX,
  selfName: `my-laptop.${MOCK_TAILNET_SUFFIX}`,
  httpsEnabled: true,
};

function tailnetWithout(provider: ProviderState): TailnetInfo {
  return { provider, suffix: null, selfName: null, httpsEnabled: null };
}

const BASE: Omit<MockScenario, 'hosts'> = {
  appInfo: DESKTOP_APP,
  tailnet: TAILNET_OK,
  mdns: { state: 'ok' },
  connectedViewerIds: [],
  refreshError: null,
  peersAfterAdd: [],
};

export function buildScenario(name: MockScenarioName, now: number): MockScenario {
  switch (name) {
    case 'default': {
      const hosts = defaultHosts(now);
      return { ...BASE, hosts, connectedViewerIds: [hosts[0].device.id] };
    }
    case 'empty':
      return { ...BASE, hosts: [] };
    case 'tailscale-off':
      return {
        ...BASE,
        tailnet: tailnetWithout({ state: 'notRunning', detail: 'Stopped' }),
        hosts: tailscaleOffHosts(now),
      };
    case 'not-installed':
      return { ...BASE, tailnet: tailnetWithout({ state: 'notInstalled' }), hosts: [] };
    case 'android':
      return {
        ...BASE,
        appInfo: ANDROID_APP,
        tailnet: tailnetWithout({ state: 'unsupported' }),
        mdns: { state: 'unsupported' },
        hosts: androidHosts(now),
      };
    case 'android-empty':
      return {
        ...BASE,
        appInfo: ANDROID_APP,
        tailnet: tailnetWithout({ state: 'unsupported' }),
        mdns: { state: 'unsupported' },
        hosts: [],
        peersAfterAdd: androidPeerHosts(now),
      };
    case 'many':
      return { ...BASE, hosts: manyHosts(now) };
    case 'error':
      return {
        ...BASE,
        tailnet: tailnetWithout({ state: 'error', detail: 'tailscale status --json: timed out after 8s' }),
        hosts: tailscaleOffHosts(now),
      };
    case 'https-off':
      return {
        ...BASE,
        tailnet: { ...TAILNET_OK, httpsEnabled: false },
        hosts: tailscaleOffHosts(now),
      };
    case 'fail':
      return {
        ...BASE,
        hosts: [],
        refreshError: { code: 'internal', message: 'discovery task panicked (mock)' },
      };
  }
}

export function isScenarioName(value: string | null): value is MockScenarioName {
  return value !== null && (MOCK_SCENARIOS as readonly string[]).includes(value);
}
