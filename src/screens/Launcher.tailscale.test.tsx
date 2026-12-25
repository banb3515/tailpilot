import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { STARTING_HINT_DELAY_MS } from '../hooks/useTailscale';
import { COMMANDS } from '../lib/backend';
import type { CommandName } from '../lib/backend';
import { TAILSCALE_MACHINES_ADMIN_URL } from '../lib/links';
import type { TailscalePhase, TailscaleStatus } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import {
  TEST_ACCOUNTS,
  TEST_APP_INFO,
  makeDevice,
  makeReport,
  makeTailscaleStatus,
  makeViewer,
} from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const ACTION_COMMANDS: CommandName[] = [
  COMMANDS.tailscaleConnect,
  COMMANDS.tailscaleSwitchAccount,
  COMMANDS.tailscaleOpenApp,
];

/** 가짜 셸이 기억하는 Tailscale 상태. 명령이 상태를 바꾸면 그 뒤의 `tailscale_status` 도 바뀐 값을 돌려준다. */
interface FakeTailscale {
  status: TailscaleStatus;
  /** 상태를 바꾸고 그 값을 돌려준다. 명령의 응답으로 그대로 쓴다. */
  become: (next: TailscaleStatus) => TailscaleStatus;
}

/** 첫 화면을 그 Tailscale 상태로 그린다. `configure` 로 나머지 명령의 응답을 더 바꿀 수 있다. */
function renderWith(
  status: Partial<TailscaleStatus>,
  configure?: (backend: FakeBackend, tailscale: FakeTailscale) => void,
) {
  const tailscale: FakeTailscale = {
    status: makeTailscaleStatus(status),
    become: (next) => {
      tailscale.status = next;
      return next;
    },
  };
  const rendered = renderApp({
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend.on(COMMANDS.tailscaleStatus, () => tailscale.status);
      configure?.(backend, tailscale);
    },
  });
  return { ...rendered, tailscale };
}

const line = () => within(screen.getByRole('region', { name: 'Tailscale' }));

function indexOfLast(backend: FakeBackend, command: CommandName): number {
  return backend.calls.map((call) => call.command).lastIndexOf(command);
}

describe('Tailscale status line', () => {
  it('shows the tailnet name when connected and offers nothing to do', async () => {
    renderWith({ phase: 'running', tailnet: 'example.com' });

    expect(await line().findByText('Tailscale 연결됨')).toBeInTheDocument();
    expect(line().getByText('example.com')).toBeInTheDocument();
    expect(line().queryByRole('button')).not.toBeInTheDocument();
    expect(line().queryByRole('link')).not.toBeInTheDocument();
  });

  it('falls back to the MagicDNS suffix when the tailnet name is unknown', async () => {
    renderWith({ phase: 'running', tailnet: null });

    expect(await line().findByText('tail1234.ts.net')).toBeInTheDocument();
  });

  it.each<TailscalePhase>([
    'running',
    'starting',
    'stopped',
    'needsLogin',
    'needsApproval',
    'unreachable',
    'notInstalled',
    'accessDenied',
    'inUseOtherUser',
    'unknown',
    'error',
  ])('does nothing on its own in phase %s', async (phase) => {
    const { backend } = renderWith({ phase, canConnect: true, canSwitch: true, accounts: TEST_ACCOUNTS });

    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(0));
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });

    expect(backend.calls.filter((call) => ACTION_COMMANDS.includes(call.command))).toEqual([]);
  });

  it('reads the state together with each device refresh, without a timer of its own', async () => {
    const { backend, user } = renderWith({ phase: 'running' });
    await screen.findByRole('button', { name: '새로 고침' });
    expect(backend.callsTo(COMMANDS.tailscaleStatus)).toHaveLength(1);

    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus)).toHaveLength(2));
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);
  });

  it('stops showing the last state once it can no longer be read, and shows it again when it can', async () => {
    let isBroken = false;
    const { user } = renderWith({ phase: 'running', tailnet: 'example.com' }, (backend, tailscale) =>
      backend.on(COMMANDS.tailscaleStatus, () =>
        isBroken ? Promise.reject({ code: 'internal', message: 'boom' }) : tailscale.status,
      ),
    );
    expect(await line().findByText('Tailscale 연결됨')).toBeInTheDocument();

    isBroken = true;
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    // 읽지 못한 상태를 「연결됨」으로 계속 보여 주지 않는다.
    expect(await line().findByText('Tailscale 상태 모름')).toBeInTheDocument();
    expect(line().queryByText('Tailscale 연결됨')).not.toBeInTheDocument();
    expect(line().queryByText('example.com')).not.toBeInTheDocument();

    isBroken = false;
    await user.click(line().getByRole('button', { name: '다시 확인' }));

    expect(await line().findByText('Tailscale 연결됨')).toBeInTheDocument();
  });
});

