import { describe, expect, it } from 'vitest';
import { TAILSCALE_MACHINES_ADMIN_URL, isHttpsUrl } from './links';
import {
  canShowAccountMenu,
  connectFailureKey,
  currentAccountLabel,
  isTailscaleAppMissing,
  summarizeTailscale,
  switchFailureKey,
  tailscaleActions,
} from './tailscaleView';
import type { TailscaleAction } from './tailscaleView';
import type { TailscalePhase, TailscaleStatus } from './types';
import { TEST_ACCOUNTS, makeTailscaleStatus } from '../test/factories';

const IDLE = { isLoading: false, isStartingLong: false };
const LONG = { isLoading: false, isStartingLong: true };

const PLAY_STORE_URL = 'https://play.google.com/store/apps/details?id=com.tailscale.ipn';

/** Android 에서 Tailscale 앱이 없을 때 셸이 보내는 모양. 단계는 늘 `unknown` 이고 `installed` 만 거짓이다. */
const ANDROID_WITHOUT_APP: Partial<TailscaleStatus> = {
  phase: 'unknown',
  installed: false,
  canConnect: false,
  canOpenApp: false,
  accounts: [],
  tailnet: null,
  vpnActive: false,
  vpnLooksLikeTailscale: false,
  downloadUrl: PLAY_STORE_URL,
};

/** "connect:연결 키" 처럼 한 줄로 줄여 비교하기 쉽게 한다. */
function brief(actions: TailscaleAction[]): string[] {
  return actions.map((action) =>
    action.type === 'command' ? `${action.command}:${action.labelKey}` : `link:${action.labelKey}:${action.url}`,
  );
}

const actionsFor = (patch: Partial<TailscaleStatus>, context = IDLE) =>
  brief(tailscaleActions(makeTailscaleStatus(patch), context));

describe('summarizeTailscale', () => {
  it.each<[TailscalePhase, string, string]>([
    ['running', 'tailscale.running', 'ok'],
    ['starting', 'tailscale.starting', 'muted'],
    ['stopped', 'tailscale.stopped', 'warning'],
    ['needsLogin', 'tailscale.needsLogin', 'warning'],
    ['needsApproval', 'tailscale.needsApproval', 'warning'],
    ['unreachable', 'tailscale.unreachable', 'warning'],
    ['notInstalled', 'tailscale.notInstalled', 'warning'],
    ['accessDenied', 'tailscale.accessDenied', 'warning'],
    ['inUseOtherUser', 'tailscale.inUseOtherUser', 'warning'],
    ['error', 'tailscale.error', 'danger'],
  ])('describes %s', (phase, titleKey, tone) => {
    expect(summarizeTailscale(makeTailscaleStatus({ phase }), IDLE)).toMatchObject({ titleKey, tone });
  });

  it('tells checking apart from not knowing', () => {
    expect(summarizeTailscale(null, { isLoading: true, isStartingLong: false }).titleKey).toBe('tailscale.loading');
    expect(summarizeTailscale(null, IDLE).titleKey).toBe('tailscale.unavailable');
  });

  it('treats a phase this build does not know as not knowing', () => {
    const drifted = makeTailscaleStatus({ phase: 'frozen' as TailscalePhase });

    expect(summarizeTailscale(drifted, IDLE).titleKey).toBe('tailscale.unavailable');
    expect(brief(tailscaleActions(drifted, IDLE))).toEqual(['recheck:tailscale.action.recheck']);
  });

  it('adds a hint once starting has taken long', () => {
    const starting = makeTailscaleStatus({ phase: 'starting' });

    expect(summarizeTailscale(starting, IDLE).bodyKey).toBeNull();
    expect(summarizeTailscale(starting, LONG).bodyKey).toBe('tailscale.starting.body');
  });

  it.each([
    [true, true, 'tailscale.vpn.on', 'ok'],
    [true, false, 'tailscale.vpn.other', 'warning'],
    [true, null, 'tailscale.vpn.other', 'warning'],
    [false, false, 'tailscale.vpn.off', 'warning'],
    [null, null, 'tailscale.vpn.unknown', 'muted'],
  ] as const)('words the Android guess for vpnActive=%j looksLikeTailscale=%j', (vpnActive, looks, titleKey, tone) => {
    const status = makeTailscaleStatus({ phase: 'unknown', vpnActive, vpnLooksLikeTailscale: looks });

    expect(summarizeTailscale(status, IDLE)).toMatchObject({ titleKey, tone });
  });

  it('never calls the Android guess "connected"', () => {
    const status = makeTailscaleStatus({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true });

    expect(summarizeTailscale(status, IDLE).titleKey).not.toBe('tailscale.running');
    expect(summarizeTailscale(status, IDLE).bodyKey).toBe('tailscale.vpn.on.body');
  });

  it('says that the Tailscale app is missing on Android instead of asking to turn the VPN on', () => {
    for (const vpnActive of [false, true]) {
      const missing = makeTailscaleStatus({ ...ANDROID_WITHOUT_APP, vpnActive });

      expect(summarizeTailscale(missing, IDLE)).toMatchObject({
        titleKey: 'tailscale.notInstalled',
        bodyKey: 'tailscale.vpn.notInstalled.body',
        tone: 'warning',
      });
    }
  });

  it('does not call the app missing while nothing is known, or while a Tailscale-like VPN is on', () => {
    const nothingKnown = makeTailscaleStatus({ ...ANDROID_WITHOUT_APP, vpnActive: null, vpnLooksLikeTailscale: null });
    const vpnOn = makeTailscaleStatus({ ...ANDROID_WITHOUT_APP, vpnActive: true, vpnLooksLikeTailscale: true });

    expect(summarizeTailscale(nothingKnown, IDLE).titleKey).toBe('tailscale.vpn.unknown');
    expect(summarizeTailscale(vpnOn, IDLE).titleKey).toBe('tailscale.vpn.on');
    expect(isTailscaleAppMissing(nothingKnown)).toBe(false);
    expect(isTailscaleAppMissing(vpnOn)).toBe(false);
    expect(isTailscaleAppMissing(makeTailscaleStatus({ phase: 'unknown', vpnActive: false }))).toBe(false);
  });
});

