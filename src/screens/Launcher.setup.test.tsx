import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { BACK_HOOK_NAME } from '../lib/backButton';
import { COMMANDS } from '../lib/backend';
import type { CommandName } from '../lib/backend';
import type { DiscoveryReport, LanDiscovery, SetupItem, SetupState, SetupStatus } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { Deferred, FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeSetupStatus, makeTailscaleStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

const MAC_FIRST_RUN: Partial<SetupStatus> = {
  platform: 'macos',
  onboardingSeen: false,
  lanDiscovery: 'ask',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
    { id: 'downloads', state: 'unknown' },
    { id: 'paste', state: 'unknown' },
  ],
};

const WINDOWS_FIRST_RUN: Partial<SetupStatus> = {
  platform: 'windows',
  onboardingSeen: false,
  lanDiscovery: 'ask',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
  ],
};

const ANDROID_FIRST_RUN: Partial<SetupStatus> = {
  platform: 'android',
  onboardingSeen: false,
  lanDiscovery: 'ask',
  items: [{ id: 'tailscale', state: 'needed' }],
};

interface SetupOptions {
  /** 같은 네트워크 검색을 켰을 때 셸이 알려줄 상태. */
  lanStateWhenOn?: SetupState;
  configure?: (backend: FakeBackend) => void;
}

/** 설정 상태를 기억하는 가짜 셸로 첫 화면을 그린다. 검색 설정과 「안내를 봤음」이 명령에 따라 바뀐다. */
function renderSetup(initial: Partial<SetupStatus>, { lanStateWhenOn = 'ok', configure }: SetupOptions = {}) {
  let status = makeSetupStatus(initial);
  const withLan = (mode: LanDiscovery): SetupStatus => ({
    ...status,
    lanDiscovery: mode,
    items: status.items.map((item): SetupItem =>
      item.id === 'lanDiscovery' ? { ...item, state: mode === 'on' ? lanStateWhenOn : 'optional' } : item,
    ),
  });

  return renderApp({
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend
        .on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: status.platform, mobile: status.platform === 'android' }))
        .on(COMMANDS.getSetupStatus, () => status)
        .on(COMMANDS.setLanDiscovery, (args) => {
          status = withLan(args?.mode as LanDiscovery);
          return status;
        })
        .on(COMMANDS.markOnboardingSeen, () => {
          status = { ...status, onboardingSeen: true };
        });
      configure?.(backend);
    },
  });
}

/**
 * 처음 실행 안내. 저절로 뜨는 창이라 화면에 그려진 것과, 열릴 때 하는 일(포커스 옮기기, 뒤로 가기 받기)이 끝난 것 사이에
 * 틈이 있다. 기기가 바쁠 때 그 틈에 걸리면 포커스나 뒤로 가기를 보는 테스트가 실패하므로, 포커스가 들어올 때까지 기다린다.
 */
async function firstRunDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
  await waitFor(() => expect(dialog).toContainElement(document.activeElement as HTMLElement));
  return dialog;
}

function item(dialog: HTMLElement, title: string | RegExp) {
  return within(within(dialog).getByRole('group', { name: title }));
}

function commandOrder(backend: FakeBackend, commands: CommandName[]): CommandName[] {
  return backend.calls.map((call) => call.command).filter((command) => commands.includes(command));
}

