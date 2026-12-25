import { screen, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { Locale } from '../i18n';
import { COMMANDS } from '../lib/backend';
import type { SetupStatus, TailnetInfo, TailscaleStatus } from '../lib/types';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeSetupStatus, makeTailscaleStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

// 안내와 알림 문구가 「한 문단에 한 가지」로 그려지는지 본다. 문구 자체는 사전(src/i18n)의 것이다.

const desk = makeDevice({ name: 'Desk iMac' });

const ANDROID_APP = { ...TEST_APP_INFO, platform: 'android' as const, mobile: true };
const ANDROID_TAILNET: TailnetInfo = { provider: { state: 'unsupported' }, suffix: null, selfName: null, httpsEnabled: null };
const VPN_OFF: TailscaleStatus = makeTailscaleStatus({
  phase: 'unknown',
  tailnet: null,
  accounts: [],
  canConnect: true,
  vpnActive: false,
  vpnLooksLikeTailscale: false,
});
const VPN_ON: TailscaleStatus = { ...VPN_OFF, canConnect: false, vpnActive: true, vpnLooksLikeTailscale: true };

const MAC_FIRST_RUN: Partial<SetupStatus> = { onboardingSeen: false, lanDiscovery: 'ask' };
const ANDROID_FIRST_RUN: Partial<SetupStatus> = {
  platform: 'android',
  onboardingSeen: false,
  lanDiscovery: 'ask',
  items: [{ id: 'tailscale', state: 'needed' }],
};

interface Options {
  locale?: Locale;
  setup?: Partial<SetupStatus>;
  tailscale?: TailscaleStatus;
  isAndroid?: boolean;
  hasDevices?: boolean;
  configure?: (backend: FakeBackend) => void;
}

function renderWith({ locale, setup = {}, tailscale, isAndroid = false, hasDevices = true, configure }: Options = {}) {
  const report = makeReport({
    devices: hasDevices ? [desk] : [],
    ...(isAndroid ? { tailnet: ANDROID_TAILNET, mdns: { state: 'unsupported' } } : {}),
  });
  return renderApp({
    locale,
    report,
    configure: (backend) => {
      backend.on(COMMANDS.getSetupStatus, () => makeSetupStatus(setup));
      if (isAndroid) backend.on(COMMANDS.appInfo, () => ANDROID_APP);
      if (tailscale) backend.on(COMMANDS.tailscaleStatus, () => tailscale);
      configure?.(backend);
    },
  });
}

const paragraphs = (block: Element) => Array.from(block.querySelectorAll(':scope > p'), (paragraph) => paragraph.textContent);
const steps = (list: Element) => Array.from(list.querySelectorAll(':scope > li'), (step) => step.textContent);
const keptTogether = (block: Element) => Array.from(block.querySelectorAll('.keep-together'), (piece) => piece.textContent);

async function openSetup(user: UserEvent, entry = '권한 및 설정'): Promise<HTMLElement> {
  await user.click(within(screen.getByRole('contentinfo')).getByRole('button', { name: entry }));
  const dialog = await screen.findByRole('dialog', { name: entry });
  await within(dialog).findAllByRole('heading', { level: 3 });
  return dialog;
}

describe('setup guide', () => {
  it('opens the first-run guide with one idea per paragraph and says where to find it again', async () => {
    renderWith({ setup: MAC_FIRST_RUN });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    const intro = within(dialog).getByText(prose(/^TailPilot 에 필요한 준비와/));

    expect(paragraphs(intro)).toEqual([
      'TailPilot 에 필요한 준비와, 시스템 권한이 무엇을 위한 것인지 모았습니다.',
      '닫아도 앱은 그대로 쓸 수 있습니다. 창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.',
    ]);
    // 이름이 두 줄로 갈리거나, 조사만 다음 줄로 떨어지지 않는다. 로마자 낱말 뒤에 띄어 쓴 조사도 그렇다.
    expect(keptTogether(intro)).toEqual(['TailPilot 에', '「권한 및 설정」에서']);
  });

  it('leaves out where to find the guide when the user opened it from there', async () => {
    const { user } = renderWith();

    const intro = within(await openSetup(user)).getByText(prose(/^TailPilot 에 필요한 준비와/));

    expect(paragraphs(intro)).toEqual([
      'TailPilot 에 필요한 준비와, 시스템 권한이 무엇을 위한 것인지 모았습니다.',
      '닫아도 앱은 그대로 쓸 수 있습니다.',
    ]);
  });

  it('lists what to do in the Tailscale app on Android as numbered steps', async () => {
    renderWith({ setup: ANDROID_FIRST_RUN, tailscale: VPN_OFF, isAndroid: true });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    const tailscale = within(within(dialog).getByRole('group', { name: 'Tailscale 연결' }));
    await tailscale.findByText('Tailscale VPN 이 꺼져 있습니다');

    expect(steps(tailscale.getByRole('list'))).toEqual([
      'Tailscale 앱을 엽니다.',
      '같은 계정으로 로그인합니다.',
      '연결을 켭니다. 상태 표시줄에 열쇠(VPN) 아이콘이 보이면 됩니다.',
    ]);
    expect(tailscale.getByRole('list').tagName).toBe('OL');
  });

  it('keeps the single desktop instruction a sentence, not a list', async () => {
    const stopped = makeTailscaleStatus({ phase: 'stopped', canConnect: true });
    renderWith({
      setup: { ...MAC_FIRST_RUN, items: [{ id: 'tailscale', state: 'needed' }] },
      tailscale: stopped,
    });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    const tailscale = within(within(dialog).getByRole('group', { name: 'Tailscale 연결' }));

    expect(await tailscale.findByText('Tailscale 앱에서 연결을 켜 주세요.')).toBeInTheDocument();
    expect(tailscale.queryByRole('list')).not.toBeInTheDocument();
  });

  it('separates how LAN / VPN-mode hosts are added from what they need on Android', async () => {
    renderWith({ setup: ANDROID_FIRST_RUN, tailscale: VPN_OFF, isAndroid: true });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    const note = within(dialog).getByText(prose(/^LAN \/ VPN 모드 호스트는/));

    expect(paragraphs(note)).toEqual([
      'LAN / VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다.',
      '권한은 필요 없습니다. 모바일 데이터에서는 열리지 않습니다.',
    ]);
  });

  it('says what same-network search is for and when it is not needed in separate paragraphs', async () => {
    renderWith({ setup: MAC_FIRST_RUN });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    const lan = within(within(dialog).getByRole('group', { name: /같은 네트워크/ }));

    expect(paragraphs(lan.getByText(prose(/자동으로 찾습니다/)))).toEqual([
      '같은 Wi-Fi·유선 네트워크의 TailRemote 호스트를 자동으로 찾습니다.',
      'Tailscale 로 연결할 때는 필요 없습니다.',
    ]);
    expect(keptTogether(lan.getByText(prose(/누르면 macOS 가 묻습니다/)))).toEqual(['「허용 요청」을', 'macOS 가', '「허용」을']);
  });

  it('does the same in English', async () => {
    renderWith({ locale: 'en', setup: ANDROID_FIRST_RUN, tailscale: VPN_OFF, isAndroid: true });

    const dialog = await screen.findByRole('dialog', { name: 'Before you start' });
    const tailscale = within(within(dialog).getByRole('group', { name: 'Connect Tailscale' }));
    await tailscale.findByText('Tailscale VPN is off');

    expect(paragraphs(within(dialog).getByText(prose(/^What TailPilot needs/)))).toEqual([
      'What TailPilot needs, and what each system permission is for.',
      'You can close this and keep using the app. You can open this again from “Permissions & setup” at the bottom of the window.',
    ]);
    expect(keptTogether(within(dialog).getByText(prose(/^What TailPilot needs/)))).toEqual(['“Permissions & setup”']);
    expect(steps(tailscale.getByRole('list'))).toEqual([
      'Open the Tailscale app.',
      'Sign in with the same account.',
      'Turn the connection on. A key (VPN) icon appears in the status bar.',
    ]);
    expect(paragraphs(within(dialog).getByText(prose(/^Add LAN \/ VPN-mode hosts/)))).toEqual([
      'Add LAN / VPN-mode hosts by address or share URL while on the same Wi-Fi.',
      'No permission is needed. They do not load over mobile data.',
    ]);
  });
});

describe('Tailscale status line', () => {
  it('says that the state is a guess and why, in two short paragraphs', async () => {
    renderWith({ tailscale: VPN_ON, isAndroid: true });
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));
    await line.findByText('Tailscale VPN 이 켜진 것으로 보입니다');

    expect(paragraphs(line.getByText(prose(/^VPN 주소로 짐작한/)))).toEqual([
      'VPN 주소로 짐작한 결과입니다.',
      '이 기기에서는 Tailscale 앱의 상태를 직접 읽을 수 없습니다.',
    ]);
  });

  it('explains how to switch accounts on Android as numbered steps', async () => {
    const { user } = renderWith({ tailscale: VPN_ON, isAndroid: true });
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));
    const toggle = await line.findByRole('button', { name: '계정 전환 방법' });

    await user.click(toggle);

    const guide = document.getElementById(toggle.getAttribute('aria-controls') ?? '');
    expect(guide).not.toBeNull();
    const inGuide = within(guide as HTMLElement);
    expect(inGuide.getByText('계정은 Tailscale 앱에서 바꿉니다.')).toBeInTheDocument();
    expect(steps(inGuide.getByRole('list'))).toEqual([
      '오른쪽 위의 아이콘을 누릅니다.',
      '현재 계정을 누릅니다.',
      '바꿀 계정이나 「Add another account」를 누릅니다.',
    ]);
    expect(keptTogether(inGuide.getByRole('list'))).toEqual(['「Add another account」를']);
  });

  it('explains how to switch accounts in English', async () => {
    const { user } = renderWith({ locale: 'en', tailscale: VPN_ON, isAndroid: true });
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));
    const toggle = await line.findByRole('button', { name: 'How to switch accounts' });

    await user.click(toggle);

    const guide = within(document.getElementById(toggle.getAttribute('aria-controls') ?? '') as HTMLElement);
    expect(guide.getByText('Accounts are switched in the Tailscale app.')).toBeInTheDocument();
    expect(steps(guide.getByRole('list'))).toEqual([
      'Tap the icon in the upper right.',
      'Tap the current account.',
      'Tap the account you want, or “Add another account”.',
    ]);
  });
});

