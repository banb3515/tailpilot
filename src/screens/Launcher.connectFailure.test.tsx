// 연결하지 못했을 때 목록 위에 뜨는 알림. (docs/ARCHITECTURE.md 6절 「Viewer 상태」, 「열기의 답」)
// 셸은 호스트에 닿지 못한 것을 `open_viewer` 의 거절이 아니라 창 없는 실패 기록(`failed` 와 `reason`)으로 알린다.
// 알림은 그 기록에서 나온다. 이벤트로 왔든, 목록 화면이 뜰 때 `list_viewers` 로 읽었든 같다.

import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import App from '../App';
import type { Locale } from '../i18n';
import { translatorFor } from '../i18n/translate';
import { setBackend } from '../lib/api';
import { COMMANDS, EVENTS } from '../lib/backend';
import { createMockBackend } from '../lib/mockBackend';
import type { AppInfo, Device, FailureReason, TailscaleStatus, ViewerState } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import {
  TAILNET_OK,
  TEST_ACCOUNTS,
  TEST_APP_INFO,
  makeDevice,
  makeFailedOpen,
  makeLanDevice,
  makeReport,
  makeTailscaleStatus,
  makeViewer,
} from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const studio = makeDevice({
  id: 'https://studio.tail1234.ts.net:7443',
  name: 'Studio Mac',
  hostLabel: 'studio.tail1234.ts.net',
});
/** 같은 네트워크의 저장된 장치(LAN / VPN 모드). */
const livingRoom = makeLanDevice();

const ANDROID_APP: AppInfo = { ...TEST_APP_INFO, platform: 'android', mobile: true };
const WINDOWS_APP: AppInfo = { ...TEST_APP_INFO, platform: 'windows' };
const PLATFORMS = [
  ['desktop', TEST_APP_INFO],
  ['android', ANDROID_APP],
] as const;

const STOPPED: Partial<TailscaleStatus> = { phase: 'stopped', canConnect: true };
const VPN_OFF: Partial<TailscaleStatus> = {
  phase: 'unknown',
  tailnet: null,
  accounts: [],
  canConnect: true,
  vpnActive: false,
  vpnLooksLikeTailscale: false,
};

const REASONS: readonly FailureReason[] = ['tailscaleOff', 'nameNotFound', 'noAnswer', 'notTailRemote', 'pageFailed'];
const LOCALES: readonly Locale[] = ['ko', 'en'];
const NOT_FOUND = { code: 'notFound', message: 'gone' };

interface LauncherOptions {
  app?: AppInfo;
  locale?: Locale;
  devices?: Device[];
  /** `list_viewers` 가 돌려줄 상태. */
  viewers?: ViewerState[];
  /** `tailscale_status` 가 돌려줄 상태. 주지 않으면 연결돼 있다. */
  tailscale?: Partial<TailscaleStatus>;
  configure?: (backend: FakeBackend) => void;
}

/** 첫 화면을 그리고, 플랫폼을 알고 Viewer 상태를 듣기 시작할 때까지 기다린다. */
async function renderLauncher(options: LauncherOptions = {}) {
  const { app = TEST_APP_INFO, locale = 'ko', devices = [desk, studio], viewers = [], tailscale, configure } = options;
  const rendered = renderApp({
    locale,
    report: makeReport({ devices }),
    configure: (backend) => {
      backend.on(COMMANDS.appInfo, () => app).on(COMMANDS.listViewers, () => viewers);
      if (tailscale) backend.on(COMMANDS.tailscaleStatus, () => makeTailscaleStatus(tailscale));
      configure?.(backend);
    },
  });
  await screen.findByRole('heading', { level: 3, name: devices[0].name });
  await screen.findByText(`TailPilot ${app.version}`);
  await waitFor(() => expect(rendered.backend.callsTo(COMMANDS.listViewers)).toHaveLength(1));
  await act(async () => undefined);
  return rendered;
}

function report(backend: FakeBackend, state: ViewerState): void {
  act(() => backend.emit(EVENTS.viewerState, state));
}

function rowOf(name: string): HTMLElement {
  const row = screen.getByRole('heading', { level: 3, name }).closest('li');
  if (!row) throw new Error(`no row for ${name}`);
  return row;
}

/**
 * 알림 전체(글과 버튼). 화면 읽기 프로그램에 알리는 것은 그 안의 글(`role="alert"`)뿐이라서, 글에서 알림을 찾아 올라간다.
 */