describe('stopped', () => {
  it('connects on request, shows progress, then refreshes the devices', async () => {
    const pending = createDeferred<TailscaleStatus>();
    const { backend, user, tailscale } = renderWith({ phase: 'stopped', canConnect: true }, (fake) =>
      fake.on(COMMANDS.tailscaleConnect, () => pending.promise),
    );
    expect(await line().findByText('Tailscale 연결이 꺼져 있습니다')).toBeInTheDocument();

    await user.click(line().getByRole('button', { name: '연결' }));

    const busy = line().getByRole('button', { name: '연결 중…' });
    expect(busy).toHaveAttribute('aria-busy', 'true');
    await user.click(busy);
    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toEqual([{ command: 'tailscale_connect', args: undefined }]);

    const connected = tailscale.become(makeTailscaleStatus({ phase: 'running', tailnet: 'example.com' }));
    await act(async () => pending.resolve(connected));

    expect(await line().findByText('Tailscale 연결됨')).toBeInTheDocument();
    await waitFor(() =>
      expect(indexOfLast(backend, COMMANDS.refreshDevices)).toBeGreaterThan(indexOfLast(backend, COMMANDS.tailscaleConnect)),
    );
    const live = screen.getAllByRole('status').find((region) => region.classList.contains('visually-hidden'));
    await waitFor(() => expect(live).toHaveTextContent(/Tailscale 연결됨|장치 1대를 찾았습니다/));
  });

  it('moves keyboard focus to the status line when the pressed button goes away, instead of dropping it', async () => {
    const { user } = renderWith({ phase: 'stopped', canConnect: true }, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleConnect, () =>
        tailscale.become(makeTailscaleStatus({ phase: 'running', tailnet: 'example.com' })),
      ),
    );

    (await line().findByRole('button', { name: '연결' })).focus();
    await user.keyboard('{Enter}');

    expect(await line().findByText('Tailscale 연결됨')).toBeInTheDocument();
    expect(line().queryByRole('button', { name: '연결' })).not.toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Tailscale' })).toHaveFocus();
  });

  it('shows the state the command came back with when connecting did not work', async () => {
    const { user } = renderWith({ phase: 'stopped', canConnect: true }, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleConnect, () =>
        tailscale.become(
          makeTailscaleStatus({ phase: 'needsLogin', authUrl: 'https://login.tailscale.com/a/0123456789ab' }),
        ),
      ),
    );

    await user.click(await line().findByRole('button', { name: '연결' }));

    expect(await line().findByText('Tailscale 로그인이 필요합니다')).toBeInTheDocument();
    // 상태 줄이 할 일을 말해 주므로 실패 알림을 따로 띄우지 않는다.
    expect(screen.queryByText(/연결하지 못했습니다/)).not.toBeInTheDocument();
  });

  it('says that connecting did not work when the command comes back still disconnected', async () => {
    // 셸은 연결에 실패해도 오류 대신 상태를 돌려준다. 꺼진 채로 남으면 상태 줄이 그대로라서 아무 일도 없던 것처럼 보인다.
    const { user } = renderWith({ phase: 'stopped', canConnect: true }, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleConnect, () =>
        tailscale.become(makeTailscaleStatus({ phase: 'stopped', canConnect: true, detail: 'backend error: boom' })),
      ),
    );

    await user.click(await line().findByRole('button', { name: '연결' }));

    expect(
      await screen.findByText(prose('Tailscale 에 연결하지 못했습니다. 자세히: backend error: boom')),
    ).toBeInTheDocument();
    expect(line().getByRole('button', { name: '연결' })).toBeInTheDocument();
    const live = screen.getAllByRole('status').find((region) => region.classList.contains('visually-hidden'));
    expect(live).not.toHaveTextContent('Tailscale 연결이 꺼져 있습니다');
  });

  it('says that connecting did not work even when Tailscale gave no reason', async () => {
    const { user } = renderWith({ phase: 'stopped', canConnect: true }, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleConnect, () => tailscale.status),
    );

    await user.click(await line().findByRole('button', { name: '연결' }));

    expect(await screen.findByText(prose('Tailscale 에 연결하지 못했습니다.'))).toBeInTheDocument();
  });

  it('reports a rejected connect and reads the state again', async () => {
    const { backend, user } = renderWith({ phase: 'stopped', canConnect: true }, (fake) =>
      fake.on(COMMANDS.tailscaleConnect, () => Promise.reject({ code: 'internal', message: 'tailscale up: killed' })),
    );

    await user.click(await line().findByRole('button', { name: '연결' }));

    expect(await screen.findByText(/자세히: tailscale up: killed/)).toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(1));
    expect(line().getByRole('button', { name: '연결' })).toBeInTheDocument();
  });

  it('sends the user to the Tailscale app when this user may not connect', async () => {
    const { backend, user } = renderWith({ phase: 'stopped', canConnect: false, canOpenApp: true });

    await user.click(await line().findByRole('button', { name: 'Tailscale 열기' }));

    expect(line().queryByRole('button', { name: '연결' })).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleOpenApp)).toHaveLength(1);
  });
});