describe('first run', () => {
  it('shows the guide once, with the items of the platform in the given order', async () => {
    renderSetup(MAC_FIRST_RUN);

    const dialog = await firstRunDialog();

    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      'Tailscale 연결',
      '같은 네트워크에서 장치 찾기 (선택)',
      '파일 받기',
      '붙여넣기',
    ]);
    expect(item(dialog, 'Tailscale 연결').getByText('준비됨')).toBeInTheDocument();
    expect(item(dialog, /같은 네트워크/).getByText('선택')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: '나중에' })).toHaveFocus();
  });

  it('records that the guide was seen when it is closed, and does not show it again', async () => {
    const { backend, user } = renderSetup(MAC_FIRST_RUN);

    await user.click(within(await firstRunDialog()).getByRole('button', { name: '나중에' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toEqual([{ command: 'mark_onboarding_seen', args: undefined }]);

    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(1));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toHaveLength(1);
  });

  it('can be dismissed with Escape at any time and leaves the app usable', async () => {
    const { backend, user } = renderSetup(MAC_FIRST_RUN);
    await firstRunDialog();

    await user.keyboard('{Escape}');

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: desk.id } }]);
  });

  it('closes on Android Back like any other way of closing, and only then lets Back leave the app', async () => {
    // Android 쪽(LauncherBack)이 뒤로 가기를 받았을 때 하는 것과 같은 호출. 화면이 받았으면 참이다.
    const pressBack = (): boolean => {
      let isHandled = false;
      act(() => {
        isHandled = window[BACK_HOOK_NAME]?.() === true;
      });
      return isHandled;
    };
    const { backend } = renderSetup(ANDROID_FIRST_RUN);
    await firstRunDialog();

    expect(pressBack()).toBe(true);

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toHaveLength(1);
    expect(pressBack()).toBe(false);
  });

  it('does not show the guide by itself once it has been seen', async () => {
    const { backend } = renderSetup({ onboardingSeen: true });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(backend.callsTo(COMMANDS.getSetupStatus).length).toBeGreaterThan(0));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toEqual([]);
  });

  it('asks the system for nothing before a button is pressed', async () => {
    const { backend } = renderSetup(MAC_FIRST_RUN);

    await firstRunDialog();

    expect(backend.callsTo(COMMANDS.setLanDiscovery)).toEqual([]);
    expect(backend.callsTo(COMMANDS.openSettingsTarget)).toEqual([]);
  });
});

describe('permissions & setup entry', () => {
  it('opens the same guide from the footer and returns focus there', async () => {
    const { backend, user } = renderSetup({ onboardingSeen: true });
    const entry = within(screen.getByRole('contentinfo')).getByRole('button', { name: '권한 및 설정' });

    await user.click(entry);
    const dialog = await screen.findByRole('dialog', { name: '권한 및 설정' });
    expect(await within(dialog).findByRole('heading', { level: 3, name: 'Tailscale 연결' })).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: '완료' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(entry).toHaveFocus();
    expect(backend.callsTo(COMMANDS.markOnboardingSeen)).toEqual([]);
  });

  it('reads every state again on "다시 확인"', async () => {
    const { backend, user } = renderSetup({ onboardingSeen: true });
    await user.click(within(screen.getByRole('contentinfo')).getByRole('button', { name: '권한 및 설정' }));
    const dialog = await screen.findByRole('dialog', { name: '권한 및 설정' });
    await within(dialog).findByRole('heading', { level: 3, name: 'Tailscale 연결' });
    const setupReads = backend.callsTo(COMMANDS.getSetupStatus).length;
    const tailscaleReads = backend.callsTo(COMMANDS.tailscaleStatus).length;

    await user.click(within(dialog).getByRole('button', { name: '다시 확인' }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.getSetupStatus).length).toBeGreaterThan(setupReads));
    expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(tailscaleReads);
  });

  it('says that the state could not be read instead of guessing', async () => {
    const { user } = renderSetup(
      { onboardingSeen: true },
      { configure: (backend) => backend.on(COMMANDS.getSetupStatus, () => Promise.reject({ code: 'internal', message: 'boom' })) },
    );
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    await user.click(within(screen.getByRole('contentinfo')).getByRole('button', { name: '권한 및 설정' }));

    const dialog = await screen.findByRole('dialog', { name: '권한 및 설정' });
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('설정 상태를 읽지 못했습니다.');
  });

  it('skips an item this build does not know rather than inventing a description', async () => {
    const drifted = [{ id: 'tailscale', state: 'ok' }, { id: 'bluetooth', state: 'needed' }] as unknown as SetupItem[];
    renderSetup({ ...MAC_FIRST_RUN, items: drifted });

    const dialog = await firstRunDialog();

    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      'Tailscale 연결',
    ]);
  });
});