describe('tailscaleActions', () => {
  it('offers nothing while connected or while the first state is being read', () => {
    expect(actionsFor({ phase: 'running' })).toEqual([]);
    expect(tailscaleActions(null, { isLoading: true, isStartingLong: false })).toEqual([]);
  });

  it('offers to read the state again when it could not be read', () => {
    expect(brief(tailscaleActions(null, IDLE))).toEqual(['recheck:tailscale.action.recheck']);
    expect(actionsFor({ phase: 'error' })).toEqual(['recheck:tailscale.action.recheck']);
  });

  it('connects only from stopped, and only when allowed', () => {
    expect(actionsFor({ phase: 'stopped', canConnect: true })).toEqual(['connect:tailscale.action.connect']);
    expect(actionsFor({ phase: 'stopped', canConnect: false })).toEqual(['openApp:tailscale.action.openApp']);
    expect(actionsFor({ phase: 'stopped', canConnect: false, canOpenApp: false })).toEqual([]);
  });

  it.each<TailscalePhase>(['needsLogin', 'needsApproval', 'starting', 'unreachable', 'accessDenied', 'inUseOtherUser'])(
    'never offers to connect in %s, even if the shell says it could',
    (phase) => {
      const actions = tailscaleActions(makeTailscaleStatus({ phase, canConnect: true }), LONG);

      expect(actions.filter((action) => action.type === 'command' && action.command === 'connect')).toEqual([]);
    },
  );

  it('sends a login to the Tailscale app, with the login page only for an https address', () => {
    const authUrl = 'https://login.tailscale.com/a/0123456789ab';

    expect(actionsFor({ phase: 'needsLogin', authUrl })).toEqual([
      'openApp:tailscale.action.login',
      `link:tailscale.action.loginPage:${authUrl}`,
    ]);
    expect(actionsFor({ phase: 'needsLogin', authUrl: null })).toEqual(['openApp:tailscale.action.login']);
    expect(actionsFor({ phase: 'needsLogin', authUrl: 'file:///etc/passwd' })).toEqual(['openApp:tailscale.action.login']);
    expect(actionsFor({ phase: 'needsLogin', authUrl, canOpenApp: false })).toEqual([
      `link:tailscale.action.loginPage:${authUrl}`,
    ]);
  });

  it('links a pending approval to the machines page of the admin console', () => {
    expect(actionsFor({ phase: 'needsApproval' })).toEqual([
      `link:tailscale.action.adminConsole:${TAILSCALE_MACHINES_ADMIN_URL}`,
    ]);
  });

  it('opens the app for unreachable, accessDenied and inUseOtherUser when there is an app to open', () => {
    for (const phase of ['unreachable', 'accessDenied', 'inUseOtherUser'] as const) {
      expect(actionsFor({ phase, canOpenApp: true })).toEqual(['openApp:tailscale.action.openApp']);
      expect(actionsFor({ phase, canOpenApp: false })).toEqual([]);
    }
  });

  it('links to the download address the shell gave', () => {
    const downloadUrl = 'https://tailscale.com/download/windows';

    expect(actionsFor({ phase: 'notInstalled', downloadUrl })).toEqual([`link:tailscale.action.download:${downloadUrl}`]);
    expect(actionsFor({ phase: 'notInstalled', downloadUrl: 'market://details?id=com.tailscale.ipn' })).toEqual([]);
  });

  it('offers the app only after starting has taken long', () => {
    expect(actionsFor({ phase: 'starting' }, IDLE)).toEqual([]);
    expect(actionsFor({ phase: 'starting' }, LONG)).toEqual(['openApp:tailscale.action.openApp']);
  });

  it('asks Tailscale to connect on Android and offers the app', () => {
    expect(actionsFor({ phase: 'unknown', vpnActive: false, canConnect: true })).toEqual([
      'connect:tailscale.action.requestConnect',
      'openApp:tailscale.action.openApp',
    ]);
    expect(actionsFor({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true })).toEqual([
      'openApp:tailscale.action.openApp',
    ]);
  });

  it('links to the install page on Android when the Tailscale app is missing', () => {
    expect(actionsFor(ANDROID_WITHOUT_APP)).toEqual([`link:tailscale.action.download:${PLAY_STORE_URL}`]);
    // 셸이 https 가 아닌 주소를 주면 링크로 내지 않는다.
    expect(actionsFor({ ...ANDROID_WITHOUT_APP, downloadUrl: 'market://details?id=com.tailscale.ipn' })).toEqual([]);
  });
});

