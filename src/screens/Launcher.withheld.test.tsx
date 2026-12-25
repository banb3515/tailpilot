// 셸이 답을 싣지 않고 거절한 명령(`withheld`)을 첫 화면이 어떻게 다루는가. (docs/ARCHITECTURE.md 6절)
// Android 에서 `main` WebView 가 호스트 페이지로 넘어가는 동안 끝난 명령이 이렇게 온다.

import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Locale } from '../i18n';
import { COMMANDS } from '../lib/backend';
import { AUTO_REFRESH_INTERVAL_MS } from '../lib/refreshScheduler';
import type { DiscoveryReport } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { makeDevice, makeReport } from '../test/factories';
import { paragraphsText, prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const studio = makeDevice({ name: 'Studio Mac', origin: 'https://studio.tail1234.ts.net:7443' });

/** 셸이 보내는 문구는 한국어뿐이다. 어느 언어의 화면에도 나오면 안 된다. */
const SHELL_TEXT = '화면이 바뀌어 결과를 전달하지 않습니다';
const withheld = () => Promise.reject({ code: 'withheld', message: SHELL_TEXT });

const TEXT = {
  ko: {
    refresh: '새로 고침',
    searching: '장치를 찾는 중입니다.',
    found: '장치 1대를 찾았습니다. 연결 가능 1대.',
    failed: '장치를 찾지 못했습니다',
    retry: '다시 시도',
    addDevice: '장치 추가',
    addressField: '장치 이름, 주소 또는 공유 URL',
    more: 'Desk iMac 더 보기',
    chooseDisplay: '모니터 선택…',
    displays: '모니터 선택',
    sentence: '다른 화면으로 넘어가는 중이라 결과를 받지 못했습니다. 잠시 뒤 다시 시도하세요.',
  },
  en: {
    refresh: 'Refresh',
    searching: 'Looking for devices.',
    found: 'Devices found: 1. Available: 1.',
    failed: 'Device discovery failed',
    retry: 'Try again',
    addDevice: 'Add device',
    addressField: 'Device name, address or share URL',
    more: 'More actions for Desk iMac',
    chooseDisplay: 'Choose display…',
    displays: 'Choose display',
    sentence: 'The app was switching screens, so the result did not arrive. Try again in a moment.',
  },
} as const;

const LOCALES: readonly Locale[] = ['ko', 'en'];

/** 탐색마다 정해 둔 답을 차례로 준다. 답이 떨어지면 마지막 답을 되풀이한다. */
function refreshReplies(...replies: Array<() => unknown>) {
  let attempts = 0;
  return (backend: FakeBackend) =>
    backend.on(COMMANDS.refreshDevices, () => {
      const reply = replies[Math.min(attempts, replies.length - 1)];
      attempts += 1;
      return reply();
    });
}

/** 탐색마다 시작 시각이 다르다. 같으면 첫 화면이 같은 탐색의 중복 결과로 보고 버린다. */
const found = (...devices: Array<typeof desk>) => () => makeReport({ devices, startedAt: 1_000 * devices.length });

/** 화면 읽기 프로그램에 들려주는 보이지 않는 줄. */
const liveRegion = () => screen.getAllByRole('status').find((region) => region.classList.contains('visually-hidden'));

function expectNoFailureOnScreen(locale: Locale): void {
  const text = TEXT[locale];
  expect(screen.queryByRole('heading', { name: text.failed })).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: text.retry })).not.toBeInTheDocument();
  expect(document.body).not.toHaveTextContent(SHELL_TEXT);
  expect(document.body).not.toHaveTextContent(text.sentence);
}