describe('macOS', () => {
  it('turns same-network search on only on request, then refreshes the devices', async () => {
    const { backend, user } = renderSetup(MAC_FIRST_RUN);
    const dialog = await firstRunDialog();
    const lan = item(dialog, /같은 네트워크/);
    expect(lan.getByText(prose(/^같은 Wi-Fi·유선 네트워크의 TailRemote 호스트를 자동으로 찾습니다\./))).toBeInTheDocument();
    expect(lan.getByText(prose('「허용 요청」을 누르면 macOS 가 묻습니다. 「허용」을 선택하세요.'))).toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(0));
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.click(lan.getByRole('button', { name: '허용 요청' }));

    expect(backend.callsTo(COMMANDS.setLanDiscovery)).toEqual([{ command: 'set_lan_discovery', args: { mode: 'on' } }]);
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore + 1));
    // 설정을 바꾼 뒤의 탐색이어야 OS 가 그 탐색에서 묻는다.
    const order = commandOrder(backend, [COMMANDS.setLanDiscovery, COMMANDS.refreshDevices]);
    expect(order.slice(-2)).toEqual(['set_lan_discovery', 'refresh_devices']);

    expect(await lan.findByText('같은 네트워크 검색이 켜져 있습니다.')).toBeInTheDocument();
    expect(lan.getByText('준비됨')).toBeInTheDocument();
  });

  it('shows the result of the search the request started as soon as that search has finished', async () => {
    // 검색을 켠 직후에는 허용됐는지 알 수 없다. 그 탐색이 장치를 찾고 끝나야 셸이 「준비됨」으로 답한다.
    let lanState: SetupState = 'unknown';
    let pendingSearch: Deferred<DiscoveryReport> | null = null;
    const report = makeReport({ devices: [desk] });
    const lanOn = (): SetupStatus =>
      makeSetupStatus({
        ...MAC_FIRST_RUN,
        lanDiscovery: 'on',
        items: [
          { id: 'tailscale', state: 'ok' },
          { id: 'lanDiscovery', state: lanState },
        ],
      });
    let current = makeSetupStatus(MAC_FIRST_RUN);
    const { user } = renderApp({
      report,
      configure: (backend) =>
        backend
          .on(COMMANDS.getSetupStatus, () => (current.lanDiscovery === 'on' ? lanOn() : current))
          .on(COMMANDS.setLanDiscovery, () => {
            current = lanOn();
            return current;
          })
          .on(COMMANDS.refreshDevices, () => pendingSearch?.promise ?? report),
    });
    const lan = item(await firstRunDialog(), /같은 네트워크/);
    await screen.findByRole('button', { name: '새로 고침' });

    pendingSearch = createDeferred<DiscoveryReport>();
    await user.click(lan.getByRole('button', { name: '허용 요청' }));
    expect(await lan.findByText(/시스템이 허용했는지는 앱에서 알 수 없습니다/)).toBeInTheDocument();

    lanState = 'ok';
    await act(async () => pendingSearch?.resolve(report));

    expect(await lan.findByText('같은 네트워크 검색이 켜져 있습니다.')).toBeInTheDocument();
    expect(lan.getByText('준비됨')).toBeInTheDocument();
  });

  it('lets the user turn same-network search off again', async () => {
    const { backend, user } = renderSetup({ ...MAC_FIRST_RUN, onboardingSeen: true, lanDiscovery: 'on' });
    await user.click(within(screen.getByRole('contentinfo')).getByRole('button', { name: '권한 및 설정' }));
    const lan = item(await screen.findByRole('dialog', { name: '권한 및 설정' }), /같은 네트워크/);

    await user.click(await lan.findByRole('button', { name: '검색 끄기' }));

    expect(backend.callsTo(COMMANDS.setLanDiscovery)).toEqual([{ command: 'set_lan_discovery', args: { mode: 'off' } }]);
    expect(await lan.findByText('꺼 두었습니다. 같은 네트워크의 장치를 찾지 않습니다.')).toBeInTheDocument();
    expect(lan.getByRole('button', { name: '허용 요청' })).toBeInTheDocument();
    // 검색으로만 알던 장치가 목록에서 빠지도록, 끈 뒤에도 탐색을 다시 돌린다.
    await waitFor(() =>
      expect(commandOrder(backend, [COMMANDS.setLanDiscovery, COMMANDS.refreshDevices]).slice(-2)).toEqual([
        'set_lan_discovery',
        'refresh_devices',
      ]),
    );
  });

  it('opens the right settings page for each item and writes out the path with the system labels', async () => {
    const { backend, user } = renderSetup(MAC_FIRST_RUN);
    const dialog = await firstRunDialog();

    const lan = item(dialog, /같은 네트워크/);
    expect(lan.getByText('시스템 설정 > 개인정보 보호 및 보안 > 로컬 네트워크')).toBeInTheDocument();
    await user.click(lan.getByRole('button', { name: '설정 열기' }));

    const downloads = item(dialog, '파일 받기');
    expect(downloads.getByText('호스트에서 받은 파일을 다운로드 폴더에 저장합니다.')).toBeInTheDocument();
    expect(downloads.getByText(prose('처음 받을 때 macOS 가 물으면 「허용」을 선택하세요.'))).toBeInTheDocument();
    expect(
      downloads.getByText('시스템 설정 > 개인정보 보호 및 보안 > 파일 및 폴더 > TailPilot > 다운로드'),
    ).toBeInTheDocument();
    await user.click(downloads.getByRole('button', { name: '설정 열기' }));

    const paste = item(dialog, '붙여넣기');
    expect(paste.getByText('시스템 설정 > 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기')).toBeInTheDocument();
    await user.click(paste.getByRole('button', { name: '설정 열기' }));

    expect(backend.callsTo(COMMANDS.openSettingsTarget).map((call) => call.args)).toEqual([
      { target: 'localNetwork' },
      { target: 'filesAndFolders' },
      { target: 'paste' },
    ]);
  });

  it('says to find the page by hand when the settings page could not be opened', async () => {
    const { user } = renderSetup(MAC_FIRST_RUN, {
      configure: (backend) =>
        backend.on(COMMANDS.openSettingsTarget, () => Promise.reject({ code: 'internal', message: 'open failed' })),
    });
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    await user.click(lan.getByRole('button', { name: '설정 열기' }));

    // 설정 화면 링크는 OS 판마다 듣지 않을 수 있다. 「잠시 뒤 다시 시도」가 아니라 손으로 찾아가라고 한다.
    expect(await screen.findByText(prose(/^설정 화면을 열지 못했습니다\. 시스템 설정에서 직접 찾아가 주세요\./))).toBeInTheDocument();
    expect(screen.queryByText(/잠시 뒤 다시 시도하세요/)).not.toBeInTheDocument();
    expect(lan.getByText('시스템 설정 > 개인정보 보호 및 보안 > 로컬 네트워크')).toBeInTheDocument();
  });

  it('says that it cannot tell for a permission the system does not report, never that it is allowed', async () => {
    renderSetup(MAC_FIRST_RUN);
    const downloads = item(await firstRunDialog(), '파일 받기');

    expect(downloads.getByText('확인할 수 없음')).toBeInTheDocument();
    expect(
      downloads.getByText('허용됐는지 앱에서는 알 수 없습니다. 거부했다면 아래 경로에서 다운로드를 켭니다.'),
    ).toBeInTheDocument();
    expect(downloads.queryByText('준비됨')).not.toBeInTheDocument();
    expect(downloads.queryByText('허용됨')).not.toBeInTheDocument();
  });

  it('says that it cannot tell whether the search was allowed after turning it on', async () => {
    const { user } = renderSetup(MAC_FIRST_RUN, { lanStateWhenOn: 'unknown' });
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    await user.click(lan.getByRole('button', { name: '허용 요청' }));

    expect(await lan.findByText(/검색을 켰지만 시스템이 허용했는지는 앱에서 알 수 없습니다/)).toBeInTheDocument();
    expect(lan.getByText('확인할 수 없음')).toBeInTheDocument();
    expect(lan.queryByText('같은 네트워크 검색이 켜져 있습니다.')).not.toBeInTheDocument();
  });

  it('explains a denied permission and where to turn it on', async () => {
    const { user } = renderSetup(MAC_FIRST_RUN, { lanStateWhenOn: 'denied' });
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    await user.click(lan.getByRole('button', { name: '허용 요청' }));

    expect(await lan.findByText(prose('꺼져 있습니다. 아래 경로에서 TailPilot 을 켜 주세요.'))).toBeInTheDocument();
    expect(lan.getByText('허용 안 됨')).toBeInTheDocument();
    expect(lan.getByRole('button', { name: '설정 열기' })).toBeInTheDocument();
  });

  it('reports a failed change and keeps the previous setting', async () => {
    const { user } = renderSetup(MAC_FIRST_RUN, {
      configure: (backend) =>
        backend.on(COMMANDS.setLanDiscovery, () => Promise.reject({ code: 'internal', message: 'settings.json is read-only' })),
    });
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    await user.click(lan.getByRole('button', { name: '허용 요청' }));

    expect(await screen.findByText(/같은 네트워크 검색 설정을 바꾸지 못했습니다\./)).toBeInTheDocument();
    expect(screen.getByText(prose(/ 자세히: settings\.json is read-only$/))).toBeInTheDocument();
    expect(lan.getByRole('button', { name: '허용 요청' })).toBeInTheDocument();
  });
});

