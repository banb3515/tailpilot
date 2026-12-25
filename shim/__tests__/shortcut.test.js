// 전체 화면 단축키(Ctrl+Alt+Enter)와 그 안내. 셸이 Windows 와 Linux 에서만 본체 뒤에 붙여 넣는 스크립트다.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  HOST_ORIGIN,
  SHORTCUT_SOURCE,
  createViewer,
  disposeViewers,
  flushMicrotasks,
} from './harness.js';

const FULLSCREEN_ON = { fullscreen: true };
const HINT_MS = 4000;
const CTRL = 2;
const ALT = 4;
const CHORD = { code: 'Enter', key: 'Enter', ctrlKey: true, altKey: true };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  disposeViewers();
});

// 셸이 넣는 스크립트 묶음. Windows 에서 설정(inputSourceKey)이 켜져 있으면 본체와 단축키 사이에 key-remap.js 가 든다.
const SCRIPT_SETS = [
  ['shim and shortcut (Linux, or Windows with the input-source key off)', false],
  ['shim, key-remap and shortcut (Windows with the input-source key on)', true],
];

/** 본체, (넣는 경우) key-remap, 단축키 스크립트를 셸이 넣는 순서대로 실행한다. */
function loadInShellOrder(viewer, withKeyRemap) {
  viewer.load();
  if (withKeyRemap) viewer.loadKeyRemap();
  viewer.loadShortcut();
}

/** 사용자가 누른 키처럼 #stage 에 키 이벤트를 보낸다. 기본 동작이 막혔으면 false 를 돌려준다. */
function press(viewer, type, init, target = viewer.byId('stage')) {
  const event = new viewer.window.KeyboardEvent(type, { bubbles: true, cancelable: true, composed: true, ...init });
  return target.dispatchEvent(event);
}

/** 원본이 키를 듣는 자리(#stage, window)에 도착한 키를 적어 둔다. 단축키 스크립트보다 늦게 붙는다. */
function recordPageKeys(viewer) {
  const seen = [];
  const note = (where) => (event) => seen.push(`${where}:${event.type}:${event.code}`);
  for (const type of ['keydown', 'keyup']) {
    viewer.byId('stage').addEventListener(type, note('stage'));
    viewer.window.addEventListener(type, note('window'));
    viewer.window.addEventListener(type, note('capture'), true);
  }
  return seen;
}

function fullscreenRequests(viewer) {
  return viewer.argsFor('viewer_set_fullscreen').map((args) => args.on);
}

/** 안내는 페이지의 어느 요소 안에도 넣지 않고 <html> 바로 아래에 둔다. */
function hintOf(viewer) {
  return Array.from(viewer.document.documentElement.children).find(
    (element) => element !== viewer.document.head && element !== viewer.document.body,
  );
}

async function toggleByChord(viewer) {
  press(viewer, 'keydown', CHORD);
  press(viewer, 'keyup', CHORD);
  await flushMicrotasks();
}

