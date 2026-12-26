import { describe, expect, it } from 'vitest';
import { COMMANDS } from './backend';
import type { Backend } from './backend';
import { MOCK_SCENARIOS, createMockBackend } from './mockBackend';
import type { MockScenarioName } from './mockBackend';
import type { HomeWidgetStatus, SetupStatus } from './types';

// 가짜 셸의 앱 설정: 원격 화면 창을 여는 방식의 플랫폼별 기본값, 작은 창으로 이어 보기, 키 설정 둘.
// 나머지 「권한과 설정」 동작은 mockBackend.test.ts 에 있다.

function instant(scenario: MockScenarioName = 'default'): Backend {
  return createMockBackend(scenario, { timeScale: 0 });
}

const setup = (backend: Backend) => backend.invoke<SetupStatus>(COMMANDS.getSetupStatus);

describe('mock app settings', () => {
  it('opens remote screen windows maximized on Windows as on macOS', async () => {
    expect((await setup(instant('windows'))).viewerWindow).toBe('maximized');
    expect((await setup(instant('default'))).viewerWindow).toBe('maximized');
  });

  it('keeps a remote screen window choice made on Windows', async () => {
    const backend = instant('windows');

    await backend.invoke(COMMANDS.setViewerWindow, { mode: 'fullscreen' });

    expect((await setup(backend)).viewerWindow).toBe('fullscreen');
  });

  it.each(MOCK_SCENARIOS)('keeps picture-in-picture on until told otherwise in %s', async (scenario) => {
    expect((await setup(instant(scenario))).pictureInPicture).toBe(true);
  });

  it('remembers whether picture-in-picture is wanted and changes nothing else', async () => {
    const backend = instant('android');
    const before = await setup(backend);

    const changed = await backend.invoke<SetupStatus>(COMMANDS.setPictureInPicture, { enabled: false });

    expect(changed).toEqual({ ...before, pictureInPicture: false });
    expect(await setup(backend)).toEqual(changed);

    await backend.invoke(COMMANDS.setPictureInPicture, { enabled: true });
    expect(await setup(backend)).toEqual(before);
  });

  it('accepts only true or false for picture-in-picture', async () => {
    const backend = instant('android');

    for (const enabled of ['false', 0, null, undefined]) {
      await expect(backend.invoke(COMMANDS.setPictureInPicture, { enabled })).rejects.toMatchObject({ code: 'internal' });
    }
    expect((await setup(backend)).pictureInPicture).toBe(true);
  });

  it.each(MOCK_SCENARIOS)('keeps both key settings on until told otherwise in %s', async (scenario) => {
    const status = await setup(instant(scenario));

    expect(status.swapCtrlCmd).toBe(true);
    expect(status.inputSourceKey).toBe(true);
  });

  it.each([
    ['swapCtrlCmd', COMMANDS.setSwapCtrlCmd],
    ['inputSourceKey', COMMANDS.setInputSourceKey],
  ] as const)('remembers %s and changes nothing else', async (field, command) => {
    const backend = instant('windows');
    const before = await setup(backend);

    const changed = await backend.invoke<SetupStatus>(command, { enabled: false });

    expect(changed).toEqual({ ...before, [field]: false });
    expect(await setup(backend)).toEqual(changed);

    await backend.invoke(command, { enabled: true });
    expect(await setup(backend)).toEqual(before);
  });

  it.each([COMMANDS.setSwapCtrlCmd, COMMANDS.setInputSourceKey])('accepts only true or false for %s', async (command) => {
    const backend = instant('windows');

    for (const enabled of ['false', 0, null, undefined]) {
      await expect(backend.invoke(command, { enabled })).rejects.toMatchObject({ code: 'internal' });
    }
    const status = await setup(backend);
    expect(status.swapCtrlCmd).toBe(true);
    expect(status.inputSourceKey).toBe(true);
  });

  it('has a home screen that places the widget on Android only', async () => {
    const android = instant('android');

    await expect(android.invoke<HomeWidgetStatus>(COMMANDS.homeWidgetStatus)).resolves.toEqual({ canPin: true });
    await expect(android.invoke(COMMANDS.addHomeWidget)).resolves.toBeUndefined();

    for (const scenario of ['default', 'windows'] as const) {
      const desktop = instant(scenario);
      await expect(desktop.invoke<HomeWidgetStatus>(COMMANDS.homeWidgetStatus)).resolves.toEqual({ canPin: false });
      // 셸처럼 `notFound` 로 거절한다. 데스크톱에는 놓을 홈 화면이 없다.
      await expect(desktop.invoke(COMMANDS.addHomeWidget)).rejects.toMatchObject({ code: 'notFound' });
    }
  });
});