describe('Windows', () => {
  it('lists only Tailscale and the firewall item, and starts searching on request', async () => {
    const { backend, user } = renderSetup(WINDOWS_FIRST_RUN);
    const dialog = await firstRunDialog();
    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      'Tailscale 연결',
      '같은 네트워크에서 장치 찾기 (선택)',
    ]);
    const lan = item(dialog, /같은 네트워크/);
    expect(lan.getByText(prose(/Windows 방화벽이 TailPilot 을 허용해야 합니다/))).toBeInTheDocument();
    expect(
      lan.getByText(prose('「찾기 시작」을 누른 뒤 Windows 보안 창이 뜨면 「허용」(또는 「액세스 허용」)을 누르세요.')),
    ).toBeInTheDocument();

    await user.click(lan.getByRole('button', { name: '찾기 시작' }));

    expect(backend.callsTo(COMMANDS.setLanDiscovery)).toEqual([{ command: 'set_lan_discovery', args: { mode: 'on' } }]);
    await waitFor(() =>
      expect(commandOrder(backend, [COMMANDS.setLanDiscovery, COMMANDS.refreshDevices]).slice(-2)).toEqual([
        'set_lan_discovery',
        'refresh_devices',
      ]),
    );
  });

  it('opens the allowed-apps page and writes out the firewall path', async () => {
    const { backend, user } = renderSetup(WINDOWS_FIRST_RUN);
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    expect(
      lan.getByText('Windows 보안 > 방화벽 및 네트워크 보호 > 방화벽에서 앱 허용 > 설정 변경'),
    ).toBeInTheDocument();
    await user.click(lan.getByRole('button', { name: '허용되는 앱 열기' }));

    expect(backend.callsTo(COMMANDS.openSettingsTarget)).toEqual([
      { command: 'open_settings_target', args: { target: 'firewallApps' } },
    ]);
  });

  it('explains a blocked firewall rule', async () => {
    const { user } = renderSetup(WINDOWS_FIRST_RUN, { lanStateWhenOn: 'denied' });
    const lan = item(await firstRunDialog(), /같은 네트워크/);

    await user.click(lan.getByRole('button', { name: '찾기 시작' }));

    expect(await lan.findByText(prose('차단돼 있습니다. 아래 경로에서 TailPilot 을 체크해 주세요.'))).toBeInTheDocument();
  });
});