function noticeAround(alert: HTMLElement): HTMLElement {
  const notice = alert.closest<HTMLElement>('[data-notice="connectFailed"]');
  if (!notice) throw new Error('the alert is not the text of the connect-failure notice');
  return notice;
}

const getNotice = () => noticeAround(screen.getByRole('alert'));
const findNotice = async () => noticeAround(await screen.findByRole('alert'));
const noticeTitle = (notice: HTMLElement) => within(notice).getByRole('heading', { level: 2 }).textContent;
const buttonsOf = (notice: HTMLElement) => within(notice).getAllByRole('button').map((button) => button.textContent);
/** 화면 아래에 잠깐 뜨는 알림. 명령이 거절됐을 때 뜬다. */
const toast = () => document.querySelector('.toast');
const closesOf = (backend: FakeBackend) => backend.callsTo(COMMANDS.closeViewer).map((call) => call.args);
const opensOf = (backend: FakeBackend) => backend.callsTo(COMMANDS.openViewer).map((call) => call.args);

function menuItems(): Array<string | null> {
  return within(screen.getByRole('menu'))
    .getAllByRole('menuitem')
    .map((item) => item.textContent);
}

describe('the notice for a connect that failed', () => {
  const CASES = LOCALES.flatMap((locale) => REASONS.map((reason) => [locale, reason] as const));

  it.each(CASES)('says in %s what happened to the device and what to do for %s', async (locale, reason) => {
    const [title, body] = translatorFor(locale)(`connectFailed.${reason}`, { name: 'Desk iMac' }).split('\n');
    const { backend } = await renderLauncher({ locale });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();

    report(backend, makeFailedOpen(reason, { id: desk.id }));

    const notice = getNotice();
    expect(notice).toHaveClass('notice', 'notice--danger');
    expect(noticeTitle(notice)).toBe(title);
    expect(within(notice).getByText(prose(body))).toBeInTheDocument();
  });

  it('names the device and keeps its name on one line with what follows it', async () => {
    const { backend } = await renderLauncher();

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    const notice = getNotice();
    expect(noticeTitle(notice)).toBe('「Desk iMac」 장치가 응답하지 않습니다.');
    expect(within(notice).getByText(prose('장치가 켜져 있고 TailRemote 가 실행 중인지 확인하세요.'))).toBeInTheDocument();
    expect(Array.from(notice.querySelectorAll('h2 .keep-together'), (piece) => piece.textContent)).toEqual(['「Desk iMac」']);
  });

  it.each(PLATFORMS)('is there when the list loads after the failure (%s)', async (_platform, app) => {
    // Android 는 호스트로 갔다가 돌아와 목록 화면을 다시 띄운다. 데스크톱은 Dock·트레이의 연결이 실패하면 목록 창을 새로 연다.
    await renderLauncher({ app, viewers: [makeFailedOpen('pageFailed', { id: desk.id })] });

    const notice = await findNotice();

    expect(noticeTitle(notice)).toBe('「Desk iMac」 장치의 화면을 불러오지 못했습니다.');
    expect(within(rowOf('Desk iMac')).getByText('연결 실패')).toBeInTheDocument();
  });

  it('takes the name from the record, and from the list when the record has none', async () => {
    const { backend } = await renderLauncher();

    report(backend, makeFailedOpen('noAnswer', { id: desk.id, title: 'Office desk' }));
    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Office desk」 장치가 응답하지 않습니다.');

    report(backend, makeFailedOpen('noAnswer', { id: desk.id, title: null }));
    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Desk iMac」 장치가 응답하지 않습니다.');
  });

  it('shows one notice, for the failure reported last, and the earlier one again when that is gone', async () => {
    const { backend } = await renderLauncher();

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));
    report(backend, makeFailedOpen('notTailRemote', { id: studio.id, title: 'Studio Mac' }));

    expect(screen.getAllByRole('alert')).toHaveLength(1);
    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Studio Mac」 장치의 주소에서 응답은 왔지만 TailRemote 가 아닙니다.');

    report(backend, makeFailedOpen('pageFailed', { id: desk.id }));
    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Desk iMac」 장치의 화면을 불러오지 못했습니다.');

    report(backend, makeViewer({ id: desk.id, phase: 'closed' }));
    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Studio Mac」 장치의 주소에서 응답은 왔지만 TailRemote 가 아닙니다.');
  });

  it('sits above the other notices of the list', async () => {
    const { backend } = renderApp({
      report: makeReport({ devices: [desk], tailnet: { ...TAILNET_OK, httpsEnabled: false } }),
    });
    await screen.findByRole('heading', { name: 'Tailscale HTTPS 인증서가 꺼져 있습니다' });
    await waitFor(() => expect(backend.listenerCount(EVENTS.viewerState)).toBe(1));

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    const kinds = Array.from(screen.getByRole('main').querySelectorAll('[data-notice]'), (notice) =>
      notice.getAttribute('data-notice'),
    );
    expect(kinds).toEqual(['connectFailed', 'httpsOff']);
  });

  it('is not raised for a failed window, which the shell reports without a reason', async () => {
    const { backend } = await renderLauncher();

    report(backend, makeViewer({ id: desk.id, phase: 'failed', codec: null }));

    expect(within(rowOf('Desk iMac')).getByText('연결 실패')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('what the notice offers', () => {
  it.each(LOCALES)('offers to try again and to close when the device could not be reached (%s)', async (locale) => {
    const labels = locale === 'ko' ? ['다시 시도', '닫기'] : ['Try again', 'Close'];
    const { backend } = await renderLauncher({ locale });

    for (const reason of REASONS.filter((candidate) => candidate !== 'tailscaleOff')) {
      report(backend, makeFailedOpen(reason, { id: desk.id }));

      expect(buttonsOf(getNotice()), reason).toEqual(labels);
    }
  });

  it('tries again through the normal connect of that device', async () => {
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' })] });

    await user.click(within(await findNotice()).getByRole('button', { name: '다시 시도' }));

    expect(opensOf(backend)).toEqual([{ id: studio.id }]);
  });

  it.each(PLATFORMS)('closes the record through close_viewer and is gone once the shell says so (%s)', async (_platform, app) => {
    const { backend, user } = await renderLauncher({ app, viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    const close = within(await findNotice()).getByRole('button', { name: '닫기' });

    await user.click(close);

    expect(closesOf(backend)).toEqual([{ id: desk.id }]);
    expect(opensOf(backend)).toEqual([]);

    report(backend, makeViewer({ id: desk.id, phase: 'closed', title: 'Desk iMac', codec: null }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    const row = rowOf('Desk iMac');
    expect(within(row).queryByText('연결 실패')).not.toBeInTheDocument();
    expect(within(row).getByRole('button', { name: 'Desk iMac 연결' })).not.toHaveAttribute('aria-disabled');
    // 누른 버튼이 사라져도 포커스가 문서 바탕에 떨어지지 않는다.
    expect(screen.getByRole('main')).toHaveFocus();
  });

  it('cannot try again a device that is no longer in the list, but can still be closed', async () => {
    const gone = 'https://gone.tail1234.ts.net:7443';
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: gone, title: 'Old box' })] });
    const notice = await findNotice();

    expect(noticeTitle(notice)).toBe('「Old box」 장치가 응답하지 않습니다.');
    expect(buttonsOf(notice)).toEqual(['닫기']);

    await user.click(within(notice).getByRole('button', { name: '닫기' }));
    expect(closesOf(backend)).toEqual([{ id: gone }]);
  });

  it('offers to connect Tailscale, in place of trying again, when Tailscale is off on desktop', async () => {
    const connecting = createDeferred<TailscaleStatus>();
    const { backend, user } = await renderLauncher({
      tailscale: STOPPED,
      viewers: [makeFailedOpen('tailscaleOff', { id: desk.id })],
      configure: (fake) => fake.on(COMMANDS.tailscaleConnect, () => connecting.promise),
    });
    const notice = await findNotice();
    await within(notice).findByRole('button', { name: '연결' });
    expect(buttonsOf(notice)).toEqual(['연결', '닫기']);

    await user.click(within(notice).getByRole('button', { name: '연결' }));

    expect(backend.callsTo(COMMANDS.tailscaleConnect)).toHaveLength(1);
    expect(within(notice).getByRole('button', { name: '연결 중…' })).toHaveAttribute('aria-busy', 'true');
    expect(opensOf(backend)).toEqual([]);
  });

  it.each(LOCALES)('offers what the Tailscale line offers on Android when the VPN is off (%s)', async (locale) => {
    const labels = locale === 'ko' ? ['연결 요청', 'Tailscale 열기', '닫기'] : ['Ask to connect', 'Open Tailscale', 'Close'];
    const { backend, user } = await renderLauncher({
      app: ANDROID_APP,
      locale,
      tailscale: VPN_OFF,
      viewers: [makeFailedOpen('tailscaleOff', { id: desk.id })],
    });
    const notice = await findNotice();
    await within(notice).findByRole('button', { name: labels[0] });

    expect(buttonsOf(notice)).toEqual(labels);

    await user.click(within(notice).getByRole('button', { name: labels[1] }));
    expect(backend.callsTo(COMMANDS.tailscaleOpenApp)).toHaveLength(1);
  });

  it('offers to try again when Tailscale already looks connected, where the Tailscale line has nothing to offer', async () => {
    await renderLauncher({ viewers: [makeFailedOpen('tailscaleOff', { id: desk.id })] });

    const notice = await findNotice();

    expect(buttonsOf(notice)).toEqual(['다시 시도', '닫기']);
  });
});

describe('a device on the same network that did not answer', () => {
  const devices = [livingRoom, desk];
  const lanRecord = makeFailedOpen('noAnswer', { id: livingRoom.id, title: 'Living room PC' });

  // 「설정 열기」만으로는 어느 설정인지 알 수 없고, 응답하지 않는 장치마다 뜬다. 그래서 어느 플랫폼에서든 두 버튼뿐이다.
  it.each([
    ['macOS', TEST_APP_INFO],
    ['Windows', WINDOWS_APP],
    ['Android', ANDROID_APP],
  ] as const)('offers to try again and to close, and no settings button, on %s', async (_platform, app) => {
    const { backend, user } = await renderLauncher({ app, devices, viewers: [lanRecord] });
    const notice = await findNotice();

    expect(buttonsOf(notice)).toEqual(['다시 시도', '닫기']);

    await user.click(within(notice).getByRole('button', { name: '다시 시도' }));
    expect(opensOf(backend)).toEqual([{ id: livingRoom.id }]);
    expect(backend.callsTo(COMMANDS.openSettingsTarget)).toEqual([]);
  });
});

describe('a notice about Tailscale once Tailscale connects', () => {
  const record = makeFailedOpen('tailscaleOff', { id: desk.id });
  const closedDesk = makeViewer({ id: desk.id, phase: 'closed', title: 'Desk iMac', codec: null });

  /** `tailscale_status` 가 그때그때의 상태를 돌려주게 한다. */
  function changingTailscale(start: Partial<TailscaleStatus>) {
    const tailscale = { status: makeTailscaleStatus(start) };
    const configure = (backend: FakeBackend) => backend.on(COMMANDS.tailscaleStatus, () => tailscale.status);
    return { tailscale, configure };
  }

  it('dismisses the record when Tailscale is connected from the notice, and connects to nothing by itself', async () => {
    const { tailscale, configure } = changingTailscale(STOPPED);
    const { backend, user } = await renderLauncher({
      viewers: [record],
      configure: (fake) => {
        configure(fake);
        fake.on(COMMANDS.tailscaleConnect, () => {
          tailscale.status = makeTailscaleStatus();
          return tailscale.status;
        });
      },
    });

    await user.click(await within(await findNotice()).findByRole('button', { name: '연결' }));

    await waitFor(() => expect(closesOf(backend)).toEqual([{ id: desk.id }]));
    report(backend, closedDesk);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    // 탐색이 한 번 더 돌고 상태를 다시 읽어도 한 번만 닫고, 연결은 사용자가 누를 때까지 하지 않는다.
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(1));
    await act(async () => undefined);
    expect(closesOf(backend)).toEqual([{ id: desk.id }]);
    expect(opensOf(backend)).toEqual([]);
  });

  it('dismisses the record when Tailscale was connected somewhere else and the list reads the state again', async () => {
    const { tailscale, configure } = changingTailscale(VPN_OFF);
    const { backend, user } = await renderLauncher({ app: ANDROID_APP, viewers: [record], configure });
    await within(await findNotice()).findByRole('button', { name: '연결 요청' });

    tailscale.status = makeTailscaleStatus({ ...VPN_OFF, canConnect: false, vpnActive: true, vpnLooksLikeTailscale: true });
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    await waitFor(() => expect(closesOf(backend)).toEqual([{ id: desk.id }]));
    expect(opensOf(backend)).toEqual([]);
  });

  it('asks once: reading the state again before the shell says closed does not ask again', async () => {
    const { tailscale, configure } = changingTailscale(STOPPED);
    const { backend, user } = await renderLauncher({ viewers: [record], configure });
    await within(await findNotice()).findByRole('button', { name: '연결' });
    tailscale.status = makeTailscaleStatus();
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(closesOf(backend)).toEqual([{ id: desk.id }]));
    const reads = backend.callsTo(COMMANDS.tailscaleStatus).length;

    // 셸이 아직 `closed` 를 알려 오지 않았다. 기록도 알림도 그대로인 채로 상태를 한 번 더 읽는다.
    tailscale.status = makeTailscaleStatus();
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(reads));
    await act(async () => undefined);

    expect(getNotice()).toBeInTheDocument();
    expect(closesOf(backend)).toEqual([{ id: desk.id }]);
  });

  it('dismisses every record that blames Tailscale, not only the one the notice shows', async () => {
    // 꺼진 채로 두 장치를 눌렀다. 켠 뒤에 앞 장치의 알림이 「Tailscale 이 연결돼 있지 않아…」로 다시 뜨면 안 된다.
    const { tailscale, configure } = changingTailscale(STOPPED);
    const { backend, user } = await renderLauncher({
      viewers: [record, makeFailedOpen('tailscaleOff', { id: studio.id, title: 'Studio Mac' })],
      configure: (fake) => {
        configure(fake);
        fake.on(COMMANDS.tailscaleConnect, () => {
          tailscale.status = makeTailscaleStatus();
          return tailscale.status;
        });
      },
    });
    const notice = await findNotice();
    expect(noticeTitle(notice)).toBe('Tailscale 이 연결돼 있지 않아 「Studio Mac」 장치에 연결하지 못했습니다.');

    await user.click(await within(notice).findByRole('button', { name: '연결' }));

    await waitFor(() => expect(closesOf(backend)).toHaveLength(2));
    expect(closesOf(backend)).toEqual(expect.arrayContaining([{ id: desk.id }, { id: studio.id }]));
    expect(opensOf(backend)).toEqual([]);
  });

  it('dismisses a record that blames Tailscale while the notice shows a later failure of another kind', async () => {
    const { tailscale, configure } = changingTailscale(STOPPED);
    const { backend, user } = await renderLauncher({
      viewers: [record, makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' })],
      configure,
    });
    expect(noticeTitle(await findNotice())).toBe('「Studio Mac」 장치가 응답하지 않습니다.');
    await within(screen.getByRole('region', { name: 'Tailscale' })).findByRole('button', { name: '연결' });

    tailscale.status = makeTailscaleStatus();
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    await waitFor(() => expect(closesOf(backend)).toEqual([{ id: desk.id }]));
    expect(noticeTitle(getNotice())).toBe('「Studio Mac」 장치가 응답하지 않습니다.');
  });

  it('does not dismiss the record of the device that is being connected again', async () => {
    // 그 장치는 이미 새 연결을 기다리는 중이다. 여기서 닫으면 방금 누른 연결이 취소된다.
    const { tailscale, configure } = changingTailscale(VPN_OFF);
    const { backend, user } = await renderLauncher({ app: ANDROID_APP, viewers: [record], configure });
    await within(await findNotice()).findByRole('button', { name: '연결 요청' });
    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    expect(opensOf(backend)).toEqual([{ id: desk.id }]);

    tailscale.status = makeTailscaleStatus({ ...VPN_OFF, canConnect: false, vpnActive: true, vpnLooksLikeTailscale: true });
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() =>
      expect(within(screen.getByRole('region', { name: 'Tailscale' })).queryByRole('button', { name: '연결 요청' })).toBeNull(),
    );
    await act(async () => undefined);

    expect(closesOf(backend)).toEqual([]);
  });

  it('leaves the record alone when the list never saw Tailscale disconnected', async () => {
    // 목록 화면의 Tailscale 상태는 탐색 주기만큼 늦다. 방금 꺼진 것을 아직 모를 수 있으므로, 연결돼 있다는 것만으로 지우지 않는다.
    const { backend, user } = await renderLauncher({ viewers: [record] });
    await screen.findByRole('alert');

    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus)).toHaveLength(2));
    await act(async () => undefined);

    expect(closesOf(backend)).toEqual([]);
    expect(screen.getByRole('alert')).toBeInTheDocument();
  });

  it('leaves a record with another reason alone', async () => {
    const { tailscale, configure } = changingTailscale(STOPPED);
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })], configure });
    await screen.findByRole('alert');
    await within(screen.getByRole('region', { name: 'Tailscale' })).findByRole('button', { name: '연결' });

    tailscale.status = makeTailscaleStatus();
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await within(screen.getByRole('region', { name: 'Tailscale' })).findByText('Tailscale 연결됨');

    expect(closesOf(backend)).toEqual([]);
    expect(screen.getByRole('alert')).toBeInTheDocument();
  });
});

