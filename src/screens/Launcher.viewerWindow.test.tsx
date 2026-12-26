import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { Locale } from '../i18n';
import type { SetupStatus, ViewerWindowMode } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeSetupStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

const WINDOWS_SEEN: Partial<SetupStatus> = {
  platform: 'windows',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
  ],
};

const ANDROID_SEEN: Partial<SetupStatus> = {
  platform: 'android',
  items: [{ id: 'tailscale', state: 'ok' }],
};

interface Options {
  configure?: (backend: FakeBackend) => void;
  locale?: Locale;
}

/** 원격 화면 창을 여는 방식을 기억하는 가짜 셸로 첫 화면을 그린다. 기본은 안내를 이미 본 macOS 다. */
function renderWith(initial: Partial<SetupStatus> = {}, { configure, locale }: Options = {}) {
  let status = makeSetupStatus(initial);
  return renderApp({
    locale,
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend
        .on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: status.platform, mobile: status.platform === 'android' }))
        .on(COMMANDS.getSetupStatus, () => status)
        .on(COMMANDS.setViewerWindow, (args) => {
          status = { ...status, viewerWindow: args?.mode as ViewerWindowMode };
          return status;
        });
      configure?.(backend);
    },
  });
}

async function openSetup(user: UserEvent, entry = '권한 및 설정'): Promise<HTMLElement> {
  await user.click(within(screen.getByRole('contentinfo')).getByRole('button', { name: entry }));
  const dialog = await screen.findByRole('dialog', { name: entry });
  // 항목이 그려졌으면 상태를 받은 것이다.
  await within(dialog).findAllByRole('heading', { level: 3 });
  return dialog;
}

function choices(dialog: HTMLElement, name = '원격 화면 창') {
  const group = within(dialog).getByRole('radiogroup', { name });
  return {
    group,
    fullscreen: within(group).getByRole('radio', { name: '전체 화면으로 열기' }),
    maximized: within(group).getByRole('radio', { name: '최대화해서 열기' }),
    window: within(group).getByRole('radio', { name: '창으로 열기' }),
  };
}

const savedModes = (backend: FakeBackend) => backend.callsTo(COMMANDS.setViewerWindow).map((call) => call.args);