describe('Android', () => {
  const vpnOff = makeTailscaleStatus({ phase: 'unknown', vpnActive: false, vpnLooksLikeTailscale: false, canConnect: true });

  it('has the Tailscale VPN as its only item, with the same actions as the status line', async () => {
    const { backend, user } = renderSetup(ANDROID_FIRST_RUN, {
      configure: (fake) =>
        fake.on(COMMANDS.tailscaleStatus, () => vpnOff).on(COMMANDS.tailscaleConnect, () => vpnOff),
    });
    const dialog = await firstRunDialog();
    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      'Tailscale 연결',
    ]);
    const tailscale = item(dialog, 'Tailscale 연결');
    expect(tailscale.getByText('필요')).toBeInTheDocument();
    expect(await tailscale.findByText('Tailscale VPN 이 꺼져 있습니다')).toBeInTheDocument();
    expect(tailscale.getByText(prose(/상태 표시줄에 열쇠\(VPN\) 아이콘이 보이면 됩니다\.$/))).toBeInTheDocument();
    expect(tailscale.getByRole('button', { name: 'Tailscale 열기' })).toBeInTheDocument();

    await user.click(tailscale.getByRole('button', { name: '연결 요청' }));
    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toHaveLength(1);

    await user.click(tailscale.getByRole('button', { name: 'VPN 설정 열기' }));
    expect(backend.callsTo(COMMANDS.openSettingsTarget)).toEqual([
      { command: 'open_settings_target', args: { target: 'vpn' } },
    ]);
  });

  it('points to the install page, not to steps inside the app, when the Tailscale app is missing', async () => {
    const downloadUrl = 'https://play.google.com/store/apps/details?id=com.tailscale.ipn';
    const missing = makeTailscaleStatus({
      phase: 'unknown',
      installed: false,
      canConnect: false,
      canOpenApp: false,
      accounts: [],
      vpnActive: false,
      vpnLooksLikeTailscale: false,
      downloadUrl,
    });
    const { backend, user } = renderSetup(ANDROID_FIRST_RUN, {
      configure: (fake) => fake.on(COMMANDS.tailscaleStatus, () => missing),
    });
    const tailscale = item(await firstRunDialog(), 'Tailscale 연결');

    expect(await tailscale.findByText('Tailscale 이 설치되어 있지 않습니다')).toBeInTheDocument();
    expect(tailscale.queryByText(/같은 계정으로 로그인합니다/)).not.toBeInTheDocument();
    expect(tailscale.queryByRole('list')).not.toBeInTheDocument();
    expect(tailscale.queryByRole('button', { name: '연결 요청' })).not.toBeInTheDocument();
    expect(tailscale.queryByRole('button', { name: 'Tailscale 열기' })).not.toBeInTheDocument();

    await user.click(tailscale.getByRole('link', { name: 'Tailscale 내려받기' }));

    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([{ command: 'open_external', args: { url: downloadUrl } }]);
  });

  it('says that LAN / VPN-mode hosts need no permission', async () => {
    renderSetup(ANDROID_FIRST_RUN, { configure: (fake) => fake.on(COMMANDS.tailscaleStatus, () => vpnOff) });

    const dialog = await firstRunDialog();

    expect(within(dialog).getByText(prose(/^LAN \/ VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다\. 권한은 필요 없습니다\./))).toBeInTheDocument();
    expect(within(dialog).queryByRole('group', { name: /같은 네트워크/ })).not.toBeInTheDocument();
  });
});

