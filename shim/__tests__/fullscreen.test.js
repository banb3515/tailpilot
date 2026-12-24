// 전체 화면: 페이지의 Fullscreen API 를 네이티브 창 전체 화면으로 잇는다.
import { afterEach, describe, expect, test, vi } from 'vitest';
import { createViewer, deferred, disposeViewers, outcome } from './harness.js';

const FULLSCREEN_ON = { fullscreen: true };

afterEach(() => {
  disposeViewers();
});

/** fullscreenchange 가 날 때마다 그 순간의 document.fullscreenElement 를 적어 둔다. */
function recordChanges(viewer) {
  const events = [];
  for (const type of ['fullscreenchange', 'webkitfullscreenchange']) {
    viewer.document.addEventListener(type, (event) => {
      events.push({ type, target: event.target, element: viewer.document.fullscreenElement });
    });
  }
  return events;
}

/** 브라우저의 원래 Fullscreen API 를 흉내 낸다(jsdom 에는 없다). */
function installOriginalFullscreen(window) {
  const original = {
    element: null,
    request: vi.fn(function request() {
      original.element = this;
      return Promise.resolve();
    }),
    exit: vi.fn(() => {
      original.element = null;
      return Promise.resolve();
    }),
  };
  window.Element.prototype.requestFullscreen = original.request;
  window.Document.prototype.exitFullscreen = original.exit;
  Object.defineProperty(window.Document.prototype, 'fullscreenElement', {
    configurable: true,
    get: () => original.element,
  });
  return original;
}

describe('page-initiated fullscreen', () => {
  test('exposes the API even when the engine has none', () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });

    viewer.load();

    expect(viewer.document.fullscreenEnabled).toBe(true);
    expect(viewer.document.fullscreenElement).toBeNull();
    expect(viewer.document.webkitFullscreenElement).toBeNull();
    expect(typeof viewer.byId('viewer').requestFullscreen).toBe('function');
    expect(typeof viewer.byId('viewer').webkitRequestFullscreen).toBe('function');
    expect(typeof viewer.document.exitFullscreen).toBe('function');
    expect(typeof viewer.document.webkitExitFullscreen).toBe('function');
  });

  test('requestFullscreen asks the native window and fires fullscreenchange after it resolves', async () => {
    const pending = deferred();
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      handlers: { viewer_set_fullscreen: () => pending.promise },
    });
    viewer.load();
    const events = recordChanges(viewer);
    const element = viewer.byId('viewer');

    const request = element.requestFullscreen();
    await Promise.resolve();

    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }]);
    expect(events).toEqual([]);
    expect(viewer.document.fullscreenElement).toBeNull();

    pending.resolve();
    await expect(request).resolves.toBeUndefined();

    expect(viewer.document.fullscreenElement).toBe(element);
    expect(viewer.document.webkitFullscreenElement).toBe(element);
    expect(events).toEqual([
      { type: 'fullscreenchange', target: element, element },
      { type: 'webkitfullscreenchange', target: element, element },
    ]);
  });

  test('exitFullscreen leaves native fullscreen and fires fullscreenchange', async () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    const element = viewer.byId('viewer');
    await element.requestFullscreen();
    const events = recordChanges(viewer);

    await expect(viewer.document.exitFullscreen()).resolves.toBeUndefined();

    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }, { on: false }]);
    expect(viewer.document.fullscreenElement).toBeNull();
    expect(events).toEqual([
      { type: 'fullscreenchange', target: element, element: null },
      { type: 'webkitfullscreenchange', target: element, element: null },
    ]);
  });

  test('the webkit-prefixed methods follow the same route', async () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    const events = recordChanges(viewer);
    const element = viewer.byId('stage');

    expect(element.webkitRequestFullscreen()).toBeUndefined();
    await vi.waitFor(() => expect(viewer.document.webkitFullscreenElement).toBe(element));
    viewer.document.webkitExitFullscreen();
    await vi.waitFor(() => expect(viewer.document.webkitFullscreenElement).toBeNull());

    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }, { on: false }]);
    expect(events.map((event) => event.type)).toEqual([
      'fullscreenchange',
      'webkitfullscreenchange',
      'fullscreenchange',
      'webkitfullscreenchange',
    ]);
  });

  test('a repeated request for the same element fires no second event', async () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    const element = viewer.byId('viewer');
    await element.requestFullscreen();
    const events = recordChanges(viewer);

    await element.requestFullscreen();

    expect(events).toEqual([]);
    expect(viewer.document.fullscreenElement).toBe(element);
  });

  test('native-window fullscreen wins over the engine state that lives on the prototypes', async () => {
    // 실제 엔진에서는 fullscreenElement·fullscreenEnabled·exitFullscreen 이 Document.prototype 에 있다.
    let original;
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      setup: (window) => {
        original = installOriginalFullscreen(window);
        Object.defineProperty(window.Document.prototype, 'fullscreenEnabled', { configurable: true, get: () => false });
      },
    });
    viewer.load();
    const element = viewer.byId('viewer');

    await element.requestFullscreen();

    expect(original.request).not.toHaveBeenCalled();
    expect(original.element).toBeNull();
    expect(viewer.document.fullscreenElement).toBe(element);
    expect(viewer.document.fullscreenEnabled).toBe(true);

    await viewer.document.exitFullscreen();

    expect(original.exit).not.toHaveBeenCalled();
    expect(viewer.document.fullscreenElement).toBeNull();
    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: true }, { on: false }]);
  });

  test('exitFullscreen without fullscreen does not call the bridge', async () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    const events = recordChanges(viewer);

    await expect(viewer.document.exitFullscreen()).resolves.toBeUndefined();

    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([]);
    expect(events).toEqual([]);
  });
});

