// 출처 확인, http(s) 가 아닌 문서, 문서의 종류, 중복 실행, 공개 API 모양, 요소가 없을 때의 동작.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  EMPTY_HTML,
  HOST_ORIGIN,
  SHIM_SOURCE,
  VIEWER_HTML,
  createViewer,
  disposeViewers,
  finishParsing,
  installFakePeer,
  setContentType,
  setReadyState,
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

describe('protocol guard', () => {
  // 엔진이 스스로 그린 문서(오류 화면 등)의 주소는 http(s) 가 아니고 출처는 "null" 이다. 설정의 출처가 그 값과 같더라도
  // (이 테스트의 설정이 그렇다) 그런 문서에서는 돌지 않는다. 문서가 시작될 때 들어와도 이른 보고를 보내지 않는다.
  const ENGINE_DOCUMENTS = [
    'chrome-error://chromewebdata/',
    'about:blank',
    'file:///Users/tester/index.html',
    'data:text/html,<p>error</p>',
  ];

  test.each(ENGINE_DOCUMENTS)('installs nothing in %s, though config.origin names that very origin', async (url) => {
    let OriginalPeer;
    const viewer = createViewer({
      url,
      features: ALL_FEATURES,
      config: { keys: { swapCtrlCmd: true } },
      setup: (window) => {
        OriginalPeer = installFakePeer(window);
      },
    });
    const originalSetSelectionRange = viewer.window.HTMLTextAreaElement.prototype.setSelectionRange;
    expect(viewer.window.__TAILPILOT_CONFIG__.origin).toBe(viewer.window.location.origin);

    viewer.load();
    await settle();

    expect(viewer.window.__tailpilot).toBeUndefined();
    expect(viewer.calls).toEqual([]);
    expect(viewer.window.Element.prototype.requestFullscreen).toBeUndefined();
    expect('fullscreenEnabled' in viewer.document).toBe(false);
    expect(viewer.window.RTCPeerConnection).toBe(OriginalPeer);
    expect(viewer.window.HTMLTextAreaElement.prototype.setSelectionRange).toBe(originalSetSelectionRange);
  });

  test.each(ENGINE_DOCUMENTS)('sends nothing from %s: no early report, none at DOMContentLoaded, none at pagehide', async (url) => {
    const viewer = createViewer({ url, setup: (window) => setReadyState(window, 'loading') });

    viewer.load();
    await settle();
    finishParsing(viewer.window);
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
    await settle();

    expect(viewer.calls).toEqual([]);
  });

  test('an engine document answers 0 to the probe script of the shell', () => {
    const viewer = createViewer({ url: 'chrome-error://chromewebdata/' });

    viewer.load();

    expect(viewer.window.eval('window.__tailpilot ? 1 : 0')).toBe(0);
  });

  test.each(['https://desk.tail1234.ts.net:7443/', 'http://192.168.0.10:7444/display/2'])('runs in %s', (url) => {
    const viewer = createViewer({ url });

    viewer.load();

    expect(viewer.window.__tailpilot).toBeDefined();
  });
});

describe('document type guard', () => {
  // 셸이 호스트의 문서가 떴는지 물을 때 실행하는 글이다(src-tauri/src/viewer_registry 의 PROBE_SCRIPT).
  const PROBE_SCRIPT = 'window.__tailpilot ? 1 : 0';

  // 호스트가 페이지 주소에 HTML 이 아닌 답(JSON 오류 본문 등)을 주면 엔진은 그것을 같은 출처의 문서로 띄운다.
  test.each(['application/json', 'text/plain', 'image/png', 'application/xml', 'text/htmlx', 'application/xhtml+xml2'])(
    'installs nothing in a %s document',
    async (contentType) => {
      let OriginalPeer;
      const viewer = createViewer({
        features: ALL_FEATURES,
        config: { keys: { swapCtrlCmd: true } },
        setup: (window) => {
          setContentType(window, contentType);
          OriginalPeer = installFakePeer(window);
        },
      });
      const originalSetSelectionRange = viewer.window.HTMLTextAreaElement.prototype.setSelectionRange;

      viewer.load();
      await settle();

      expect(viewer.window.__tailpilot).toBeUndefined();
      expect(viewer.window.navigator.clipboard).toBeUndefined();
      expect(viewer.window.Element.prototype.requestFullscreen).toBeUndefined();
      expect('fullscreenEnabled' in viewer.document).toBe(false);
      expect(viewer.window.RTCPeerConnection).toBe(OriginalPeer);
      expect(viewer.window.HTMLTextAreaElement.prototype.setSelectionRange).toBe(originalSetSelectionRange);
      expect(viewer.window.localStorage.getItem('tailremote.swapCtrlCmd')).toBeNull();
    },
  );

  test('a non-HTML document sends no report, not at DOMContentLoaded and not at pagehide', async () => {
    const viewer = createViewer({ setup: (window) => setContentType(window, 'application/json') });

    viewer.load();
    await settle();
    finishParsing(viewer.window);
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
    await settle();

    expect(viewer.calls).toEqual([]);
  });

  test('a non-HTML document that is still loading sends no early report either', async () => {
    const viewer = createViewer({
      setup: (window) => {
        setContentType(window, 'application/json');
        setReadyState(window, 'loading');
      },
    });

    viewer.load();
    await settle();
    finishParsing(viewer.window);
    await settle();

    expect(viewer.calls).toEqual([]);
  });

  test('the scripts the shell appends after the shim stay out of a non-HTML document too', () => {
    const viewer = createViewer({ setup: (window) => setContentType(window, 'application/json') });

    viewer.load();
    viewer.loadKeyRemap();
    viewer.loadShortcut();

    expect(viewer.window.__tailpilotKeyRemap).toBeUndefined();
    expect(viewer.window.__tailpilotFullscreenShortcut).toBeUndefined();
  });

  test('a non-HTML document answers 0 to the probe script of the shell', () => {
    const viewer = createViewer({ setup: (window) => setContentType(window, 'application/json') });

    viewer.load();

    expect(viewer.window.eval(PROBE_SCRIPT)).toBe(0);
  });

  test('the viewer document answers 1 to the probe script of the shell', () => {
    const viewer = createViewer();

    viewer.load();

    expect(viewer.window.eval(PROBE_SCRIPT)).toBe(1);
  });

  // 종류를 알 수 없으면(빈 값, 값이 없는 엔진) HTML 로 본다. 진짜 Viewer 를 막는 쪽이 더 나쁘다.
  test.each([
    ['text/html'],
    ['application/xhtml+xml'],
    ['TEXT/HTML'],
    ['text/html; charset=utf-8'],
    [''],
    [undefined],
  ])('runs in a document whose content type is %j', async (contentType) => {
    const viewer = createViewer({ setup: (window) => setContentType(window, contentType) });

    viewer.load();
    await settle();

    expect(viewer.window.__tailpilot).toBeDefined();
    expect(viewer.reports()).toHaveLength(1);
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
      origin: HOST_ORIGIN,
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
