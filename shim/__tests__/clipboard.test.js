// 클립보드: 네이티브 다리 연결, 평문 HTTP(보안 컨텍스트가 아님)에서의 정의, 다리 실패 시 되돌리기.
import { afterEach, describe, expect, test, vi } from 'vitest';
import { LAN_ORIGIN, createViewer, disposeViewers, outcome } from './harness.js';

const CLIPBOARD_ON = { clipboard: true };

afterEach(() => {
  disposeViewers();
});

/** 브라우저가 원래 갖고 있던 navigator.clipboard 를 흉내 낸다. */
function installOriginalClipboard(window, overrides = {}) {
  const original = {
    readText: vi.fn(() => Promise.resolve('from browser')),
    writeText: vi.fn(() => Promise.resolve()),
    read: vi.fn(() => Promise.resolve(['browser item'])),
    write: vi.fn(() => Promise.resolve()),
    ...overrides,
  };
  Object.defineProperty(window.navigator, 'clipboard', { value: original, configurable: true });
  return original;
}

class FakeClipboardItem {
  constructor(data) {
    this.data = data;
    this.types = Object.keys(data);
  }

  getType(type) {
    return Promise.resolve(this.data[type]);
  }
}

function textItem(text) {
  return new FakeClipboardItem({ 'text/plain': new Blob([text], { type: 'text/plain' }) });
}

describe('insecure context (navigator.clipboard is undefined)', () => {
  test('defines navigator.clipboard backed by the native bridge', async () => {
    const viewer = createViewer({
      url: `${LAN_ORIGIN}/`,
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'hello' },
    });
    expect(viewer.window.navigator.clipboard).toBeUndefined();

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    expect('clipboard' in viewer.window.navigator).toBe(true);
    expect(viewer.window.navigator.clipboard).toBe(clipboard);
    expect(typeof clipboard.readText).toBe('function');
    expect(typeof clipboard.writeText).toBe('function');
    expect(typeof clipboard.read).toBe('function');
    expect(typeof clipboard.write).toBe('function');
    await expect(clipboard.readText()).resolves.toBe('hello');
    await expect(clipboard.writeText('copied')).resolves.toBeUndefined();
    expect(viewer.argsFor('viewer_clipboard_read')).toEqual([{}]);
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([{ text: 'copied' }]);
  });

  test('rejects when the bridge fails, because there is nothing to fall back to', async () => {
    const failure = new Error('clipboard unavailable');
    const viewer = createViewer({
      url: `${LAN_ORIGIN}/`,
      features: CLIPBOARD_ON,
      handlers: {
        viewer_clipboard_read: () => {
          throw failure;
        },
        viewer_clipboard_write: () => {
          throw failure;
        },
      },
    });

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    expect(await outcome(clipboard.readText())).toEqual({ status: 'rejected', reason: failure });
    expect(await outcome(clipboard.writeText('x'))).toEqual({ status: 'rejected', reason: failure });
  });

  test('rejects instead of throwing when the bridge is missing', async () => {
    const viewer = createViewer({ url: `${LAN_ORIGIN}/`, features: CLIPBOARD_ON, bridge: false });

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    expect((await outcome(clipboard.readText())).status).toBe('rejected');
    expect((await outcome(clipboard.writeText('x'))).status).toBe('rejected');
  });

  test('read() resolves to an empty list when ClipboardItem is unavailable', async () => {
    const viewer = createViewer({
      url: `${LAN_ORIGIN}/`,
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'hello' },
    });
    expect(viewer.window.ClipboardItem).toBeUndefined();

    viewer.load();
    const items = await viewer.window.navigator.clipboard.read();

    expect(Array.from(items)).toEqual([]);
  });

  test('read() resolves to one text/plain item built from the native text', async () => {
    const viewer = createViewer({
      url: `${LAN_ORIGIN}/`,
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'hello' },
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
      },
    });

    viewer.load();
    const items = await viewer.window.navigator.clipboard.read();

    expect(items).toHaveLength(1);
    expect(items[0].types).toEqual(['text/plain']);
    await expect((await items[0].getType('text/plain')).text()).resolves.toBe('hello');
  });

  test('read() resolves to an empty list when the native clipboard has no text', async () => {
    const viewer = createViewer({
      url: `${LAN_ORIGIN}/`,
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => '' },
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
      },
    });

    viewer.load();

    expect(Array.from(await viewer.window.navigator.clipboard.read())).toEqual([]);
  });

  test('write(items) sends the text/plain part through the bridge', async () => {
    const viewer = createViewer({ url: `${LAN_ORIGIN}/`, features: CLIPBOARD_ON });

    viewer.load();
    await viewer.window.navigator.clipboard.write([textItem('from item')]);

    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([{ text: 'from item' }]);
  });

  test('write(items) rejects when no item carries text/plain', async () => {
    const viewer = createViewer({ url: `${LAN_ORIGIN}/`, features: CLIPBOARD_ON });

    viewer.load();
    const imageOnly = new FakeClipboardItem({ 'image/png': new Blob(['x'], { type: 'image/png' }) });

    expect((await outcome(viewer.window.navigator.clipboard.write([imageOnly]))).status).toBe('rejected');
    expect((await outcome(viewer.window.navigator.clipboard.write(undefined))).status).toBe('rejected');
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([]);
  });
});

