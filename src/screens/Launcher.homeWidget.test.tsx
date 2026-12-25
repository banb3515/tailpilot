import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { Locale } from '../i18n';
import type { HomeWidgetStatus, SetupStatus } from '../lib/types';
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
  viewerWindow: 'window',
  items: [
    { id: 'tailscale', state: 'ok' },
    { id: 'lanDiscovery', state: 'optional' },
  ],
};

const TITLE = '홈 화면 위젯';
const ADD = '홈 화면에 위젯 추가';
// 문단 둘이 한 덩어리다. 화면에서는 문단으로 나뉘어 보이고, 여기서는 빈칸 하나로 이어 견준다.
const HINT =
  'Tailscale 연결 상태와 지금 연결할 수 있는 장치를 홈 화면에 보여 줍니다. ' +
  '위젯의 장치를 누르면 바로 연결합니다. 장치 이름은 홈 화면에 그대로 보입니다.';
const CANNOT_PIN =
  '이 홈 화면은 앱에서 위젯을 추가할 수 없습니다. 홈 화면의 빈 곳을 길게 눌러 위젯 목록에서 TailPilot 을 고르세요.';

interface Options {
  widget?: HomeWidgetStatus | (() => unknown);
  configure?: (backend: FakeBackend) => void;
  locale?: Locale;
}

/** 위젯을 놓아 주는 홈 화면이 달린 가짜 셸로 첫 화면을 그린다. 기본은 안내를 이미 본 Android 다. */
function renderWith(initial: Partial<SetupStatus> = ANDROID_SEEN, { widget, configure, locale }: Options = {}) {
  const status = makeSetupStatus(initial);
  const readWidget = typeof widget === 'function' ? widget : () => widget ?? { canPin: true };
  return renderApp({
    locale,
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend
        .on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: status.platform, mobile: status.platform === 'android' }))
        .on(COMMANDS.getSetupStatus, () => status)
        .on(COMMANDS.homeWidgetStatus, readWidget)
        .on(COMMANDS.addHomeWidget, () => undefined);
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

const addButton = (dialog: HTMLElement, name = ADD) => within(dialog).getByRole('button', { name });
const requests = (backend: FakeBackend) => backend.callsTo(COMMANDS.addHomeWidget);

/** 홈 화면이 위젯을 놓아 주는지 읽은 답이 화면에 반영될 때까지 기다린다. */
async function readyButton(dialog: HTMLElement, name = ADD): Promise<HTMLElement> {
  const button = addButton(dialog, name);
  await waitFor(() => expect(button).not.toHaveAttribute('aria-disabled', 'true'));
  return button;
}

