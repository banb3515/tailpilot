import { describe, expect, it } from 'vitest';
import { COMMANDS } from './backend';
import type { Backend } from './backend';
import { MOCK_SCENARIOS, createMockBackend } from './mockBackend';
import type { MockScenarioName } from './mockBackend';
import type { SetupStatus } from './types';

// 가짜 셸의 앱 설정: 원격 화면 창을 여는 방식의 플랫폼별 기본값과, 작은 창으로 이어 보기.
// 나머지 「권한과 설정」 동작은 mockBackend.test.ts 에 있다.

function instant(scenario: MockScenarioName = 'default'): Backend {
  return createMockBackend(scenario, { timeScale: 0 });
}

const setup = (backend: Backend) => backend.invoke<SetupStatus>(COMMANDS.getSetupStatus);

describe('mock app settings', () => {
  it('has a Windows scenario, so that the other default can be seen', async () => {
    expect((await setup(instant('windows'))).viewerWindow).toBe('window');
    expect((await setup(instant('default'))).viewerWindow).toBe('fullscreen');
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
});
