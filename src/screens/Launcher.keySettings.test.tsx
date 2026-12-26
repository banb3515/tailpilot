import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { CommandName } from '../lib/backend';
import type { Locale } from '../i18n';
import type { SetupStatus } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeReport, makeSetupStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

const MACOS_SEEN: Partial<SetupStatus> = {};

const WINDOWS_SEEN: Partial<SetupStatus> = {
  platform: 'windows',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
  ],
};

const LINUX_SEEN: Partial<SetupStatus> = { ...WINDOWS_SEEN, platform: 'linux' };

const ANDROID_SEEN: Partial<SetupStatus> = {
  platform: 'android',
  items: [{ id: 'tailscale', state: 'ok' }],
};

type KeySetting = 'swapCtrlCmd' | 'inputSourceKey';

interface SwitchCase {
  setting: KeySetting;
  command: CommandName;
  name: string;
  hint: string;
  failed: RegExp;
}

const SWAP: SwitchCase = {
  setting: 'swapCtrlCmd',
  command: COMMANDS.setSwapCtrlCmd,
  name: 'Ctrl 과 Cmd 맞바꾸기',
  hint:
    'Mac 과 Windows·Linux 사이를 조종할 때 쓰던 단축키를 그대로 씁니다. Mac 의 ⌘V 는 Ctrl+V 로, Windows 의 Ctrl+V 는 ⌘V 로 나갑니다. ' +
    '복사한 파일을 붙여넣기로 보내려면 켜져 있어야 합니다. ' +
    '다음에 여는 창부터 적용됩니다.',
  failed: /^단축키 설정을 바꾸지 못했습니다\. 자세히: settings\.json is read-only$/,
};

const INPUT_SOURCE: SwitchCase = {
  setting: 'inputSourceKey',
  command: COMMANDS.setInputSourceKey,
  name: 'Caps Lock 으로 Mac 의 한/영 전환',
  hint:
    'Mac 을 조종할 때 Caps Lock 이나 한/영 키를 누르면 Mac 에 Control+Space 를 보냅니다. ' +
    '그 Mac 에 TailPilot 이 켜져 있으면 한/영이 바뀝니다. ' +
    '켜져 있지 않으면 Mac 의 시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스에서 「이전 입력 소스 선택」(⌃Space)을 켜야 합니다. ' +
    '다음에 여는 창부터 적용됩니다.',
  failed: /^한\/영 키 설정을 바꾸지 못했습니다\. 자세히: settings\.json is read-only$/,
};

const BOTH = [SWAP, INPUT_SOURCE];

// 같은 설정(inputSourceKey)이 Mac 에서는 그 Mac 이 조종받을 때의 일이라 이름과 설명이 다르다.
const CONTROLLED_MAC = {
  name: '원격으로 조종받을 때 한/영 전환',
  hint:
    '이 Mac 을 원격으로 조종하는 동안 Control+Space 로 한/영을 바꿉니다. macOS 의 입력 소스 단축키가 꺼져 있어도 됩니다. ' +
    'TailPilot 이 켜져 있어야 합니다.',
};

interface Options {
  configure?: (backend: FakeBackend) => void;
  locale?: Locale;
}

/** 키 설정 둘을 기억하는 가짜 셸로 첫 화면을 그린다. 기본은 안내를 이미 본 Windows 다(두 스위치가 다 보인다). */
function renderWith(initial: Partial<SetupStatus> = WINDOWS_SEEN, { configure, locale }: Options = {}) {
  let status = makeSetupStatus(initial);
  const remember = (setting: KeySetting) => (args: Record<string, unknown> | undefined) => {
    status = { ...status, [setting]: args?.enabled as boolean };
    return status;
  };
  return renderApp({
    locale,
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend
        .on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: status.platform, mobile: status.platform === 'android' }))
        .on(COMMANDS.getSetupStatus, () => status)
        .on(COMMANDS.setSwapCtrlCmd, remember('swapCtrlCmd'))
        .on(COMMANDS.setInputSourceKey, remember('inputSourceKey'));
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

const switchOf = (dialog: HTMLElement, name: string) => within(dialog).getByRole('switch', { name });
const querySwitch = (dialog: HTMLElement, name: string) => within(dialog).queryByRole('switch', { name });
const saved = (backend: FakeBackend, command: CommandName) => backend.callsTo(command).map((call) => call.args);
const headings = (dialog: HTMLElement) =>
  within(dialog)
    .getAllByRole('heading', { level: 3 })
    .map((heading) => heading.textContent);

