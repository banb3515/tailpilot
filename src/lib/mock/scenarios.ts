// `?mock=<이름>` 으로 고르는 가짜 셸 시나리오와, 그 위에 한 가지씩 덮어쓰는 값.

import type { AppInfo, CommandError, LanDiscovery, ProviderState, TailnetInfo, TailscalePhase } from '../types';
import {
  MOCK_TAILNET_SUFFIX,
  androidHosts,
  androidLongestNameHost,
  androidPeerHosts,
  defaultHosts,
  manyHosts,
  tailscaleOffHosts,
} from './fixtures';
import type { MockHost } from './fixtures';
import type { MockLocalHostPreset } from './localHost';
import type { MockLanOutcome, MockSetupOptions } from './setup';
import { tailscalePreset } from './tailscale';
import type { MockTailscalePreset } from './tailscale';
import type { MockConnectFailure } from './viewers';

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
  // 처음 실행 안내와 플랫폼별 모습.
  'first-run',
  'windows',
  'windows-first-run',
  'android-first-run',
  // Android 에서 장치를 열어 `main` 이 호스트 페이지로 넘어가는 동안. 목록 화면으로 갈 답을 셸이 싣지 않는다.
  'android-opening',
  // Android 에서 셸이 열기를 포기한 뒤 다시 뜬 목록 화면. 한 장치에 「연결 실패」 표시가 남아 있다.
  'android-failed',
] as const;

export type MockScenarioName = (typeof MOCK_SCENARIOS)[number];

export const DEFAULT_SCENARIO: MockScenarioName = 'default';

/** 시나리오 위에 한 가지씩 덮어쓰는 값. 주소 표시줄에서는 `ts`, `host`, `lan`, `lanResult`, `setup`, `fail` 로 준다. */
export interface MockOverrides {
  tailscale?: MockTailscalePreset;
  connectFailure?: MockConnectFailure;
  localHost?: MockLocalHostPreset;
  lanDiscovery?: LanDiscovery;
  lanOutcome?: MockLanOutcome;
  onboardingSeen?: boolean;
}

export interface MockScenario {
  appInfo: AppInfo;
  tailnet: TailnetInfo;
  mdns: ProviderState;
  hosts: MockHost[];
  /** 시작할 때 이미 연결돼 있는 Viewer 의 장치 id. */
  connectedViewerIds: string[];
  /**
   * 시작할 때 「연결 실패」 표시가 남아 있는 장치의 id. Android 에서 셸이 열기를 포기하고 목록 화면을 다시 불렀을 때
   * `list_viewers` 가 이렇게 답한다(docs/ARCHITECTURE.md 7절 「열기 감시」).
   */
  failedViewerIds: string[];
  /** 있으면 `refresh_devices` 가 이 오류로 거절한다. */
  refreshError: CommandError | null;
  /** 있으면 어느 장치에 연결하든 호스트의 확인이 이 결과로 끝난다. 목록 위의 알림을 까닭별로 볼 때 쓴다. */
  connectFailure: MockConnectFailure | null;
  /** Tailscale 장치를 하나 추가하면 그 장치의 /api/peers 로 나타나는 나머지 장치. */
  peersAfterAdd: MockHost[];
  /** 이 기기의 Tailscale 이 시작할 때의 상태. */
  tailscale: MockTailscalePreset;
  /** 이 기기의 TailRemote 호스트가 시작할 때의 상태. */
  localHost: MockLocalHostPreset;
  setup: MockSetupOptions;
  /** Tailscale 이 연결되면 보이게 되는 장치. `null` 이면 목록이 그대로다. */
  hostsWhenConnected: MockHost[] | null;
  /**
   * 참이면 장치를 연 뒤로 목록 화면으로 갈 답(`get_devices`, `refresh_devices`, `add_host`, `host_details`)을
   * `withheld` 로 거절하고 두 이벤트(탐색, Viewer 상태)도 보내지 않는다. (docs/ARCHITECTURE.md 6절)
   * 실제 Android 에서는 그때 호스트의 페이지가 화면을 차지한다. 여기서는 목록 화면이 그대로 남아 있어서,
   * 페이지가 늦게 뜨는 동안 첫 화면이 그 거절을 조용히 넘기는지와 그 줄이 스스로 「연결 중」을 보이는지 볼 수 있다.
   * 페이지가 끝내 뜨지 않는 호스트와 같아서 기다림이 끝나지 않는다. 화면을 새로 고치면 풀린다.
   */
  withholdsLauncherReplies: boolean;
}

