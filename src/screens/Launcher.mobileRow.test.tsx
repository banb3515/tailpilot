// 창이 하나뿐인 모바일에서 장치 줄이 「연결」을 누른 뒤와 「연결 실패」만 남았을 때 보이는 모습.
// (docs/ARCHITECTURE.md 6절 「Viewer 상태」, 7절 「열기 감시」)
// 셸은 호스트가 답하는지 확인하는 동안 `opening` 을 알려 오고, 호스트로 보낸 뒤로는 목록 화면에 아무것도 알려 주지 않는다.
// 그래서 기다리는 동안의 표시는 목록 화면이 스스로 한다.

import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import App from '../App';
import type { Locale } from '../i18n';
import { setBackend } from '../lib/api';
import { COMMANDS, EVENTS } from '../lib/backend';
import { createMockBackend } from '../lib/mockBackend';
import type { AppInfo, ViewerState } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeViewer } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const studio = makeDevice({
  id: 'https://studio.tail1234.ts.net:7443',
  name: 'Studio Mac',
  hostLabel: 'studio.tail1234.ts.net',
});

const ANDROID_APP: AppInfo = { ...TEST_APP_INFO, platform: 'android', mobile: true };
const NOT_FOUND = { code: 'notFound', message: 'gone' };
/** 셸이 Desk iMac 이 답하는지 확인하는 동안 알려 오는 상태. 아직 창도 호스트의 페이지도 없다. */
const checkingDesk = makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null });

const TEXT = {
  ko: {
    connectDesk: 'Desk iMac 연결',
    connectStudio: 'Studio Mac 연결',
    showDesk: 'Desk iMac 창 보기',
    connect: '연결',
    showWindow: '창 보기',
    connecting: '연결 중',
    failed: '연결 실패',
    announcement: 'Desk iMac에 연결하는 중입니다.',
    moreDesk: 'Desk iMac 더 보기',
    clearFailure: '연결 실패 표시 지우기',
    disconnect: '연결 끊기',
    notFound: '장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.',
    withheld: '다른 화면으로 넘어가는 중이라 결과를 받지 못했습니다. 잠시 뒤 다시 시도하세요.',
  },
  en: {
    connectDesk: 'Connect to Desk iMac',
    connectStudio: 'Connect to Studio Mac',
    showDesk: 'Show window for Desk iMac',
    connect: 'Connect',
    showWindow: 'Show window',
    connecting: 'Connecting',
    failed: 'Connection failed',
    announcement: 'Connecting to Desk iMac.',
    moreDesk: 'More actions for Desk iMac',
    clearFailure: 'Clear connection failure',
    disconnect: 'Disconnect',
    notFound: 'The device was not found. Refresh the list and try again.',
    withheld: 'The app was switching screens, so the result did not arrive. Try again in a moment.',
  },
} as const;

const LOCALES: readonly Locale[] = ['ko', 'en'];
const KO = TEXT.ko;

interface LauncherOptions {
  app?: AppInfo;
  locale?: Locale;
  /** `list_viewers` 가 돌려줄 상태. 모바일에서는 포기한 열기가 남긴 `failed` 뿐이다. */
  viewers?: ViewerState[];
  configure?: (backend: FakeBackend) => void;
}

/** 첫 화면을 그리고, 플랫폼과 Viewer 목록이 반영될 때까지 기다린다. */
async function renderLauncher({ app = ANDROID_APP, locale = 'ko', viewers = [], configure }: LauncherOptions = {}) {
  const rendered = renderApp({
    locale,
    report: makeReport({ devices: [desk, studio] }),
    configure: (backend) => {
      backend.on(COMMANDS.appInfo, () => app).on(COMMANDS.listViewers, () => viewers);
      configure?.(backend);
    },
  });
  await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
  await screen.findByText(`TailPilot ${app.version}`);
  await waitFor(() => expect(rendered.backend.listenerCount(EVENTS.viewerState)).toBe(1));
  await act(async () => undefined);
  return rendered;
}

