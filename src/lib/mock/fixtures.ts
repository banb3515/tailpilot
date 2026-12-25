// 가짜 셸이 쓰는 장치 데이터. 실제 주소가 아니라 전부 자리표시 값이다.

import type { Device, DeviceSource, DeviceStatus, DisplayInfo } from '../types';

export const MOCK_TAILNET_SUFFIX = 'tail1234.ts.net';
/** 계정을 바꿨을 때의 다른 tailnet. */
export const MOCK_SECOND_TAILNET_SUFFIX = 'tail5678.ts.net';
export const TAILNET_PORT = 7443;
export const DIRECT_PORT = 7444;

const DAY_MS = 24 * 60 * 60 * 1000;

/** 장치 하나의 「탐색이 끝났을 때 모습」과 가짜 셸이 따로 기억할 값. */
export interface MockHost {
  device: Device;
  /** 호스트가 알려준 이름. 별칭을 지우면 이 이름으로 돌아간다. */
  hostName: string;
  displays: DisplayInfo[];
}

interface HostOptions {
  os?: Device['os'];
  deviceType?: Device['deviceType'];
  status?: DeviceStatus;
  latencyMs?: number | null;
  networkPath?: string | null;
  alias?: string | null;
  saved?: boolean;
  sources?: DeviceSource[];
  offlineDays?: number;
  displays?: DisplayInfo[];
  /** 주지 않으면 기본 tailnet 이다. */
  suffix?: string;
}

const DESKTOP_DISPLAYS: DisplayInfo[] = [
  { id: '1', name: 'Studio Display', width: 5120, height: 2880, refreshRate: 60, primary: true, isVirtual: false },
  { id: '2', name: 'DELL U2720Q', width: 3840, height: 2160, refreshRate: 60, primary: false, isVirtual: false },
  { id: '4001', name: 'Virtual Display', width: 1920, height: 1080, refreshRate: 60, primary: false, isVirtual: true },
];

const LAPTOP_DISPLAYS: DisplayInfo[] = [
  { id: '1', name: 'Built-in Retina Display', width: 3024, height: 1964, refreshRate: 120, primary: true, isVirtual: false },
];

const SINGLE_DISPLAY: DisplayInfo[] = [
  { id: '1', name: 'Display 1', width: 2560, height: 1440, refreshRate: null, primary: true, isVirtual: false },
];

function defaultDisplays(deviceType: Device['deviceType']): DisplayInfo[] {
  if (deviceType === 'desktop') return DESKTOP_DISPLAYS;
  if (deviceType === 'laptop') return LAPTOP_DISPLAYS;
  return SINGLE_DISPLAY;
}

function buildHost(
  base: Pick<Device, 'origin' | 'kind' | 'hostLabel'>,
  hostName: string,
  now: number,
  options: HostOptions,
): MockHost {
  const status = options.status ?? 'online';
  const reachable = status === 'online' || status === 'needsPairing';
  const alias = options.alias ?? null;
  const deviceType = options.deviceType ?? null;
  const device: Device = {
    id: base.origin,
    origin: base.origin,
    kind: base.kind,
    name: alias ?? hostName,
    alias,
    hostLabel: base.hostLabel,
    os: options.os ?? null,
    deviceType,
    status,
    latencyMs: reachable ? (options.latencyMs ?? null) : null,
    networkPath: reachable ? (options.networkPath ?? null) : null,
    viewing: false,
    lastSeen:
      status === 'offline' && options.offlineDays !== undefined
        ? new Date(now - options.offlineDays * DAY_MS).toISOString()
        : null,
    sources: options.sources ?? ['tailscale'],
    saved: options.saved ?? false,
  };
  return { device, hostName, displays: options.displays ?? defaultDisplays(deviceType) };
}