describe('the row of a device whose connect failed', () => {
  it.each(LOCALES)('offers to connect again on desktop too, because no window is left (%s)', async (locale) => {
    const text =
      locale === 'ko'
        ? { failed: '연결 실패', connect: 'Desk iMac 연결', show: 'Desk iMac 창 보기', more: 'Desk iMac 더 보기' }
        : { failed: 'Connection failed', connect: 'Connect to Desk iMac', show: 'Show window for Desk iMac', more: 'More actions for Desk iMac' };
    const clear = locale === 'ko' ? '연결 실패 표시 지우기' : 'Clear connection failure';
    const disconnect = locale === 'ko' ? '연결 끊기' : 'Disconnect';
    const { backend, user } = await renderLauncher({ locale, viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    const row = rowOf('Desk iMac');
    expect(await within(row).findByText(text.failed)).toBeInTheDocument();

    const button = within(row).getByRole('button', { name: text.connect });
    expect(button).toHaveClass('button', 'button--tinted');
    expect(button).not.toHaveAttribute('aria-disabled');
    expect(screen.queryByRole('button', { name: text.show })).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: text.more }));
    expect(menuItems()).toContain(clear);
    expect(menuItems()).not.toContain(disconnect);

    await user.click(screen.getByRole('menuitem', { name: clear }));
    expect(closesOf(backend)).toEqual([{ id: desk.id }]);
  });

  it('takes the notice away on desktop once the shell starts the new connect', async () => {
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    await screen.findByRole('alert');

    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    expect(opensOf(backend)).toEqual([{ id: desk.id }]);

    report(backend, makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).getByText('연결 중')).toBeInTheDocument();
  });

  it('takes the notice away on mobile as soon as that device is connected again, before the shell says anything', async () => {
    const { backend, user } = await renderLauncher({ app: ANDROID_APP, viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });

    await user.click(within(await findNotice()).getByRole('button', { name: '다시 시도' }));

    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).getByText('연결 중')).toBeInTheDocument();
  });

  it('keeps the notice of one device while another device is being connected', async () => {
    const { user } = await renderLauncher({ app: ANDROID_APP, viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    await screen.findByRole('alert');

    await user.click(screen.getByRole('button', { name: 'Studio Mac 연결' }));

    expect(noticeTitle(screen.getByRole('alert'))).toBe('「Desk iMac」 장치가 응답하지 않습니다.');
  });
});