function rowOf(name: string): HTMLElement {
  const row = screen.getByRole('heading', { level: 3, name }).closest('li');
  if (!row) throw new Error(`no row for ${name}`);
  return row;
}

/** 화면 읽기 프로그램에 들려주는 보이지 않는 줄. */
function liveRegion(): HTMLElement {
  const region = screen.getAllByRole('status').find((candidate) => candidate.classList.contains('visually-hidden'));
  if (!region) throw new Error('no live region');
  return region;
}

const opensOf = (backend: FakeBackend) => backend.callsTo(COMMANDS.openViewer).map((call) => call.args);

function menuItems(): Array<string | null> {
  return within(screen.getByRole('menu'))
    .getAllByRole('menuitem')
    .map((item) => item.textContent);
}

describe('waiting for the host page on mobile', () => {
  it.each(LOCALES)('says so on the row as soon as Connect is tapped, and once to screen readers (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = await renderLauncher({ locale });
    expect(liveRegion()).not.toHaveTextContent(text.announcement);

    await user.click(screen.getByRole('button', { name: text.connectDesk }));

    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
    const row = rowOf('Desk iMac');
    expect(within(row).getByText(text.connecting)).toBeInTheDocument();
    // 줄을 busy 로 두지 않는다. 그러면 화면 읽기 프로그램이 기다리는 동안 그 줄을 통째로 가릴 수 있다.
    expect(row).not.toHaveAttribute('aria-busy');
    const button = within(row).getByRole('button', { name: text.connectDesk });
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).toHaveTextContent(text.connect);
    expect(screen.queryByRole('button', { name: text.showDesk })).not.toBeInTheDocument();
    expect(liveRegion().textContent).toBe(text.announcement);

    const other = rowOf('Studio Mac');
    expect(within(other).queryByText(text.connecting)).not.toBeInTheDocument();
    expect(within(other).getByRole('button', { name: text.connectStudio })).not.toHaveAttribute('aria-disabled');
  });

  it('does not send the open again for the device it is waiting for, whichever way it is asked', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    rowOf('Desk iMac').focus();
    await user.keyboard('{Enter}');
    await user.dblClick(within(rowOf('Desk iMac')).getByText('desk.tail1234.ts.net'));

    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
    expect(liveRegion().textContent).toBe(KO.announcement);
  });

  it('does not start over from the display dialog either, whose reply the shell withholds meanwhile', async () => {
    const withheld = () => Promise.reject({ code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' });
    const { backend, user } = await renderLauncher({ configure: (fake) => fake.on(COMMANDS.hostDetails, withheld) });
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    await user.click(screen.getByRole('button', { name: KO.moreDesk }));
    await user.click(screen.getByRole('menuitem', { name: '모니터 선택…' }));
    const dialog = await screen.findByRole('dialog', { name: '모니터 선택' });

    await user.click(await within(dialog).findByRole('button', { name: '기본 모니터로 연결' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();
  });

  it('goes back to Connect when open_viewer is rejected, with the usual message', async () => {
    const reply = createDeferred<void>();
    const { backend, user } = await renderLauncher({
      configure: (fake) => fake.on(COMMANDS.openViewer, () => reply.promise),
    });
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();

    await act(async () => reply.reject(NOT_FOUND));

    expect(await screen.findByText(prose(KO.notFound))).toBeInTheDocument();
    const row = rowOf('Desk iMac');
    expect(within(row).queryByText(KO.connecting)).not.toBeInTheDocument();
    const button = within(row).getByRole('button', { name: KO.connectDesk });
    expect(button).not.toHaveAttribute('aria-disabled');

    await user.click(button);
    expect(opensOf(backend)).toHaveLength(2);
  });

  it.each(LOCALES)('says to try again, without the text of the shell, when the shell would not open yet (%s)', async (locale) => {
    // 셸은 포기한 열기를 거두고 목록 화면을 다시 부르는 짧은 동안에 온 `open_viewer` 를 `withheld` 로 거절한다.
    const text = TEXT[locale];
    const shellText = '목록 화면으로 돌아가는 중이라 열지 않았습니다';
    const { user } = await renderLauncher({
      locale,
      configure: (fake) => fake.on(COMMANDS.openViewer, () => Promise.reject({ code: 'withheld', message: shellText })),
    });

    await user.click(screen.getByRole('button', { name: text.connectDesk }));

    expect(await screen.findByText(prose(text.withheld))).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(shellText);
    const row = rowOf('Desk iMac');
    expect(within(row).queryByText(text.connecting)).not.toBeInTheDocument();
    expect(within(row).getByRole('button', { name: text.connectDesk })).not.toHaveAttribute('aria-disabled');
  });

  it('moves to another device that is opened meanwhile, and a late rejection of the first does not end it', async () => {
    const first = createDeferred<void>();
    const { backend, user } = await renderLauncher({
      configure: (fake) =>
        fake.on(COMMANDS.openViewer, (args) => (args?.id === desk.id ? first.promise : undefined)),
    });
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    await user.click(screen.getByRole('button', { name: KO.connectStudio }));

    expect(opensOf(backend)).toEqual([{ id: desk.id }, { id: studio.id }]);
    expect(within(rowOf('Desk iMac')).queryByText(KO.connecting)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: KO.connectDesk })).not.toHaveAttribute('aria-disabled');
    expect(within(rowOf('Studio Mac')).getByText(KO.connecting)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: KO.connectStudio })).toHaveAttribute('aria-disabled', 'true');

    await act(async () => first.reject(NOT_FOUND));

    expect(await screen.findByText(prose(KO.notFound))).toBeInTheDocument();
    expect(within(rowOf('Studio Mac')).getByText(KO.connecting)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: KO.connectStudio })).toHaveAttribute('aria-disabled', 'true');
  });

  it('gives way to what the shell reports for that device', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: desk.id, phase: 'failed', codec: null })));

    const row = rowOf('Desk iMac');
    expect(within(row).getByText(KO.failed)).toBeInTheDocument();
    expect(within(row).queryByText(KO.connecting)).not.toBeInTheDocument();
    expect(within(row).getByRole('button', { name: KO.connectDesk })).not.toHaveAttribute('aria-disabled');

    await user.click(within(row).getByRole('button', { name: KO.connectDesk }));
    expect(opensOf(backend)).toHaveLength(2);
    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: desk.id, phase: 'closed' })));
    expect(within(rowOf('Desk iMac')).queryByText(KO.connecting)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: KO.connectDesk })).not.toHaveAttribute('aria-disabled');
  });

  it('keeps waiting when the shell says that it is checking the host, and still does not send the open again', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    act(() => backend.emit(EVENTS.viewerState, checkingDesk));

    const row = rowOf('Desk iMac');
    expect(within(row).getByText(KO.connecting)).toBeInTheDocument();
    const button = within(row).getByRole('button', { name: KO.connectDesk });
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).toHaveTextContent(KO.connect);
    expect(screen.queryByRole('button', { name: KO.showDesk })).not.toBeInTheDocument();

    await user.click(button);
    row.focus();
    await user.keyboard('{Enter}');
    await user.dblClick(within(row).getByText('desk.tail1234.ts.net'));

    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
  });

  it('still does not start over from the display dialog once the shell says that it is checking the host', async () => {
    // 줄의 버튼은 셸이 알려 준 「연결 중」으로도 막힌다. 대화상자를 거쳐 온 연결을 막는 것은 목록 화면이 기억하는 기다림뿐이다.
    const withheld = () => Promise.reject({ code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' });
    const { backend, user } = await renderLauncher({ configure: (fake) => fake.on(COMMANDS.hostDetails, withheld) });
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    act(() => backend.emit(EVENTS.viewerState, checkingDesk));

    await user.click(screen.getByRole('button', { name: KO.moreDesk }));
    await user.click(screen.getByRole('menuitem', { name: '모니터 선택…' }));
    const dialog = await screen.findByRole('dialog', { name: '모니터 선택' });
    await user.click(await within(dialog).findByRole('button', { name: '기본 모니터로 연결' }));

    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();
  });

  it.each(['connecting', 'connected', 'auth', 'failed', 'closed'] as const)(
    'stops waiting when the shell reports %s after the check',
    async (phase) => {
      const { backend, user } = await renderLauncher();
      await user.click(screen.getByRole('button', { name: KO.connectDesk }));
      act(() => backend.emit(EVENTS.viewerState, checkingDesk));

      act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: desk.id, phase, codec: null })));

      // 기다림이 끝났으므로 그 줄에서 다시 시키면 보낸다.
      rowOf('Desk iMac').focus();
      await user.keyboard('{Enter}');
      expect(opensOf(backend)).toEqual([{ id: desk.id }, { id: desk.id }]);
    },
  );

  it('lets the check be given up from the menu once the shell says that it is checking', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    act(() => backend.emit(EVENTS.viewerState, checkingDesk));

    await user.click(screen.getByRole('button', { name: KO.moreDesk }));
    expect(menuItems()).toContain(KO.disconnect);
    await user.click(screen.getByRole('menuitem', { name: KO.disconnect }));

    expect(backend.callsTo(COMMANDS.closeViewer)).toEqual([{ command: 'close_viewer', args: { id: desk.id } }]);

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: desk.id, phase: 'closed', codec: null })));

    const row = rowOf('Desk iMac');
    expect(within(row).queryByText(KO.connecting)).not.toBeInTheDocument();
    expect(within(row).getByRole('button', { name: KO.connectDesk })).not.toHaveAttribute('aria-disabled');
  });

  it('keeps waiting when the shell reports something about another device', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: studio.id, phase: 'closed' })));

    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();
  });

  it('has no entry to disconnect while it only waits: the shell has reported no viewer', async () => {
    const { user } = await renderLauncher({ viewers: [makeViewer({ id: desk.id, phase: 'failed' })] });
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));

    await user.click(screen.getByRole('button', { name: KO.moreDesk }));

    expect(menuItems()).toEqual(['모니터 선택…', '이름 바꾸기…', '주소 복사']);
  });
});