export function tailnetHost(shortName: string, hostName: string, now: number, options: HostOptions = {}): MockHost {
  const hostLabel = `${shortName}.${options.suffix ?? MOCK_TAILNET_SUFFIX}`;
  return buildHost(
    { origin: `https://${hostLabel}:${TAILNET_PORT}`, kind: 'tailnet', hostLabel },
    hostName,
    now,
    options,
  );
}

export function lanHost(ip: string, hostName: string, now: number, options: HostOptions = {}): MockHost {
  const hostLabel = `${ip}:${DIRECT_PORT}`;
  return buildHost(
    { origin: `http://${hostLabel}`, kind: 'direct', hostLabel },
    hostName,
    now,
    { sources: ['mdns'], ...options },
  );
}

export function defaultHosts(now: number): MockHost[] {
  return [
    tailnetHost('desk', 'Desk iMac', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 39, networkPath: 'direct',
      saved: true, sources: ['tailscale', 'saved'],
    }),
    tailnetHost('studio', 'Studio Mac', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 12, networkPath: 'direct',
    }),
    tailnetHost('office-pc', 'OFFICE-PC', now, {
      os: 'windows', deviceType: 'desktop', latencyMs: 120, networkPath: 'relay:tok',
      saved: true, sources: ['tailscale', 'saved'],
    }),
    tailnetHost('build-box', 'build-box', now, {
      os: 'linux', latencyMs: 64, networkPath: 'relay:sea',
    }),
    lanHost('192.168.0.24', 'Mac mini', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 3,
    }),
    lanHost('192.168.0.10', 'LIVINGROOM-PC', now, {
      os: 'windows', deviceType: 'desktop', status: 'needsPairing', latencyMs: 4,
      alias: '거실 미니 PC', saved: true, sources: ['mdns', 'saved'],
    }),
    tailnetHost('travel-book', 'Travel MacBook', now, {
      os: 'macos', deviceType: 'laptop', status: 'offline', offlineDays: 3,
      saved: true, sources: ['tailscale', 'saved'],
    }),
  ];
}

/** 다른 계정으로 바꿨을 때 보이는 목록: 그 tailnet 의 장치와, 계정과 상관없는 같은 네트워크의 장치. */
export function secondAccountHosts(now: number): MockHost[] {
  const suffix = MOCK_SECOND_TAILNET_SUFFIX;
  return [
    tailnetHost('lab-mac', 'Lab Mac mini', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 21, networkPath: 'direct', suffix,
    }),
    tailnetHost('render-pc', 'RENDER-PC', now, {
      os: 'windows', deviceType: 'desktop', latencyMs: 88, networkPath: 'relay:tok', suffix,
    }),
    lanHost('192.168.0.24', 'Mac mini', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 3,
    }),
  ];
}

/** Tailscale 을 쓸 수 없을 때 남는 목록: LAN 호스트와, 닿지 않는 저장된 Tailscale 호스트. */
export function tailscaleOffHosts(now: number): MockHost[] {
  return [
    lanHost('192.168.0.24', 'Mac mini', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 3, saved: true, sources: ['mdns', 'saved'],
    }),
    tailnetHost('desk', 'Desk iMac', now, {
      os: 'macos', deviceType: 'desktop', status: 'offline', saved: true, sources: ['saved'],
    }),
  ];
}

/** Android: 저장된 호스트 하나와, 그 호스트의 /api/peers 로 얻은 나머지. */
export function androidHosts(now: number): MockHost[] {
  return [
    tailnetHost('desk', 'Desk iMac', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 46, saved: true, sources: ['saved'],
    }),
    ...androidPeerHosts(now),
    lanHost('192.168.0.10', 'LIVINGROOM-PC', now, {
      os: 'windows', deviceType: 'desktop', status: 'needsPairing', latencyMs: 9,
      saved: true, sources: ['saved'],
    }),
  ];
}