const MOCK_VERSION = '0.1.1';
const MOCK_TESTED_UPSTREAM = 'v2.4.0';

function app(platform: AppInfo['platform']): AppInfo {
  return { version: MOCK_VERSION, platform, mobile: platform === 'android', testedUpstream: MOCK_TESTED_UPSTREAM };
}

const DESKTOP_APP = app('macos');
const WINDOWS_APP = app('windows');
const ANDROID_APP = app('android');

export const MOCK_TAILNET_OK: TailnetInfo = {
  provider: { state: 'ok' },
  suffix: MOCK_TAILNET_SUFFIX,
  selfName: `my-laptop.${MOCK_TAILNET_SUFFIX}`,
  httpsEnabled: true,
};

function tailnetWithout(provider: ProviderState): TailnetInfo {
  return { provider, suffix: null, selfName: null, httpsEnabled: null };
}

const SEEN_SETUP: MockSetupOptions = { onboardingSeen: true, lanDiscovery: 'on', lanOutcome: 'ok' };
/** 처음 실행: 안내를 본 적이 없고, 같은 네트워크 검색은 아직 묻기 전이다. */
const FIRST_RUN_SETUP: MockSetupOptions = { onboardingSeen: false, lanDiscovery: 'ask', lanOutcome: 'ok' };

const BASE: Omit<MockScenario, 'hosts'> = {
  appInfo: DESKTOP_APP,
  tailnet: MOCK_TAILNET_OK,
  mdns: { state: 'ok' },
  connectedViewerIds: [],
  failedViewerIds: [],
  refreshError: null,
  connectFailure: null,
  peersAfterAdd: [],
  tailscale: 'running',
  localHost: 'running',
  setup: SEEN_SETUP,
  hostsWhenConnected: null,
  withholdsLauncherReplies: false,
};

const ANDROID_BASE: Omit<MockScenario, 'hosts'> = {
  ...BASE,
  appInfo: ANDROID_APP,
  tailnet: tailnetWithout({ state: 'unsupported' }),
  mdns: { state: 'unsupported' },
  tailscale: 'vpnOn',
  localHost: 'unsupported',
};

function defaultScenario(now: number): MockScenario {
  const hosts = defaultHosts(now);
  // 「시작」 버튼을 바로 볼 수 있게, 기본 시나리오에서는 이 기기의 호스트가 꺼져 있다.
  return { ...BASE, hosts, connectedViewerIds: [hosts[0].device.id], localHost: 'stopped' };
}

/** 포기한 열기 뒤의 목록 화면. 표시는 이름이 가장 긴 장치에 남겨, 좁은 화면에서 그 줄을 같이 볼 수 있게 한다. */
function androidFailedScenario(now: number): MockScenario {
  const marked = androidLongestNameHost(now);
  return {
    ...ANDROID_BASE,
    hosts: [...androidHosts(now), marked],
    failedViewerIds: [marked.device.id],
    withholdsLauncherReplies: true,
  };
}

