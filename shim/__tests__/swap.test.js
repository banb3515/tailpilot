// Ctrl 과 Cmd 맞바꾸기 설정. 본체가 원본의 저장 값(localStorage)을 문서가 시작될 때 적어 둔다.
import { afterEach, describe, expect, test } from 'vitest';
import { HOST_ORIGIN, SHIM_SOURCE, createViewer, disposeViewers } from './harness.js';

// 원본이 시작할 때 한 번 읽는 값(upstream/contract.json 의 viewer.keys.swapPreference).
const SWAP_KEY = 'tailremote.swapCtrlCmd';

afterEach(() => {
  disposeViewers();
});

function viewerWithKeys(keys, options = {}) {
  return createViewer({ ...options, config: { keys, ...(options.config ?? {}) } });
}

describe('swap setting', () => {
  test.each([
    [true, '1'],
    [false, '0'],
  ])('writes the setting %j as %j before any page script can read it', (swapCtrlCmd, stored) => {
    const viewer = viewerWithKeys({ swapCtrlCmd });

    viewer.load();
    // 원본(app.js)이 시작할 때 하는 읽기와 같다. shim 은 그보다 먼저 돈다.
    const readByPage = viewer.window.eval(`localStorage.getItem('${SWAP_KEY}')`);

    expect(readByPage).toBe(stored);
  });

  test('replaces what an earlier window or the page left behind, in both directions', () => {
    const on = viewerWithKeys({ swapCtrlCmd: true }, { setup: (window) => window.localStorage.setItem(SWAP_KEY, '0') });
    const off = viewerWithKeys({ swapCtrlCmd: false }, { setup: (window) => window.localStorage.setItem(SWAP_KEY, '1') });

    on.load();
    off.load();

    expect(on.window.localStorage.getItem(SWAP_KEY)).toBe('1');
    expect(off.window.localStorage.getItem(SWAP_KEY)).toBe('0');
  });

  test('is the first thing the shim does and touches no other stored value', () => {
    const order = [];
    const viewer = viewerWithKeys(
      { swapCtrlCmd: true },
      {
        setup: (window) => {
          window.localStorage.setItem('tailremote.clientId', 'client-1234');
          const setItem = window.Storage.prototype.setItem;
          window.Storage.prototype.setItem = function recordingSetItem(key, value) {
            order.push({ key, value, apiExisted: window.__tailpilot !== undefined });
            return setItem.call(this, key, value);
          };
        },
      },
    );

    viewer.load();

    expect(order).toEqual([{ key: SWAP_KEY, value: '1', apiExisted: false }]);
    expect(viewer.window.localStorage.getItem('tailremote.clientId')).toBe('client-1234');
    expect(viewer.window.localStorage.length).toBe(2);
  });

  test('a change the user makes in the page afterwards is kept for the life of that document', () => {
    const viewer = viewerWithKeys({ swapCtrlCmd: true });
    viewer.load();

    // 원본 패널의 「Ctrl / Cmd 바꾸기」를 끈 것과 같다.
    viewer.window.localStorage.setItem(SWAP_KEY, '0');
    viewer.load();

    expect(viewer.window.localStorage.getItem(SWAP_KEY)).toBe('0');
  });
});

describe('where the swap setting is left alone', () => {
  test.each([
    ['no keys at all (the single WebView of a phone)', undefined],
    ['keys that are not an object', 'on'],
    ['keys without the setting', {}],
    ['a setting that is not true or false', { swapCtrlCmd: 'true' }],
    ['a setting that is a number', { swapCtrlCmd: 1 }],
    ['a setting that is null', { swapCtrlCmd: null }],
  ])('%s writes nothing', (_name, keys) => {
    const untouched = viewerWithKeys(keys);
    const kept = viewerWithKeys(keys, { setup: (window) => window.localStorage.setItem(SWAP_KEY, '1') });

    untouched.load();
    kept.load();

    expect(untouched.window.__tailpilot).toBeDefined();
    expect(untouched.window.localStorage.getItem(SWAP_KEY)).toBeNull();
    expect(kept.window.localStorage.getItem(SWAP_KEY)).toBe('1');
  });

  test('a document of another origin is not written to', () => {
    const viewer = viewerWithKeys(
      { swapCtrlCmd: true },
      { url: 'https://other.tail1234.ts.net:7443/', config: { origin: HOST_ORIGIN } },
    );

    viewer.load();

    expect(viewer.window.__tailpilot).toBeUndefined();
    expect(viewer.window.localStorage.getItem(SWAP_KEY)).toBeNull();
  });

  test('a sub-frame is not written to', () => {
    const viewer = viewerWithKeys({ swapCtrlCmd: true }, { html: '<!doctype html><body><iframe></iframe></body>' });
    const frame = viewer.document.querySelector('iframe').contentWindow;
    const writes = [];
    frame.__TAILPILOT_CONFIG__ = { ...viewer.window.__TAILPILOT_CONFIG__, origin: frame.location.origin };
    Object.defineProperty(frame, 'localStorage', {
      configurable: true,
      get: () => ({ setItem: (key, value) => writes.push([key, value]) }),
    });

    expect(() => frame.eval(SHIM_SOURCE)).not.toThrow();

    expect(writes).toEqual([]);
  });
});

describe('storage that cannot be used', () => {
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
      'a write that throws',
      (window) => {
        window.Storage.prototype.setItem = () => {
          throw new Error('QuotaExceededError');
        };
      },
    ],
    [
      'no localStorage at all',
      (window) => Object.defineProperty(window, 'localStorage', { configurable: true, get: () => undefined }),
    ],
  ])('%s does not stop the shim', (_name, setup) => {
    const viewer = viewerWithKeys({ swapCtrlCmd: true }, { setup });

    expect(() => viewer.load()).not.toThrow();

    expect(viewer.window.__tailpilot).toBeDefined();
    expect(viewer.window.__tailpilot.key('KeyA', true, 0)).toBe(true);
  });
});