describe('key settings', () => {
  it.each(BOTH)('$setting is a switch that is on unless the user turned it off, with what it does next to it', async (item) => {
    const { backend, user } = renderWith();

    const dialog = await openSetup(user);
    const control = switchOf(dialog, item.name);

    expect(control).toBeChecked();
    expect(control).toHaveAccessibleDescription(item.hint);
    expect(within(dialog).getByRole('heading', { level: 3, name: item.name })).toBeInTheDocument();
    expect(within(dialog).getByText(prose(item.hint))).toBeInTheDocument();
    expect(saved(backend, item.command)).toEqual([]);
  });

  it('says plainly what the Mac needs: TailPilot running there, or its own input source shortcut', async () => {
    const { user } = renderWith();

    const dialog = await openSetup(user);

    // 둘 다 없는 Mac 에서는 이 설정이 켜져 있어도 한/영이 바뀌지 않는다.
    expect(switchOf(dialog, INPUT_SOURCE.name)).toHaveAccessibleDescription(/그 Mac 에 TailPilot 이 켜져 있으면 한\/영이 바뀝니다/);
    expect(switchOf(dialog, INPUT_SOURCE.name)).toHaveAccessibleDescription(/「이전 입력 소스 선택」\(⌃Space\)을 켜야 합니다/);
    expect(switchOf(dialog, INPUT_SOURCE.name)).toHaveAccessibleDescription(/시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스/);
  });

  it('keeps a key name whole and a spaced particle with its word in the hints, so that neither starts a line alone', async () => {
    const { user } = renderWith();

    const dialog = await openSetup(user);
    const keptIn = (hint: string) =>
      Array.from(within(dialog).getByText(prose(hint)).querySelectorAll('.keep-together'), (piece) => piece.textContent);

    // 줄 끝에서 「로,」 만 다음 줄로 떨어지거나 「한/」 과 「영은」 으로 갈리던 문단이다.
    expect(keptIn(SWAP.hint)).toEqual(['Mac 과', 'Mac 의', '⌘V 는', 'Ctrl+V 로,', 'Windows 의', 'Ctrl+V 는', '⌘V 로']);
    expect(keptIn(INPUT_SOURCE.hint)).toEqual([
      'Mac 을',
      'Lock 이나',
      '한/영',
      'Mac 에',
      'Control+Space 를',
      'Mac 에',
      'TailPilot 이',
      '한/영이',
      'Mac 의',
      '」(⌃Space)을',
    ]);
  });

  it('come after the window setting and before the permission items', async () => {
    const { user } = renderWith();

    const dialog = await openSetup(user);

    expect(headings(dialog)).toEqual([
      '원격 화면 창',
      SWAP.name,
      INPUT_SOURCE.name,
      'Tailscale 연결',
      '같은 네트워크에서 장치 찾기 (선택)',
    ]);
  });

  it.each(BOTH)('$setting shows the stored choice when the dialog opens', async (item) => {
    const { user } = renderWith({ ...WINDOWS_SEEN, [item.setting]: false });

    const dialog = await openSetup(user);

    expect(switchOf(dialog, item.name)).not.toBeChecked();
    // 다른 쪽은 그대로 켜져 있다.
    for (const other of BOTH.filter((candidate) => candidate !== item)) {
      expect(switchOf(dialog, other.name)).toBeChecked();
    }
  });

  it.each(BOTH)('$setting is saved at once, without another button and without searching for devices again', async (item) => {
    const { backend, user } = renderWith();
    const control = switchOf(await openSetup(user), item.name);
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(0));
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.click(control);

    expect(backend.callsTo(item.command)).toEqual([{ command: item.command, args: { enabled: false } }]);
    await waitFor(() => expect(control).not.toBeChecked());
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore);

    await user.click(control);

    expect(saved(backend, item.command)).toEqual([{ enabled: false }, { enabled: true }]);
    await waitFor(() => expect(control).toBeChecked());
    // 한쪽을 바꿔도 다른 쪽 명령은 부르지 않는다.
    for (const other of BOTH.filter((candidate) => candidate !== item)) {
      expect(saved(backend, other.command)).toEqual([]);
    }
  });

  it.each(BOTH)('$setting can be changed with the keyboard and by pressing its title', async (item) => {
    const { backend, user } = renderWith();
    const dialog = await openSetup(user);
    const control = switchOf(dialog, item.name);

    act(() => control.focus());
    await user.keyboard(' ');
    await waitFor(() => expect(control).not.toBeChecked());

    await user.click(within(dialog).getByText(item.name));
    await waitFor(() => expect(control).toBeChecked());
    expect(saved(backend, item.command)).toEqual([{ enabled: false }, { enabled: true }]);
  });

  it.each(BOTH)('$setting reports a change that could not be saved and goes back to the previous value', async (item) => {
    const { user } = renderWith(WINDOWS_SEEN, {
      configure: (backend) =>
        backend.on(item.command, () => Promise.reject({ code: 'internal', message: 'settings.json is read-only' })),
    });
    const control = switchOf(await openSetup(user), item.name);

    await user.click(control);

    expect(await screen.findByText(prose(item.failed))).toBeInTheDocument();
    await waitFor(() => expect(control).toBeChecked());
  });

  it.each(BOTH)('$setting shows what the shell has after a save that failed halfway', async (item) => {
    // 셸이 값을 적은 뒤에 실패를 알릴 수도 있다. 화면이 기억하는 값이 아니라 셸에 저장돼 있는 값을 다시 읽어 보인다.
    let stored = makeSetupStatus(WINDOWS_SEEN);
    const { user } = renderWith(WINDOWS_SEEN, {
      configure: (backend) =>
        backend
          .on(COMMANDS.getSetupStatus, () => stored)
          .on(item.command, (args) => {
            stored = { ...stored, [item.setting]: args?.enabled as boolean };
            return Promise.reject({ code: 'internal', message: 'fsync failed' });
          }),
    });
    const control = switchOf(await openSetup(user), item.name);
    expect(control).toBeChecked();

    await user.click(control);

    expect(await screen.findByText(prose(/설정을 바꾸지 못했습니다\. 자세히: fsync failed$/))).toBeInTheDocument();
    await waitFor(() => expect(control).not.toBeChecked());
  });

  it.each(BOTH)('$setting ends on the last choice when it is changed again before the first save has finished', async (item) => {
    const firstSave = createDeferred<SetupStatus>();
    const sent: boolean[] = [];
    const { backend, user } = renderWith(WINDOWS_SEEN, {
      configure: (fake) =>
        fake.on(item.command, (args) => {
          const enabled = args?.enabled as boolean;
          sent.push(enabled);
          const status = makeSetupStatus({ ...WINDOWS_SEEN, [item.setting]: enabled });
          return sent.length === 1 ? firstSave.promise : status;
        }),
    });
    const control = switchOf(await openSetup(user), item.name);

    await user.click(control);
    // 저장이 끝나기 전에도 고른 쪽이 보인다.
    expect(control).not.toBeChecked();
    await user.click(control);
    expect(control).toBeChecked();
    // 앞선 저장이 끝나기 전에는 다음 것을 보내지 않는다. 두 저장이 뒤바뀌어 도착하는 일이 없다.
    expect(saved(backend, item.command)).toEqual([{ enabled: false }]);

    await act(async () => firstSave.resolve(makeSetupStatus({ ...WINDOWS_SEEN, [item.setting]: false })));

    await waitFor(() => expect(saved(backend, item.command)).toEqual([{ enabled: false }, { enabled: true }]));
    await waitFor(() => expect(control).toBeChecked());
  });

  it('are not part of the first-run guide', async () => {
    renderWith({ ...WINDOWS_SEEN, onboardingSeen: false, lanDiscovery: 'ask' });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    await within(dialog).findAllByRole('heading', { level: 3 });

    expect(within(dialog).queryByRole('switch')).not.toBeInTheDocument();
    for (const item of BOTH) expect(within(dialog).queryByText(item.name)).not.toBeInTheDocument();
  });
});