describe.each(SCRIPT_SETS)('%s', (_name, withKeyRemap) => {
  const loadScripts = (viewer) => loadInShellOrder(viewer, withKeyRemap);

  function loadedViewer(options = {}) {
    const viewer = createViewer({ features: FULLSCREEN_ON, ...options });
    loadScripts(viewer);
    return viewer;
  }

  describe('fullscreen chord', () => {
    test('Ctrl+Alt+Enter turns the native window fullscreen and tells the page', async () => {
      const viewer = loadedViewer();

      await toggleByChord(viewer);

      expect(fullscreenRequests(viewer)).toEqual([true]);
      expect(viewer.document.fullscreenElement).toBe(viewer.document.documentElement);
    });

    test('the same chord leaves fullscreen, however it was entered', async () => {
      const viewer = loadedViewer();
      // 설정에 따라 처음부터 전체 화면으로 연 창이다. 셸이 페이지에 알렸다.
      viewer.window.__tailpilot.onNativeFullscreen(true);

      await toggleByChord(viewer);

      expect(fullscreenRequests(viewer)).toEqual([false]);
      expect(viewer.document.fullscreenElement).toBeNull();
    });

    test('the chord is never seen by the page, so it is not sent to the remote computer', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      press(viewer, 'keydown', { code: 'ControlLeft', key: 'Control', ctrlKey: true });
      press(viewer, 'keydown', { code: 'AltLeft', key: 'Alt', ctrlKey: true, altKey: true });
      const downAllowed = press(viewer, 'keydown', CHORD);
      // 수식 키를 먼저 떼도 Enter 의 keyup 은 넘기지 않는다.
      press(viewer, 'keyup', { code: 'AltLeft', key: 'Alt', ctrlKey: true });
      const upAllowed = press(viewer, 'keyup', { code: 'Enter', key: 'Enter', ctrlKey: true });
      await flushMicrotasks();

      expect(seen.filter((entry) => entry.endsWith(':Enter'))).toEqual([]);
      expect(downAllowed).toBe(false);
      expect(upAllowed).toBe(false);
      // 수식 키는 단축키가 될지 알 수 없을 때 이미 지나갔다. 평소대로 원격으로 간다.
      expect(seen).toContain('stage:keydown:ControlLeft');
      expect(seen).toContain('stage:keyup:AltLeft');
    });

    test('the numpad Enter works too', async () => {
      const viewer = loadedViewer();

      press(viewer, 'keydown', { ...CHORD, code: 'NumpadEnter' });
      await flushMicrotasks();

      expect(fullscreenRequests(viewer)).toEqual([true]);
    });

    test('a held chord toggles once and its repeats are swallowed', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      press(viewer, 'keydown', CHORD);
      press(viewer, 'keydown', { ...CHORD, repeat: true });
      press(viewer, 'keydown', { ...CHORD, repeat: true });
      await flushMicrotasks();

      expect(fullscreenRequests(viewer)).toEqual([true]);
      expect(seen).toEqual([]);
    });

    test('repeats of a held chord stay swallowed after a modifier is let go', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      press(viewer, 'keydown', CHORD);
      // Ctrl 을 먼저 뗐고 Enter 는 아직 눌려 있다. 되풀이되는 Enter 는 이제 Alt+Enter 로 온다.
      press(viewer, 'keyup', { code: 'ControlLeft', key: 'Control', altKey: true });
      const repeatAllowed = press(viewer, 'keydown', { code: 'Enter', key: 'Enter', altKey: true, repeat: true });
      // Alt 도 뗐다. 되풀이는 Enter 하나로 온다.
      press(viewer, 'keyup', { code: 'AltLeft', key: 'Alt' });
      const bareRepeatAllowed = press(viewer, 'keydown', { code: 'Enter', key: 'Enter', repeat: true });
      const upAllowed = press(viewer, 'keyup', { code: 'Enter', key: 'Enter' });
      await flushMicrotasks();

      // 넘기면 원격에는 Alt 가 눌린 채로 Enter 가 간다(원격에서 Alt+Enter 가 된다).
      expect(seen.filter((entry) => entry.endsWith(':Enter'))).toEqual([]);
      expect([repeatAllowed, bareRepeatAllowed, upAllowed]).toEqual([false, false, false]);
      expect(fullscreenRequests(viewer)).toEqual([true]);
    });

    test('an Enter that was already down when the modifiers came is left to the page', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      // Enter 를 먼저 눌렀다. 이 누름은 이미 원격으로 갔다.
      press(viewer, 'keydown', { code: 'Enter', key: 'Enter' });
      press(viewer, 'keydown', { code: 'ControlLeft', key: 'Control', ctrlKey: true });
      press(viewer, 'keydown', { code: 'AltLeft', key: 'Alt', ctrlKey: true, altKey: true });
      const repeatAllowed = press(viewer, 'keydown', { ...CHORD, repeat: true });
      const upAllowed = press(viewer, 'keyup', CHORD);
      await flushMicrotasks();

      // 뗌을 삼키면 원격에는 Enter 가 눌린 채로 남는다.
      expect(seen).toContain('stage:keyup:Enter');
      expect([repeatAllowed, upAllowed]).toEqual([true, true]);
      expect(fullscreenRequests(viewer)).toEqual([]);
    });

    test('a chord whose keyup never came does not take the keyup of the next Enter', async () => {
      const viewer = loadedViewer();

      // 단축키를 누른 채 다른 창으로 갔다. Enter 의 keyup 은 이 문서에 오지 않았다.
      press(viewer, 'keydown', CHORD);
      await flushMicrotasks();
      const seen = recordPageKeys(viewer);

      const downAllowed = press(viewer, 'keydown', { code: 'Enter', key: 'Enter' });
      const upAllowed = press(viewer, 'keyup', { code: 'Enter', key: 'Enter' });

      expect([downAllowed, upAllowed]).toEqual([true, true]);
      expect(seen).toContain('stage:keydown:Enter');
      expect(seen).toContain('stage:keyup:Enter');
    });

    test('each Enter key is followed on its own', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      // 숫자판 Enter 를 먼저 눌러 원격으로 보낸 채, 본 자판의 Enter 로 단축키를 눌렀다.
      press(viewer, 'keydown', { code: 'NumpadEnter', key: 'Enter' });
      press(viewer, 'keydown', CHORD);
      const numpadUpAllowed = press(viewer, 'keyup', { ...CHORD, code: 'NumpadEnter' });
      const chordUpAllowed = press(viewer, 'keyup', CHORD);
      await flushMicrotasks();

      expect(numpadUpAllowed).toBe(true);
      expect(chordUpAllowed).toBe(false);
      expect(seen).toContain('stage:keyup:NumpadEnter');
      expect(seen.filter((entry) => entry.endsWith(':Enter'))).toEqual([]);
    });

    test('works wherever the focus is', async () => {
      const viewer = loadedViewer();

      press(viewer, 'keydown', CHORD, viewer.byId('otherField'));
      await flushMicrotasks();
      press(viewer, 'keydown', CHORD, viewer.document.body);
      await flushMicrotasks();

      expect(fullscreenRequests(viewer)).toEqual([true, false]);
    });

    test.each([
      ['Enter alone', { code: 'Enter' }],
      ['Ctrl+Enter', { code: 'Enter', ctrlKey: true }],
      ['Alt+Enter', { code: 'Enter', altKey: true }],
      ['Ctrl+Alt+Shift+Enter', { code: 'Enter', ctrlKey: true, altKey: true, shiftKey: true }],
      ['Ctrl+Alt+Meta+Enter', { code: 'Enter', ctrlKey: true, altKey: true, metaKey: true }],
      ['Ctrl+Alt+A', { code: 'KeyA', ctrlKey: true, altKey: true }],
      ['Ctrl+Alt+End', { code: 'End', ctrlKey: true, altKey: true }],
      // AltGr 은 Windows 에서 Ctrl+Alt 로 온다. 글자를 치다가 누른 Enter 로 화면이 바뀌면 안 된다.
      ['AltGr+Enter', { code: 'Enter', ctrlKey: true, altKey: true, modifierAltGraph: true }],
    ])('%s goes to the page untouched', async (_name, init) => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      const downAllowed = press(viewer, 'keydown', init);
      const upAllowed = press(viewer, 'keyup', init);
      await flushMicrotasks();

      expect(fullscreenRequests(viewer)).toEqual([]);
      expect(downAllowed).toBe(true);
      expect(upAllowed).toBe(true);
      expect(seen).toContain(`stage:keydown:${init.code}`);
      expect(seen).toContain(`stage:keyup:${init.code}`);
    });

    test('keys injected by the shell reach the page even when they spell the chord', async () => {
      const viewer = loadedViewer();
      const seen = recordPageKeys(viewer);

      // 셸이 원격으로 보내려고 넣는 키다. 이 창의 전체 화면을 바꾸면 안 된다.
      viewer.window.__tailpilot.key('Enter', true, CTRL | ALT);
      viewer.window.__tailpilot.key('Enter', false, CTRL | ALT);
      await flushMicrotasks();

      expect(fullscreenRequests(viewer)).toEqual([]);
      expect(seen).toContain('stage:keydown:Enter');
      expect(seen).toContain('stage:keyup:Enter');
      // 넣는 동안만 그렇다. 그 뒤에 사용자가 누른 단축키는 평소대로 듣는다.
      await toggleByChord(viewer);
      expect(fullscreenRequests(viewer)).toEqual([true]);
    });

    test('a refused native call falls back to the page API without throwing', async () => {
      const viewer = loadedViewer({
        handlers: {
          viewer_set_fullscreen: () => {
            throw new Error('refused');
          },
        },
      });

      expect(() => press(viewer, 'keydown', CHORD)).not.toThrow();
      await flushMicrotasks();

      expect(viewer.document.fullscreenElement).toBeNull();
    });
  });

  describe('fullscreen hint', () => {
    test('shows the chord for a few seconds when the window enters fullscreen', async () => {
      const viewer = loadedViewer();
      expect(hintOf(viewer)).toBeUndefined();

      viewer.window.__tailpilot.onNativeFullscreen(true);

      const hint = hintOf(viewer);
      expect(hint.textContent).toBe('Press Ctrl+Alt+Enter to exit full screen');
      await vi.advanceTimersByTimeAsync(HINT_MS - 1);
      expect(hintOf(viewer)).toBe(hint);
      await vi.advanceTimersByTimeAsync(1);
      expect(hintOf(viewer)).toBeUndefined();
      // 사라진 뒤에도 전체 화면은 그대로다.
      expect(viewer.document.fullscreenElement).not.toBeNull();
    });

    test('is shown whichever way fullscreen was entered', async () => {
      const byPage = loadedViewer();
      await byPage.byId('viewer').requestFullscreen();
      expect(hintOf(byPage)).toBeDefined();

      const byChord = loadedViewer();
      await toggleByChord(byChord);
      expect(hintOf(byChord)).toBeDefined();
    });

    test('goes away at once when the window leaves fullscreen', async () => {
      const viewer = loadedViewer();
      viewer.window.__tailpilot.onNativeFullscreen(true);
      expect(hintOf(viewer)).toBeDefined();

      viewer.window.__tailpilot.onNativeFullscreen(false);

      expect(hintOf(viewer)).toBeUndefined();
      // 남은 시계가 나중에 건드릴 것도 없다.
      await vi.advanceTimersByTimeAsync(HINT_MS);
      expect(hintOf(viewer)).toBeUndefined();
    });

    test('entering again starts the few seconds over', async () => {
      const viewer = loadedViewer();
      viewer.window.__tailpilot.onNativeFullscreen(true);
      await vi.advanceTimersByTimeAsync(HINT_MS - 1000);
      viewer.window.__tailpilot.onNativeFullscreen(false);

      viewer.window.__tailpilot.onNativeFullscreen(true);
      await vi.advanceTimersByTimeAsync(HINT_MS - 1);

      expect(hintOf(viewer)).toBeDefined();
    });

    test.each([
      ['ko-KR', 'Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다'],
      ['ko', 'Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다'],
      ['en-US', 'Press Ctrl+Alt+Enter to exit full screen'],
      ['ja-JP', 'Press Ctrl+Alt+Enter to exit full screen'],
      // 언어를 알 수 없으면 첫 화면과 같이 한국어다.
      ['', 'Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다'],
    ])('follows the display language %j', (language, text) => {
      const viewer = loadedViewer({
        setup: (window) => {
          Object.defineProperty(window.navigator, 'language', { configurable: true, get: () => language });
        },
      });

      viewer.window.__tailpilot.onNativeFullscreen(true);

      expect(hintOf(viewer).textContent).toBe(text);
    });

    test('never takes pointer input and stays out of the page layout', () => {
      const viewer = loadedViewer();

      viewer.window.__tailpilot.onNativeFullscreen(true);

      const hint = hintOf(viewer);
      for (const [name, value] of [
        ['pointer-events', 'none'],
        ['position', 'fixed'],
        ['user-select', 'none'],
      ]) {
        expect(hint.style.getPropertyValue(name)).toBe(value);
        // 페이지의 스타일이 이길 수 없어야 한다.
        expect(hint.style.getPropertyPriority(name)).toBe('important');
      }
      // 원본의 요소 안이나 사이에 끼어들지 않는다. 원본은 #stage 의 형제 요소를 세고 고른다.
      expect(hint.parentNode).toBe(viewer.document.documentElement);
      expect(viewer.byId('viewer').contains(hint)).toBe(false);
      expect(viewer.document.body.contains(hint)).toBe(false);
    });

    test('showing and hiding the hint sends no state report', async () => {
      const viewer = loadedViewer();
      await vi.advanceTimersByTimeAsync(300);
      const before = viewer.reports().length;

      viewer.window.__tailpilot.onNativeFullscreen(true);
      await vi.advanceTimersByTimeAsync(HINT_MS + 300);

      expect(viewer.reports().length).toBe(before);
    });
  });

  describe('where the shortcut script does nothing', () => {
    test('a document the main shim did not accept gets no chord and no hint', async () => {
      // 출처가 달라 본체가 돌지 않은 문서(오류 화면, 다른 출처로 넘어간 문서).
      const viewer = createViewer({ features: FULLSCREEN_ON, config: { origin: 'https://other.tail1234.ts.net:7443' } });
      loadScripts(viewer);
      const seen = recordPageKeys(viewer);

      const allowed = press(viewer, 'keydown', CHORD);
      await flushMicrotasks();

      expect(viewer.window.__tailpilot).toBeUndefined();
      expect(allowed).toBe(true);
      expect(seen).toContain('stage:keydown:Enter');
      expect(viewer.calls).toEqual([]);
    });

    test('running twice in one document does not toggle twice', async () => {
      const viewer = loadedViewer();
      if (withKeyRemap) viewer.loadKeyRemap();
      viewer.loadShortcut();

      await toggleByChord(viewer);

      expect(fullscreenRequests(viewer)).toEqual([true]);
      expect(viewer.document.fullscreenElement).not.toBeNull();
    });

    test('loads without throwing when there is no document element yet or no bridge', async () => {
      const viewer = createViewer({ url: `${HOST_ORIGIN}/`, bridge: false, features: FULLSCREEN_ON });

      expect(() => loadScripts(viewer)).not.toThrow();
      expect(() => press(viewer, 'keydown', CHORD)).not.toThrow();
      await flushMicrotasks();
    });
  });
});

