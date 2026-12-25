// Mac 의 입력 소스 전환 키(key-remap.js). 셸이 Windows 에서만, 설정이 켜져 있을 때만 본체 뒤에 붙여 넣는다.
// 원격으로 무엇이 나가는지는 원본의 키 처리를 줄여 옮긴 가짜 페이지(fake-page.js)의 프레임으로 본다.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { installFakePage } from './fake-page.js';
import {
  HOST_ORIGIN,
  KEY_REMAP_SOURCE,
  SHIM_SOURCE,
  SHORTCUT_SOURCE,
  createViewer,
  deferred,
  disposeViewers,
  flushMicrotasks,
} from './harness.js';

const SWAP_KEY = 'tailremote.swapCtrlCmd';
const STATUS_RETRY_MS = 2000;
const CAPS_BIT = 16;
const WINDOWS_UA =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0';
const UNAUTHORIZED = Symbol('401');

const CAPS = { code: 'CapsLock', key: 'CapsLock' };
const HANGUL = { code: 'Lang1', key: 'HangulMode' };
const HANGUL_ON_RIGHT_ALT = { code: 'AltRight', key: 'HangulMode' };

/** Mac 이 받아야 하는 것: Control+Space 한 번. 페이지가 Ctrl 과 Cmd 를 바꾸든 아니든 같아야 한다. */
const CONTROL_SPACE = [
  { type: 'key', action: 'down', code: 'ControlLeft', modifiers: 2 },
  { type: 'key', action: 'down', code: 'Space', modifiers: 2 },
  { type: 'key', action: 'up', code: 'Space', modifiers: 2 },
  { type: 'key', action: 'up', code: 'ControlLeft', modifiers: 0 },
];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  disposeViewers();
});

/** jsdom 은 테스트를 돌리는 컴퓨터의 OS 를 알린다. WebView2 처럼 Windows 로 보이게 한다. */
function asWindows(window) {
  Object.defineProperty(window.navigator, 'platform', { configurable: true, get: () => 'Win32' });
  Object.defineProperty(window.navigator, 'userAgent', { configurable: true, get: () => WINDOWS_UA });
}

function statusResponse(answer) {
  if (answer === UNAUTHORIZED) {
    return { ok: false, status: 401, json: () => Promise.resolve({ authRequired: true }) };
  }
  return { ok: true, status: 200, json: () => Promise.resolve(answer) };
}

/** 호스트의 `/api/status` 를 흉내 낸다. answers 를 차례로 돌려주고, 마지막 것은 되풀이한다. */
function fakeStatus(window, answers) {
  const queue = [...answers];
  const fetch = vi.fn(() => {
    const answer = queue.length > 1 ? queue.shift() : queue[0];
    if (answer instanceof Error) return Promise.reject(answer);
    if (typeof answer === 'function') return answer();
    return Promise.resolve(statusResponse(answer));
  });
  window.fetch = fetch;
  return fetch;
}

/**
 * 셸이 Windows 에서 넣는 순서대로(본체, key-remap) 실행한 다음 원본의 스크립트(가짜 페이지)를 돌린다.
 * `host` 는 호스트의 OS 다. `status` 를 주면 `/api/status` 의 답을 그것으로 바꾼다.
 */
async function remapViewer(options = {}) {
  const { host = 'macos', swapSetting = true, status, page = {}, setup, features, remap = true } = options;
  let fetch;
  const viewer = createViewer({
    features,
    config: { platform: 'windows', engine: 'chromium', keys: { swapCtrlCmd: swapSetting } },
    setup: (window) => {
      asWindows(window);
      fetch = fakeStatus(window, status ?? [{ platform: host }]);
      if (setup) setup(window);
    },
  });
  viewer.load();
  if (remap) viewer.loadKeyRemap();
  const fakePage = installFakePage(viewer.window, { hostPlatform: host, ...page });
  await flushMicrotasks();
  return { ...viewer, page: fakePage, fetch };
}