export function androidPeerHosts(now: number): MockHost[] {
  return [
    tailnetHost('studio', 'Studio Mac', now, {
      os: 'macos', deviceType: 'desktop', latencyMs: 58, networkPath: 'direct', sources: ['peers'],
    }),
    tailnetHost('office-pc', 'OFFICE-PC', now, {
      os: 'windows', deviceType: 'desktop', latencyMs: 141, networkPath: 'relay:tok', sources: ['peers'],
    }),
  ];
}

/** 호스트가 알려 주는 이름의 상한(글자 수). docs/ARCHITECTURE.md 5절 `probe` 의 100자와 같다. */
const MAX_HOST_NAME_CHARS = 100;

/**
 * 이름이 상한까지 꽉 찬 장치. 끊을 자리가 없고 폭이 넓은 글자로 채워, 좁은 화면에서 줄이 넘치는지 볼 때 쓴다.
 */
export function androidLongestNameHost(now: number): MockHost {
  const name = 'RENDER-WORKSTATION-'.padEnd(MAX_HOST_NAME_CHARS, 'W');
  return tailnetHost('render-workstation', name, now, {
    os: 'windows', deviceType: 'desktop', latencyMs: 73, networkPath: 'relay:tok', sources: ['peers'],
  });
}

const MANY_NAMES: readonly string[] = [
  'Desk iMac', 'Studio Mac', 'OFFICE-PC', 'build-box', 'render-node-01', 'render-node-02',
  'render-node-03', '회의실-3층-프레젠테이션용-윈도우-데스크톱-01', 'QA Windows 11', 'QA Ubuntu 24.04',
  'Design MacBook Pro 16', 'Front Desk', 'Lab Linux A', 'Lab Linux B', 'Media Server',
  'editing-suite-with-a-very-long-machine-name-that-keeps-going', 'Kiosk 1', 'Kiosk 2',
  'Training Room PC', 'Finance Laptop', 'Warehouse Terminal', 'Dev Mini', 'Archive Box',
  'Guest Laptop', 'Streaming Rig', 'Reception iMac', 'Test Bench', 'Spare ThinkPad',
];

const MANY_OS: ReadonlyArray<Device['os']> = ['macos', 'windows', 'linux', null];
const MANY_TYPES: ReadonlyArray<Device['deviceType']> = ['desktop', 'laptop', null];
const MANY_OFFLINE_EVERY = 5;
const MANY_RELAY_EVERY = 3;
const MANY_LAN_EVERY = 7;

function slug(name: string, index: number): string {
  const ascii = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
  return ascii || `device-${index + 1}`;
}

function manyHost(name: string, index: number, now: number): MockHost {
  const os = MANY_OS[index % MANY_OS.length];
  const deviceType = MANY_TYPES[index % MANY_TYPES.length];
  if (index % MANY_LAN_EVERY === MANY_LAN_EVERY - 1) {
    return lanHost(`192.168.0.${30 + index}`, name, now, {
      os, deviceType, latencyMs: 2 + (index % 4),
      status: index % 2 === 0 ? 'needsPairing' : 'online',
      saved: true, sources: ['mdns', 'saved'],
    });
  }
  if (index % MANY_OFFLINE_EVERY === MANY_OFFLINE_EVERY - 1) {
    return tailnetHost(slug(name, index), name, now, {
      os, deviceType, status: 'offline', offlineDays: index, saved: true, sources: ['tailscale', 'saved'],
    });
  }
  const relayed = index % MANY_RELAY_EVERY === MANY_RELAY_EVERY - 1;
  return tailnetHost(slug(name, index), name, now, {
    os, deviceType,
    latencyMs: relayed ? 90 + index * 3 : 8 + index * 2,
    networkPath: relayed ? 'relay:fra' : 'direct',
    saved: index % 4 === 0,
    sources: index % 4 === 0 ? ['tailscale', 'saved'] : ['tailscale'],
  });
}

export function manyHosts(now: number): MockHost[] {
  return MANY_NAMES.map((name, index) => manyHost(name, index, now));
}