describe('window.__tailpilot.onNativeFullscreen', () => {
  test('mirrors fullscreen that the OS entered or left on its own', () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    const events = recordChanges(viewer);
    const { onNativeFullscreen } = viewer.window.__tailpilot;

    onNativeFullscreen(true);
    expect(viewer.document.fullscreenElement).toBe(viewer.document.documentElement);
    expect(events.map((event) => event.type)).toEqual(['fullscreenchange', 'webkitfullscreenchange']);

    onNativeFullscreen(true);
    expect(events).toHaveLength(2);

    onNativeFullscreen(false);
    expect(viewer.document.fullscreenElement).toBeNull();
    expect(events).toHaveLength(4);
    expect(events[2]).toMatchObject({ type: 'fullscreenchange', element: null });

    onNativeFullscreen(false);
    expect(events).toHaveLength(4);
    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([]);
  });

  test('lets the page leave a fullscreen that the OS started', async () => {
    const viewer = createViewer({ features: FULLSCREEN_ON });
    viewer.load();
    viewer.window.__tailpilot.onNativeFullscreen(true);

    await viewer.document.exitFullscreen();

    expect(viewer.argsFor('viewer_set_fullscreen')).toEqual([{ on: false }]);
    expect(viewer.document.fullscreenElement).toBeNull();
  });

  test('a native notification that arrives before the bridge answer causes no duplicate event', async () => {
    const pending = deferred();
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      handlers: { viewer_set_fullscreen: () => pending.promise },
    });
    viewer.load();
    const events = recordChanges(viewer);
    const element = viewer.byId('viewer');

    const request = element.requestFullscreen();
    viewer.window.__tailpilot.onNativeFullscreen(true);
    expect(viewer.document.fullscreenElement).toBe(element);
    pending.resolve();
    await request;
    viewer.window.__tailpilot.onNativeFullscreen(true);

    expect(events.map((event) => event.type)).toEqual(['fullscreenchange', 'webkitfullscreenchange']);
    expect(viewer.document.fullscreenElement).toBe(element);
  });

  test('is a no-op when features.fullscreen is off', () => {
    const viewer = createViewer({ features: { fullscreen: false } });
    viewer.load();
    const events = recordChanges(viewer);

    expect(() => viewer.window.__tailpilot.onNativeFullscreen(true)).not.toThrow();

    expect(events).toEqual([]);
    expect(viewer.window.Element.prototype.requestFullscreen).toBeUndefined();
    expect('fullscreenEnabled' in viewer.document).toBe(false);
  });
});

describe('fallback to the original implementation', () => {
  test('requestFullscreen uses the original when the bridge rejects', async () => {
    let original;
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      handlers: {
        viewer_set_fullscreen: () => {
          throw new Error('not allowed');
        },
      },
      setup: (window) => {
        original = installOriginalFullscreen(window);
      },
    });
    viewer.load();
    const events = recordChanges(viewer);
    const element = viewer.byId('viewer');
    const options = { navigationUI: 'hide' };

    await element.requestFullscreen(options);

    expect(original.request).toHaveBeenCalledTimes(1);
    expect(original.request.mock.contexts[0]).toBe(element);
    expect(original.request).toHaveBeenCalledWith(options);
    // 원래 구현이 맡았으므로 shim 은 이벤트를 만들지 않고, fullscreenElement 도 원래 값을 따른다.
    expect(events).toEqual([]);
    expect(viewer.document.fullscreenElement).toBe(element);

    await viewer.document.exitFullscreen();
    expect(original.exit).toHaveBeenCalledTimes(1);
    expect(viewer.document.fullscreenElement).toBeNull();
  });

  test('requestFullscreen uses the original when the bridge is missing', async () => {
    let original;
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      bridge: false,
      setup: (window) => {
        original = installOriginalFullscreen(window);
      },
    });
    viewer.load();

    await viewer.byId('viewer').requestFullscreen();

    expect(original.request).toHaveBeenCalledTimes(1);
  });

  test('requestFullscreen rejects when the bridge rejects and the engine has no fullscreen', async () => {
    const failure = new Error('not allowed');
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      handlers: {
        viewer_set_fullscreen: () => {
          throw failure;
        },
      },
    });
    viewer.load();
    const events = recordChanges(viewer);

    expect(await outcome(viewer.byId('viewer').requestFullscreen())).toEqual({ status: 'rejected', reason: failure });
    expect(() => viewer.byId('viewer').webkitRequestFullscreen()).not.toThrow();
    await Promise.resolve();

    expect(viewer.document.fullscreenElement).toBeNull();
    expect(events).toEqual([]);
  });

  test('exitFullscreen uses the original when the bridge rejects', async () => {
    let original;
    let failExit = false;
    const viewer = createViewer({
      features: FULLSCREEN_ON,
      handlers: {
        viewer_set_fullscreen: () => {
          if (failExit) throw new Error('not allowed');
        },
      },
      setup: (window) => {
        original = installOriginalFullscreen(window);
      },
    });
    viewer.load();
    await viewer.byId('viewer').requestFullscreen();
    failExit = true;

    await viewer.document.exitFullscreen();

    expect(original.exit).toHaveBeenCalledTimes(1);
  });
});