describe('shortcut source constraints', () => {
  test('is one classic script without module syntax', () => {
    expect(() => new Function(SHORTCUT_SOURCE)).not.toThrow();
    expect(SHORTCUT_SOURCE).not.toMatch(/^\s*(import|export)\s/m);
    expect(SHORTCUT_SOURCE).toMatch(/^\(function /m);
  });

  test('leaves no console.log and avoids features newer than ES2020', () => {
    expect(SHORTCUT_SOURCE).not.toMatch(/console\.(log|info|warn|error)\b/);
    expect(SHORTCUT_SOURCE).not.toMatch(/\?\?=|\|\|=|&&=/);
    expect(SHORTCUT_SOURCE).not.toMatch(/\.replaceAll\(|\.at\(|Object\.hasOwn\(|Promise\.any\(|structuredClone\(/);
  });

  test('uses none of the upstream page ids', () => {
    // 원본의 값에 기대는 곳은 본체(viewer-shim.js)로 한정한다(upstream/CONTRACT.md).
    for (const id of ['stage', 'connection', 'authForm', 'softKeyboard', 'screen', 'viewer', 'toolbar']) {
      expect(SHORTCUT_SOURCE).not.toMatch(new RegExp(`['"\`#]${id}['"\`]`));
    }
  });
});
