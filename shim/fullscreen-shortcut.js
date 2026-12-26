/*
 * TailPilot Viewer shim: 전체 화면 단축키와 안내
 *
 * 셸이 Windows 와 Linux 에서만 본체(viewer-shim.js) 뒤에 붙여 넣는다. macOS 와 Android 에는 넣지 않는다.
 * - 계약: docs/ARCHITECTURE.md 7절(「전체 화면에서 나오기」)
 * - 설명: shim/README.md 의 「전체 화면 단축키와 안내」
 *
 * Windows 의 전체 화면 창에는 제목 막대도 닫기 단추도 없다. 그래서 호스트의 페이지가 무엇을 보이든 듣는
 * 단축키(Ctrl+Alt+Enter)를 하나 두고, 창이 전체 화면이 될 때마다 그 단축키를 몇 초 동안 알린다.
 *
 * 본체는 Viewer 안에 UI 를 넣지 않는다. 그 규칙의 예외는 이 안내와 file-transfer.js 의 안내 둘뿐이다.
 * 몇 초 뒤 스스로 사라지고, 포인터 입력을 받지 않고, 원본의 요소 안이 아니라 <html> 바로 아래에 둔다.
 *
 * 본체와는 공개된 것으로만 이어진다. 본체가 네이티브 창에 이어 둔 Fullscreen API(requestFullscreen,
 * exitFullscreen, fullscreenElement, fullscreenchange)와 window.__tailpilot.injecting 이다.
 * 원본의 DOM id 는 쓰지 않는다.
 */