describe('where the key settings are shown', () => {
  it('macOS has both, the second one in its own words: it is about this Mac being controlled', async () => {
    const { backend, user } = renderWith(MACOS_SEEN);

    const dialog = await openSetup(user);
    const control = switchOf(dialog, CONTROLLED_MAC.name);

    expect(within(dialog).getAllByRole('switch')).toHaveLength(2);
    expect(switchOf(dialog, SWAP.name)).toBeChecked();
    expect(control).toBeChecked();
    expect(control).toHaveAccessibleDescription(CONTROLLED_MAC.hint);
    // 바로 쓰이는 설정이라 「다음에 여는 창부터」 라는 말이 없다.
    expect(control).not.toHaveAccessibleDescription(/다음에 여는 창/);
    expect(querySwitch(dialog, INPUT_SOURCE.name)).not.toBeInTheDocument();

    await user.click(control);

    expect(saved(backend, COMMANDS.setInputSourceKey)).toEqual([{ enabled: false }]);
    await waitFor(() => expect(control).not.toBeChecked());
  });

  it('Linux has the swap switch but not the input source one', async () => {
    const { backend, user } = renderWith(LINUX_SEEN);

    const dialog = await openSetup(user);

    expect(switchOf(dialog, SWAP.name)).toBeChecked();
    expect(querySwitch(dialog, INPUT_SOURCE.name)).not.toBeInTheDocument();
    expect(within(dialog).queryByText(INPUT_SOURCE.name)).not.toBeInTheDocument();
    expect(within(dialog).getAllByRole('switch')).toHaveLength(1);
    expect(saved(backend, COMMANDS.setInputSourceKey)).toEqual([]);
  });

  it('Windows has both', async () => {
    const { user } = renderWith(WINDOWS_SEEN);

    const dialog = await openSetup(user);

    expect(within(dialog).getAllByRole('switch')).toHaveLength(2);
    expect(switchOf(dialog, SWAP.name)).toBeChecked();
    expect(switchOf(dialog, INPUT_SOURCE.name)).toBeChecked();
  });

  it('Android has neither: the page does not swap there and the script is not sent', async () => {
    const { backend, user } = renderWith(ANDROID_SEEN);

    const dialog = await openSetup(user);

    for (const item of BOTH) {
      expect(querySwitch(dialog, item.name)).not.toBeInTheDocument();
      expect(within(dialog).queryByText(item.name)).not.toBeInTheDocument();
      expect(saved(backend, item.command)).toEqual([]);
    }
    // Android 의 설정(작은 창)은 그대로 있다.
    expect(within(dialog).getByRole('switch', { name: '작은 창으로 계속 보기(PIP)' })).toBeInTheDocument();
  });

  it('uses the English labels', async () => {
    const { user } = renderWith(WINDOWS_SEEN, { locale: 'en' });

    const dialog = await openSetup(user, 'Permissions & setup');

    expect(switchOf(dialog, 'Swap Ctrl and Cmd')).toHaveAccessibleDescription(
      'Keep using your own shortcuts between a Mac and Windows or Linux. ⌘V on a Mac is sent as Ctrl+V, and Ctrl+V on Windows is sent as ⌘V. ' +
        'It has to be on to send a copied file by pasting it. ' +
        'Applies to windows you open from now on.',
    );
    expect(switchOf(dialog, 'Switch the Mac’s input language with Caps Lock')).toHaveAccessibleDescription(
      'While you control a Mac, Caps Lock or the Han/Eng key sends Control+Space to it. ' +
        'The language switches while TailPilot is running on that Mac. ' +
        'Without it, turn on “Select the previous input source” (⌃Space) on the Mac, under System Settings > Keyboard > Keyboard Shortcuts > Input Sources. ' +
        'Applies to windows you open from now on.',
    );
  });

  it('uses the English labels on a Mac too', async () => {
    const { user } = renderWith(MACOS_SEEN, { locale: 'en' });

    const dialog = await openSetup(user, 'Permissions & setup');

    expect(switchOf(dialog, 'Switch input language while this Mac is controlled')).toHaveAccessibleDescription(
      'While this Mac is controlled remotely, Control+Space switches its input language, even if the input source shortcut in macOS is turned off. ' +
        'TailPilot has to be running.',
    );
  });

  it('reports a failed change in English too', async () => {
    const { user } = renderWith(WINDOWS_SEEN, {
      locale: 'en',
      configure: (backend) =>
        backend
          .on(COMMANDS.setSwapCtrlCmd, () => Promise.reject({ code: 'internal', message: 'disk full' }))
          .on(COMMANDS.setInputSourceKey, () => Promise.reject({ code: 'internal', message: 'disk full' })),
    });
    const dialog = await openSetup(user, 'Permissions & setup');

    await user.click(switchOf(dialog, 'Swap Ctrl and Cmd'));
    expect(await screen.findByText(prose(/^Could not change the shortcut setting\./))).toBeInTheDocument();
    await user.click(switchOf(dialog, 'Switch the Mac’s input language with Caps Lock'));
    expect(await screen.findByText(prose(/^Could not change the input language key setting\./))).toBeInTheDocument();
  });
});
