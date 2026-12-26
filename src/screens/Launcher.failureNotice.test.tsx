// 연결하지 못했을 때 목록 위에 뜨는 알림이 사용자에게 닿는 길: 화면 읽기 프로그램에 알리기, 보이는 곳으로 데려오기, 포커스와 Tab 순서.
// 알림의 글과 버튼이 무엇인지는 Launcher.connectFailure.test.tsx 가 본다.

import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS, EVENTS } from '../lib/backend';
import type { AppInfo, Device, TailscaleStatus, ViewerState } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeFailedOpen, makeReport, makeTailscaleStatus, makeViewer } from '../test/factories';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const studio = makeDevice({
  id: 'https://studio.tail1234.ts.net:7443',
  name: 'Studio Mac',
  hostLabel: 'studio.tail1234.ts.net',
});

const ANDROID_APP: AppInfo = { ...TEST_APP_INFO, platform: 'android', mobile: true };
const STOPPED: Partial<TailscaleStatus> = { phase: 'stopped', canConnect: true };
const checkingDesk = makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null });

interface LauncherOptions {
  app?: AppInfo;
  devices?: Device[];
  /** `list_viewers` 가 돌려줄 상태. */
  viewers?: ViewerState[];
  /** `tailscale_status` 가 돌려줄 상태. 주지 않으면 연결돼 있다. */
  tailscale?: Partial<TailscaleStatus>;
  configure?: (backend: FakeBackend) => void;
}

