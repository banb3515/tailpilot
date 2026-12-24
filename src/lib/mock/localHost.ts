// 가짜 「이 기기의 TailRemote 호스트」. 실제 호스트는 건드리지 않는다.

import { commandError } from '../errors';
import type { LocalHostPhase, LocalHostStatus } from '../types';

/**
 * `?host=<이름>` 으로 고르는 시작 상태.
 * `admin` 은 시작할 때 관리자 승인이 필요할 수 있는 Windows, `failing` 은 시작이 실패하는 경우다.
 * `unverified` 는 떠 있기는 한데 tailnet 주소로 준비 상태를 읽지 못한 경우다(단계는 `running`, 문제가 딸려 온다).
 */
export const MOCK_LOCAL_HOST_PRESETS = [
  'unsupported',
  'notInstalled',
  'stopped',
  'admin',
  'starting',
  'running',
  'needsAttention',
  'unverified',
  'failing',
] as const;

export type MockLocalHostPreset = (typeof MOCK_LOCAL_HOST_PRESETS)[number];

export function isLocalHostPreset(value: string | null): value is MockLocalHostPreset {
  return value !== null && (MOCK_LOCAL_HOST_PRESETS as readonly string[]).includes(value);
}

const DOWNLOAD_URL = 'https://tailremote.com/download';
const MOCK_HOST_VERSION = '2.4.0';
const START_DELAY_MS = 2_500;
/** 관리자 승인 창이 떠 있는 동안은 더 오래 걸린다. */
const ADMIN_START_DELAY_MS = 5_000;
const START_FAILURE_MESSAGE = 'Timed out waiting for TailRemote host on 127.0.0.1:17581.';

function status(phase: LocalHostPhase, patch: Partial<LocalHostStatus> = {}): LocalHostStatus {
  return { phase, version: null, issues: [], needsAdminApproval: false, downloadUrl: DOWNLOAD_URL, ...patch };
}

export function localHostPreset(name: MockLocalHostPreset): LocalHostStatus {
  switch (name) {
    case 'unsupported':
    case 'notInstalled':
    case 'starting':
      return status(name);
    case 'stopped':
    case 'failing':
      return status('stopped', { version: MOCK_HOST_VERSION });
    case 'admin':
      return status('stopped', { version: MOCK_HOST_VERSION, needsAdminApproval: true });
    case 'running':
      return status('running', { version: MOCK_HOST_VERSION });
    case 'unverified':
      return status('running', { version: MOCK_HOST_VERSION, issues: [{ kind: 'tailscale', detail: null }] });
    case 'needsAttention':
      return status('needsAttention', {
        version: MOCK_HOST_VERSION,
        issues: [
          { kind: 'screenRecording', detail: null },
          { kind: 'accessibility', detail: null },
        ],
      });
  }
}

export class MockLocalHost {
  private current: LocalHostStatus;

  constructor(
    private readonly preset: MockLocalHostPreset,
    private readonly delay: (ms: number) => Promise<void>,
  ) {
    this.current = localHostPreset(preset);
  }

  read(): LocalHostStatus {
    return this.current;
  }

  /** 꺼져 있던 호스트를 켠다. 기다리는 동안 상태를 읽으면 「시작 중」이 보인다. */
  async start(): Promise<LocalHostStatus> {
    if (this.current.phase !== 'stopped') return this.current;
    const stopped = this.current;
    this.current = { ...stopped, phase: 'starting' };
    await this.delay(stopped.needsAdminApproval ? ADMIN_START_DELAY_MS : START_DELAY_MS);
    if (this.preset === 'failing') {
      this.current = stopped;
      throw commandError('internal', START_FAILURE_MESSAGE);
    }
    this.current = { ...stopped, phase: 'running', needsAdminApproval: false };
    return this.current;
  }

  /** 호스트의 자체 창을 연다. 권한은 그 창에서 사용자가 주므로 여기서는 달라지는 것이 없다. */
  async open(): Promise<void> {
    if (this.current.phase === 'unsupported' || this.current.phase === 'notInstalled') {
      throw commandError('notFound', 'TailRemote is not installed on this device');
    }
  }
}