describe('home screen widget', () => {
  it('is offered on Android with what it shows and that device names become visible there', async () => {
    const { backend, user } = renderWith();

    const dialog = await openSetup(user);

    expect(within(dialog).getByRole('heading', { level: 3, name: TITLE })).toBeInTheDocument();
    expect(within(dialog).getByText(prose(HINT))).toBeInTheDocument();
    await readyButton(dialog);
    expect(within(dialog).queryByText(prose(CANNOT_PIN))).not.toBeInTheDocument();
    // 보여 주기만 했다. 누르기 전에는 아무것도 요청하지 않는다.
    expect(requests(backend)).toEqual([]);
  });

  it('sits with the other app setting, before the permission items', async () => {
    const { user } = renderWith();

    const dialog = await openSetup(user);

    expect(within(dialog).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      '작은 창으로 계속 보기(PIP)',
      TITLE,
      'Tailscale 연결',
    ]);
  });

  it('asks the home screen to place the widget when the button is pressed', async () => {
    const { backend, user } = renderWith();
    const dialog = await openSetup(user);

    await user.click(await readyButton(dialog));

    expect(requests(backend)).toEqual([{ command: 'add_home_widget', args: undefined }]);
    // 놓을지는 홈 화면의 확인 창에서 정한다. 앱은 됐다고도 안 됐다고도 알리지 않는다.
    await waitFor(() => expect(addButton(dialog)).not.toHaveAttribute('aria-busy', 'true'));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(screen.queryByText(prose(/위젯을 추가하지 못했습니다/))).not.toBeInTheDocument();
  });

  it('sends one request while the home screen has not answered yet', async () => {
    const answer = createDeferred<void>();
    const { backend, user } = renderWith(ANDROID_SEEN, {
      configure: (fake) => fake.on(COMMANDS.addHomeWidget, () => answer.promise),
    });
    const dialog = await openSetup(user);
    const button = await readyButton(dialog);

    await user.click(button);
    await user.click(button);

    expect(button).toHaveAttribute('aria-busy', 'true');
    expect(requests(backend)).toHaveLength(1);

    await act(async () => answer.resolve());

    await waitFor(() => expect(button).not.toHaveAttribute('aria-busy', 'true'));
    await user.click(button);
    expect(requests(backend)).toHaveLength(2);
  });

  it('keeps the button out of reach and says how to add the widget by hand where the home screen cannot place one', async () => {
    const { backend, user } = renderWith(ANDROID_SEEN, { widget: { canPin: false } });

    const dialog = await openSetup(user);

    expect(await within(dialog).findByText(prose(CANNOT_PIN))).toBeInTheDocument();
    const button = addButton(dialog);
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).toHaveAccessibleDescription(CANNOT_PIN);

    await user.click(button);

    expect(requests(backend)).toEqual([]);
  });

  it('treats a home screen it could not ask about as one that cannot place the widget', async () => {
    const { backend, user } = renderWith(ANDROID_SEEN, {
      widget: () => Promise.reject({ code: 'internal', message: 'plugin is gone' }),
    });

    const dialog = await openSetup(user);

    expect(await within(dialog).findByText(prose(CANNOT_PIN))).toBeInTheDocument();
    expect(addButton(dialog)).toHaveAttribute('aria-disabled', 'true');
    // 읽지 못한 것으로 사용자를 방해하지 않는다. 손으로 놓는 방법이 이미 보인다.
    expect(screen.queryByText(prose(/plugin is gone/))).not.toBeInTheDocument();
    expect(requests(backend)).toEqual([]);
  });

  it('reports a request that failed and looks again at what the home screen can do', async () => {
    let canPin = true;
    const { backend, user } = renderWith(ANDROID_SEEN, {
      widget: () => ({ canPin }),
      configure: (fake) =>
        fake.on(COMMANDS.addHomeWidget, () => {
          canPin = false;
          return Promise.reject({ code: 'notFound', message: 'the launcher refused' });
        }),
    });
    const dialog = await openSetup(user);

    await user.click(await readyButton(dialog));

    // 홈 화면이 받지 않은 것(`notFound`)은 무엇을 못 했는지만 알린다. 셸의 기술 문구는 붙이지 않는다.
    expect(await screen.findByText(prose(/^위젯을 추가하지 못했습니다\.$/))).toBeInTheDocument();
    expect(await within(dialog).findByText(prose(CANNOT_PIN))).toBeInTheDocument();
    expect(addButton(dialog)).toHaveAttribute('aria-disabled', 'true');
    expect(backend.callsTo(COMMANDS.homeWidgetStatus)).toHaveLength(2);
  });

  it('adds what the shell said when the request failed for a reason it cannot name', async () => {
    const { user } = renderWith(ANDROID_SEEN, {
      configure: (fake) =>
        fake.on(COMMANDS.addHomeWidget, () => Promise.reject({ code: 'internal', message: 'plugin is not registered' })),
    });
    const dialog = await openSetup(user);

    await user.click(await readyButton(dialog));

    expect(
      await screen.findByText(prose(/^위젯을 추가하지 못했습니다\. 자세히: plugin is not registered$/)),
    ).toBeInTheDocument();
    // 홈 화면은 여전히 놓아 줄 수 있다. 다시 눌러 볼 수 있게 둔다.
    await waitFor(() => expect(addButton(dialog)).not.toHaveAttribute('aria-disabled', 'true'));
  });

  it('is not part of the first-run guide', async () => {
    const { backend } = renderWith({ ...ANDROID_SEEN, onboardingSeen: false, lanDiscovery: 'ask' });

    const dialog = await screen.findByRole('dialog', { name: '시작하기 전에' });
    await within(dialog).findAllByRole('heading', { level: 3 });

    expect(within(dialog).queryByText(TITLE)).not.toBeInTheDocument();
    expect(within(dialog).queryByRole('button', { name: ADD })).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.homeWidgetStatus)).toEqual([]);
  });

  it.each([
    ['macOS', {}],
    ['Windows', WINDOWS_SEEN],
  ])('is hidden on %s, which has no such widget', async (_name, initial) => {
    const { backend, user } = renderWith(initial);

    const dialog = await openSetup(user);

    expect(within(dialog).queryByText(TITLE)).not.toBeInTheDocument();
    expect(within(dialog).queryByRole('button', { name: ADD })).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.homeWidgetStatus)).toEqual([]);
    expect(requests(backend)).toEqual([]);
  });

  it('uses the English labels', async () => {
    const { backend, user } = renderWith(ANDROID_SEEN, { locale: 'en' });

    const dialog = await openSetup(user, 'Permissions & setup');

    expect(within(dialog).getByRole('heading', { level: 3, name: 'Home screen widget' })).toBeInTheDocument();
    expect(
      within(dialog).getByText(
        prose(
          'Shows whether Tailscale is connected and the devices you can connect to right now on the Home screen. ' +
            'Tap a device on the widget to connect. Device names are visible on the Home screen.',
        ),
      ),
    ).toBeInTheDocument();
    await user.click(await readyButton(dialog, 'Add widget to Home screen'));
    expect(requests(backend)).toHaveLength(1);
  });

  it('explains in English how to add it by hand', async () => {
    const { user } = renderWith(ANDROID_SEEN, { locale: 'en', widget: { canPin: false } });

    const dialog = await openSetup(user, 'Permissions & setup');

    expect(
      await within(dialog).findByText(
        prose(
          'This Home screen cannot add widgets from an app. ' +
            'Touch and hold an empty spot on the Home screen and pick TailPilot from the widget list.',
        ),
      ),
    ).toBeInTheDocument();
  });
});