describe('secure context (navigator.clipboard exists)', () => {
  test('routes readText and writeText to the bridge and leaves the originals unused', async () => {
    let original;
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'native text' },
      setup: (window) => {
        original = installOriginalClipboard(window);
      },
    });

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    expect(clipboard).toBe(original);
    await expect(clipboard.readText()).resolves.toBe('native text');
    await clipboard.writeText('copied');
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([{ text: 'copied' }]);
  });

  test('patches the prototype, so a clipboard object the engine re-creates stays bridged', async () => {
    const originalReadText = vi.fn(() => Promise.resolve('from browser'));
    class EngineClipboard {
      readText() {
        return originalReadText();
      }

      writeText() {
        return Promise.resolve();
      }
    }
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'native text' },
      setup: (window) => {
        // 엔진이 접근할 때마다 새 래퍼 객체를 내주는 상황을 흉내 낸다.
        Object.defineProperty(window.navigator, 'clipboard', {
          configurable: true,
          get: () => new EngineClipboard(),
        });
      },
    });

    viewer.load();
    const fresh = viewer.window.navigator.clipboard;

    expect(Object.keys(fresh)).toEqual([]);
    await expect(fresh.readText()).resolves.toBe('native text');
    expect(typeof fresh.read).toBe('function');
    expect(originalReadText).not.toHaveBeenCalled();
  });

  test('chromium: falls back to the original readText when the bridge rejects', async () => {
    const originalReadText = vi.fn(() => Promise.resolve('from browser'));
    const viewer = createViewer({
      config: { engine: 'chromium' },
      features: CLIPBOARD_ON,
      handlers: {
        viewer_clipboard_read: () => {
          throw new Error('denied');
        },
      },
      setup: (window) => {
        installOriginalClipboard(window, { readText: originalReadText });
      },
    });

    viewer.load();

    await expect(viewer.window.navigator.clipboard.readText()).resolves.toBe('from browser');
    expect(originalReadText).toHaveBeenCalledTimes(1);
  });

  test('webkit: readText rejects without calling the original when the bridge answers with an error', async () => {
    // WebKit 의 원래 readText 는 「붙여넣기」 단추를 띄우고 사용자가 누를 때까지 끝나지 않는다.
    // 원본은 그동안 입력을 모두 미루므로, 셸이 거절했다고 원래 구현을 부르면 안 된다.
    const failure = new Error('clipboard has no text');
    const originalReadText = vi.fn(() => new Promise(() => {}));
    const viewer = createViewer({
      config: { engine: 'webkit' },
      features: CLIPBOARD_ON,
      handlers: {
        viewer_clipboard_read: () => {
          throw failure;
        },
      },
      setup: (window) => {
        installOriginalClipboard(window, { readText: originalReadText });
      },
    });

    viewer.load();

    expect(await outcome(viewer.window.navigator.clipboard.readText())).toEqual({
      status: 'rejected',
      reason: failure,
    });
    expect(originalReadText).not.toHaveBeenCalled();
  });

  test.each([['webkit'], ['chromium']])('%s: writeText falls back to the original when the bridge rejects', async (engine) => {
    const originalWriteText = vi.fn(() => Promise.resolve());
    const viewer = createViewer({
      config: { engine },
      features: CLIPBOARD_ON,
      handlers: {
        viewer_clipboard_write: () => {
          throw new Error('denied');
        },
      },
      setup: (window) => {
        installOriginalClipboard(window, { writeText: originalWriteText });
      },
    });

    viewer.load();

    await expect(viewer.window.navigator.clipboard.writeText('copied')).resolves.toBeUndefined();
    expect(originalWriteText).toHaveBeenCalledWith('copied');
  });

  test('falls back to the originals when the bridge is missing', async () => {
    const originalReadText = vi.fn(() => Promise.resolve('from browser'));
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      bridge: false,
      setup: (window) => {
        installOriginalClipboard(window, { readText: originalReadText });
      },
    });

    viewer.load();

    await expect(viewer.window.navigator.clipboard.readText()).resolves.toBe('from browser');
  });

  test('coerces values to strings in both directions', async () => {
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => null },
      setup: (window) => {
        installOriginalClipboard(window);
      },
    });

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    await expect(clipboard.readText()).resolves.toBe('');
    await clipboard.writeText(123);
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([{ text: '123' }]);
  });

  test('chromium: read() keeps the original and uses the bridge only when it rejects', async () => {
    const originalRead = vi
      .fn()
      .mockImplementationOnce(() => Promise.resolve(['browser item']))
      .mockImplementationOnce(() => Promise.reject(new Error('NotAllowedError')));
    const viewer = createViewer({
      config: { engine: 'chromium' },
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'native text' },
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
        installOriginalClipboard(window, { read: originalRead });
      },
    });

    viewer.load();
    const { clipboard } = viewer.window.navigator;

    await expect(clipboard.read()).resolves.toEqual(['browser item']);
    expect(viewer.argsFor('viewer_clipboard_read')).toEqual([]);

    const fallbackItems = await clipboard.read();
    expect(fallbackItems).toHaveLength(1);
    await expect((await fallbackItems[0].getType('text/plain')).text()).resolves.toBe('native text');
  });

  test('webkit: read() uses the bridge first so that WebKit shows no paste prompt', async () => {
    const originalRead = vi.fn(() => Promise.resolve(['browser item']));
    const viewer = createViewer({
      config: { engine: 'webkit' },
      features: CLIPBOARD_ON,
      handlers: { viewer_clipboard_read: () => 'native text' },
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
        installOriginalClipboard(window, { read: originalRead });
      },
    });

    viewer.load();
    const items = await viewer.window.navigator.clipboard.read();

    expect(originalRead).not.toHaveBeenCalled();
    expect(items).toHaveLength(1);
    await expect((await items[0].getType('text/plain')).text()).resolves.toBe('native text');
  });

  test('webkit: read() rejects without calling the original when the bridge answers with an error', async () => {
    const failure = new Error('window is not focused');
    const originalRead = vi.fn(() => new Promise(() => {}));
    const viewer = createViewer({
      config: { engine: 'webkit' },
      features: CLIPBOARD_ON,
      handlers: {
        viewer_clipboard_read: () => {
          throw failure;
        },
      },
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
        installOriginalClipboard(window, { read: originalRead });
      },
    });

    viewer.load();

    expect(await outcome(viewer.window.navigator.clipboard.read())).toEqual({ status: 'rejected', reason: failure });
    expect(originalRead).not.toHaveBeenCalled();
  });

  test('webkit: read() uses the original only when there is no bridge at all', async () => {
    const originalRead = vi.fn(() => Promise.resolve(['browser item']));
    const viewer = createViewer({
      config: { engine: 'webkit' },
      features: CLIPBOARD_ON,
      bridge: false,
      setup: (window) => {
        window.ClipboardItem = FakeClipboardItem;
        installOriginalClipboard(window, { read: originalRead });
      },
    });

    viewer.load();

    await expect(viewer.window.navigator.clipboard.read()).resolves.toEqual(['browser item']);
  });

  test('webkit: a bridge that appears after the shim started is still preferred over the original', async () => {
    // Tauri 가 자기 스크립트를 shim 보다 늦게 넣어도, 부를 때마다 다리를 새로 찾는다.
    const originalReadText = vi.fn(() => new Promise(() => {}));
    const viewer = createViewer({
      config: { engine: 'webkit' },
      features: CLIPBOARD_ON,
      bridge: false,
      setup: (window) => {
        installOriginalClipboard(window, { readText: originalReadText });
      },
    });
    viewer.load();
    const failure = new Error('clipboard has no text');
    viewer.window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(failure) };

    expect(await outcome(viewer.window.navigator.clipboard.readText())).toEqual({
      status: 'rejected',
      reason: failure,
    });
    expect(originalReadText).not.toHaveBeenCalled();
  });

  test('write(items) keeps the original and uses the bridge only when it rejects', async () => {
    const originalWrite = vi
      .fn()
      .mockImplementationOnce(() => Promise.resolve())
      .mockImplementationOnce(() => Promise.reject(new Error('NotAllowedError')));
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      setup: (window) => {
        installOriginalClipboard(window, { write: originalWrite });
      },
    });

    viewer.load();
    const { clipboard } = viewer.window.navigator;
    const items = [textItem('from item')];

    await clipboard.write(items);
    expect(originalWrite).toHaveBeenCalledWith(items);
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([]);

    await clipboard.write(items);
    expect(viewer.argsFor('viewer_clipboard_write')).toEqual([{ text: 'from item' }]);
  });

  test('write(items) reports the original error when neither path can write', async () => {
    const failure = new Error('NotAllowedError');
    const viewer = createViewer({
      features: CLIPBOARD_ON,
      setup: (window) => {
        installOriginalClipboard(window, { write: () => Promise.reject(failure) });
      },
    });

    viewer.load();
    const imageOnly = new FakeClipboardItem({ 'image/png': new Blob(['x'], { type: 'image/png' }) });

    expect(await outcome(viewer.window.navigator.clipboard.write([imageOnly]))).toEqual({
      status: 'rejected',
      reason: failure,
    });
  });
});

describe('feature flag', () => {
  test('leaves navigator.clipboard alone when features.clipboard is off', () => {
    let original;
    const secure = createViewer({
      features: { clipboard: false },
      setup: (window) => {
        original = installOriginalClipboard(window);
      },
    });
    const originalReadText = original.readText;
    const insecure = createViewer({ url: `${LAN_ORIGIN}/`, features: { clipboard: false } });

    secure.load();
    insecure.load();

    expect(secure.window.navigator.clipboard.readText).toBe(originalReadText);
    expect(insecure.window.navigator.clipboard).toBeUndefined();
  });
});
