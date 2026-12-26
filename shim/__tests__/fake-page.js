// 원본 Viewer(v2.5.0)가 키와 포인터를 원격으로 보내는 부분의 축소판. key-remap.js 의 테스트가 쓴다.
//
// 아래 규칙을 원본에서 그대로 옮겼다. 원본이 바꾸면 upstream/contract.json 의 viewer.keys.* 가 먼저 실패한다.
// - web/app.js: 저장 값(`tailremote.swapCtrlCmd`)을 시작할 때 한 번 읽고, 패널이 바꿀 때 적는다. `touch-mode` 클래스.
// - web/input-soft-keyboard.js: `canSwapCtrlCmd`, `swapCodes`, `swapModBits`, `modifierBits`, `createKeyCodeResolver`.
// - web/input.js: `hardwareKey`, `emitKey`, `rawEventModifiers`, `fallbackHardwareKey`, `releaseAll`.
// v2.4.0 과 다른 것은 한/영 키뿐이다. v2.4.0 은 Windows 호스트에만 Lang1 로 바꿔 보냈다.
// 붙여넣기, 터치, 포인터 좌표처럼 키 바꾸기와 무관한 부분은 뺐다. 보낸 프레임은 `frames` 에 쌓는다.

const SWAP_KEY = 'tailremote.swapCtrlCmd';
const MODIFIER_BITS = {
  ShiftLeft: 1,
  ShiftRight: 1,
  ControlLeft: 2,
  ControlRight: 2,
  AltLeft: 4,
  AltRight: 4,
  MetaLeft: 8,
  MetaRight: 8,
};
const SWAP_CODES = {
  ControlLeft: 'MetaLeft',
  ControlRight: 'MetaRight',
  MetaLeft: 'ControlLeft',
  MetaRight: 'ControlRight',
};
const swapModBits = (flags) => (flags & ~10) | ((flags & 2) << 2) | ((flags & 8) >> 2);

/**
 * @param {Window} window shim 과 key-remap.js 를 이미 실행한 창(원본의 스크립트는 그 뒤에 돈다)
 * @param {object} [options]
 * @param {string | null} [options.hostPlatform] 원본이 `/api/status` 에서 읽은 호스트의 OS. 아직 모르면 null
 * @param {boolean} [options.touchViewer] 터치 Viewer 인가
 * @param {boolean} [options.hasSwap] 거짓이면 「Ctrl / Cmd 바꾸기」가 없는 v2.3.0 이전의 원본이다
 */
export function installFakePage(window, options = {}) {
  const { hostPlatform = null, touchViewer = false, hasSwap = true } = options;
  const { document, navigator } = window;
  const stage = document.getElementById('stage');
  const frames = [];
  const held = new Set();
  const wireHeld = new Set();
  const physicalToWire = new Map();
  let host = hostPlatform ? { platform: hostPlatform } : null;

  document.body.classList.toggle('touch-mode', touchViewer);
  let swapCtrlCmd = false;
  if (hasSwap) {
    try {
      swapCtrlCmd = window.localStorage.getItem(SWAP_KEY) === '1';
    } catch {
      // 원본도 읽지 못하면 꺼진 것으로 시작한다.
    }
  }

  function canSwapCtrlCmd(platform) {
    if (touchViewer || !platform) return false;
    const ua = navigator.userAgent || '';
    const plat = navigator.platform || ua;
    if (/iPhone|iPad|iPod|Android/i.test(ua)) return false;
    return /Mac/i.test(plat) ? platform === 'windows' || platform === 'linux' : platform === 'macos';
  }

  const swapEnabled = () => Boolean(hasSwap && swapCtrlCmd && canSwapCtrlCmd(host && host.platform));
  const wireModMask = () => [...wireHeld].reduce((mask, code) => mask | (MODIFIER_BITS[code] || 0), 0);

  function emitKey(action, code, flags = 0) {
    if (!code || code === 'Unidentified') return;
    const bit = MODIFIER_BITS[code] || 0;
    const caps = flags & 16;
    if (action === 'up') {
      if (!wireHeld.has(code)) return;
      wireHeld.delete(code);
      frames.push({ type: 'key', action, code, modifiers: wireModMask() | caps });
      return;
    }
    const modifiers = (bit ? wireModMask() | bit : wireModMask() | (flags & 0x0f)) | caps;
    frames.push({ type: 'key', action, code, modifiers });
    wireHeld.add(code);
  }

  const rawEventModifiers = (event) =>
    (event.shiftKey ? 1 : 0) |
    (event.ctrlKey ? 2 : 0) |
    (event.altKey ? 4 : 0) |
    (event.metaKey ? 8 : 0) |
    (event.getModifierState && event.getModifierState('CapsLock') ? 16 : 0);
  const modifiers = (event) => (swapEnabled() ? swapModBits(rawEventModifiers(event)) : rawEventModifiers(event));

  function resolveKeyCode(event) {
    const raw = event.code && event.code !== 'Unidentified' ? event.code : '';
    if (event.key === 'HangulMode') return 'Lang1';
    return raw;
  }

  function hardwareKey(event) {
    const down = event.type === 'keydown';
    const code = resolveKeyCode(event);
    if (!code) return;
    const mods = modifiers(event);
    event.preventDefault();
    let wireCode;
    if (down) {
      held.add(code);
      wireCode = swapEnabled() ? SWAP_CODES[code] || code : code;
      if (wireCode !== code) physicalToWire.set(code, wireCode);
    } else {
      held.delete(code);
      wireCode = physicalToWire.get(code) || code;
      physicalToWire.delete(code);
    }
    emitKey(down ? 'down' : 'up', wireCode, mods);
  }

  const isUnclaimedFocus = (node) =>
    !node || node === window || node === document || node === document.body || node === document.documentElement;

  function fallbackHardwareKey(event) {
    if (event.defaultPrevented || !resolveKeyCode(event)) return;
    if (!isUnclaimedFocus(document.activeElement) || !isUnclaimedFocus(event.target)) return;
    hardwareKey(event);
  }

  function releaseAll() {
    for (const code of [...wireHeld]) emitKey('up', code, 0);
    held.clear();
    wireHeld.clear();
    physicalToWire.clear();
  }

  stage.addEventListener('keydown', hardwareKey);
  stage.addEventListener('keyup', hardwareKey);
  window.addEventListener('keydown', fallbackHardwareKey);
  window.addEventListener('keyup', fallbackHardwareKey);
  stage.addEventListener('mousedown', (event) => {
    frames.push({ type: 'pointer', action: 'down', modifiers: modifiers(event) });
  });
  stage.addEventListener('wheel', (event) => {
    frames.push({ type: 'wheel', modifiers: modifiers(event) });
  });
  window.addEventListener('blur', releaseAll);

  return {
    frames,
    held,
    wireHeld,
    isSwapping: swapEnabled,
    /** 원본이 `/api/status` 의 답을 받았다. */
    setHost(platform) {
      host = { platform };
    },
    /** 원본 패널의 「Ctrl / Cmd 바꾸기」를 사용자가 바꿨다. */
    setSwapCtrlCmd(enabled) {
      swapCtrlCmd = Boolean(enabled);
      try {
        window.localStorage.setItem(SWAP_KEY, swapCtrlCmd ? '1' : '0');
      } catch {
        // 원본도 적지 못한 것을 무시하고 메모리의 값만 바꾼다.
      }
      releaseAll();
    },
  };
}