describe('a failure mark left by an earlier attempt on mobile', () => {
  const failedDesk = [makeViewer({ id: desk.id, phase: 'failed', title: null, codec: null })];

  it.each(LOCALES)('offers to connect again instead of showing a window that does not exist (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = await renderLauncher({ locale, viewers: failedDesk });
    const row = rowOf('Desk iMac');
    expect(await within(row).findByText(text.failed)).toBeInTheDocument();

    const button = within(row).getByRole('button', { name: text.connectDesk });
    expect(button).toHaveTextContent(text.connect);
    expect(button).toHaveClass('button', 'button--tinted');
    expect(button).not.toHaveAttribute('aria-disabled');
    expect(screen.queryByRole('button', { name: text.showDesk })).not.toBeInTheDocument();
    expect(row).not.toHaveTextContent(text.showWindow);

    await user.click(button);
    expect(opensOf(backend)).toEqual([{ id: desk.id }]);
  });

  it.each(LOCALES)('is not shown while the same device is waiting again (%s)', async (locale) => {
    const text = TEXT[locale];
    const { user } = await renderLauncher({ locale, viewers: failedDesk });
    await within(rowOf('Desk iMac')).findByText(text.failed);

    await user.click(screen.getByRole('button', { name: text.connectDesk }));

    const row = rowOf('Desk iMac');
    expect(within(row).queryByText(text.failed)).not.toBeInTheDocument();
    expect(within(row).getByText(text.connecting)).toBeInTheDocument();
  });

  it('comes back when that open is rejected', async () => {
    const reply = createDeferred<void>();
    const { user } = await renderLauncher({
      viewers: failedDesk,
      configure: (fake) => fake.on(COMMANDS.openViewer, () => reply.promise),
    });
    await within(rowOf('Desk iMac')).findByText(KO.failed);
    await user.click(screen.getByRole('button', { name: KO.connectDesk }));
    expect(within(rowOf('Desk iMac')).queryByText(KO.failed)).not.toBeInTheDocument();

    await act(async () => reply.reject(NOT_FOUND));

    expect(await within(rowOf('Desk iMac')).findByText(KO.failed)).toBeInTheDocument();
  });

  it('stays on its own row while another device is waiting', async () => {
    const { user } = await renderLauncher({ viewers: failedDesk });
    await within(rowOf('Desk iMac')).findByText(KO.failed);

    await user.click(screen.getByRole('button', { name: KO.connectStudio }));

    expect(within(rowOf('Desk iMac')).getByText(KO.failed)).toBeInTheDocument();
    expect(within(rowOf('Studio Mac')).getByText(KO.connecting)).toBeInTheDocument();
  });

  it.each(LOCALES)('is cleared from the menu, under a name that says so (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = await renderLauncher({ locale, viewers: failedDesk });
    await within(rowOf('Desk iMac')).findByText(text.failed);

    await user.click(screen.getByRole('button', { name: text.moreDesk }));

    expect(menuItems()).toContain(text.clearFailure);
    expect(menuItems()).not.toContain(text.disconnect);

    await user.click(screen.getByRole('menuitem', { name: text.clearFailure }));
    expect(backend.callsTo(COMMANDS.closeViewer)).toEqual([{ command: 'close_viewer', args: { id: desk.id } }]);
  });
});

