// 출처 확인, 중복 실행, 공개 API 모양, 요소가 없을 때의 동작.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  EMPTY_HTML,
  HOST_ORIGIN,
  SHIM_SOURCE,
  VIEWER_HTML,
  createViewer,
  disposeViewers,
  installFakePeer,
  settle,
} from './harness.js';

const ALL_FEATURES = {
  clipboard: true,
  fullscreen: true,
  webkitPatches: true,
  hevcSmoothPatch: true,
  stats: true,
};

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  disposeViewers();
  vi.useRealTimers();
});

describe('origin guard', () => {
  test('does nothing when the document origin differs from config.origin', async () => {
    let OriginalPeer;
    const viewer = createViewer({
      url: 'https://other.tail1234.ts.net:7443/',
      config: { origin: HOST_ORIGIN },
      features: ALL_FEATURES,
      setup: (window) => {
        OriginalPeer = installFakePeer(window);
      },
    });
    const originalSetSelectionRange = viewer.window.HTMLTextAreaElement.prototype.setSelectionRange;

    viewer.load();
    await settle();

    expect(viewer.window.__tailpilot).toBeUndefined();
    expect(viewer.calls).toEqual([]);
    expect(viewer.window.navigator.clipboard).toBeUndefined();
    expect(viewer.window.Element.prototype.requestFullscreen).toBeUndefined();
    expect('fullscreenEnabled' in viewer.document).toBe(false);
    expect(viewer.window.RTCPeerConnection).toBe(OriginalPeer);
    expect(viewer.window.HTMLTextAreaElement.prototype.setSelectionRange).toBe(originalSetSelectionRange);
  });

  test('does nothing and does not throw when the config is missing', async () => {
    const viewer = createViewer({
      setup: (window) => {
        delete window.__TAILPILOT_CONFIG__;
      },
    });

    expect(() => viewer.load()).not.toThrow();
    await settle();

    expect(viewer.window.__tailpilot).toBeUndefined();
    expect(viewer.calls).toEqual([]);
  });

  test.each([
    ['https://desk.tail1234.ts.net/', 'https://desk.tail1234.ts.net:443'],
    ['http://192.168.0.10/', 'http://192.168.0.10:80'],
    ['https://desk.tail1234.ts.net:7443/', 'https://DESK.tail1234.ts.net:7443'],
  ])('treats %s and config.origin %s as the same origin', (url, origin) => {
    const viewer = createViewer({ url, config: { origin } });

    viewer.load();

    expect(viewer.window.__tailpilot).toBeDefined();
  });

  test('does not run inside a sub-frame', () => {
    const viewer = createViewer({ html: '<!doctype html><body><iframe></iframe></body>' });
    const frame = viewer.document.querySelector('iframe').contentWindow;
    frame.__TAILPILOT_CONFIG__ = { ...viewer.window.__TAILPILOT_CONFIG__, origin: frame.location.origin };
    frame.__TAURI_INTERNALS__ = viewer.window.__TAURI_INTERNALS__;

    expect(() => frame.eval(SHIM_SOURCE)).not.toThrow();

    expect(frame.__tailpilot).toBeUndefined();
  });
});

describe('idempotence', () => {
  test('a second evaluation in the same document changes nothing', async () => {
    const viewer = createViewer({
      features: ALL_FEATURES,
      setup: (window) => {
        installFakePeer(window);
      },
    });

    viewer.load();
    const first = {
      api: viewer.window.__tailpilot,
      peer: viewer.window.RTCPeerConnection,
      readText: viewer.window.navigator.clipboard.readText,
      requestFullscreen: viewer.window.Element.prototype.requestFullscreen,
      createOffer: viewer.window.RTCPeerConnection.prototype.createOffer,
      setSelectionRange: viewer.window.HTMLTextAreaElement.prototype.setSelectionRange,
    };
    expect(() => viewer.load()).not.toThrow();
    await settle();

    expect(viewer.window.__tailpilot).toBe(first.api);
    expect(viewer.window.RTCPeerConnection).toBe(first.peer);
    expect(viewer.window.navigator.clipboard.readText).toBe(first.readText);
    expect(viewer.window.Element.prototype.requestFullscreen).toBe(first.requestFullscreen);
    expect(viewer.window.RTCPeerConnection.prototype.createOffer).toBe(first.createOffer);
    expect(viewer.window.HTMLTextAreaElement.prototype.setSelectionRange).toBe(first.setSelectionRange);
    expect(viewer.reports()).toHaveLength(1);
  });
});