describe('remote screen window setting', () => {
  it('offers fullscreen, maximized and a window as one radio group, with maximized chosen unless the user chose otherwise', async () => {
    const { backend, user } = renderWith();

    const { group, fullscreen, maximized, window } = choices(await openSetup(user));

    expect(within(group).getAllByRole('radio')).toEqual([fullscreen, maximized, window]);
    expect(maximized).toBeChecked();
    expect(fullscreen).not.toBeChecked();
    expect(window).not.toBeChecked();
    expect(group).toHaveAccessibleDescription('다음에 여는 창부터 적용됩니다.');
    expect(savedModes(backend)).toEqual([]);
  });

  it.each(['fullscreen', 'maximized', 'window'] as const)('shows the stored choice when the dialog opens: %s', async (stored) => {
    const { user } = renderWith({ viewerWindow: stored });

    const { group, ...radios } = choices(await openSetup(user));

    expect(radios[stored]).toBeChecked();
    expect(within(group).getAllByRole('radio', { checked: true })).toHaveLength(1);
  });

  it('saves maximized when it is chosen', async () => {
    const { backend, user } = renderWith({ viewerWindow: 'fullscreen' });
    const { fullscreen, maximized } = choices(await openSetup(user));

    await user.click(maximized);

    expect(savedModes(backend)).toEqual([{ mode: 'maximized' }]);
    await waitFor(() => expect(maximized).toBeChecked());
    expect(fullscreen).not.toBeChecked();
  });

  it('saves a choice at once, without another button and without searching for devices again', async () => {
    const { backend, user } = renderWith();
    const { fullscreen, maximized, window } = choices(await openSetup(user));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(0));
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.click(window);

    expect(backend.callsTo(COMMANDS.setViewerWindow)).toEqual([{ command: 'set_viewer_window', args: { mode: 'window' } }]);
    await waitFor(() => expect(window).toBeChecked());
    expect(maximized).not.toBeChecked();
    // 같은 네트워크 검색과 달리 탐색 결과가 달라지는 설정이 아니다.
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore);

    await user.click(fullscreen);

    expect(savedModes(backend)).toEqual([{ mode: 'window' }, { mode: 'fullscreen' }]);
    await waitFor(() => expect(fullscreen).toBeChecked());
  });

  it('can be chosen by its label text and moved with the arrow keys like any radio group', async () => {
    const { backend, user } = renderWith();
    const { group, maximized, window } = choices(await openSetup(user));

    await user.click(within(group).getByText('창으로 열기'));
    await waitFor(() => expect(window).toBeChecked());

    act(() => window.focus());
    await user.keyboard('{ArrowUp}');

    expect(maximized).toHaveFocus();
    await waitFor(() => expect(maximized).toBeChecked());

    await user.keyboard('{ArrowDown}');

    expect(window).toHaveFocus();
    await waitFor(() => expect(window).toBeChecked());
    expect(savedModes(backend)).toEqual([{ mode: 'window' }, { mode: 'maximized' }, { mode: 'window' }]);
  });

  it('reports a change that could not be saved and goes back to the previous choice', async () => {
    const { user } = renderWith(
      {},
      {
        configure: (backend) =>
          backend.on(COMMANDS.setViewerWindow, () => Promise.reject({ code: 'internal', message: 'settings.json is read-only' })),
      },
    );
    const { maximized, window } = choices(await openSetup(user));

    await user.click(window);

    expect(
      await screen.findByText(prose('원격 화면 창 설정을 바꾸지 못했습니다. 자세히: settings.json is read-only')),
    ).toBeInTheDocument();
    await waitFor(() => expect(maximized).toBeChecked());
    expect(window).not.toBeChecked();
  });

  it('ends on the last choice when the user changes it again before the first save has finished', async () => {
    const firstSave = createDeferred<SetupStatus>();
    const saved: ViewerWindowMode[] = [];
    const { backend, user } = renderWith(
      {},
      {
        configure: (fake) =>
          fake.on(COMMANDS.setViewerWindow, (args) => {
            const mode = args?.mode as ViewerWindowMode;
            saved.push(mode);
            const status = makeSetupStatus({ viewerWindow: mode });
            return saved.length === 1 ? firstSave.promise : status;
          }),
      },
    );
    const { fullscreen, window } = choices(await openSetup(user));

    await user.click(window);
    // 저장이 끝나기 전에도 고른 쪽이 보인다.
    expect(window).toBeChecked();
    await user.click(fullscreen);
    expect(fullscreen).toBeChecked();
    // 앞선 저장이 끝나기 전에는 다음 것을 보내지 않는다. 두 저장이 뒤바뀌어 도착하는 일이 없다.
    expect(savedModes(backend)).toEqual([{ mode: 'window' }]);

    await act(async () => firstSave.resolve(makeSetupStatus({ viewerWindow: 'window' })));

    await waitFor(() => expect(savedModes(backend)).toEqual([{ mode: 'window' }, { mode: 'fullscreen' }]));
    await waitFor(() => expect(fullscreen).toBeChecked());
    expect(window).not.toBeChecked();
  });

  it('is not part of the first-run guide', async () => {
    renderWith({ onboardingSeen: false, lanDiscovery: 'ask' });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    await within(dialog).findAllByRole('heading', { level: 3 });

    expect(within(dialog).queryByRole('radiogroup')).not.toBeInTheDocument();
    expect(within(dialog).queryByText('원격 화면 창')).not.toBeInTheDocument();
  });

  it('is offered on Windows too', async () => {
    const { user } = renderWith(WINDOWS_SEEN);

    const { maximized } = choices(await openSetup(user));

    expect(maximized).toBeChecked();
  });

  it('is hidden on Android, which has one screen and no windows', async () => {
    const { backend, user } = renderWith(ANDROID_SEEN);

    const dialog = await openSetup(user);

    expect(within(dialog).queryByRole('radiogroup')).not.toBeInTheDocument();
    expect(within(dialog).queryByText('원격 화면 창')).not.toBeInTheDocument();
    expect(savedModes(backend)).toEqual([]);
  });

  it('uses the English labels', async () => {
    const { user } = renderWith({}, { locale: 'en' });

    const dialog = await openSetup(user, 'Permissions & setup');

    const group = within(dialog).getByRole('radiogroup', { name: 'Remote screen window' });
    expect(within(group).getByRole('radio', { name: 'Open maximized' })).toBeChecked();
    expect(within(group).getByRole('radio', { name: 'Open in fullscreen' })).not.toBeChecked();
    expect(within(group).getByRole('radio', { name: 'Open in a window' })).not.toBeChecked();
    expect(group).toHaveAccessibleDescription('Applies to windows you open from now on.');
  });
});