describe('desktop rows stay as they were', () => {
  const failedDesk = [makeViewer({ id: desk.id, phase: 'failed', title: null, codec: null })];
  const ROW_ATTRIBUTES = ['class', 'data-device-id', 'tabindex', 'aria-keyshortcuts'];

  it.each(LOCALES)('a failed viewer is a window: Show window and Disconnect (%s)', async (locale) => {
    const text = TEXT[locale];
    const { user } = await renderLauncher({ app: TEST_APP_INFO, locale, viewers: failedDesk });
    const row = rowOf('Desk iMac');
    expect(await within(row).findByText(text.failed)).toBeInTheDocument();

    const button = within(row).getByRole('button', { name: text.showDesk });
    expect(button.outerHTML).toBe(`<button type="button" class="button" aria-label="${text.showDesk}">${text.showWindow}</button>`);
    expect(screen.queryByRole('button', { name: text.connectDesk })).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: text.moreDesk }));
    expect(menuItems()).toContain(text.disconnect);
    expect(menuItems()).not.toContain(text.clearFailure);
  });

  it.each(LOCALES)('pressing Connect changes nothing on the row until the shell reports (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = await renderLauncher({ app: TEST_APP_INFO, locale });
    const row = rowOf('Desk iMac');
    const before = row.outerHTML;
    expect(within(row).getByRole('button', { name: text.connectDesk }).outerHTML).toBe(
      `<button type="button" class="button button--tinted" aria-label="${text.connectDesk}">${text.connect}</button>`,
    );
    expect(row.getAttributeNames()).toEqual(ROW_ATTRIBUTES);

    await user.click(within(row).getByRole('button', { name: text.connectDesk }));
    await act(async () => undefined);

    expect(rowOf('Desk iMac').outerHTML).toBe(before);
    expect(liveRegion()).not.toHaveTextContent(text.announcement);

    // 데스크톱에서 다시 누르는 것은 열린 창을 앞으로 가져오는 일이라 그대로 보낸다.
    await user.click(within(row).getByRole('button', { name: text.connectDesk }));
    expect(opensOf(backend)).toEqual([{ id: desk.id }, { id: desk.id }]);
  });

  it('follows the phases the shell reports, with Show window once the page of the host has shown itself', async () => {
    const { backend, user } = await renderLauncher({ app: TEST_APP_INFO });

    // 셸이 호스트를 확인하거나 창을 보이지 않는 곳에서 띄우는 동안에는 앞으로 가져올 창이 없다. 버튼은 「연결」인 채로 눌리지 않는다.
    act(() => backend.emit(EVENTS.viewerState, checkingDesk));

    const row = rowOf('Desk iMac');
    expect(within(row).getByText(KO.connecting)).toBeInTheDocument();
    expect(row.getAttributeNames()).toEqual(ROW_ATTRIBUTES);
    const waiting = within(row).getByRole('button', { name: KO.connectDesk });
    expect(waiting.outerHTML).toBe(
      `<button type="button" class="button button--tinted" aria-label="${KO.connectDesk}" aria-disabled="true">${KO.connect}</button>`,
    );
    expect(screen.queryByRole('button', { name: KO.showDesk })).not.toBeInTheDocument();

    await user.click(waiting);
    row.focus();
    await user.keyboard('{Enter}');
    await user.dblClick(within(row).getByText('desk.tail1234.ts.net'));
    expect(opensOf(backend)).toEqual([]);

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: desk.id, phase: 'connecting', codec: null })));

    expect(within(rowOf('Desk iMac')).getByText(KO.connecting)).toBeInTheDocument();
    expect(within(rowOf('Desk iMac')).getByRole('button', { name: KO.showDesk }).outerHTML).toBe(
      `<button type="button" class="button" aria-label="${KO.showDesk}">${KO.showWindow}</button>`,
    );
  });

  it('lets the check be given up from the menu, under Disconnect', async () => {
    const { backend, user } = await renderLauncher({ app: TEST_APP_INFO });
    act(() => backend.emit(EVENTS.viewerState, checkingDesk));

    await user.click(screen.getByRole('button', { name: KO.moreDesk }));
    await user.click(screen.getByRole('menuitem', { name: KO.disconnect }));

    expect(backend.callsTo(COMMANDS.closeViewer)).toEqual([{ command: 'close_viewer', args: { id: desk.id } }]);
  });
});