function baseScenario(name: MockScenarioName, now: number): MockScenario {
  switch (name) {
    case 'default':
      return defaultScenario(now);
    case 'first-run':
      return { ...defaultScenario(now), setup: FIRST_RUN_SETUP };
    case 'windows':
      return { ...defaultScenario(now), appInfo: WINDOWS_APP, localHost: 'admin' };
    case 'windows-first-run':
      return { ...defaultScenario(now), appInfo: WINDOWS_APP, localHost: 'admin', setup: FIRST_RUN_SETUP };
    case 'empty':
      return { ...BASE, hosts: [] };
    case 'tailscale-off':
      return {
        ...BASE,
        tailnet: tailnetWithout({ state: 'notRunning', detail: 'Stopped' }),
        hosts: tailscaleOffHosts(now),
        tailscale: 'stopped',
        hostsWhenConnected: defaultHosts(now),
      };
    case 'not-installed':
      return { ...BASE, tailnet: tailnetWithout({ state: 'notInstalled' }), hosts: [], tailscale: 'notInstalled' };
    case 'android':
      return { ...ANDROID_BASE, hosts: androidHosts(now) };
    case 'android-first-run':
      return { ...ANDROID_BASE, hosts: androidHosts(now), setup: FIRST_RUN_SETUP };
    case 'android-empty':
      return { ...ANDROID_BASE, hosts: [], peersAfterAdd: androidPeerHosts(now) };
    case 'android-opening':
      return { ...ANDROID_BASE, hosts: androidHosts(now), withholdsLauncherReplies: true };
    case 'android-failed':
      return androidFailedScenario(now);
    case 'many':
      return { ...BASE, hosts: manyHosts(now) };
    case 'error':
      return {
        ...BASE,
        tailnet: tailnetWithout({ state: 'error', detail: 'tailscale status --json: timed out after 8s' }),
        hosts: tailscaleOffHosts(now),
        tailscale: 'error',
      };
    case 'https-off':
      return { ...BASE, tailnet: { ...MOCK_TAILNET_OK, httpsEnabled: false }, hosts: tailscaleOffHosts(now) };
    case 'fail':
      return {
        ...BASE,
        hosts: [],
        refreshError: { code: 'internal', message: 'discovery task panicked (mock)' },
      };
  }
}

/** 연결돼 있지 않을 때 Tailscale CLI 가 알려줄 법한 상태 이름. 탐색 결과의 `detail` 에 싣는다. */
const BACKEND_STATES: Partial<Record<TailscalePhase, string>> = {
  starting: 'Starting',
  stopped: 'Stopped',
  needsLogin: 'NeedsLogin',
  needsApproval: 'NeedsMachineAuth',
};

function providerFor(phase: TailscalePhase): ProviderState {
  if (phase === 'notInstalled') return { state: 'notInstalled' };
  if (phase === 'error') return { state: 'error', detail: 'tailscale status --json: timed out after 8s' };
  return { state: 'notRunning', detail: BACKEND_STATES[phase] ?? phase };
}

/** Tailscale 상태를 덮어쓰면 탐색 결과도 거기에 맞춘다. 연결돼 있지 않으면 tailnet 장치는 보이지 않는다. */
function withTailscale(scenario: MockScenario, preset: MockTailscalePreset, now: number): MockScenario {
  const { phase } = tailscalePreset(preset);
  // Android 는 저장된 호스트를 통해 장치를 찾으므로 목록이 Tailscale 상태에 매이지 않는다.
  if (phase === 'unknown') return { ...scenario, tailscale: preset };
  if (phase === 'running') {
    return {
      ...scenario,
      tailscale: preset,
      tailnet: scenario.tailnet.provider.state === 'ok' ? scenario.tailnet : MOCK_TAILNET_OK,
      hosts: scenario.hostsWhenConnected ?? scenario.hosts,
      hostsWhenConnected: null,
    };
  }
  return {
    ...scenario,
    tailscale: preset,
    tailnet: tailnetWithout(providerFor(phase)),
    hosts: tailscaleOffHosts(now),
    hostsWhenConnected: scenario.hostsWhenConnected ?? scenario.hosts,
    connectedViewerIds: [],
  };
}

export function buildScenario(name: MockScenarioName, now: number, overrides: MockOverrides = {}): MockScenario {
  const base = baseScenario(name, now);
  const scenario: MockScenario = {
    ...base,
    connectFailure: overrides.connectFailure ?? base.connectFailure,
    localHost: overrides.localHost ?? base.localHost,
    setup: {
      onboardingSeen: overrides.onboardingSeen ?? base.setup.onboardingSeen,
      lanDiscovery: overrides.lanDiscovery ?? base.setup.lanDiscovery,
      lanOutcome: overrides.lanOutcome ?? base.setup.lanOutcome,
    },
  };
  const { tailscale } = overrides;
  return tailscale && tailscale !== base.tailscale ? withTailscale(scenario, tailscale, now) : scenario;
}

export function isScenarioName(value: string | null): value is MockScenarioName {
  return value !== null && (MOCK_SCENARIOS as readonly string[]).includes(value);
}