(function tailpilotFullscreenShortcut() {
  'use strict';

  const API_NAME = '__tailpilot';
  const MARK_NAME = '__tailpilotFullscreenShortcut';
  const LOG_PREFIX = '[tailpilot]';

  // 단축키: Ctrl+Alt+Enter. Shift 나 Meta 가 같이 눌렸으면 단축키가 아니다.
  const CHORD_CODES = new Set(['Enter', 'NumpadEnter']);
  const CHORD_LABEL = 'Ctrl+Alt+Enter';
  const MODIFIER_ALT_GRAPH = 'AltGraph';

  const HINT_MS = 4000;
  const HINT_TEXT = {
    ko: `${CHORD_LABEL} 를 누르면 전체 화면에서 나갑니다`,
    en: `Press ${CHORD_LABEL} to exit full screen`,
  };
  const KOREAN = 'ko';
  const ENGLISH = 'en';
  // 모두 !important 로 넣는다. 페이지의 스타일이 안내를 키우거나 포인터를 받게 만들지 못한다.
  const HINT_STYLE = [
    ['all', 'initial'],
    ['position', 'fixed'],
    ['top', '24px'],
    ['left', '50%'],
    ['transform', 'translateX(-50%)'],
    ['z-index', '2147483647'],
    ['max-width', '90vw'],
    ['padding', '8px 14px'],
    ['border-radius', '8px'],
    ['background', 'rgba(0, 0, 0, 0.78)'],
    ['color', '#fff'],
    ['font', '13px/1.4 system-ui, sans-serif'],
    ['white-space', 'nowrap'],
    ['pointer-events', 'none'],
    ['user-select', 'none'],
  ];

  const win = window;
  const doc = win.document;
  const config = win.__TAILPILOT_CONFIG__;

  let hint = null;
  let hintTimer = 0;
  // 단축키로 삼킨 Enter 가운데 아직 떼지 않은 것(code). 그 키의 되풀이와 keyup 은 수식 키를 먼저 떼도 삼킨다.
  // 원본이 이미 받은 Enter(단축키가 되기 전에 눌린 것)는 여기 없으므로 그 되풀이와 keyup 은 원본으로 간다.
  const swallowedCodes = new Set();

  try {
    if (shouldRun()) start();
  } catch (error) {
    debug('fullscreen shortcut failed', error);
  }

  // 본체가 이 문서를 맡았을 때만 돈다(본체가 출처와 최상위 문서인지를 이미 확인했다). 두 번 돌지 않는다.
  function shouldRun() {
    return Boolean(win[API_NAME]) && !win[MARK_NAME];
  }

  function start() {
    Object.defineProperty(win, MARK_NAME, { value: true, writable: false, configurable: false, enumerable: false });
    // 원본은 #stage 와 window 의 키 이벤트를 원격으로 보낸다. 캡처 단계의 window 에서 먼저 듣고,
    // 문서가 시작될 때 붙으므로 원본의 어느 처리기보다 앞선다.
    win.addEventListener('keydown', onKeyDown, true);
    win.addEventListener('keyup', onKeyUp, true);
    doc.addEventListener('fullscreenchange', syncHint);
  }

  function debug(...args) {
    if (!config || config.debug !== true) return;
    try {
      win.console.debug(LOG_PREFIX, ...args);
    } catch {
      // 콘솔을 쓸 수 없어도 Viewer 동작에는 영향이 없다.
    }
  }

  // ---------------------------------------------------------------- 단축키

  // 셸이 원격으로 보내려고 넣는 키(window.__tailpilot.key)는 단축키로 듣지 않는다.
  function isInjected() {
    return win[API_NAME].injecting === true;
  }

  // AltGr 은 Windows 에서 Ctrl+Alt 로 온다. 글자를 치다가 누른 Enter 를 단축키로 듣지 않는다.
  function isChord(event) {
    if (!CHORD_CODES.has(event.code)) return false;
    if (!event.ctrlKey || !event.altKey || event.shiftKey || event.metaKey) return false;
    return !(typeof event.getModifierState === 'function' && event.getModifierState(MODIFIER_ALT_GRAPH));
  }

  function swallow(event) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  function onKeyDown(event) {
    try {
      if (isInjected() || !CHORD_CODES.has(event.code)) return;
      if (event.repeat) {
        // 되풀이는 처음 누름을 따른다. 삼킨 키면 삼키고, 원본이 받은 키면 넘긴다.
        if (swallowedCodes.has(event.code)) swallow(event);
        return;
      }
      // 새로 누른 것이다. 앞선 keyup 을 받지 못했어도(누른 채 다른 창으로 갔을 때) 여기서 다시 정한다.
      swallowedCodes.delete(event.code);
      if (!isChord(event)) return;
      swallow(event);
      swallowedCodes.add(event.code);
      toggleFullscreen();
    } catch (error) {
      debug('fullscreen shortcut failed', error);
    }
  }

  function onKeyUp(event) {
    try {
      if (isInjected() || !swallowedCodes.delete(event.code)) return;
      swallow(event);
    } catch (error) {
      debug('fullscreen shortcut failed', error);
    }
  }

  // 페이지의 전체 화면 단추와 같은 길로 바꾼다. 본체가 네이티브 창을 바꾸고 fullscreenchange 를 낸다.
  function toggleFullscreen() {
    const done = doc.fullscreenElement ? doc.exitFullscreen() : doc.documentElement.requestFullscreen();
    Promise.resolve(done).catch((error) => debug('fullscreen shortcut failed', error));
  }

  // ---------------------------------------------------------------- 안내

  function syncHint() {
    try {
      if (doc.fullscreenElement) showHint();
      else hideHint();
    } catch (error) {
      debug('fullscreen hint failed', error);
    }
  }

  function showHint() {
    const root = doc.documentElement;
    if (!root) return;
    if (!hint) hint = createHint();
    hint.textContent = HINT_TEXT[pickLanguage()];
    if (hint.parentNode !== root) root.appendChild(hint);
    win.clearTimeout(hintTimer);
    hintTimer = win.setTimeout(hideHint, HINT_MS);
  }

  function hideHint() {
    win.clearTimeout(hintTimer);
    hintTimer = 0;
    if (hint && hint.parentNode) hint.parentNode.removeChild(hint);
  }

  function createHint() {
    const element = doc.createElement('div');
    element.setAttribute('role', 'status');
    for (const [name, value] of HINT_STYLE) element.style.setProperty(name, value, 'important');
    return element;
  }

  // 첫 화면과 같은 규칙이다. 화면 언어가 한국어면 한국어, 다른 언어면 영어, 알 수 없으면 한국어.
  function pickLanguage() {
    const tag = String(win.navigator.language || '').trim().toLowerCase();
    if (!tag) return KOREAN;
    return tag === KOREAN || tag.startsWith(`${KOREAN}-`) ? KOREAN : ENGLISH;
  }
})();
