import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { Locale } from '../i18n';
import type { SetupStatus } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeSetupStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

const ANDROID_SEEN: Partial<SetupStatus> = {
  platform: 'android',
  items: [{ id: 'tailscale', state: 'ok' }],
};

const WINDOWS_SEEN: Partial<SetupStatus> = {
  platform: 'windows',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
  ],
};

const SWITCH_NAME = '작은 창으로 계속 보기(PIP)';
const HINT = '원격 화면을 보다가 홈으로 나가거나 다른 앱으로 넘어가면 작은 창으로 계속 보여 줍니다.';

interface Options {
  configure?: (backend: FakeBackend) => void;
  locale?: Locale;
}

/** 작은 창 설정을 기억하는 가짜 셸로 첫 화면을 그린다. 기본은 안내를 이미 본 Android 다. */
function renderWith(initial: Partial<SetupStatus> = ANDROID_SEEN, { configure, locale }: Options = {}) {
  let status = makeSetupStatus(initial);
  return renderApp({
    locale,
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend
        .on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: status.platform, mobile: status.platform === 'android' }))
        .on(COMMANDS.getSetupStatus, () => status)
        .on(COMMANDS.setPictureInPicture, (args) => {
          status = { ...status, pictureInPicture: args?.enabled as boolean };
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

const pipSwitch = (dialog: HTMLElement, name = SWITCH_NAME) => within(dialog).getByRole('switch', { name });
const saved = (backend: FakeBackend) => backend.callsTo(COMMANDS.setPictureInPicture).map((call) => call.args);

describe('picture-in-picture setting', () => {
  it('is a switch on Android, on unless the user turned it off, with what it does next to it', async () => {
    const { backend, user } = renderWith();

    const dialog = await openSetup(user);
    const control = pipSwitch(dialog);

    expect(control).toBeChecked();
    expect(control).toHaveAccessibleDescription(HINT);
    expect(within(dialog).getByRole('heading', { level: 3, name: SWITCH_NAME })).toBeInTheDocument();
    expect(within(dialog).getByText(prose(HINT))).toBeInTheDocument();
    expect(saved(backend)).toEqual([]);
  });

  it('comes before the permission items', async () => {
    const { user } = renderWith();

    const dialog = await openSetup(user);

    // 앱의 설정 둘(작은 창, 홈 화면 위젯)이 먼저 오고 권한 항목이 뒤따른다.
    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      SWITCH_NAME,
      '홈 화면 위젯',
      'Tailscale 연결',
    ]);
  });

  it('shows the stored choice when the dialog opens', async () => {
    const { user } = renderWith({ ...ANDROID_SEEN, pictureInPicture: false });

    expect(pipSwitch(await openSetup(user))).not.toBeChecked();
  });

  it('saves a change at once, without another button and without searching for devices again', async () => {
    const { backend, user } = renderWith();
    const control = pipSwitch(await openSetup(user));
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(0));
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.click(control);

    expect(backend.callsTo(COMMANDS.setPictureInPicture)).toEqual([
      { command: 'set_picture_in_picture', args: { enabled: false } },
    ]);
    await waitFor(() => expect(control).not.toBeChecked());
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore);

    await user.click(control);

    expect(saved(backend)).toEqual([{ enabled: false }, { enabled: true }]);
    await waitFor(() => expect(control).toBeChecked());
  });

  it('can be changed with the keyboard and by pressing its title', async () => {
    const { backend, user } = renderWith();
    const dialog = await openSetup(user);
    const control = pipSwitch(dialog);

    act(() => control.focus());
    await user.keyboard(' ');
    await waitFor(() => expect(control).not.toBeChecked());

    await user.click(within(dialog).getByText(SWITCH_NAME));
    await waitFor(() => expect(control).toBeChecked());
    expect(saved(backend)).toEqual([{ enabled: false }, { enabled: true }]);
  });

  it('reports a change that could not be saved and goes back to the previous value', async () => {
    const { user } = renderWith(ANDROID_SEEN, {
      configure: (backend) =>
        backend.on(COMMANDS.setPictureInPicture, () => Promise.reject({ code: 'internal', message: 'settings.json is read-only' })),
    });
    const control = pipSwitch(await openSetup(user));

    await user.click(control);

    expect(await screen.findByText(prose(/^작은 창 설정을 바꾸지 못했습니다\. 자세히: settings\.json is read-only$/))).toBeInTheDocument();
    await waitFor(() => expect(control).toBeChecked());
  });

  it('shows what the shell has after a save that failed halfway', async () => {
    // 셸이 값을 적은 뒤에 실패를 알릴 수도 있다. 화면이 기억하는 값이 아니라 셸에 저장돼 있는 값을 다시 읽어 보인다.
    let stored = makeSetupStatus(ANDROID_SEEN);
    const { user } = renderWith(ANDROID_SEEN, {
      configure: (backend) =>
        backend
          .on(COMMANDS.getSetupStatus, () => stored)
          .on(COMMANDS.setPictureInPicture, (args) => {
            stored = { ...stored, pictureInPicture: args?.enabled as boolean };
            return Promise.reject({ code: 'internal', message: 'fsync failed' });
          }),
    });
    const control = pipSwitch(await openSetup(user));
    expect(control).toBeChecked();

    await user.click(control);

    expect(await screen.findByText(prose(/^작은 창 설정을 바꾸지 못했습니다\./))).toBeInTheDocument();
    await waitFor(() => expect(control).not.toBeChecked());
  });

  it('ends on the last choice when the user changes it again before the first save has finished', async () => {
    const firstSave = createDeferred<SetupStatus>();
    const sent: boolean[] = [];
    const { backend, user } = renderWith(ANDROID_SEEN, {
      configure: (fake) =>
        fake.on(COMMANDS.setPictureInPicture, (args) => {
          const enabled = args?.enabled as boolean;
          sent.push(enabled);
          const status = makeSetupStatus({ ...ANDROID_SEEN, pictureInPicture: enabled });
          return sent.length === 1 ? firstSave.promise : status;
        }),
    });
    const control = pipSwitch(await openSetup(user));

    await user.click(control);
    // 저장이 끝나기 전에도 고른 쪽이 보인다.
    expect(control).not.toBeChecked();
    await user.click(control);
    expect(control).toBeChecked();
    // 앞선 저장이 끝나기 전에는 다음 것을 보내지 않는다. 두 저장이 뒤바뀌어 도착하는 일이 없다.
    expect(saved(backend)).toEqual([{ enabled: false }]);

    await act(async () => firstSave.resolve(makeSetupStatus({ ...ANDROID_SEEN, pictureInPicture: false })));

    await waitFor(() => expect(saved(backend)).toEqual([{ enabled: false }, { enabled: true }]));
    await waitFor(() => expect(control).toBeChecked());
  });

  it('is not part of the first-run guide', async () => {
    renderWith({ ...ANDROID_SEEN, onboardingSeen: false, lanDiscovery: 'ask' });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    await within(dialog).findAllByRole('heading', { level: 3 });

    expect(within(dialog).queryByRole('switch')).not.toBeInTheDocument();
    expect(within(dialog).queryByText(SWITCH_NAME)).not.toBeInTheDocument();
  });

  it.each([
    ['macOS', {}],
    ['Windows', WINDOWS_SEEN],
  ])('is hidden on %s, where a remote screen has a window of its own', async (_name, initial) => {
    const { backend, user } = renderWith(initial);

    const dialog = await openSetup(user);

    // 데스크톱에는 키 설정의 스위치가 있다. 작은 창 스위치만 없어야 한다.
    expect(within(dialog).queryByRole('switch', { name: SWITCH_NAME })).not.toBeInTheDocument();
    expect(within(dialog).queryByText(SWITCH_NAME)).not.toBeInTheDocument();
    expect(within(dialog).getByRole('radiogroup', { name: '원격 화면 창' })).toBeInTheDocument();
    expect(saved(backend)).toEqual([]);
  });

  it('uses the English labels', async () => {
    const { user } = renderWith(ANDROID_SEEN, { locale: 'en' });

    const dialog = await openSetup(user, 'Permissions & setup');

    const control = pipSwitch(dialog, 'Keep watching in a small window (PiP)');
    expect(control).toBeChecked();
    expect(control).toHaveAccessibleDescription(
      'When you leave the app during a remote session, the remote screen stays in a small window.',
    );
  });
});

describe('remote screen window setting next to it', () => {
  it('shows the value the shell reports, which is maximized on Windows unless the user chose otherwise', async () => {
    const { user } = renderWith(WINDOWS_SEEN);

    const group = within(await openSetup(user)).getByRole('radiogroup', { name: '원격 화면 창' });

    expect(within(group).getByRole('radio', { name: '최대화해서 열기' })).toBeChecked();
    expect(within(group).getByRole('radio', { name: '전체 화면으로 열기' })).not.toBeChecked();
    expect(within(group).getByRole('radio', { name: '창으로 열기' })).not.toBeChecked();
  });
});
