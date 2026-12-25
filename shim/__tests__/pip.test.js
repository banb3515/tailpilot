// 작은 창(PIP): Android 에서 앱이 작은 창이 된 동안 원격 화면 위에 겹쳐 뜨는 것들을 가린다.
import { afterEach, describe, expect, test } from 'vitest';
import { VIEWER_HTML, createViewer, disposeViewers } from './harness.js';

const PIP_CLASS = 'tailpilot-pip';
const STAGE = '<div id="stage" tabindex="0"><video id="screen"></video></div>';

// 원본처럼 무대(#stage) 뒤에 도구 막대와 터치용 단추가 이어지는 뼈대.
const VIEWER_WITH_CHROME = VIEWER_HTML.replace(
  '<textarea id="softKeyboard">',
  '<nav id="toolbar"><button id="full"></button></nav><div id="mouseDock"></div><textarea id="softKeyboard">',
);

afterEach(() => {
  disposeViewers();
});

function loadViewer(options = {}) {
  const viewer = createViewer({ html: VIEWER_WITH_CHROME, ...options });
  viewer.load();
  const visibility = (id) => viewer.window.getComputedStyle(viewer.byId(id)).visibility;
  return { viewer, visibility, root: viewer.document.documentElement, pip: viewer.window.__tailpilot.onPictureInPicture };
}

describe('window.__tailpilot.onPictureInPicture', () => {
  test('hides what is drawn over the remote picture while the app is a small window', () => {
    const { pip, visibility } = loadViewer();

    pip(true);

    expect(visibility('toolbar')).toBe('hidden');
    expect(visibility('full')).toBe('hidden');
    expect(visibility('mouseDock')).toBe('hidden');
    expect(visibility('softKeyboard')).toBe('hidden');
    // 원격 화면과, 연결 상태를 알리는 카드는 그대로 보인다.
    expect(visibility('stage')).toBe('visible');
    expect(visibility('screen')).toBe('visible');
    expect(visibility('connection')).toBe('visible');
    expect(visibility('connectionTitle')).toBe('visible');
  });

  test('shows everything again when the app is back to the full screen', () => {
    const { pip, visibility, root } = loadViewer();

    pip(true);
    expect(root.classList.contains(PIP_CLASS)).toBe(true);
    pip(false);

    expect(root.classList.contains(PIP_CLASS)).toBe(false);
    for (const id of ['toolbar', 'full', 'mouseDock', 'softKeyboard', 'stage', 'screen', 'connection']) {
      expect(visibility(id), id).toBe('visible');
    }
  });

  test('adds no element and leaves the attributes of the page elements alone', () => {
    const { viewer, pip } = loadViewer();
    const before = viewer.document.documentElement.outerHTML;

    pip(true);

    expect(viewer.document.querySelectorAll('style')).toHaveLength(0);
    // 달라지는 것은 우리가 <html> 에 붙인 표시 하나뿐이다.
    expect(viewer.document.documentElement.outerHTML).toBe(before.replace('<html>', `<html class="${PIP_CLASS}">`));
    pip(false);
    expect(viewer.document.documentElement.outerHTML).toBe(before.replace('<html>', '<html class="">'));
  });

  test('keeps the page sheets and adopts its own only once across round trips', () => {
    let pageSheet;
    const { viewer, pip, visibility } = loadViewer({
      setup: (window) => {
        pageSheet = new window.CSSStyleSheet();
        window.document.adoptedStyleSheets = [pageSheet];
      },
    });

    pip(true);
    pip(true);
    pip(false);
    pip(true);

    const adopted = viewer.document.adoptedStyleSheets;
    expect(adopted).toHaveLength(2);
    expect(adopted[0]).toBe(pageSheet);
    expect(adopted[1].cssRules).toHaveLength(1);
    expect(visibility('toolbar')).toBe('hidden');
  });

  test('leaves the page alone when the remote picture is not inside the stage', () => {
    // 원본의 구조가 바뀌어 화면이 무대 밖에 있으면, 가리는 규칙이 화면까지 가릴 수 있다.
    const moved = VIEWER_WITH_CHROME.replace(STAGE, '<div id="stage" tabindex="0"></div><video id="screen"></video>');
    const { viewer, pip, visibility, root } = loadViewer({ html: moved });

    pip(true);

    expect(root.classList.contains(PIP_CLASS)).toBe(false);
    expect(viewer.document.adoptedStyleSheets).toHaveLength(0);
    expect(visibility('screen')).toBe('visible');
    expect(visibility('toolbar')).toBe('visible');
  });

  test('leaves the page alone when the stage or the picture is missing', () => {
    for (const missing of [STAGE, '<video id="screen"></video>']) {
      const { viewer, pip, visibility, root } = loadViewer({ html: VIEWER_WITH_CHROME.replace(missing, '') });

      expect(() => pip(true)).not.toThrow();

      expect(root.classList.contains(PIP_CLASS), missing).toBe(false);
      expect(viewer.document.adoptedStyleSheets, missing).toHaveLength(0);
      expect(visibility('toolbar'), missing).toBe('visible');
    }
  });

  test('leaves the page alone on an engine without constructed style sheets', () => {
    const { pip, visibility, root } = loadViewer({
      setup: (window) => {
        delete window.CSSStyleSheet;
      },
    });

    expect(() => pip(true)).not.toThrow();

    expect(root.classList.contains(PIP_CLASS)).toBe(false);
    expect(visibility('toolbar')).toBe('visible');
    expect(() => pip(false)).not.toThrow();
  });

  test('clearing never throws, even before anything was hidden', () => {
    const { viewer, pip, root } = loadViewer();

    expect(() => pip(false)).not.toThrow();

    expect(root.classList.contains(PIP_CLASS)).toBe(false);
    expect(viewer.document.adoptedStyleSheets).toHaveLength(0);
  });

  test('does not talk to the shell', () => {
    const { viewer, pip } = loadViewer();
    const before = viewer.calls.length;

    pip(true);
    pip(false);

    expect(viewer.calls.length).toBe(before);
  });
});