describe('notices', () => {
  it('puts the example name on a line of its own when the device list cannot be read', async () => {
    renderWith({ tailscale: VPN_ON, isAndroid: true, hasDevices: false });
    const main = within(screen.getByRole('main'));
    await main.findByRole('heading', { name: '이 기기에서는 Tailscale 장치 목록을 직접 읽을 수 없습니다' });

    expect(paragraphs(main.getByText(prose(/^Tailscale 장치 하나를/)))).toEqual([
      'Tailscale 장치 하나를 전체 이름으로 추가하세요.',
      '예: desk.tail1234.ts.net',
      '나머지 장치는 그 장치를 통해 찾습니다.',
    ]);
  });

  it('says what to check and what else can be done in separate paragraphs when there is no device', async () => {
    renderWith({ hasDevices: false });
    const main = within(screen.getByRole('main'));
    await main.findByRole('heading', { name: '연결할 수 있는 장치가 없습니다' });

    expect(paragraphs(main.getByText(prose(/같은 네트워크에 있는지 확인하세요/)))).toEqual([
      'TailRemote 가 실행 중인 컴퓨터가 같은 tailnet 이나 같은 네트워크에 있는지 확인하세요.',
      '주소를 알면 직접 추가할 수 있습니다.',
    ]);
  });
});

