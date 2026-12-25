/*
 * TailPilot Viewer shim: Mac 의 입력 소스(한/영) 전환 키
 *
 * 셸이 Windows 에서만, 설정(12절 inputSourceKey)이 켜져 있을 때만 본체(viewer-shim.js) 바로 뒤에 붙여 넣는다.
 * - 계약: docs/ARCHITECTURE.md 7절(「키 설정」)
 * - 설명: shim/README.md 의 「Mac 의 입력 소스 전환 키」
 *
 * Windows 키보드의 Caps Lock 과 한/영 키로는 원격 Mac 의 입력 소스가 바뀌지 않는다. 그래서 원격이 Mac 인 동안
 * 두 키를 원본보다 먼저 삼키고, 대신 Control+Space(macOS 의 「이전 입력 소스 선택」)를 한 번 보낸다.
 * 이 PC 의 Caps Lock 상태도 Mac 으로 보내지 않는다. 원격이 Mac 인지 알기 전과 Mac 이 아닐 때는 아무것도 바꾸지 않는다.
 *
 * 본체와는 공개된 것으로만 이어진다. 키는 window.__tailpilot.key 로만 보내고, 셸이 넣는 키는
 * window.__tailpilot.injecting 으로 가려낸다. Viewer 에 요소를 넣지 않는다.
 */
