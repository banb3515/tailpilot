// 테스트용 값 만들기. 주소는 전부 자리표시 값이다.

import type {
  AppInfo,
  Device,
  DiscoveryReport,
  FailureReason,
  HostDetails,
  LocalHostStatus,
  SetupStatus,
  TailnetInfo,
  TailscaleAccount,
  TailscaleStatus,
  ViewerState,
} from '../lib/types';

export const TEST_SUFFIX = 'tail1234.ts.net';

export function makeDevice(overrides: Partial<Device> = {}): Device {
  const origin = overrides.origin ?? overrides.id ?? `https://desk.${TEST_SUFFIX}:7443`;
  return {
    id: origin,
    origin,
    kind: 'tailnet',
    name: 'Desk iMac',
    alias: null,
    hostLabel: `desk.${TEST_SUFFIX}`,
    os: 'macos',
    deviceType: 'desktop',
    status: 'online',
    latencyMs: 39,
    networkPath: 'direct',
    viewing: false,
    lastSeen: null,
    sources: ['tailscale'],
    saved: false,
    ...overrides,
  };
}

export function makeLanDevice(overrides: Partial<Device> = {}): Device {
  return makeDevice({
    origin: 'http://192.168.0.10:7444',
    kind: 'direct',
    name: 'Living room PC',
    hostLabel: '192.168.0.10:7444',
    os: 'windows',
    latencyMs: 4,
    networkPath: null,
    sources: ['mdns', 'saved'],
    saved: true,
    ...overrides,
  });
}

export const TAILNET_OK: TailnetInfo = {
  provider: { state: 'ok' },
  suffix: TEST_SUFFIX,
  selfName: `my-laptop.${TEST_SUFFIX}`,
  httpsEnabled: true,
};

export function makeReport(overrides: Partial<DiscoveryReport> = {}): DiscoveryReport {
  return {
    devices: [],
    tailnet: TAILNET_OK,
    mdns: { state: 'ok' },
    complete: true,
    startedAt: 1_000,
    ...overrides,
  };
}

export function makeViewer(overrides: Partial<ViewerState> = {}): ViewerState {
  return {
    id: `https://desk.${TEST_SUFFIX}:7443`,
    phase: 'connected',
    title: 'Desk iMac · TailRemote',
    codec: 'H265',
    width: 2560,
    height: 1440,
    fps: 60,
    // 셸은 실패 기록이 아닌 상태에도 이 키를 빠뜨리지 않고 `null` 로 보낸다.
    reason: null,
    ...overrides,
  };
}

/**
 * 연결하지 못한 뒤에 남는 창 없는 실패 기록. 까닭(`reason`)이 실려 있고, 제목은 셸이 싣는 것처럼 장치의 표시 이름이다.
 * 기본값은 `makeDevice` 의 장치(Desk iMac)에 남은 기록이다.
 */
export function makeFailedOpen(reason: FailureReason, overrides: Partial<ViewerState> = {}): ViewerState {
  return makeViewer({
    phase: 'failed',
    title: 'Desk iMac',
    codec: null,
    width: null,
    height: null,
    fps: null,
    reason,
    ...overrides,
  });
}

export function makeHostDetails(overrides: Partial<HostDetails> = {}): HostDetails {
  return {
    name: 'Desk iMac',
    platform: 'macos',
    version: '2.4.0',
    displays: [
      { id: '1', name: 'Studio Display', width: 5120, height: 2880, refreshRate: 60, primary: true, isVirtual: false },
      { id: '2', name: 'Side Monitor', width: 1920, height: 1080, refreshRate: null, primary: false, isVirtual: false },
    ],
    connections: 0,
    sameDevice: false,
    ...overrides,
  };
}

export const TEST_ACCOUNTS: TailscaleAccount[] = [
  { id: '1a2b', label: 'user@example.com', detail: 'example.com', current: true },
  { id: '3c4d', label: 'user1234@github', detail: 'example-tailnet', current: false },
];

/** 기본값은 「연결됨, 계정 하나」다. 계정 메뉴를 보려면 `accounts` 와 `canSwitch` 를 준다. */
export function makeTailscaleStatus(overrides: Partial<TailscaleStatus> = {}): TailscaleStatus {
  return {
    phase: 'running',
    detail: null,
    tailnet: 'example.com',
    authUrl: null,
    accounts: [TEST_ACCOUNTS[0]],
    installed: true,
    canConnect: false,
    canSwitch: false,
    canOpenApp: true,
    vpnActive: null,
    vpnLooksLikeTailscale: null,
    downloadUrl: 'https://tailscale.com/download',
    ...overrides,
  };
}

export function makeLocalHostStatus(overrides: Partial<LocalHostStatus> = {}): LocalHostStatus {
  return {
    phase: 'running',
    version: '2.4.0',
    issues: [],
    readinessChecked: true,
    needsAdminApproval: false,
    downloadUrl: 'https://github.com/LewisOrton/tailremote/releases/latest',
    ...overrides,
  };
}

/** 기본값은 「안내를 이미 본 macOS」다. 처음 실행을 보려면 `onboardingSeen: false` 를 준다. */
export function makeSetupStatus(overrides: Partial<SetupStatus> = {}): SetupStatus {
  return {
    platform: 'macos',
    onboardingSeen: true,
    lanDiscovery: 'on',
    viewerWindow: 'maximized',
    pictureInPicture: true,
    swapCtrlCmd: true,
    inputSourceKey: true,
    items: [
      { id: 'tailscale', state: 'ok' },
      { id: 'lanDiscovery', state: 'ok' },
      { id: 'downloads', state: 'unknown' },
      { id: 'paste', state: 'unknown' },
    ],
    ...overrides,
  };
}

export const TEST_APP_INFO: AppInfo = {
  version: '0.1.1',
  platform: 'macos',
  mobile: false,
  testedUpstream: 'v2.5.0',
};