describe('Tailscale item', () => {
  it('connects from the guide exactly as from the status line', async () => {
    const stopped = makeTailscaleStatus({ phase: 'stopped', canConnect: true });
    const { backend, user } = renderSetup(
      { ...MAC_FIRST_RUN, items: [{ id: 'tailscale', state: 'needed' }] },
      { configure: (fake) => fake.on(COMMANDS.tailscaleStatus, () => stopped).on(COMMANDS.tailscaleConnect, () => stopped) },
    );
    const tailscale = item(await firstRunDialog(), 'Tailscale 연결');
    expect(tailscale.getByText(prose('Tailscale 모드 호스트는 이 기기가 tailnet 에 연결돼 있어야 보입니다.'))).toBeInTheDocument();
    expect(await tailscale.findByText('Tailscale 연결이 꺼져 있습니다')).toBeInTheDocument();
    expect(tailscale.getByText('Tailscale 앱에서 연결을 켜 주세요.')).toBeInTheDocument();

    await user.click(tailscale.getByRole('button', { name: '연결' }));

    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toHaveLength(1);
  });
});

describe('English', () => {
  it('uses the English system labels', async () => {
    const { user } = renderApp({
      locale: 'en',
      report: makeReport({ devices: [desk] }),
      configure: (backend) => backend.on(COMMANDS.getSetupStatus, () => makeSetupStatus(MAC_FIRST_RUN)),
    });

    const dialog = await screen.findByRole('dialog', { name: 'Before you start' });

    const lan = item(dialog, 'Find devices on this network (optional)');
    expect(lan.getByRole('button', { name: 'Ask to allow' })).toBeInTheDocument();
    expect(lan.getByText('System Settings > Privacy & Security > Local Network')).toBeInTheDocument();
    expect(item(dialog, 'File downloads').getByText('Can’t tell')).toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: 'Later' }));
    expect(within(screen.getByRole('contentinfo')).getByRole('button', { name: 'Permissions & setup' })).toBeInTheDocument();
  });
});