/** 사용자가 누른 키처럼 보낸다. 기본 동작이 막혔으면 false 를 돌려준다. */
function press(viewer, type, init, target = viewer.byId('stage')) {
  const event = new viewer.window.KeyboardEvent(type, { bubbles: true, cancelable: true, composed: true, ...init });
  return target.dispatchEvent(event);
}

function tap(viewer, init, target) {
  return [press(viewer, 'keydown', init, target), press(viewer, 'keyup', init, target)];
}

/** key-remap.js 를 넣지 않았을 때(지금까지의 동작) 같은 키가 원격으로 보내는 것. */
async function framesWithoutRemap(options, act) {
  const viewer = await remapViewer({ ...options, remap: false });
  act(viewer);
  return viewer.page.frames;
}

describe('Caps Lock while the remote computer is a Mac', () => {
  test('sends one Control+Space tap and never the Caps Lock key itself', async () => {
    const viewer = await remapViewer({ swapSetting: false });

    const allowed = tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(allowed).toEqual([false, false]);
  });

  test.each([
    ['the page swaps Ctrl and Cmd (the swap setting is on)', { swapSetting: true }, true],
    ['the page does not swap (the swap setting is off)', { swapSetting: false }, false],
    ['the page is older than 2.3.0 and has no swap at all', { swapSetting: true, page: { hasSwap: false } }, false],
    ['the page is a touch viewer, which never swaps', { swapSetting: true, page: { touchViewer: true } }, false],
  ])('sends the same Control+Space when %s', async (_name, options, swapping) => {
    const viewer = await remapViewer(options);
    expect(viewer.page.isSwapping()).toBe(swapping);

    tap(viewer, CAPS);

    // 짐작이 틀리면 Mac 에는 Command+Space(Spotlight)가 간다.
    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('follows the page when the user flips its own swap toggle, in both directions', async () => {
    const viewer = await remapViewer({ swapSetting: true });

    viewer.page.setSwapCtrlCmd(false);
    tap(viewer, CAPS);
    viewer.page.setSwapCtrlCmd(true);
    tap(viewer, CAPS);
    viewer.page.setSwapCtrlCmd(false);
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual([...CONTROL_SPACE, ...CONTROL_SPACE, ...CONTROL_SPACE]);
  });

  test('follows what this page holds in memory, not what another window stored since', async () => {
    let rawSetItem;
    const viewer = await remapViewer({
      swapSetting: true,
      setup: (window) => {
        rawSetItem = window.Storage.prototype.setItem;
      },
    });

    // 같은 호스트의 다른 창이 패널에서 껐다. 이 문서의 원본은 저장소를 다시 읽지 않는다.
    rawSetItem.call(viewer.window.localStorage, SWAP_KEY, '0');
    expect(viewer.page.isSwapping()).toBe(true);
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('follows a toggle whose write to storage failed', async () => {
    let isFailing = false;
    const viewer = await remapViewer({
      swapSetting: false,
      setup: (window) => {
        const setItem = window.Storage.prototype.setItem;
        window.Storage.prototype.setItem = function setItemOrFail(...args) {
          if (isFailing) throw new Error('QuotaExceededError');
          return setItem.apply(this, args);
        };
      },
    });

    isFailing = true;
    viewer.page.setSwapCtrlCmd(true);
    expect(viewer.page.isSwapping()).toBe(true);
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('is not confused by the same key in sessionStorage', async () => {
    const viewer = await remapViewer({ swapSetting: false });

    viewer.window.sessionStorage.setItem(SWAP_KEY, '1');
    viewer.window.sessionStorage.getItem(SWAP_KEY);
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('a held Caps Lock switches once, and its repeats and release stay off the wire', async () => {
    const viewer = await remapViewer();

    const allowed = [
      press(viewer, 'keydown', CAPS),
      press(viewer, 'keydown', { ...CAPS, repeat: true }),
      press(viewer, 'keydown', { ...CAPS, repeat: true }),
      press(viewer, 'keyup', CAPS),
    ];

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(allowed).toEqual([false, false, false, false]);
  });

  test('leaves nothing pressed on the remote, whatever else is held', async () => {
    const viewer = await remapViewer();

    press(viewer, 'keydown', { code: 'KeyA', key: 'a' });
    tap(viewer, CAPS);

    // 누르고 있는 A 만 남는다. Control 과 Space 는 한 번에 눌렀다 뗐다.
    expect([...viewer.page.wireHeld]).toEqual(['KeyA']);
    expect(viewer.page.frames.slice(1)).toEqual(CONTROL_SPACE);
    press(viewer, 'keyup', { code: 'KeyA', key: 'a' });
    expect(viewer.page.wireHeld.size).toBe(0);
    expect(viewer.page.held.size).toBe(0);
  });

  test('a Caps Lock whose release never came switches again on the next press', async () => {
    const viewer = await remapViewer();

    // 누른 채 다른 창으로 갔다. keyup 은 이 문서에 오지 않았다.
    press(viewer, 'keydown', CAPS);
    viewer.window.dispatchEvent(new viewer.window.Event('blur'));
    expect(viewer.page.wireHeld.size).toBe(0);
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual([...CONTROL_SPACE, ...CONTROL_SPACE]);
  });

  test('a held Caps Lock first pressed outside the remote screen never reaches the Mac', async () => {
    const viewer = await remapViewer();

    // 다른 입력란에서 누른 채 원격 화면으로 포커스가 옮겨 왔다. 되풀이와 뗌은 원격 화면에 도착한다.
    const first = press(viewer, 'keydown', CAPS, viewer.byId('otherField'));
    const repeats = [
      press(viewer, 'keydown', { ...CAPS, repeat: true }),
      press(viewer, 'keydown', { ...CAPS, repeat: true }),
    ];
    press(viewer, 'keyup', CAPS);

    // 처음 누름은 그 입력란의 것이라 건드리지 않는다. 되풀이를 넘기면 원본이 Caps Lock 을 누른 것으로 보낸다.
    expect(first).toBe(true);
    expect(repeats).toEqual([false, false]);
    expect(viewer.page.frames).toEqual([]);
    expect(viewer.page.wireHeld.size).toBe(0);
  });

  test.each([
    ['Shift', { shiftKey: true }],
    ['Ctrl', { ctrlKey: true }],
    ['Alt', { altKey: true }],
    ['the Windows key', { metaKey: true }],
  ])('with %s held it is swallowed and sends nothing', async (_name, modifiers) => {
    const viewer = await remapViewer();

    const allowed = tap(viewer, { ...CAPS, ...modifiers });

    expect(viewer.page.frames).toEqual([]);
    expect(allowed).toEqual([false, false]);
  });

  test('works when nothing has the focus, where the page would also send keys to the remote', async () => {
    const viewer = await remapViewer();

    const allowed = tap(viewer, CAPS, viewer.document.body);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(allowed).toEqual([false, false]);
  });

  test.each([
    ['the token field', 'authToken'],
    ['a field outside the remote screen', 'otherField'],
  ])('is left alone in %s', async (_name, id) => {
    const viewer = await remapViewer();

    const allowed = tap(viewer, CAPS, viewer.byId(id));

    expect(viewer.page.frames).toEqual([]);
    expect(allowed).toEqual([true, true]);
  });
});

describe('the Han/Eng key while the remote computer is a Mac', () => {
  test.each([
    ['a key of its own (Lang1)', HANGUL],
    ['the right Alt key of a 101-key keyboard', HANGUL_ON_RIGHT_ALT],
    // 그 키가 Alt 로도 알려지는 자판이어도 그 키 자신은 「같이 누른 수식 키」가 아니다.
    ['a right Alt key that also reports Alt', { ...HANGUL_ON_RIGHT_ALT, altKey: true }],
    ['a key the engine could not name', { code: '', key: 'HangulMode' }],
  ])('sends the same Control+Space from %s', async (_name, init) => {
    const viewer = await remapViewer();

    const allowed = tap(viewer, init);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(allowed).toEqual([false, false]);
  });

  test('a release that arrives under another name sends nothing either', async () => {
    const viewer = await remapViewer();

    press(viewer, 'keydown', HANGUL_ON_RIGHT_ALT);
    // 엔진이 뗌을 다른 모습으로 알리는 일이 있다(원본의 hangulDegradedKeys).
    press(viewer, 'keyup', { code: '', key: 'Process', keyCode: 229 });
    press(viewer, 'keyup', { code: 'AltRight', key: 'Alt', keyCode: 18 });

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(viewer.page.wireHeld.size).toBe(0);
  });

  test('other keys of that kind go to the remote as before', async () => {
    const act = (viewer) => {
      tap(viewer, { code: 'Lang2', key: 'HanjaMode' });
      tap(viewer, { code: 'AltRight', key: 'Alt', altKey: true });
      tap(viewer, { code: 'Lang1', key: 'KanaMode' });
    };
    const viewer = await remapViewer();

    act(viewer);

    expect(viewer.page.frames).toEqual(await framesWithoutRemap({}, act));
    expect(viewer.page.frames).toHaveLength(6);
  });
});

describe('the local Caps Lock state', () => {
  const typeWithCapsLockOn = (viewer) => {
    const { window } = viewer;
    const stage = viewer.byId('stage');
    tap(viewer, { code: 'KeyA', key: 'A', modifierCapsLock: true });
    stage.dispatchEvent(new window.MouseEvent('mousedown', { bubbles: true, modifierCapsLock: true }));
    stage.dispatchEvent(new window.WheelEvent('wheel', { bubbles: true, modifierCapsLock: true }));
  };

  test('is never sent to a Mac, on key, pointer or wheel input', async () => {
    const viewer = await remapViewer();

    typeWithCapsLockOn(viewer);

    expect(viewer.page.frames.map((frame) => frame.modifiers & CAPS_BIT)).toEqual([0, 0, 0, 0]);
    expect(viewer.page.frames.map((frame) => frame.type)).toEqual(['key', 'key', 'pointer', 'wheel']);
  });

  test.each(['windows', 'linux'])('is sent to a %s host as before', async (host) => {
    const viewer = await remapViewer({ host });

    typeWithCapsLockOn(viewer);

    expect(viewer.page.frames.map((frame) => frame.modifiers & CAPS_BIT)).toEqual([16, 16, 16, 16]);
    expect(viewer.page.frames).toEqual(await framesWithoutRemap({ host }, typeWithCapsLockOn));
  });

  test('every other modifier state is answered by the engine', async () => {
    const viewer = await remapViewer();
    const { window } = viewer;
    const key = new window.KeyboardEvent('keydown', {
      shiftKey: true,
      modifierAltGraph: true,
      modifierNumLock: true,
      modifierCapsLock: true,
    });
    const mouse = new window.MouseEvent('mousedown', { ctrlKey: true, modifierCapsLock: true });

    expect(key.getModifierState('CapsLock')).toBe(false);
    expect(mouse.getModifierState('CapsLock')).toBe(false);
    // 전체 화면 단축키는 AltGraph 로 AltGr 을 가려낸다.
    expect(key.getModifierState('AltGraph')).toBe(true);
    expect(key.getModifierState('Shift')).toBe(true);
    expect(key.getModifierState('NumLock')).toBe(true);
    expect(key.getModifierState('Control')).toBe(false);
    expect(mouse.getModifierState('Control')).toBe(true);
  });

  test('a Caps Lock state the shell injects on purpose still reaches the page', async () => {
    const viewer = await remapViewer();

    viewer.window.__tailpilot.key('KeyA', true, CAPS_BIT);
    viewer.window.__tailpilot.key('KeyA', false, CAPS_BIT);

    expect(viewer.page.frames.map((frame) => frame.modifiers)).toEqual([16, 16]);
  });
});

describe('until the script knows the remote computer is a Mac', () => {
  const capsLockOnAndTyping = (viewer) => {
    tap(viewer, { ...CAPS, modifierCapsLock: true });
    tap(viewer, HANGUL);
    tap(viewer, { code: 'KeyA', key: 'A', modifierCapsLock: true });
  };

  test.each(['windows', 'linux'])('a %s host gets every key exactly as before', async (host) => {
    const viewer = await remapViewer({ host });

    const allowed = tap(viewer, CAPS);
    capsLockOnAndTyping(viewer);

    expect(allowed).toEqual([false, false]);
    expect(viewer.page.frames).toEqual(
      await framesWithoutRemap({ host }, (plain) => {
        tap(plain, CAPS);
        capsLockOnAndTyping(plain);
      }),
    );
    expect(viewer.page.frames.some((frame) => frame.code === 'Space')).toBe(false);
  });

  test('keys pressed before the host has answered go out exactly as before', async () => {
    const answer = deferred();
    const viewer = await remapViewer({ status: [() => answer.promise] });

    capsLockOnAndTyping(viewer);
    const before = [...viewer.page.frames];
    answer.resolve(statusResponse({ platform: 'macos' }));
    await flushMicrotasks();
    viewer.page.frames.length = 0;
    tap(viewer, CAPS);

    expect(before).toEqual(await framesWithoutRemap({}, capsLockOnAndTyping));
    expect(before.map((frame) => frame.code)).toContain('CapsLock');
    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('a Caps Lock that went to the remote before the answer is also released there', async () => {
    const answer = deferred();
    const viewer = await remapViewer({ status: [() => answer.promise] });

    press(viewer, 'keydown', CAPS);
    answer.resolve(statusResponse({ platform: 'macos' }));
    await flushMicrotasks();
    press(viewer, 'keyup', CAPS);

    // 누름은 이미 원격으로 갔다. 뗌을 삼키면 원격에 Caps Lock 이 눌린 채로 남는다.
    expect(viewer.page.frames.map((frame) => `${frame.action}:${frame.code}`)).toEqual(['down:CapsLock', 'up:CapsLock']);
    expect(viewer.page.wireHeld.size).toBe(0);
  });

  test('that Caps Lock stops repeating once the answer is in, and is still released there', async () => {
    const answer = deferred();
    const viewer = await remapViewer({ status: [() => answer.promise] });

    press(viewer, 'keydown', CAPS);
    answer.resolve(statusResponse({ platform: 'macos' }));
    await flushMicrotasks();
    press(viewer, 'keydown', { ...CAPS, repeat: true });
    press(viewer, 'keydown', { ...CAPS, repeat: true });
    press(viewer, 'keyup', CAPS);

    // 되풀이를 삼켜도 적어 두지 않으므로 뗌은 원본으로 간다.
    expect(viewer.page.frames.map((frame) => `${frame.action}:${frame.code}`)).toEqual(['down:CapsLock', 'up:CapsLock']);
    expect(viewer.page.wireHeld.size).toBe(0);
  });

  test('asks the host once at document start, with the request the page itself makes', async () => {
    const viewer = await remapViewer();

    tap(viewer, CAPS);
    tap(viewer, { code: 'KeyA', key: 'a' });
    await vi.advanceTimersByTimeAsync(STATUS_RETRY_MS * 3);

    expect(viewer.fetch).toHaveBeenCalledTimes(1);
    expect(viewer.fetch).toHaveBeenCalledWith('/api/status', { cache: 'no-store' });
  });

  test('asks again after a refused answer, only when the remote screen is used and at most every two seconds', async () => {
    // LAN 모드: 토큰을 넣기 전에는 401 이다.
    const viewer = await remapViewer({ status: [UNAUTHORIZED, UNAUTHORIZED, { platform: 'macos' }] });
    const typeLetter = (target) => press(viewer, 'keydown', { code: 'KeyA', key: 'a' }, target);
    expect(viewer.fetch).toHaveBeenCalledTimes(1);

    // 토큰 입력란에 치는 글자는 묻게 하지 않는다. 방금 물었으면 원격 화면의 키도 묻게 하지 않는다.
    await vi.advanceTimersByTimeAsync(STATUS_RETRY_MS);
    typeLetter(viewer.byId('authToken'));
    expect(viewer.fetch).toHaveBeenCalledTimes(1);
    typeLetter();
    typeLetter();
    await flushMicrotasks();
    expect(viewer.fetch).toHaveBeenCalledTimes(2);
    typeLetter();
    await vi.advanceTimersByTimeAsync(STATUS_RETRY_MS - 1);
    typeLetter();
    expect(viewer.fetch).toHaveBeenCalledTimes(2);

    await vi.advanceTimersByTimeAsync(1);
    viewer.byId('stage').dispatchEvent(new viewer.window.MouseEvent('mousedown', { bubbles: true }));
    await flushMicrotasks();
    expect(viewer.fetch).toHaveBeenCalledTimes(3);
    viewer.page.frames.length = 0;
    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    // 알고 나면 더 묻지 않는다.
    await vi.advanceTimersByTimeAsync(STATUS_RETRY_MS * 2);
    typeLetter();
    expect(viewer.fetch).toHaveBeenCalledTimes(3);
  });

  test.each([
    ['a request that fails', [new Error('network down')]],
    ['a fetch that throws', [() => { throw new Error('blocked'); }]],
    ['an answer that is not JSON', [() => Promise.resolve({ ok: true, json: () => Promise.reject(new Error('bad json')) })]],
    ['an answer without a platform', [{ name: 'desk' }]],
    ['a platform that is not text', [{ platform: 42 }]],
    ['an empty answer', [null]],
  ])('%s leaves every key as before and throws nothing', async (_name, status) => {
    const viewer = await remapViewer({ status });

    expect(() => capsLockOnAndTyping(viewer)).not.toThrow();
    await flushMicrotasks();

    expect(viewer.page.frames).toEqual(await framesWithoutRemap({}, capsLockOnAndTyping));
  });

  test('a page without fetch leaves every key as before', async () => {
    const viewer = await remapViewer({ setup: (window) => delete window.fetch });

    capsLockOnAndTyping(viewer);

    expect(viewer.page.frames).toEqual(await framesWithoutRemap({}, capsLockOnAndTyping));
  });
});

describe('next to the other scripts', () => {
  test('keys the shell injects are not taken, even a Caps Lock', async () => {
    const viewer = await remapViewer();

    viewer.window.__tailpilot.key('CapsLock', true, 0);
    viewer.window.__tailpilot.key('CapsLock', false, 0);

    expect(viewer.page.frames.map((frame) => `${frame.action}:${frame.code}`)).toEqual(['down:CapsLock', 'up:CapsLock']);
  });

  test.each([
    ['Control when the page does not swap', false, 'ControlLeft', { ctrlKey: true, metaKey: false }],
    // 원본이 Meta 를 Control 로 바꿔 보낸다. Control 로 넣으면 Mac 에는 Command+Space 가 간다.
    ['Meta when the page swaps', true, 'MetaLeft', { ctrlKey: false, metaKey: true }],
  ])('puts in %s, marked as injected while it is dispatched', async (_name, swapSetting, modifier, flags) => {
    const viewer = await remapViewer({ swapSetting });
    const seen = [];
    for (const type of ['keydown', 'keyup']) {
      viewer.byId('stage').addEventListener(type, (event) => {
        const { code, ctrlKey, metaKey } = event;
        seen.push({ type, code, ctrlKey, metaKey, injecting: viewer.window.__tailpilot.injecting });
      });
    }

    tap(viewer, CAPS);

    expect(seen).toEqual([
      { type: 'keydown', code: modifier, ...flags, injecting: true },
      { type: 'keydown', code: 'Space', ...flags, injecting: true },
      { type: 'keyup', code: 'Space', ...flags, injecting: true },
      // 수식 키를 뗀 이벤트에는 그 수식이 남지 않는다(브라우저가 내는 것과 같다). Caps Lock 자신의 뗌은 오지 않는다.
      { type: 'keyup', code: modifier, ctrlKey: false, metaKey: false, injecting: true },
    ]);
    expect(viewer.window.__tailpilot.injecting).toBe(false);
    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
  });

  test('runs when the shell joins the scripts into one, in its order', async () => {
    // 셸은 설정, 본체, key-remap.js, 전체 화면 단축키를 줄바꿈으로 이어 스크립트 하나로 넣는다(src-tauri/src/shim.rs).
    const viewer = createViewer({
      features: { fullscreen: true },
      config: { platform: 'windows', engine: 'chromium', keys: { swapCtrlCmd: true } },
      setup: (window) => {
        asWindows(window);
        fakeStatus(window, [{ platform: 'macos' }]);
      },
    });
    viewer.window.eval([SHIM_SOURCE, KEY_REMAP_SOURCE, SHORTCUT_SOURCE].join('\n'));
    const page = installFakePage(viewer.window, { hostPlatform: 'macos' });
    await flushMicrotasks();

    tap(viewer, CAPS);
    tap(viewer, { code: 'Enter', key: 'Enter', ctrlKey: true, altKey: true });
    await flushMicrotasks();

    // 한 스크립트가 앞의 것에 잘못 이어 붙으면(끝의 세미콜론이 빠진 경우 등) 뒤의 스크립트가 돌지 않는다.
    expect(page.frames).toEqual(CONTROL_SPACE);
    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }]);
  });

  test('the fullscreen chord and the input-source key do not see each other', async () => {
    const viewer = await remapViewer({ features: { fullscreen: true } });
    viewer.loadShortcut();

    tap(viewer, CAPS);
    await flushMicrotasks();
    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([]);
    tap(viewer, { code: 'Enter', key: 'Enter', ctrlKey: true, altKey: true, modifierCapsLock: true });
    tap(viewer, { code: 'Enter', key: 'Enter', ctrlKey: true, altKey: true, modifierAltGraph: true });
    await flushMicrotasks();

    // Caps Lock 은 화면을 바꾸지 않고, 단축키는 원격으로 아무것도 보내지 않는다.
    // AltGr 로 누른 Enter 는 단축키가 아니라서 원격으로 간다(AltGraph 상태를 그대로 읽을 수 있어야 한다).
    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }]);
    expect(viewer.page.frames.slice(0, 4)).toEqual(CONTROL_SPACE);
    expect(viewer.page.frames.slice(4).map((frame) => `${frame.action}:${frame.code}`)).toEqual(['down:Enter', 'up:Enter']);
  });

  test('adds no elements to the page', async () => {
    const before = (await remapViewer({ remap: false })).document.documentElement.outerHTML;
    const viewer = await remapViewer();

    tap(viewer, CAPS);

    expect(viewer.document.documentElement.outerHTML).toBe(before);
  });
});

describe('where the key script does nothing', () => {
  test('a document the main shim did not accept is left untouched', async () => {
    const viewer = createViewer({
      url: 'https://other.tail1234.ts.net:7443/',
      config: { origin: HOST_ORIGIN, platform: 'windows', engine: 'chromium' },
      setup: (window) => {
        asWindows(window);
        fakeStatus(window, [{ platform: 'macos' }]);
      },
    });
    const { window } = viewer;
    const before = {
      getItem: window.Storage.prototype.getItem,
      setItem: window.Storage.prototype.setItem,
      keyState: window.KeyboardEvent.prototype.getModifierState,
      mouseState: window.MouseEvent.prototype.getModifierState,
    };
    viewer.load();
    viewer.loadKeyRemap();
    const page = installFakePage(window, { hostPlatform: 'macos' });
    await flushMicrotasks();

    const allowed = tap(viewer, CAPS);

    expect(window.__tailpilot).toBeUndefined();
    expect(window.fetch).not.toHaveBeenCalled();
    expect(page.frames.map((frame) => frame.code)).toEqual(['CapsLock', 'CapsLock']);
    expect(allowed).toEqual([false, false]);
    expect(window.Storage.prototype.getItem).toBe(before.getItem);
    expect(window.Storage.prototype.setItem).toBe(before.setItem);
    expect(window.KeyboardEvent.prototype.getModifierState).toBe(before.keyState);
    expect(window.MouseEvent.prototype.getModifierState).toBe(before.mouseState);
  });

  test('running twice in one document does not switch twice', async () => {
    const viewer = await remapViewer();
    viewer.loadKeyRemap();
    await flushMicrotasks();

    tap(viewer, CAPS);

    expect(viewer.page.frames).toEqual(CONTROL_SPACE);
    expect(viewer.fetch).toHaveBeenCalledTimes(1);
  });

  test.each([
    [
      'localStorage that throws when read',
      (window) =>
        Object.defineProperty(window, 'localStorage', {
          configurable: true,
          get() {
            throw new Error('SecurityError');
          },
        }),
    ],
    [
      'no localStorage at all',
      (window) => Object.defineProperty(window, 'localStorage', { configurable: true, get: () => undefined }),
    ],
    [
      'a localStorage without getItem and setItem',
      (window) => Object.defineProperty(window, 'localStorage', { configurable: true, get: () => ({}) }),
    ],
  ])('with %s it cannot follow the page, so every key goes out as before', async (_name, setup) => {
    const act = (viewer) => {
      tap(viewer, { ...CAPS, modifierCapsLock: true });
      tap(viewer, HANGUL);
    };
    const viewer = await remapViewer({ setup });

    act(viewer);

    expect(viewer.page.frames).toEqual(await framesWithoutRemap({ setup }, act));
    expect(viewer.page.frames.map((frame) => frame.code)).toContain('CapsLock');
    expect(viewer.fetch).not.toHaveBeenCalled();
  });

  test('loads without throwing when the page has no remote screen yet', async () => {
    const viewer = createViewer({
      html: '<!doctype html><html><head></head><body></body></html>',
      config: { platform: 'windows', engine: 'chromium' },
      setup: (window) => {
        asWindows(window);
        fakeStatus(window, [{ platform: 'macos' }]);
      },
    });
    viewer.load();

    expect(() => viewer.loadKeyRemap()).not.toThrow();
    await flushMicrotasks();
    const allowed = tap(viewer, CAPS, viewer.document.body);

    // 보낼 곳(#stage)이 없으면 삼키지도 않는다.
    expect(allowed).toEqual([true, true]);
  });
});

describe('key script source constraints', () => {
  test('is one classic script without module syntax', () => {
    expect(() => new Function(KEY_REMAP_SOURCE)).not.toThrow();
    expect(KEY_REMAP_SOURCE).not.toMatch(/^\s*(import|export)\s/m);
    expect(KEY_REMAP_SOURCE).toMatch(/^\(function /m);
  });

  test('leaves no console.log and avoids features newer than ES2020', () => {
    expect(KEY_REMAP_SOURCE).not.toMatch(/console\.(log|info|warn|error)\b/);
    expect(KEY_REMAP_SOURCE).not.toMatch(/\?\?=|\|\|=|&&=/);
    expect(KEY_REMAP_SOURCE).not.toMatch(/\.replaceAll\(|\.at\(|Object\.hasOwn\(|Promise\.any\(|structuredClone\(/);
  });

  test('sends keys only through the public window.__tailpilot.key', () => {
    // 키 이벤트를 스스로 만들거나, 네이티브 다리나 데이터 채널에 손대지 않는다.
    expect(KEY_REMAP_SOURCE).not.toMatch(/dispatchEvent|KeyboardEvent\(|__TAURI_INTERNALS__|RTCDataChannel|RTCPeerConnection/);
    expect(KEY_REMAP_SOURCE).toMatch(/\.key\(/);
  });

  test('creates no elements and no style', () => {
    expect(KEY_REMAP_SOURCE).not.toMatch(/createElement|appendChild|insertAdjacent|innerHTML|adoptedStyleSheets|\.style\b/);
  });

  test('uses only the upstream names the contract lists for it', () => {
    // upstream/contract.json 의 viewer.keys.* 와 viewer.domIds.stage 가 지켜보는 값이다.
    for (const literal of ["'stage'", "'/api/status'", "'macos'", "'tailremote.swapCtrlCmd'", "'touch-mode'"]) {
      expect(KEY_REMAP_SOURCE, literal).toContain(literal);
    }
    for (const id of ['connection', 'authForm', 'softKeyboard', 'screen', 'viewer', 'toolbar', 'panel']) {
      expect(KEY_REMAP_SOURCE).not.toMatch(new RegExp(`['"\`#]${id}['"\`]`));
    }
  });
});