describe('needsLogin', () => {
  const authUrl = 'https://login.tailscale.com/a/0123456789ab';

  it('opens the Tailscale app to log in and never tries to connect itself', async () => {
    const { backend, user } = renderWith({ phase: 'needsLogin', authUrl });
    expect(await line().findByText('Tailscale 로그인이 필요합니다')).toBeInTheDocument();
    const readsBefore = backend.callsTo(COMMANDS.tailscaleStatus).length;

    await user.click(line().getByRole('button', { name: 'Tailscale 에서 로그인' }));

    expect(backend.callsTo(COMMANDS.tailscaleOpenApp)).toEqual([{ command: 'tailscale_open_app', args: undefined }]);
    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toEqual([]);
    // 앱을 연 직후의 상태를 바로 읽는다.
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(readsBefore));
  });

  it('offers the login page through open_external only when Tailscale gave a login address', async () => {
    const { backend, user } = renderWith({ phase: 'needsLogin', authUrl });

    await user.click(await line().findByRole('link', { name: '로그인 페이지 열기' }));

    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([{ command: 'open_external', args: { url: authUrl } }]);
  });

  it.each([null, '', 'http://login.tailscale.com/a/0123', 'javascript:alert(1)'])(
    'does not offer a login page for the address %j',
    async (address) => {
      renderWith({ phase: 'needsLogin', authUrl: address });

      await line().findByRole('button', { name: 'Tailscale 에서 로그인' });
      expect(line().queryByRole('link')).not.toBeInTheDocument();
    },
  );
});