describe('public API', () => {
  test('exposes a frozen window.__tailpilot with version, key, exit and the two native-state hooks', () => {
    const viewer = createViewer();

    viewer.load();
    const api = viewer.window.__tailpilot;

    expect(Object.keys(api).sort()).toEqual([
      'exit',
      'injecting',
      'key',
      'onNativeFullscreen',
      'onPictureInPicture',
      'version',
    ]);
    // 셸이 넣는 키를 보내는 동안에만 참이다. 평소에는 거짓이다.
    expect(api.injecting).toBe(false);
    expect(Object.isFrozen(api)).toBe(true);
    expect(typeof api.version).toBe('string');
    expect(api.version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(typeof api.key).toBe('function');
    expect(typeof api.exit).toBe('function');
    expect(typeof api.onNativeFullscreen).toBe('function');
    expect(typeof api.onPictureInPicture).toBe('function');
  });

  test('the page cannot replace window.__tailpilot', () => {
    const viewer = createViewer();

    viewer.load();
    const api = viewer.window.__tailpilot;
    viewer.window.eval('try { window.__tailpilot = null; } catch (error) {}');

    expect(viewer.window.__tailpilot).toBe(api);
  });

  test('adds no elements to the page', async () => {
    const viewer = createViewer({ features: ALL_FEATURES });
    const before = viewer.document.documentElement.outerHTML;

    viewer.load();
    await settle();

    expect(viewer.document.documentElement.outerHTML).toBe(before);
  });
});

describe('missing pieces', () => {
  test('nothing throws when the expected elements are absent', async () => {
    const viewer = createViewer({ html: EMPTY_HTML, features: ALL_FEATURES });

    expect(() => viewer.load()).not.toThrow();
    await settle();
    const api = viewer.window.__tailpilot;

    expect(api.key('KeyA', true, 0)).toBe(false);
    expect(() => api.onNativeFullscreen(true)).not.toThrow();
    expect(() => api.onNativeFullscreen(false)).not.toThrow();
    expect(viewer.lastReport()).toEqual({
      phase: 'connecting',
      title: null,
      codec: null,
      width: null,
      height: null,
      fps: null,
    });
  });

  test('runs before the DOM exists and picks the elements up when they arrive', async () => {
    const viewer = createViewer({ html: EMPTY_HTML, features: ALL_FEATURES });
    viewer.document.documentElement.remove();
    expect(viewer.document.documentElement).toBeNull();

    expect(() => viewer.load()).not.toThrow();
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');

    const parsed = new viewer.window.DOMParser().parseFromString(VIEWER_HTML, 'text/html');
    viewer.document.append(viewer.document.importNode(parsed.documentElement, true));
    viewer.byId('connection').classList.add('failed');
    await settle();

    expect(viewer.lastReport()).toMatchObject({ phase: 'failed', title: 'TailRemote' });
    expect(viewer.window.__tailpilot.key('KeyA', true, 0)).toBe(true);
  });

  test('keeps working without the Tauri bridge', async () => {
    const viewer = createViewer({ bridge: false, features: ALL_FEATURES });

    expect(() => viewer.load()).not.toThrow();
    await settle();
    viewer.byId('connection').classList.add('failed');
    await settle();

    await expect(viewer.window.__tailpilot.exit()).resolves.toBe(false);
    expect(viewer.window.__tailpilot.key('KeyA', true, 0)).toBe(true);
  });

  test('survives a bridge whose invoke throws synchronously', async () => {
    const viewer = createViewer({
      features: ALL_FEATURES,
      setup: (window) => {
        window.__TAURI_INTERNALS__ = {
          invoke() {
            throw new Error('ipc down');
          },
        };
      },
    });

    expect(() => viewer.load()).not.toThrow();
    await settle();

    await expect(viewer.window.__tailpilot.exit()).resolves.toBe(false);
  });

  test('a failing feature does not stop the others', async () => {
    const viewer = createViewer({
      features: ALL_FEATURES,
      setup: (window) => {
        // 클립보드 설치가 실패하도록 navigator.clipboard 를 읽을 때 던지게 한다.
        Object.defineProperty(window.navigator, 'clipboard', {
          configurable: true,
          get() {
            throw new Error('blocked');
          },
        });
      },
    });

    expect(() => viewer.load()).not.toThrow();
    await settle();

    expect(viewer.window.__tailpilot).toBeDefined();
    expect(viewer.document.fullscreenEnabled).toBe(true);
    expect(viewer.lastReport().phase).toBe('connecting');
  });
});

describe('source constraints', () => {
  test('is one classic script without module syntax', () => {
    expect(() => new Function(SHIM_SOURCE)).not.toThrow();
    expect(SHIM_SOURCE).not.toMatch(/^\s*(import|export)\s/m);
    expect(SHIM_SOURCE).toMatch(/^\(function /m);
  });

  test('leaves no console.log and logs only through console.debug', () => {
    expect(SHIM_SOURCE).not.toMatch(/console\.(log|info|warn|error)\b/);
  });

  test('avoids syntax and library features newer than ES2020', () => {
    expect(SHIM_SOURCE).not.toMatch(/\?\?=|\|\|=|&&=/);
    expect(SHIM_SOURCE).not.toMatch(/\.replaceAll\(|\.at\(|Object\.hasOwn\(|Promise\.any\(|structuredClone\(/);
  });

  test('writes debug output only when config.debug is true', async () => {
    const quiet = createViewer({ features: ALL_FEATURES });
    const quietDebug = vi.fn();
    quiet.window.console.debug = quietDebug;
    quiet.load();
    await settle();

    const verbose = createViewer({ features: ALL_FEATURES, config: { debug: true } });
    const verboseDebug = vi.fn();
    verbose.window.console.debug = verboseDebug;
    verbose.load();
    await settle();

    expect(quietDebug).not.toHaveBeenCalled();
    expect(verboseDebug).toHaveBeenCalled();
  });
});