describe('a withheld reply to a background read', () => {
  it.each(LOCALES)('keeps the list and shows no failure when a refresh was withheld (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = renderApp({ locale, configure: refreshReplies(found(desk), withheld) });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });

    await user.click(screen.getByRole('button', { name: text.refresh }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2));
    // 거절된 탐색이 끝나 단추가 다시 「새로 고침」으로 돌아온 뒤에 본다.
    await waitFor(() => expect(screen.getByRole('button', { name: text.refresh })).not.toHaveAttribute('aria-busy', 'true'));
    expect(screen.getByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
    expectNoFailureOnScreen(locale);
  });

  it('keeps searching quietly when the very first refresh and get_devices were withheld', async () => {
    const { backend } = renderApp({
      configure: (fake) => refreshReplies(withheld)(fake).on(COMMANDS.getDevices, withheld),
    });

    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(1));
    await waitFor(() => expect(screen.getByRole('button', { name: '새로 고침' })).toBeInTheDocument());

    expect(screen.getByRole('heading', { name: '장치를 찾는 중입니다' })).toBeInTheDocument();
    expectNoFailureOnScreen('ko');
    // 받은 결과가 없으므로 화면 읽기 프로그램에도 「찾았다」고 하지 않는다.
    await act(async () => undefined);
    expect(liveRegion()).not.toHaveTextContent(/찾았습니다/);
    expect(liveRegion()).not.toHaveTextContent(/찾지 못했습니다/);
  });

  it.each(LOCALES)('does not tell screen readers that devices were found when a refresh the user asked for was withheld (%s)', async (locale) => {
    const text = TEXT[locale];
    const second = createDeferred<DiscoveryReport>();
    const { user } = renderApp({ locale, configure: refreshReplies(found(desk), () => second.promise) });
    await waitFor(() => expect(liveRegion()).toHaveTextContent(text.found));
    await user.click(screen.getByRole('button', { name: text.refresh }));
    await waitFor(() => expect(liveRegion()).toHaveTextContent(text.searching));

    await act(async () => second.reject({ code: 'withheld', message: SHELL_TEXT }));

    await waitFor(() => expect(screen.getByRole('button', { name: text.refresh })).not.toHaveAttribute('aria-busy', 'true'));
    await act(async () => undefined);
    // 이번에는 받은 결과가 없다. 화면에 남아 있는 목록의 대수를 「찾았다」고 다시 말하지 않는다.
    expect(liveRegion()).not.toHaveTextContent(text.found);
  });

  it('still tells the unchanged count after a refresh the user asked for did arrive', async () => {
    const second = createDeferred<DiscoveryReport>();
    const { user } = renderApp({ configure: refreshReplies(found(desk), () => second.promise) });
    await waitFor(() => expect(liveRegion()).toHaveTextContent(TEXT.ko.found));
    await user.click(screen.getByRole('button', { name: TEXT.ko.refresh }));
    await waitFor(() => expect(liveRegion()).toHaveTextContent(TEXT.ko.searching));

    await act(async () => second.resolve(makeReport({ devices: [desk], startedAt: 2_000 })));

    await waitFor(() => expect(liveRegion()).toHaveTextContent(TEXT.ko.found));
  });

  it('does not clear a real failure that is already on screen', async () => {
    const crashed = () => Promise.reject({ code: 'internal', message: 'discovery crashed' });
    const { backend, user } = renderApp({ configure: refreshReplies(crashed, withheld) });
    const retry = await screen.findByRole('button', { name: '다시 시도' });

    await user.click(retry);

    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2));
    await waitFor(() => expect(screen.getByRole('button', { name: '다시 시도' })).not.toHaveAttribute('aria-disabled', 'true'));
    expect(screen.getByRole('heading', { name: '장치를 찾지 못했습니다' })).toBeInTheDocument();
    expect(screen.getByText('자세히: discovery crashed')).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(SHELL_TEXT);
  });

  it('keeps refreshing at the usual pace, and shows the next reply that does arrive', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { backend } = renderApp({ configure: refreshReplies(found(desk), withheld, found(desk, studio)) });
      await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
      const nextRound = () => act(async () => void (await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS)));

      await nextRound();

      expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);
      expect(screen.queryByRole('heading', { level: 3, name: 'Studio Mac' })).not.toBeInTheDocument();
      expectNoFailureOnScreen('ko');

      await nextRound();

      expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(3);
      expect(await screen.findByRole('heading', { level: 3, name: 'Studio Mac' })).toBeInTheDocument();
      expectNoFailureOnScreen('ko');
    } finally {
      vi.useRealTimers();
    }
  });

  it('raises no alert when the reads behind the screen were withheld', async () => {
    const { backend } = renderApp({
      report: makeReport({ devices: [desk] }),
      configure: (fake) =>
        fake
          .on(COMMANDS.listViewers, withheld)
          .on(COMMANDS.appInfo, withheld)
          .on(COMMANDS.tailscaleStatus, withheld)
          .on(COMMANDS.localHostStatus, withheld)
          .on(COMMANDS.getSetupStatus, withheld),
    });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(backend.callsTo(COMMANDS.tailscaleStatus).length).toBeGreaterThan(0));
    await act(async () => undefined);

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expectNoFailureOnScreen('ko');
    // 읽지 못했다고도 하지 않는다. 답이 올 때까지 확인 중으로 남는다.
    expect(screen.getByText('Tailscale 확인 중')).toBeInTheDocument();
    expect(screen.queryByText('Tailscale 상태 모름')).not.toBeInTheDocument();
  });
});

describe('a withheld reply to something the user asked for', () => {
  it.each(LOCALES)('explains it in the add dialog without the text of the shell (%s)', async (locale) => {
    const text = TEXT[locale];
    const { user } = renderApp({
      locale,
      report: makeReport({ devices: [desk] }),
      configure: (fake) => fake.on(COMMANDS.addHost, withheld),
    });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: text.addDevice }));
    const dialog = screen.getByRole('dialog', { name: text.addDevice });

    await user.type(within(dialog).getByRole('textbox', { name: text.addressField }), 'desk{Enter}');

    const alert = await within(dialog).findByRole('alert');
    expect(within(alert).getByText(prose(text.sentence))).toBeInTheDocument();
    expect(alert).not.toHaveTextContent(SHELL_TEXT);
    expect(paragraphsText(alert)).toBe(text.sentence);
    expect(screen.getByRole('dialog', { name: text.addDevice })).toBeInTheDocument();
  });

  it.each(LOCALES)('explains it in the display dialog and lets the user try again (%s)', async (locale) => {
    const text = TEXT[locale];
    const { backend, user } = renderApp({
      locale,
      report: makeReport({ devices: [desk] }),
      configure: (fake) => fake.on(COMMANDS.hostDetails, withheld),
    });
    await user.click(await screen.findByRole('button', { name: text.more }));
    await user.click(screen.getByRole('menuitem', { name: text.chooseDisplay }));
    const dialog = await screen.findByRole('dialog', { name: text.displays });

    const alert = await within(dialog).findByRole('alert');
    expect(paragraphsText(alert)).toBe(text.sentence);

    await user.click(within(dialog).getByRole('button', { name: text.retry }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.hostDetails)).toHaveLength(2));
    expect(document.body).not.toHaveTextContent(SHELL_TEXT);
  });
});