describe('states that need someone else or another app', () => {
  it('explains a pending approval and links to the admin console', async () => {
    const { backend, user } = renderWith({ phase: 'needsApproval' });

    expect(await line().findByText('tailnet 관리자의 기기 승인을 기다리고 있습니다')).toBeInTheDocument();
    expect(line().getByText('관리자가 관리 콘솔에서 이 기기를 승인하면 연결됩니다.')).toBeInTheDocument();
    expect(line().queryByRole('button', { name: '연결' })).not.toBeInTheDocument();

    await user.click(line().getByRole('link', { name: '관리 콘솔 열기' }));

    expect(TAILSCALE_MACHINES_ADMIN_URL).toBe('https://login.tailscale.com/admin/machines');
    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([
      { command: 'open_external', args: { url: TAILSCALE_MACHINES_ADMIN_URL } },
    ]);
  });

  it('opens the Tailscale app when it is not running', async () => {
    const { backend, user } = renderWith({ phase: 'unreachable' });
    expect(await line().findByText('Tailscale 이 실행 중이 아닙니다')).toBeInTheDocument();

    await user.click(line().getByRole('button', { name: 'Tailscale 열기' }));

    expect(backend.callsTo(COMMANDS.tailscaleOpenApp)).toHaveLength(1);
  });

  it('says that the Tailscale app could not be opened, not that a device is missing', async () => {
    const { user } = renderWith({ phase: 'unreachable' }, (fake) =>
      fake.on(COMMANDS.tailscaleOpenApp, () => Promise.reject({ code: 'notFound', message: 'not installed' })),
    );

    await user.click(await line().findByRole('button', { name: 'Tailscale 열기' }));

    expect(await screen.findByText('Tailscale 앱을 열지 못했습니다.')).toBeInTheDocument();
    expect(screen.queryByText(/장치를 찾을 수 없습니다/)).not.toBeInTheDocument();
  });

  it('links to the download page when Tailscale is not installed', async () => {
    const downloadUrl = 'https://tailscale.com/download/mac';
    const { backend, user } = renderWith({ phase: 'notInstalled', installed: false, canOpenApp: false, downloadUrl });
    expect(await line().findByText('Tailscale 이 설치되어 있지 않습니다')).toBeInTheDocument();

    await user.click(line().getByRole('link', { name: 'Tailscale 내려받기' }));

    expect(line().queryByRole('button')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([{ command: 'open_external', args: { url: downloadUrl } }]);
  });

  it.each([
    ['accessDenied', '이 사용자는 Tailscale 상태만 읽을 수 있습니다', /연결과 계정 전환을 할 수 없습니다/],
    ['inUseOtherUser', '다른 Windows 사용자가 Tailscale 을 사용 중입니다', /로그아웃하면 여기서 쓸 수 있습니다/],
  ] as const)('explains %s and opens Tailscale only when that is possible', async (phase, title, body) => {
    const first = renderWith({ phase, canOpenApp: true });
    expect(await line().findByText(title)).toBeInTheDocument();
    expect(line().getByText(body)).toBeInTheDocument();
    await first.user.click(line().getByRole('button', { name: 'Tailscale 열기' }));
    expect(first.backend.callsTo(COMMANDS.tailscaleOpenApp)).toHaveLength(1);
  });

  it.each(['accessDenied', 'inUseOtherUser'] as const)('offers no button for %s without an app to open', async (phase) => {
    renderWith({ phase, canOpenApp: false });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(line().queryByText('Tailscale 확인 중')).not.toBeInTheDocument());
    expect(line().queryByRole('button')).not.toBeInTheDocument();
  });

  it('keeps what Tailscale said behind "자세히"', async () => {
    const detail = 'Tailscale already in use by EXAMPLE-PC\\other, pid 1234';
    const { user } = renderWith({ phase: 'inUseOtherUser', canOpenApp: false, detail });
    const toggle = await line().findByRole('button', { name: '자세히' });
    expect(line().queryByText(detail)).not.toBeInTheDocument();

    await user.click(toggle);

    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(line().getByText(detail)).toBeInTheDocument();
  });

  it('offers only to read the state again after an error, and looks for devices again too', async () => {
    const { backend, user } = renderWith({ phase: 'error', detail: 'timed out after 8s' });
    expect(await line().findByText('Tailscale 상태를 읽지 못했습니다')).toBeInTheDocument();
    await screen.findByRole('button', { name: '새로 고침' });
    const readsBefore = backend.callsTo(COMMANDS.tailscaleStatus).length;
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.click(line().getByRole('button', { name: '다시 확인' }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(readsBefore));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore + 1));
    expect(backend.calls.filter((call) => ACTION_COMMANDS.includes(call.command))).toEqual([]);
  });
});