describe('the answer of open_viewer', () => {
  it('raises nothing more when it resolves after the shell reported why the connect failed', async () => {
    const reply = createDeferred<void>();
    const { backend, user } = await renderLauncher({
      configure: (fake) => fake.on(COMMANDS.openViewer, () => reply.promise),
    });
    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    report(backend, makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null }));
    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    await act(async () => reply.resolve());

    expect(screen.getAllByRole('alert')).toHaveLength(1);
    expect(toast()).toBeNull();
  });

  it('still raises the usual message when it is rejected, and no notice', async () => {
    const { user } = await renderLauncher({
      configure: (fake) => fake.on(COMMANDS.openViewer, () => Promise.reject(NOT_FOUND)),
    });

    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));

    expect(await screen.findByText(prose('장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.'))).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('what else a record without a window changes', () => {
  /** 같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치. */
  const stranger = makeLanDevice({ name: 'Mac mini', sources: ['mdns'], saved: false });

  it('asks about a device seen for the first time again before it tries again: the failed connect opened nothing', async () => {
    const { backend, user } = await renderLauncher({
      devices: [stranger, desk],
      viewers: [makeFailedOpen('noAnswer', { id: stranger.id, title: 'Mac mini' })],
    });

    await user.click(within(await findNotice()).getByRole('button', { name: '다시 시도' }));

    const dialog = await screen.findByRole('dialog', { name: '처음 보는 장치에 연결' });
    expect(opensOf(backend)).toEqual([]);

    await user.click(within(dialog).getByRole('button', { name: '연결' }));
    expect(opensOf(backend)).toEqual([{ id: stranger.id }]);
  });

  it('does not ask before an account switch: no viewer is open that the switch could cut off', async () => {
    const twoAccounts = { phase: 'running', tailnet: 'example.com', canSwitch: true, accounts: TEST_ACCOUNTS } as const;
    const { backend, user } = await renderLauncher({
      tailscale: twoAccounts,
      viewers: [makeFailedOpen('noAnswer', { id: desk.id })],
      configure: (fake) => fake.on(COMMANDS.tailscaleSwitchAccount, () => makeTailscaleStatus(twoAccounts)),
    });
    await screen.findByRole('alert');

    await user.click(await screen.findByRole('button', { name: '계정 전환 (지금: user@example.com)' }));
    await user.click(within(screen.getByRole('menu')).getByRole('menuitemradio', { name: /user1234@github/ }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.tailscaleSwitchAccount)).toEqual([
      { command: 'tailscale_switch_account', args: { id: '3c4d' } },
    ]);
  });
});