(function tailpilotKeyRemap() {
  'use strict';

  const API_NAME = '__tailpilot';
  const MARK_NAME = '__tailpilotKeyRemap';
  const LOG_PREFIX = '[tailpilot]';

  // 원본 계약의 값. 바꿀 때는 upstream/contract.json(viewer.keys.*, viewer.domIds.stage)도 같이 고친다.
  const ID_STAGE = 'stage';
  const STATUS_PATH = '/api/status';
  const HOST_MACOS = 'macos';
  const SWAP_STORAGE_KEY = 'tailremote.swapCtrlCmd';
  const SWAP_ON = '1';
  const TOUCH_CLASS = 'touch-mode';
  // 원본(canSwapCtrlCmd)이 보는 쪽 컴퓨터를 가리는 규칙.
  const NEVER_SWAPPING_VIEWER = /iPhone|iPad|iPod|Android/i;
  const MAC_VIEWER = /Mac/i;

  const CODE_CAPS_LOCK = 'CapsLock';
  const KEY_HANGUL = 'HangulMode';
  const STATE_CAPS_LOCK = 'CapsLock';
  const ALT_CODE = /^Alt(?:Left|Right)$/;
  // 보내는 키와 수식 비트(원본 입력 프레임의 수식 바이트와 같다).
  const CODE_SPACE = 'Space';
  const CODE_CONTROL = 'ControlLeft';
  const CODE_META = 'MetaLeft';
  const MOD_CTRL = 2;
  const MOD_META = 8;

  const STATUS_RETRY_MS = 2000;

  const win = window;
  const doc = win.document;
  const config = win.__TAILPILOT_CONFIG__;

  // 호스트의 OS. 답을 받기 전에는 null 이고, 그동안에는 아무것도 바꾸지 않는다.
  let hostPlatform = null;
  // 호스트에 묻는 중이거나, 답을 받지 못해 다시 묻기까지 쉬는 중이다.
  let isAsking = false;
  // 이 문서의 원본이 「Ctrl / Cmd 바꾸기」를 켜 두었는가. 원본이 저장 값을 읽은 적이 없으면 null 이다
  // (그 기능이 없는 v2.3.0 이전의 원본이거나 아직 시작하지 않았다).
  let pagePreference = null;
  // 삼킨 키 가운데 아직 떼지 않은 것(code). 그 키의 되풀이와 keyup 도 삼킨다.
  const swallowedCodes = new Set();

  try {
    if (shouldRun()) start();
  } catch (error) {
    debug('key remap failed', error);
  }

  // 본체가 이 문서를 맡았을 때만 돈다(본체가 출처와 최상위 문서인지를 이미 확인했다). 두 번 돌지 않는다.
  function shouldRun() {
    return Boolean(win[API_NAME]) && !win[MARK_NAME];
  }

  function start() {
    Object.defineProperty(win, MARK_NAME, { value: true, writable: false, configurable: false, enumerable: false });
    // 원본이 Ctrl 과 Cmd 를 바꿔 보내는지 따라갈 수 없으면 Mac 에 Command+Space 가 갈 수 있다.
    // 그래서 이것을 걸지 못하면(저장소를 쓸 수 없는 문서) 여기서 던지고, 아래의 어느 것도 걸지 않는다.
    watchSwapPreference();
    maskCapsLockState();
    // 원본은 #stage 와 window 의 키 이벤트를 원격으로 보낸다. 캡처 단계의 window 에서 먼저 듣는다.
    win.addEventListener('keydown', onKeyDown, true);
    win.addEventListener('keyup', onKeyUp, true);
    win.addEventListener('mousedown', onMouseDown, true);
    askHost();
  }

  function debug(...args) {
    if (!config || config.debug !== true) return;
    try {
      win.console.debug(LOG_PREFIX, ...args);
    } catch {
      // 콘솔을 쓸 수 없어도 Viewer 동작에는 영향이 없다.
    }
  }

  function defineValue(target, name, value) {
    Object.defineProperty(target, name, { value, writable: true, configurable: true, enumerable: false });
  }

  // ---------------------------------------------------------------- 호스트의 OS

  function isMacHost() {
    return hostPlatform === HOST_MACOS;
  }

  // 원본이 스스로 하는 것과 같은 요청이다. 셸이 아는 OS 는 주소로 추가한 장치에서 비어 있어 쓰지 않는다.
  function readHostPlatform() {
    return new Promise((resolve) => resolve(win.fetch(STATUS_PATH, { cache: 'no-store' })))
      .then((response) => (response && response.ok ? response.json() : null))
      .then((status) => (status && typeof status.platform === 'string' ? status.platform : null));
  }

  function askHost() {
    if (hostPlatform !== null || isAsking) return;
    isAsking = true;
    readHostPlatform()
      .then(
        (platform) => {
          hostPlatform = platform;
        },
        (error) => debug('host platform was not read', error),
      )
      .then(() => {
        if (hostPlatform !== null) return;
        // 답을 받지 못했다(LAN 모드에서 토큰을 넣기 전의 401 등). 쉬었다가, 원격 화면을 쓸 때 다시 묻는다.
        win.setTimeout(() => {
          isAsking = false;
        }, STATUS_RETRY_MS);
      });
  }

  // ---------------------------------------------------------------- 원본의 Ctrl / Cmd 바꾸기 따라가기

  // 원본은 저장 값을 시작할 때 한 번 읽어 메모리에 두고, 패널에서 바꿀 때 메모리의 값을 바꾼 다음 적는다.
  // 그 읽기와 쓰기를 지켜보면 이 문서의 원본이 가진 값을 그대로 안다. 저장소를 지금 읽는 것으로는 알 수 없다
  // (같은 호스트의 다른 창이 그 뒤에 바꿨을 수 있다). 값은 건드리지 않고 그대로 넘긴다.
  function watchSwapPreference() {
    const proto = Object.getPrototypeOf(win.localStorage);
    const getItem = proto.getItem;
    const setItem = proto.setItem;
    if (typeof getItem !== 'function' || typeof setItem !== 'function') {
      throw new Error('TailPilot: storage cannot be watched');
    }
    defineValue(proto, 'getItem', function getItemWatched(...args) {
      const value = getItem.apply(this, args);
      if (isSwapPreference(this, args[0])) pagePreference = value === SWAP_ON;
      return value;
    });
    defineValue(proto, 'setItem', function setItemWatched(...args) {
      // 적기가 실패해도 원본의 메모리 값은 이미 바뀌어 있으므로 먼저 적어 둔다.
      if (isSwapPreference(this, args[0])) pagePreference = String(args[1]) === SWAP_ON;
      return setItem.apply(this, args);
    });
  }

  function isSwapPreference(storage, key) {
    try {
      return String(key) === SWAP_STORAGE_KEY && storage === win.localStorage;
    } catch {
      return false;
    }
  }

  // 이 문서의 원본이 지금 Ctrl 과 Cmd 를 바꿔 보내는가. 원본의 판단(켜 둔 값, 터치 Viewer 가 아님,
  // canSwapCtrlCmd)과 같다. 호스트가 Mac 일 때만 부른다.
  function pageSwaps() {
    if (pagePreference !== true) return false;
    if (doc.body && doc.body.classList.contains(TOUCH_CLASS)) return false;
    const userAgent = String(win.navigator.userAgent || '');
    if (NEVER_SWAPPING_VIEWER.test(userAgent)) return false;
    // 보는 쪽이 Mac 이면 원본은 Windows·Linux 호스트에만 바꾼다.
    return !MAC_VIEWER.test(String(win.navigator.platform || userAgent));
  }

  // ---------------------------------------------------------------- Caps Lock 상태

  // 이 PC 의 Caps Lock 은 누를 때마다 켜지고 꺼진다(페이지가 막을 수 없다). 원본은 그 상태를 키·포인터·휠
  // 프레임에 실어 보내고 Mac 은 그대로 대문자를 친다. Mac 을 조종하는 동안에는 꺼진 것으로 답한다.
  // 다른 상태(전체 화면 단축키가 보는 AltGraph 등)는 엔진의 답을 그대로 넘긴다.
  function maskCapsLockState() {
    // 휠과 포인터 이벤트는 MouseEvent 의 것을 물려받는다.
    for (const eventType of [win.KeyboardEvent, win.MouseEvent]) {
      const proto = eventType && eventType.prototype;
      if (!proto || typeof proto.getModifierState !== 'function') continue;
      const getModifierState = proto.getModifierState;
      defineValue(proto, 'getModifierState', function getModifierStateMasked(...args) {
        if (args[0] === STATE_CAPS_LOCK && isMacHost()) return false;
        return getModifierState.apply(this, args);
      });
    }
  }

  // ---------------------------------------------------------------- 키

  // 셸이 원격으로 보내려고 넣는 키(window.__tailpilot.key)와 이 스크립트가 보내는 키는 듣지 않는다.
  function isInjected() {
    return win[API_NAME].injecting === true;
  }

  // 원본이 원격으로 보낼 수 있는 입력인가. 원격 화면(#stage) 안이거나 아무것도 포커스를 갖지 않았을 때다.
  // 토큰 입력란과 패널처럼 다른 요소가 받은 키는 건드리지 않는다.
  // 원본보다 조금 넓다. 원본은 포커스 없는 키를 패널이 열려 있거나 연결 안내가 떠 있는 동안에는 보내지 않는데,
  // 여기서는 그 둘을 보지 않는다(그 요소들의 id 까지 알지 않으려는 것이다). 그래서 그때 누른 전환 키도
  // Control+Space 가 된다. 반대로 원본이 보낼 키를 놓치는 일은 없다.
  function reachesRemote(event) {
    const stage = doc.getElementById(ID_STAGE);
    if (!stage) return false;
    const target = event.target;
    const isUnclaimed = !target || target === win || target === doc || target === doc.body || target === doc.documentElement;
    return isUnclaimed || stage.contains(target);
  }

  // 한/영 키는 자판에 따라 code 가 Lang1 이거나 AltRight 다. key 로 가려낸다.
  function isSourceKey(event) {
    return event.code === CODE_CAPS_LOCK || event.key === KEY_HANGUL;
  }

  // 같이 눌린 수식 키가 있는가. 한/영 키가 오른쪽 Alt 로 알려지는 자판에서 그 키 자신은 세지 않는다.
  function hasOtherModifier(event) {
    const isAltItself = ALT_CODE.test(event.code);
    return event.shiftKey || event.ctrlKey || event.metaKey || (event.altKey && !isAltItself);
  }

  function swallow(event) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  function onKeyDown(event) {
    try {
      if (isInjected()) return;
      const isForRemote = reachesRemote(event);
      if (isForRemote) askHost();
      const isForMac = isForRemote && isMacHost() && isSourceKey(event);
      if (event.repeat) {
        // 되풀이는 처음 누름을 따라 삼킨다. Mac 으로 갈 전환 키의 되풀이는 처음 누름이 어디로 갔든 삼킨다
        // (다른 입력란에서 누른 채 원격 화면으로 옮겨 온 키를 넘기면 원본이 그 키를 누른 것으로 보낸다).
        // 여기서 삼킨 것은 적어 두지 않는다. 원본이 처음 누름을 이미 보냈다면 뗌은 원본으로 가야 한다.
        if (swallowedCodes.has(event.code) || isForMac) swallow(event);
        return;
      }
      // 새로 누른 것이다. 앞선 keyup 을 받지 못했어도(누른 채 다른 창으로 갔을 때) 여기서 다시 정한다.
      swallowedCodes.delete(event.code);
      if (!isForMac) return;
      swallow(event);
      swallowedCodes.add(event.code);
      // 다른 수식 키와 같이 눌렸으면 보내지 않는다. 보내면 Mac 에는 다른 단축키가 된다.
      if (!hasOtherModifier(event)) sendToggle();
    } catch (error) {
      debug('key remap failed', error);
    }
  }

  // 원격이 Mac 인지 알기 전에 원본이 받은 누름의 keyup 은 여기 없으므로 원본으로 간다.
  function onKeyUp(event) {
    try {
      if (isInjected() || !swallowedCodes.delete(event.code)) return;
      swallow(event);
    } catch (error) {
      debug('key remap failed', error);
    }
  }

  function onMouseDown(event) {
    try {
      if (reachesRemote(event)) askHost();
    } catch (error) {
      debug('key remap failed', error);
    }
  }

  // Control+Space 를 한 번 보낸다. 네 이벤트를 한 번에 보내므로 원격에 눌린 채 남는 키가 없다.
  // 원본이 Ctrl 과 Cmd 를 바꿔 보내는 중이면 Meta 로 넣는다. 원본이 그것을 Control 로 바꿔 보내므로
  // Mac 이 받는 것은 어느 쪽이든 같다.
  function sendToggle() {
    const api = win[API_NAME];
    const swaps = pageSwaps();
    const modifier = swaps ? CODE_META : CODE_CONTROL;
    const bits = swaps ? MOD_META : MOD_CTRL;
    if (!api.key(modifier, true, bits)) return;
    api.key(CODE_SPACE, true, bits);
    api.key(CODE_SPACE, false, bits);
    api.key(modifier, false, 0);
  }
})();
