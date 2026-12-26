// 가짜 「이 기기의 TailRemote 호스트」. 실제 호스트는 건드리지 않는다.

import { commandError } from '../errors';
import type { LocalHostPhase, LocalHostStatus } from '../types';

/**
 * `?host=<이름>` 으로 고르는 시작 상태.
 * `admin` 은 시작할 때 관리자 승인이 필요할 수 있는 Windows, `failing` 은 시작이 실패하는 경우다.
 * `unverified` 는 떠 있기는 한데 tailnet 주소로 준비 상태를 읽지 못한 경우다(단계는 `running`, 문제가 딸려 온다).
 * `unchecked` 는 떠 있는 것만 알고 준비 상태는 묻지도 못한 경우다(단계는 `running`, 문제 없음, `readinessChecked` 가 거짓).
 * `running` 도 가짜 Tailscale 이 연결돼 있지 않은 동안에는 `unchecked` 처럼 답한다.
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
  'unchecked',
  'failing',
] as const;

export type MockLocalHostPreset = (typeof MOCK_LOCAL_HOST_PRESETS)[number];

export function isLocalHostPreset(value: string | null): value is MockLocalHostPreset {
  return value !== null && (MOCK_LOCAL_HOST_PRESETS as readonly string[]).includes(value);
}

const DOWNLOAD_URL = 'https://github.com/LewisOrton/tailremote/releases/latest';
const MOCK_HOST_VERSION = '2.5.0';
const START_DELAY_MS = 2_500;
/** 관리자 승인 창이 떠 있는 동안은 더 오래 걸린다. */
const ADMIN_START_DELAY_MS = 5_000;
const START_FAILURE_MESSAGE = 'Timed out waiting for TailRemote host on 127.0.0.1:17581.';

function status(phase: LocalHostPhase, patch: Partial<LocalHostStatus> = {}): LocalHostStatus {
  return {
    phase,
    version: null,
    issues: [],
    readinessChecked: true,
    needsAdminApproval: false,
    downloadUrl: DOWNLOAD_URL,
    ...patch,
  };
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
    case 'unchecked':
      return status('running', { version: MOCK_HOST_VERSION, readinessChecked: false });
    case 'unverified':
      return status('running', {
        version: MOCK_HOST_VERSION,
        issues: [{ kind: 'tailscale', detail: null }],
        readinessChecked: false,
      });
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
    /** 가짜 Tailscale 이 연결돼 있는가. 셸은 Tailscale 이 알려 준 이 기기의 이름으로 준비 상태를 읽는다. */
    private readonly isTailscaleConnected: () => boolean,
  ) {
    this.current = localHostPreset(preset);
  }

  read(): LocalHostStatus {
    return this.withReadiness(this.current);
  }

  /** 꺼져 있던 호스트를 켠다. 기다리는 동안 상태를 읽으면 「시작 중」이 보인다. */
  async start(): Promise<LocalHostStatus> {
    if (this.current.phase !== 'stopped') return this.read();
    const stopped = this.current;
    this.current = { ...stopped, phase: 'starting' };
    await this.delay(stopped.needsAdminApproval ? ADMIN_START_DELAY_MS : START_DELAY_MS);
    if (this.preset === 'failing') {
      this.current = stopped;
      throw commandError('internal', START_FAILURE_MESSAGE);
    }
    this.current = { ...stopped, phase: 'running', needsAdminApproval: false };
    return this.read();
  }

  /** 호스트의 자체 창을 연다. 권한은 그 창에서 사용자가 주므로 여기서는 달라지는 것이 없다. */
  async open(): Promise<void> {
    if (this.current.phase === 'unsupported' || this.current.phase === 'notInstalled') {
      throw commandError('notFound', 'TailRemote is not installed on this device');
    }
  }

  /**
   * 떠 있는 호스트의 준비 상태를 읽었는지를 가짜 Tailscale 에 맞춘다(docs/ARCHITECTURE.md 11절).
   * Tailscale 이 연결돼 있지 않으면 이 기기의 이름을 몰라 묻지 못한다. 떠 있지 않은 단계와,
   * 호스트가 스스로 알린 문제가 있는 단계(`needsAttention`: 이미 읽은 것이다)는 그대로 둔다.
   */
  private withReadiness(current: LocalHostStatus): LocalHostStatus {
    if (current.phase !== 'running' || this.isTailscaleConnected()) return current;
    return { ...current, readinessChecked: false };
  }
}