describe('starting', () => {
  it('shows progress and offers to open Tailscale only after a while', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      renderWith({ phase: 'starting' });
      expect(await line().findByText('Tailscale 연결 중…')).toBeInTheDocument();
      expect(line().queryByRole('button')).not.toBeInTheDocument();

      await act(async () => {
        await vi.advanceTimersByTimeAsync(STARTING_HINT_DELAY_MS);
      });

      expect(line().getByRole('button', { name: 'Tailscale 열기' })).toBeInTheDocument();
      expect(line().getByText('오래 걸리면 Tailscale 앱을 열어 확인하세요.')).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('unknown (Android)', () => {
  const onAndroid = (backend: FakeBackend) =>
    backend.on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: 'android', mobile: true }));

  it('asks Tailscale to connect when the VPN is off', async () => {
    const { backend, user } = renderWith(
      { phase: 'unknown', vpnActive: false, vpnLooksLikeTailscale: false, canConnect: true },
      (fake, tailscale) =>
        onAndroid(fake).on(COMMANDS.tailscaleConnect, () =>
          tailscale.become(makeTailscaleStatus({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true })),
        ),
    );
    expect(await line().findByText('Tailscale VPN 이 꺼져 있습니다')).toBeInTheDocument();
    expect(line().getByRole('button', { name: 'Tailscale 열기' })).toBeInTheDocument();

    await user.click(line().getByRole('button', { name: '연결 요청' }));

    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toHaveLength(1);
    expect(await line().findByText('Tailscale VPN 이 켜진 것으로 보입니다')).toBeInTheDocument();
  });

  it('says that the VPN did not turn on when the request changed nothing', async () => {
    // Tailscale 앱이 로그인돼 있지 않거나 VPN 허용을 받은 적이 없으면 요청해도 켜지지 않고, 셸은 그대로인 상태를 돌려준다.
    const { user } = renderWith(
      { phase: 'unknown', vpnActive: false, vpnLooksLikeTailscale: false, canConnect: true },
      (fake, tailscale) => onAndroid(fake).on(COMMANDS.tailscaleConnect, () => tailscale.status),
    );

    await user.click(await line().findByRole('button', { name: '연결 요청' }));

    expect(
      await screen.findByText(prose('Tailscale VPN 이 켜지지 않았습니다. Tailscale 앱을 열어 확인하세요.')),
    ).toBeInTheDocument();
    expect(line().getByRole('button', { name: '연결 요청' })).toBeInTheDocument();
  });

  it('says that an active VPN is only a guess, never that Tailscale is connected', async () => {
    renderWith({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true }, onAndroid);

    expect(await line().findByText('Tailscale VPN 이 켜진 것으로 보입니다')).toBeInTheDocument();
    expect(line().getByText(/VPN 주소로 짐작한 결과입니다/)).toBeInTheDocument();
    expect(line().queryByText('Tailscale 연결됨')).not.toBeInTheDocument();
    expect(line().queryByRole('button', { name: '연결 요청' })).not.toBeInTheDocument();
    expect(line().getByRole('button', { name: 'Tailscale 열기' })).toBeInTheDocument();
  });

  it('says so when the active VPN does not look like Tailscale', async () => {
    renderWith({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: false, canConnect: true }, onAndroid);

    expect(await line().findByText('VPN 이 켜져 있지만 Tailscale 로 보이지 않습니다')).toBeInTheDocument();
    expect(line().getByRole('button', { name: '연결 요청' })).toBeInTheDocument();
  });

  it('says that it cannot tell when the VPN state is unknown', async () => {
    renderWith({ phase: 'unknown', vpnActive: null, vpnLooksLikeTailscale: null }, onAndroid);

    expect(await line().findByText('이 기기에서는 Tailscale 상태를 읽을 수 없습니다')).toBeInTheDocument();
  });

  it('explains how to switch accounts in the Tailscale app instead of offering a menu', async () => {
    const { user } = renderWith(
      { phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true, canSwitch: true, accounts: TEST_ACCOUNTS },
      onAndroid,
    );
    const toggle = await line().findByRole('button', { name: '계정 전환 방법' });
    expect(line().queryByRole('button', { name: /계정 전환 \(/ })).not.toBeInTheDocument();

    await user.click(toggle);

    expect(line().getByText('계정은 Tailscale 앱에서 바꿉니다.')).toBeInTheDocument();
    expect(line().getAllByRole('listitem').map((step) => step.textContent)).toEqual([
      '오른쪽 위의 아이콘을 누릅니다.',
      '현재 계정을 누릅니다.',
      '바꿀 계정이나 「Add another account」를 누릅니다.',
    ]);
  });

  it('sends the user to the install page when the Tailscale app is missing, with nothing else to press', async () => {
    // Android 의 단계는 늘 `unknown` 이다. 앱이 없다는 것은 `installed` 로만 온다.
    const downloadUrl = 'https://play.google.com/store/apps/details?id=com.tailscale.ipn';
    const { backend, user } = renderWith(
      {
        phase: 'unknown',
        installed: false,
        canConnect: false,
        canOpenApp: false,
        accounts: [],
        vpnActive: false,
        vpnLooksLikeTailscale: false,
        downloadUrl,
      },
      onAndroid,
    );

    expect(await line().findByText('Tailscale 이 설치되어 있지 않습니다')).toBeInTheDocument();
    expect(line().getByText(/Tailscale 앱을 설치하고 로그인하세요/)).toBeInTheDocument();
    expect(line().queryByText('Tailscale VPN 이 꺼져 있습니다')).not.toBeInTheDocument();
    expect(line().queryByRole('button')).not.toBeInTheDocument();

    await user.click(line().getByRole('link', { name: 'Tailscale 내려받기' }));

    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([{ command: 'open_external', args: { url: downloadUrl } }]);
  });
});

describe('account switching', () => {
  const twoAccounts = { phase: 'running', tailnet: 'example.com', canSwitch: true, accounts: TEST_ACCOUNTS } as const;
  const switched = makeTailscaleStatus({
    ...twoAccounts,
    tailnet: 'example-tailnet',
    accounts: TEST_ACCOUNTS.map((account) => ({ ...account, current: account.id === '3c4d' })),
  });

  async function openAccountMenu(user: ReturnType<typeof renderApp>['user']) {
    await user.click(await line().findByRole('button', { name: '계정 전환 (지금: user@example.com)' }));
    return within(screen.getByRole('menu'));
  }

  it('lists the accounts with their tailnet and marks the current one', async () => {
    const { user } = renderWith(twoAccounts);

    const menu = await openAccountMenu(user);

    const items = menu.getAllByRole('menuitemradio');
    expect(items.map((item) => item.textContent)).toEqual(['user@example.comexample.com', 'user1234@githubexample-tailnet']);
    expect(items.map((item) => item.getAttribute('aria-checked'))).toEqual(['true', 'false']);
  });

  it.each([
    ['is not allowed to switch', { canSwitch: false, accounts: TEST_ACCOUNTS }],
    ['has a single account', { canSwitch: true, accounts: [TEST_ACCOUNTS[0]] }],
  ])('offers no account menu when the user %s', async (_label, patch) => {
    renderWith({ phase: 'running', ...patch });

    await line().findByText('Tailscale 연결됨');
    expect(line().queryByRole('button', { name: /계정 전환/ })).not.toBeInTheDocument();
  });

  it('switches right away when no viewer is open, shows progress, then refreshes the devices', async () => {
    const pending = createDeferred<TailscaleStatus>();
    const { backend, user, tailscale } = renderWith(twoAccounts, (fake) =>
      fake.on(COMMANDS.tailscaleSwitchAccount, () => pending.promise),
    );

    const menu = await openAccountMenu(user);
    await user.click(menu.getByRole('menuitemradio', { name: /user1234@github/ }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([
      { command: 'tailscale_switch_account', args: { id: '3c4d' } },
    ]);
    expect(await line().findByText('계정을 바꾸는 중…')).toBeInTheDocument();
    expect(line().getByRole('button', { name: /계정 전환/ })).toHaveAttribute('aria-disabled', 'true');

    tailscale.become(switched);
    await act(async () => pending.resolve(switched));

    expect(await line().findByText('example-tailnet')).toBeInTheDocument();
    expect(line().getByRole('button', { name: '계정 전환 (지금: user1234@github)' })).toBeInTheDocument();
    await waitFor(() =>
      expect(indexOfLast(backend, COMMANDS.refreshDevices)).toBeGreaterThan(
        indexOfLast(backend, COMMANDS.tailscaleSwitchAccount),
      ),
    );
  });

  it('asks first when a viewer of this app is open, and switches only after confirmation', async () => {
    const { backend, user } = renderWith(twoAccounts, (fake, tailscale) =>
      fake
        .on(COMMANDS.listViewers, () => [makeViewer({ id: desk.id })])
        .on(COMMANDS.tailscaleSwitchAccount, () => tailscale.become(switched)),
    );
    const row = (await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).closest('li');
    await within(row as HTMLElement).findByText('연결됨');

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user1234@github/ }));

    const dialog = await screen.findByRole('dialog', { name: '계정 전환' });
    expect(within(dialog).getByText('계정을 바꾸면 열려 있는 원격 화면 연결이 끊깁니다.')).toBeInTheDocument();
    expect(within(dialog).getByText('바꿀 계정: user1234@github')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: '취소' })).toHaveFocus();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([]);

    await user.click(within(dialog).getByRole('button', { name: '취소' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([]);

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user1234@github/ }));
    await user.click(within(await screen.findByRole('dialog', { name: '계정 전환' })).getByRole('button', { name: '계정 전환' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([
      { command: 'tailscale_switch_account', args: { id: '3c4d' } },
    ]);
    expect(await line().findByText('example-tailnet')).toBeInTheDocument();
  });

  it('does nothing when the current account is chosen again', async () => {
    const { backend, user } = renderWith(twoAccounts);

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user@example\.com/ }));

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([]);
  });

  it('says that the account was not switched when the command comes back on the same account', async () => {
    // 셸은 전환에 실패해도 오류 대신 상태를 돌려준다(계정이 그대로다). 알리지 않으면 고른 것이 무시된 것처럼 보인다.
    const { user } = renderWith(twoAccounts, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleSwitchAccount, () =>
        tailscale.become(makeTailscaleStatus({ ...twoAccounts, detail: 'profile not found' })),
      ),
    );

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user1234@github/ }));

    expect(
      await screen.findByText(prose('Tailscale 계정을 바꾸지 못했습니다. 자세히: profile not found')),
    ).toBeInTheDocument();
    expect(line().getByRole('button', { name: '계정 전환 (지금: user@example.com)' })).toBeInTheDocument();
  });

  it('says that connecting did not work when the account was switched but Tailscale stayed off', async () => {
    const { user } = renderWith(twoAccounts, (fake, tailscale) =>
      fake.on(COMMANDS.tailscaleSwitchAccount, () =>
        tailscale.become({ ...switched, phase: 'stopped', canConnect: true, tailnet: null }),
      ),
    );

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user1234@github/ }));

    expect(await screen.findByText(prose('Tailscale 에 연결하지 못했습니다.'))).toBeInTheDocument();
    expect(line().getByRole('button', { name: '계정 전환 (지금: user1234@github)' })).toBeInTheDocument();
  });

  it('reports a failed switch and reads the state again', async () => {
    const { backend, user } = renderWith(twoAccounts, (fake) =>
      fake.on(COMMANDS.tailscaleSwitchAccount, () => Promise.reject({ code: 'notFound', message: 'no such profile' })),
    );
    const readsBefore = backend.callsTo(COMMANDS.tailscaleStatus).length;

    await user.click((await openAccountMenu(user)).getByRole('menuitemradio', { name: /user1234@github/ }));

    // 셸의 `notFound` 는 여기서 「그런 계정이 없다」는 뜻이다. 장치를 못 찾았다고 말하지 않는다.
    expect(await screen.findByText('Tailscale 계정을 바꾸지 못했습니다.')).toBeInTheDocument();
    expect(screen.queryByText(/장치를 찾을 수 없습니다/)).not.toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(readsBefore));
    expect(line().getByRole('button', { name: '계정 전환 (지금: user@example.com)' })).toBeInTheDocument();
  });
});