describe('against the mock shell of ?mock=android-failed', () => {
  it('shows the mark it starts with, then the wait, and raises nothing while replies are withheld', async () => {
    setBackend(createMockBackend('android-failed', { timeScale: 0 }));
    const user = userEvent.setup();
    render(<App locale="ko" />);
    const mark = await screen.findByText(KO.failed);
    const row = mark.closest('li');
    if (!row) throw new Error('the mark is not on a row');
    const name = within(row).getByRole('heading', { level: 3 }).textContent ?? '';
    expect(name).toHaveLength(100);
    await screen.findByText('TailPilot 0.1.1');

    // 포기한 열기는 까닭을 실은 기록을 남긴다. 목록 위의 알림이 그 까닭을 말한다.
    expect(screen.getByRole('alert')).toHaveTextContent('장치의 화면을 불러오지 못했습니다.');

    const button = within(row).getByRole('button', { name: `${name} 연결` });
    expect(button).toHaveTextContent(KO.connect);
    await user.click(button);

    expect(within(row).getByText(KO.connecting)).toBeInTheDocument();
    expect(within(row).queryByText(KO.failed)).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();

    // 가짜 셸은 이때부터 목록 화면으로 갈 답을 싣지 않는다. 새로 고쳐도 실패로 보이지 않고 기다림도 그대로다.
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '새로 고침' })).not.toHaveAttribute('aria-busy', 'true'));
    await act(async () => undefined);

    expect(screen.queryByRole('heading', { name: '장치를 찾지 못했습니다' })).not.toBeInTheDocument();
    expect(within(row).getByText(KO.connecting)).toBeInTheDocument();
    expect(button).toHaveAttribute('aria-disabled', 'true');
  });
});