/** 첫 화면을 그리고, 플랫폼을 알고 Viewer 상태를 듣기 시작할 때까지 기다린다. */
async function renderLauncher(options: LauncherOptions = {}) {
  const { app = TEST_APP_INFO, devices = [desk, studio], viewers = [], tailscale, configure } = options;
  const rendered = renderApp({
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

/** 알림 전체(글과 버튼). 화면 읽기 프로그램에 알리는 것은 그 안의 글(`role="alert"`)뿐이라서, 글에서 알림을 찾아 올라간다. */
function noticeAround(alert: HTMLElement): HTMLElement {
  const notice = alert.closest<HTMLElement>('[data-notice="connectFailed"]');
  if (!notice) throw new Error('the alert is not the text of the connect-failure notice');
  return notice;
}

const getNotice = () => noticeAround(screen.getByRole('alert'));
const findNotice = async () => noticeAround(await screen.findByRole('alert'));
const buttonsOf = (notice: HTMLElement) => within(notice).getAllByRole('button').map((button) => button.textContent);

describe('how the notice is announced', () => {
  /** 화면 읽기 프로그램이 다시 읽게 되는 변화: 알리는 글 안에서 바뀐 것. */
  function watchAnnouncement(alert: HTMLElement) {
    const changes: MutationRecord[] = [];
    const observer = new MutationObserver((records) => changes.push(...records));
    observer.observe(alert, { subtree: true, childList: true, characterData: true, attributes: true });
    return {
      changes: () => [...changes, ...observer.takeRecords()],
      stop: () => observer.disconnect(),
    };
  }

  it('announces what happened and what to do, and none of the buttons', async () => {
    await renderLauncher({ tailscale: STOPPED, viewers: [makeFailedOpen('tailscaleOff', { id: desk.id })] });
    const alert = await screen.findByRole('alert');
    await within(noticeAround(alert)).findByRole('button', { name: '연결' });

    expect(alert).toHaveTextContent(
      /^Tailscale 이 연결돼 있지 않아 「Desk iMac」 장치에 연결하지 못했습니다\.\s*Tailscale 을 연결한 뒤 다시 시도하세요\.$/,
    );
    expect(within(alert).queryAllByRole('button')).toEqual([]);
    expect(buttonsOf(noticeAround(alert))).toEqual(['연결', '닫기']);
  });

  it('is not read again when a button of the notice changes', async () => {
    const connecting = createDeferred<TailscaleStatus>();
    const { user } = await renderLauncher({
      tailscale: STOPPED,
      viewers: [makeFailedOpen('tailscaleOff', { id: desk.id })],
      configure: (fake) => fake.on(COMMANDS.tailscaleConnect, () => connecting.promise),
    });
    const alert = await screen.findByRole('alert');
    const notice = noticeAround(alert);
    const announcement = watchAnnouncement(alert);

    await user.click(await within(notice).findByRole('button', { name: '연결' }));
    await within(notice).findByRole('button', { name: '연결 중…' });

    expect(announcement.changes()).toEqual([]);
    expect(screen.getByRole('alert')).toBe(alert);
    announcement.stop();
  });

  it('is not read again when the list is drawn again for something else', async () => {
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    const alert = await screen.findByRole('alert');
    const announcement = watchAnnouncement(alert);

    report(backend, makeViewer({ id: studio.id, phase: 'connecting', title: 'Studio Mac', codec: null }));
    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(1));
    await act(async () => undefined);

    expect(announcement.changes()).toEqual([]);
    expect(screen.getByRole('alert')).toBe(alert);
    announcement.stop();
  });

  it('is read again when the same device fails for another reason', async () => {
    const { backend } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    const alert = await screen.findByRole('alert');
    const announcement = watchAnnouncement(alert);

    report(backend, makeFailedOpen('pageFailed', { id: desk.id }));

    expect(announcement.changes().length).toBeGreaterThan(0);
    expect(alert).toHaveTextContent('「Desk iMac」 장치의 화면을 불러오지 못했습니다.');
    announcement.stop();
  });

  it('leaves the focus where it was when it appears', async () => {
    const { backend, user } = await renderLauncher();
    const connect = screen.getByRole('button', { name: 'Desk iMac 연결' });
    await user.click(connect);
    report(backend, makeViewer({ id: desk.id, phase: 'opening', title: 'Desk iMac', codec: null }));

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    expect(screen.getByRole('alert')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Desk iMac 연결' })).toHaveFocus();
  });

  it('puts its buttons before the rows in the order of the Tab key, and Close last among them', async () => {
    const { user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    const notice = await findNotice();
    screen.getByRole('main').focus();

    await user.tab();
    expect(within(notice).getByRole('button', { name: '다시 시도' })).toHaveFocus();
    await user.tab();
    expect(within(notice).getByRole('button', { name: '닫기' })).toHaveFocus();
    await user.tab();
    expect(rowOf('Desk iMac')).toHaveFocus();
  });
});

describe('bringing the notice into view', () => {
  const SCROLLED_DOWN = 240;
  const list = () => screen.getByRole('main');
  /** 목록을 내려 둔다. 알림은 목록 맨 위에 생기므로 이때는 보이는 곳 위쪽에 있다. */
  const scrollDown = () => {
    list().scrollTop = SCROLLED_DOWN;
  };

  it('scrolls the list back to the top when a connect fails: a list that was scrolled down would hide the notice above', async () => {
    const { backend, user } = await renderLauncher();
    await user.click(screen.getByRole('button', { name: 'Desk iMac 연결' }));
    report(backend, checkingDesk);
    scrollDown();

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    expect(getNotice()).toBeInTheDocument();
    expect(list().scrollTop).toBe(0);
    // 보이게만 한다. 포커스는 누른 자리에 둔다.
    expect(screen.getByRole('button', { name: 'Desk iMac 연결' })).toHaveFocus();
  });

  it('does not scroll again while the same failure stays, whatever else the list draws', async () => {
    const { backend, user } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    await findNotice();
    scrollDown();

    report(backend, makeViewer({ id: studio.id, phase: 'connecting', title: 'Studio Mac', codec: null }));
    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(1));
    await act(async () => undefined);

    expect(list().scrollTop).toBe(SCROLLED_DOWN);
  });

  it('scrolls again for the next failure: another reason, another device, the same device once more', async () => {
    const { backend } = await renderLauncher({ viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    await findNotice();

    scrollDown();
    report(backend, makeFailedOpen('pageFailed', { id: desk.id }));
    expect(list().scrollTop).toBe(0);

    scrollDown();
    report(backend, makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' }));
    expect(list().scrollTop).toBe(0);

    scrollDown();
    report(backend, { ...checkingDesk, id: studio.id, title: 'Studio Mac' });
    expect(list().scrollTop).toBe(SCROLLED_DOWN);
    report(backend, makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' }));
    expect(list().scrollTop).toBe(0);
  });

  it('scrolls on mobile when the device that was being connected again fails for the same reason', async () => {
    // 그 장치의 예전 기록은 다시 누른 순간부터 없는 것으로 친다. 같은 까닭으로 또 실패해도 새 실패다.
    const { backend, user } = await renderLauncher({ app: ANDROID_APP, viewers: [makeFailedOpen('noAnswer', { id: desk.id })] });
    await user.click(within(await findNotice()).getByRole('button', { name: '다시 시도' }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    scrollDown();

    report(backend, makeFailedOpen('noAnswer', { id: desk.id }));

    expect(getNotice()).toBeInTheDocument();
    expect(list().scrollTop).toBe(0);
  });

  it('does not scroll when an earlier failure shows again because the later one is gone', async () => {
    // 아래쪽 줄에서 다시 연결을 누른 것이다. 예전 알림을 보이려고 목록을 맨 위로 올리면 누른 줄이 화면 밖으로 나간다.
    const { backend, user } = await renderLauncher({
      viewers: [makeFailedOpen('pageFailed', { id: desk.id }), makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' })],
    });
    expect(await screen.findByRole('alert')).toHaveTextContent('「Studio Mac」 장치가 응답하지 않습니다.');
    scrollDown();

    await user.click(screen.getByRole('button', { name: 'Studio Mac 연결' }));
    report(backend, { ...checkingDesk, id: studio.id, title: 'Studio Mac' });

    expect(screen.getByRole('alert')).toHaveTextContent('「Desk iMac」 장치의 화면을 불러오지 못했습니다.');
    expect(list().scrollTop).toBe(SCROLLED_DOWN);

    report(backend, makeViewer({ id: studio.id, phase: 'closed', title: 'Studio Mac', codec: null }));
    expect(list().scrollTop).toBe(SCROLLED_DOWN);
  });

  it('does not scroll on mobile when the notice of another device shows while one is being connected again', async () => {
    const { user } = await renderLauncher({
      app: ANDROID_APP,
      viewers: [makeFailedOpen('pageFailed', { id: desk.id }), makeFailedOpen('noAnswer', { id: studio.id, title: 'Studio Mac' })],
    });
    await findNotice();
    scrollDown();

    await user.click(screen.getByRole('button', { name: 'Studio Mac 연결' }));

    expect(screen.getByRole('alert')).toHaveTextContent('「Desk iMac」 장치의 화면을 불러오지 못했습니다.');
    expect(list().scrollTop).toBe(SCROLLED_DOWN);
  });
});