describe('reading the viewers when the list loads', () => {
  it('asks for them only after it listens for their changes, so that a failure in between is not missed', async () => {
    const listening = createDeferred<void>();
    const { backend } = renderApp({
      report: makeReport({ devices: [desk] }),
      configure: (fake) => {
        const listen = fake.listen.bind(fake);
        fake.listen = (event, handler) =>
          event === EVENTS.viewerState ? listening.promise.then(() => listen(event, handler)) : listen(event, handler);
        fake.on(COMMANDS.listViewers, () => [makeFailedOpen('noAnswer', { id: desk.id })]);
      },
    });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await act(async () => undefined);
    expect(backend.callsTo(COMMANDS.listViewers)).toEqual([]);

    await act(async () => listening.resolve());

    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.listViewers)).toHaveLength(1);
    expect(backend.listenerCount(EVENTS.viewerState)).toBe(1);
  });

  it('still reads them when it could not start listening', async () => {
    const { backend } = renderApp({
      report: makeReport({ devices: [desk] }),
      configure: (fake) => {
        const listen = fake.listen.bind(fake);
        fake.listen = (event, handler) =>
          event === EVENTS.viewerState ? Promise.reject({ code: 'internal', message: 'boom' }) : listen(event, handler);
        fake.on(COMMANDS.listViewers, () => [makeFailedOpen('noAnswer', { id: desk.id })]);
      },
    });

    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.listViewers)).toHaveLength(1);
  });

  it.each(PLATFORMS)('shows an open that was being checked when the list loaded, and follows it to its end (%s)', async (_platform, app) => {
    // 위젯이나 트레이에서 시작한 연결을 셸이 확인하는 사이에 목록 화면이 떴다. 그 줄이 「연결 중」에 멈춰 있으면 안 된다.
    const checking = makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null });
    const { backend, user } = await renderLauncher({ app, viewers: [checking] });
    const row = rowOf('Desk iMac');
    expect(await within(row).findByText('연결 중')).toBeInTheDocument();
    const button = within(row).getByRole('button', { name: 'Desk iMac 연결' });
    expect(button).toHaveAttribute('aria-disabled', 'true');
    await user.click(button);
    expect(opensOf(backend)).toEqual([]);

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    expect(within(rowOf('Desk iMac')).getByText('연결 실패')).toBeInTheDocument();
    expect(noticeTitle(getNotice())).toBe('「Desk iMac」 장치가 응답하지 않습니다.');

    report(backend, makeViewer({ id: desk.id, phase: 'closed', title: 'Desk iMac', codec: null }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).getByRole('button', { name: 'Desk iMac 연결' })).not.toHaveAttribute('aria-disabled');
  });

  it('does not let what it read overwrite what the shell reported while it was reading', async () => {
    // 읽는 사이에 확인이 끝났다. 뒤늦게 온 답의 `opening` 이 그 줄을 「연결 중」으로 되돌리면 끝낼 것이 없어 그대로 멈춘다.
    const list = createDeferred<ViewerState[]>();
    const { backend } = renderApp({
      report: makeReport({ devices: [desk, studio] }),
      configure: (fake) => fake.on(COMMANDS.listViewers, () => list.promise),
    });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(backend.callsTo(COMMANDS.listViewers)).toHaveLength(1));

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));
    await act(async () =>
      list.resolve([
        makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null }),
        makeFailedOpen('pageFailed', { id: studio.id, title: 'Studio Mac' }),
      ]),
    );

    const row = rowOf('Desk iMac');
    expect(within(row).getByText('연결 실패')).toBeInTheDocument();
    expect(within(row).getByRole('button', { name: 'Desk iMac 연결' })).not.toHaveAttribute('aria-disabled');
    // 읽은 것은 그사이의 이벤트보다 앞선 상태다. 나중 실패는 이벤트로 온 쪽이다.
    expect(noticeTitle(getNotice())).toBe('「Desk iMac」 장치가 응답하지 않습니다.');
    expect(within(rowOf('Studio Mac')).getByText('연결 실패')).toBeInTheDocument();
  });
});

