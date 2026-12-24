// 가짜 Tailscale. 상태·계정·주소는 전부 자리표시 값이고, 실제 Tailscale 은 건드리지 않는다.

import { commandError } from '../errors';
import type { TailscaleAccount, TailscalePhase, TailscaleStatus } from '../types';

/** `?ts=<이름>` 으로 고르는 시작 상태. `vpn*` 은 Android(다른 앱의 상태를 읽을 수 없는 기기)용이다. */
export const MOCK_TAILSCALE_PRESETS = [
  'running',
  'single',
  'starting',
  'stopped',
  'needsLogin',
  'needsApproval',
  'unreachable',
  'notInstalled',
  'accessDenied',
  'inUseOtherUser',
  'error',
  'vpnOn',
  'vpnOther',
  'vpnOff',
  'vpnNoApp',
] as const;

export type MockTailscalePreset = (typeof MOCK_TAILSCALE_PRESETS)[number];

export function isTailscalePreset(value: string | null): value is MockTailscalePreset {
  return value !== null && (MOCK_TAILSCALE_PRESETS as readonly string[]).includes(value);
}

const DOWNLOAD_URL = 'https://tailscale.com/download';
const ANDROID_DOWNLOAD_URL = 'https://play.google.com/store/apps/details?id=com.tailscale.ipn';
const MOCK_AUTH_URL = 'https://login.tailscale.com/a/0123456789ab';
const CONNECT_DELAY_MS = 1_400;
const SWITCH_DELAY_MS = 1_800;
const OPEN_APP_DELAY_MS = 300;

export const MOCK_PRIMARY_ACCOUNT_ID = '1a2b';
export const MOCK_SECOND_ACCOUNT_ID = '3c4d';

const MOCK_ACCOUNTS: TailscaleAccount[] = [
  { id: MOCK_PRIMARY_ACCOUNT_ID, label: 'user@example.com', detail: 'example.com', current: true },
  { id: MOCK_SECOND_ACCOUNT_ID, label: 'user1234@github', detail: 'example-tailnet', current: false },
];

function status(phase: TailscalePhase, patch: Partial<TailscaleStatus> = {}): TailscaleStatus {
  return {
    phase,
    detail: null,
    tailnet: null,
    authUrl: null,
    accounts: [],
    installed: true,
    canConnect: false,
    canSwitch: false,
    canOpenApp: true,
    vpnActive: null,
    vpnLooksLikeTailscale: null,
    downloadUrl: DOWNLOAD_URL,
    ...patch,
  };
}

const WITH_ACCOUNTS = { tailnet: 'example.com', accounts: MOCK_ACCOUNTS, canSwitch: true };

export function tailscalePreset(name: MockTailscalePreset): TailscaleStatus {
  switch (name) {
    case 'running':
      return status('running', WITH_ACCOUNTS);
    case 'single':
      return status('running', { tailnet: 'example.com', accounts: [MOCK_ACCOUNTS[0]] });
    case 'starting':
      return status('starting', { accounts: [MOCK_ACCOUNTS[0]] });
    case 'stopped':
      return status('stopped', { ...WITH_ACCOUNTS, canConnect: true });
    case 'needsLogin':
      return status('needsLogin', { authUrl: MOCK_AUTH_URL, detail: 'Logged out.' });
    case 'needsApproval':
      return status('needsApproval', { detail: 'Machine is not yet approved by tailnet admin.' });
    case 'unreachable':
      return status('unreachable', {
        detail: 'failed to connect to local Tailscale service; is Tailscale running?',
      });
    case 'notInstalled':
      return status('notInstalled', { installed: false, canOpenApp: false });
    case 'accessDenied':
      return status('accessDenied', { detail: 'Access denied: profiles access denied' });
    case 'inUseOtherUser':
      return status('inUseOtherUser', {
        detail: 'Tailscale already in use by EXAMPLE-PC\\other, pid 1234',
        canOpenApp: false,
      });
    case 'error':
      return status('error', { detail: 'tailscale status --json: timed out after 8s' });
    case 'vpnOn':
      return status('unknown', { vpnActive: true, vpnLooksLikeTailscale: true });
    case 'vpnOther':
      return status('unknown', { vpnActive: true, vpnLooksLikeTailscale: false, canConnect: true });
    case 'vpnOff':
      return status('unknown', { vpnActive: false, vpnLooksLikeTailscale: false, canConnect: true });
    case 'vpnNoApp':
      // Android 에 Tailscale 앱이 없을 때. 단계는 그대로 `unknown` 이고 `installed` 만 거짓이다.
      return status('unknown', {
        installed: false,
        canOpenApp: false,
        vpnActive: false,
        vpnLooksLikeTailscale: false,
        downloadUrl: ANDROID_DOWNLOAD_URL,
      });
  }
}

function withCurrent(accounts: readonly TailscaleAccount[], id: string): TailscaleAccount[] {
  return accounts.map((account) => ({ ...account, current: account.id === id }));
}

/** 가짜 Tailscale 한 대. 명령은 실제처럼 조금 기다린 뒤 바뀐 상태를 돌려준다. */
export class MockTailscale {
  private current: TailscaleStatus;

  constructor(
    preset: MockTailscalePreset,
    private readonly delay: (ms: number) => Promise<void>,
  ) {
    this.current = tailscalePreset(preset);
  }

  read(): TailscaleStatus {
    return this.current;
  }

  isConnected(): boolean {
    return this.current.phase === 'running';
  }

  /** 꺼져 있을 때만 연결한다. Android 에서는 Tailscale 앱에 연결을 부탁한 것으로 치고 VPN 이 켜진 모습이 된다. */
  async connect(): Promise<TailscaleStatus> {
    await this.delay(CONNECT_DELAY_MS);
    if (this.current.phase === 'stopped') {
      this.current = { ...this.current, phase: 'running', detail: null, canConnect: false };
    } else if (this.current.phase === 'unknown') {
      this.current = { ...this.current, vpnActive: true, vpnLooksLikeTailscale: true, canConnect: false };
    }
    return this.current;
  }

  /** 계정을 바꾸고, 꺼져 있었으면 이어서 연결한다. */
  async switchAccount(id: string): Promise<TailscaleStatus> {
    const target = this.current.accounts.find((account) => account.id === id);
    if (!target || !this.current.canSwitch) throw commandError('notFound', `unknown Tailscale account: ${id}`);
    await this.delay(SWITCH_DELAY_MS);
    this.current = {
      ...this.current,
      phase: 'running',
      detail: null,
      canConnect: false,
      tailnet: target.detail,
      accounts: withCurrent(this.current.accounts, id),
    };
    return this.current;
  }

  /**
   * Tailscale 앱을 연다. 앱에서 사용자가 할 일을 마친 것으로 친다:
   * 떠 있지 않던 앱은 뜨지만 꺼진 채로 남고, 로그인이 필요했거나 연결 중이던 것은 연결된다.
   */
  async openApp(): Promise<void> {
    if (!this.current.canOpenApp) throw commandError('internal', 'Tailscale app cannot be opened here');
    await this.delay(OPEN_APP_DELAY_MS);
    if (this.current.phase === 'unreachable') {
      this.current = tailscalePreset('stopped');
    } else if (this.current.phase === 'needsLogin' || this.current.phase === 'starting') {
      this.current = tailscalePreset('running');
    }
  }
}