describe('add device dialog', () => {
  async function openAdd(options: Options = {}) {
    const rendered = renderWith(options);
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await rendered.user.click(
      within(screen.getByRole('banner')).getByRole('button', { name: options.locale === 'en' ? 'Add device' : '장치 추가' }),
    );
    return { ...rendered, dialog: screen.getByRole('dialog') };
  }

  it('shows one example per line under a label, and ties them to the field', async () => {
    const { dialog } = await openAdd();
    const input = within(dialog).getByRole('textbox', { name: '장치 이름, 주소 또는 공유 URL' });
    const examples = within(dialog).getByRole('list', { name: '예' });

    expect(steps(examples)).toEqual(['desk.tail1234.ts.net', '192.168.0.10', 'http://192.168.0.10:7444/t/ABC123']);
    expect(input).toHaveAccessibleDescription('예 desk.tail1234.ts.net 192.168.0.10 http://192.168.0.10:7444/t/ABC123');
  });

  it('labels the examples in English', async () => {
    const { dialog } = await openAdd({ locale: 'en' });

    expect(steps(within(dialog).getByRole('list', { name: 'Examples' }))).toEqual([
      'desk.tail1234.ts.net',
      '192.168.0.10',
      'http://192.168.0.10:7444/t/ABC123',
    ]);
  });

  it('says what went wrong first and what to do next below it', async () => {
    const { user, dialog } = await openAdd({
      configure: (backend) => backend.on(COMMANDS.addHost, () => Promise.reject({ code: 'unreachable', message: 'raw' })),
    });

    await user.type(within(dialog).getByRole('textbox', { name: '장치 이름, 주소 또는 공유 URL' }), 'somewhere{Enter}');

    const alert = await within(dialog).findByRole('alert');
    expect(paragraphs(within(alert).getByText(prose(/^장치가 응답하지 않습니다/)))).toEqual([
      '장치가 응답하지 않습니다.',
      '장치가 켜져 있고 같은 네트워크나 tailnet 에 있는지 확인하세요.',
    ]);
  });
});

describe('toast', () => {
  it('puts the technical detail of a failure on a line of its own', async () => {
    const { user } = renderWith({
      configure: (backend) => backend.on(COMMANDS.openViewer, () => Promise.reject('open_viewer not allowed by ACL')),
    });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 연결' }));

    const toast = await screen.findByText(prose(/^문제가 생겼습니다/));
    expect(paragraphs(toast)).toEqual([
      '문제가 생겼습니다.',
      '잠시 뒤 다시 시도하세요.',
      '자세히: open_viewer not allowed by ACL',
    ]);
  });
});

describe('confirmation dialogs', () => {
  it('says what removing does and what happens afterwards in separate paragraphs', async () => {
    const saved = makeDevice({ name: 'Desk iMac', saved: true, sources: ['tailscale', 'saved'] });
    const { user } = renderApp({ report: makeReport({ devices: [saved] }) });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 더 보기' }));
    await user.click(screen.getByRole('menuitem', { name: '목록에서 삭제…' }));

    const dialog = screen.getByRole('dialog', { name: '목록에서 삭제' });
    const body = within(dialog).getByText(prose(/장치를 저장된 목록에서 지웁니다/));
    expect(paragraphs(body)).toEqual([
      '「Desk iMac」 장치를 저장된 목록에서 지웁니다.',
      '탐색에서 다시 발견되면 목록에 다시 나타납니다.',
    ]);
    expect(keptTogether(body)).toEqual(['「Desk iMac」']);
  });
});