describe('reading the viewers while the shell closes one of them', () => {
  it('does not bring back a device that the shell reported closed while the list was being read', async () => {
    // 읽은 답은 닫히기 전의 것이다. 그 `opening` 을 되살리면 끝내 줄 이벤트가 다시 오지 않아 그 줄이 「연결 중」에 멈춘다.
    const list = createDeferred<ViewerState[]>();
    const { backend } = renderApp({
      report: makeReport({ devices: [desk, studio] }),
      configure: (fake) => fake.on(COMMANDS.listViewers, () => list.promise),
    });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(backend.callsTo(COMMANDS.listViewers)).toHaveLength(1));

    report(backend, makeViewer({ id: desk.id, phase: 'closed', title: 'Desk iMac', codec: null }));
    report(backend, makeViewer({ id: studio.id, phase: 'closed', title: 'Studio Mac', codec: null }));
    await act(async () =>
      list.resolve([
        makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null }),
        makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' }),
      ]),
    );

    expect(within(rowOf('Desk iMac')).queryByText('연결 중')).not.toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).getByRole('button', { name: 'Desk iMac 연결' })).not.toHaveAttribute('aria-disabled');
    expect(within(rowOf('Studio Mac')).queryByText('연결 실패')).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('against the mock shell', () => {
  async function renderMock(...args: Parameters<typeof createMockBackend>) {
    setBackend(createMockBackend(args[0], { timeScale: 0, ...args[1] }));
    const user = userEvent.setup();
    render(<App locale="ko" />);
    await screen.findByText('TailPilot 0.1.1');
    return user;
  }

  it('reproduces the reported case of ?mock=android&ts=vpnOff: the list stays and says that Tailscale is off', async () => {
    const user = await renderMock('android', { overrides: { tailscale: 'vpnOff' } });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 연결' }));

    const notice = await findNotice();
    expect(noticeTitle(notice)).toBe('Tailscale 이 연결돼 있지 않아 「Desk iMac」 장치에 연결하지 못했습니다.');
    expect(within(notice).getByText(prose('Tailscale 을 연결한 뒤 다시 시도하세요.'))).toBeInTheDocument();
    expect(buttonsOf(notice)).toEqual(['연결 요청', 'Tailscale 열기', '닫기']);
    const row = rowOf('Desk iMac');
    expect(within(row).getByText('연결 실패')).toBeInTheDocument();
    expect(within(row).getByRole('button', { name: 'Desk iMac 연결' })).not.toHaveAttribute('aria-disabled');

    // Tailscale 을 켜면 알림과 표시가 사라진다. 연결은 다시 누를 때까지 하지 않는다.
    await user.click(within(notice).getByRole('button', { name: '연결 요청' }));

    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument());
    expect(within(rowOf('Desk iMac')).queryByText('연결 실패')).not.toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).queryByText('연결 중')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    expect(await within(rowOf('Desk iMac')).findByText('연결됨')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('says that an offline device did not answer, and forgets it when the notice is closed', async () => {
    const user = await renderMock('default');

    await user.click(await screen.findByRole('button', { name: 'Travel MacBook 연결' }));

    const notice = await findNotice();
    expect(noticeTitle(notice)).toBe('「Travel MacBook」 장치가 응답하지 않습니다.');
    expect(buttonsOf(notice)).toEqual(['다시 시도', '닫기']);
    expect(screen.queryByRole('button', { name: 'Travel MacBook 창 보기' })).not.toBeInTheDocument();

    await user.click(within(notice).getByRole('button', { name: '닫기' }));

    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument());
    expect(within(rowOf('Travel MacBook')).queryByText('연결 실패')).not.toBeInTheDocument();
  });
});