describe('accounts', () => {
  it('shows the menu only with permission and at least two accounts', () => {
    expect(canShowAccountMenu(makeTailscaleStatus({ canSwitch: true, accounts: TEST_ACCOUNTS }))).toBe(true);
    expect(canShowAccountMenu(makeTailscaleStatus({ canSwitch: false, accounts: TEST_ACCOUNTS }))).toBe(false);
    expect(canShowAccountMenu(makeTailscaleStatus({ canSwitch: true, accounts: [TEST_ACCOUNTS[0]] }))).toBe(false);
    expect(canShowAccountMenu(null)).toBe(false);
  });

  it('names the current account, or nothing on an empty profile', () => {
    expect(currentAccountLabel(makeTailscaleStatus({ accounts: TEST_ACCOUNTS }))).toBe('user@example.com');
    const none = TEST_ACCOUNTS.map((account) => ({ ...account, current: false }));
    expect(currentAccountLabel(makeTailscaleStatus({ accounts: none }))).toBeNull();
  });
});

describe('isHttpsUrl', () => {
  it.each(['https://tailscale.com/download', 'HTTPS://LOGIN.TAILSCALE.COM/a/1'])('accepts %s', (url) => {
    expect(isHttpsUrl(url)).toBe(true);
  });

  it.each([null, undefined, '', 'https://', 'http://tailscale.com', 'javascript:alert(1)', ' https://tailscale.com'])(
    'rejects %j',
    (url) => {
      expect(isHttpsUrl(url)).toBe(false);
    },
  );
});

describe('connectFailureKey', () => {
  it('is silent when Tailscale is connected or the new state says what to do next', () => {
    const settled: TailscalePhase[] = ['running', 'starting', 'needsLogin', 'needsApproval', 'accessDenied', 'unreachable'];
    for (const phase of settled) {
      expect(connectFailureKey(makeTailscaleStatus({ phase, canConnect: false })), phase).toBeNull();
    }
  });

  it('names the failure when Tailscale is still off and can still be connected', () => {
    expect(connectFailureKey(makeTailscaleStatus({ phase: 'stopped', canConnect: true }))).toBe('tailscale.failed.connect');
  });

  it('points to the Tailscale app on a device that can only ask for the VPN', () => {
    const stillOff = makeTailscaleStatus({ phase: 'unknown', vpnActive: false, vpnLooksLikeTailscale: false, canConnect: true });

    expect(connectFailureKey(stillOff)).toBe('tailscale.failed.connectVpn');
  });

  it('is silent once the VPN looks like Tailscale', () => {
    const on = makeTailscaleStatus({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true, canConnect: false });

    expect(connectFailureKey(on)).toBeNull();
  });
});

describe('switchFailureKey', () => {
  const other = TEST_ACCOUNTS[1];
  const switched = TEST_ACCOUNTS.map((account) => ({ ...account, current: account.id === other.id }));

  it('is silent when the chosen account is now the current one', () => {
    expect(switchFailureKey(makeTailscaleStatus({ accounts: switched, canSwitch: true }), other.id)).toBeNull();
  });

  it('names the failed switch when the account is still the old one', () => {
    const unchanged = makeTailscaleStatus({ accounts: TEST_ACCOUNTS, canSwitch: true });

    expect(switchFailureKey(unchanged, other.id)).toBe('tailscale.failed.switch');
  });

  it('names the failed switch when the account list could not be read afterwards', () => {
    expect(switchFailureKey(makeTailscaleStatus({ phase: 'error', accounts: [] }), other.id)).toBe('tailscale.failed.switch');
  });

  it('names the failed connect when the account changed but Tailscale stayed off', () => {
    const off = makeTailscaleStatus({ phase: 'stopped', canConnect: true, accounts: switched });

    expect(switchFailureKey(off, other.id)).toBe('tailscale.failed.connect');
  });
});
