/*
 * TailPilot Viewer shim
 *
 * TailRemote 호스트가 내려준 Viewer 페이지에, 문서가 시작될 때마다 주입하는 스크립트다.
 * - 계약: docs/ARCHITECTURE.md 4절(DOM id)과 7절(설정, 명령, 기능)
 * - 기능별 설명과 디버깅 방법: shim/README.md
 * - WebKit 보정의 출처: shim/NOTICE.md
 *
 * 빌드 단계가 없는 고전 스크립트 한 개다(ES2020, import/export 없음).
 * 기능마다 따로 감싸서 하나가 실패해도 Viewer 는 평소대로 동작한다.
 * Viewer 안에 UI 를 넣지 않고, 원본 요소를 옮기지 않는다. 가리는 것은 하나뿐이다. Android 에서 앱이
 * 작은 창(PIP)인 동안 원격 화면 위에 겹쳐 뜨는 것들이고, 작은 창에서 나오면 되돌린다.
 * 넣는 것은 잠깐 떴다 사라지는 글 둘뿐이고 이 파일에는 없다. 셸이 이 파일 뒤에 붙여 넣는
 * fullscreen-shortcut.js(전체 화면에서 나가는 단축키)와 file-transfer.js(붙여 넣은 파일과 폴더의 진행)가 띄운다.
 */
(function tailpilotViewerShim() {
  'use strict';

  const SHIM_VERSION = '0.1.1';
  const API_NAME = '__tailpilot';
  const LOG_PREFIX = '[tailpilot]';

  // 원본 계약의 DOM id 와 클래스. 바꿀 때는 upstream/contract.json 도 같이 고친다.
  const ID_STAGE = 'stage';
  const ID_CONNECTION = 'connection';
  const ID_AUTH_FORM = 'authForm';
  const ID_SOFT_KEYBOARD = 'softKeyboard';
  const ID_SCREEN = 'screen';
  const CLASS_FAILED = 'failed';
  // 원본이 「Ctrl / Cmd 바꾸기」를 적어 두는 localStorage 키. 시작할 때 한 번 읽고 '1' 이면 켠다.
  const SWAP_STORAGE_KEY = 'tailremote.swapCtrlCmd';

  // 앱이 작은 창(PIP)인 동안 <html> 에 붙이는 표시와, 그동안 무대 뒤에 이어지는 요소를 가리는 규칙.
  // 연결 상태를 알리는 카드는 남긴다. 원본 요소의 속성은 건드리지 않는다.
  const PIP_CLASS = 'tailpilot-pip';
  const PIP_RULE = `html.${PIP_CLASS} #${ID_STAGE} ~ *:not(#${ID_CONNECTION}) { visibility: hidden !important; }`;

  const REPORT_DEBOUNCE_MS = 250;
  const STATS_INTERVAL_MS = 2000;
  // 이만큼 이내의 fps 흔들림은 같은 값으로 본다. 없으면 고정 60fps 스트림도 폴링 때마다 보고가 나간다.
  const FPS_REPORT_TOLERANCE = 2;
  const HAVE_CURRENT_DATA = 2; // HTMLMediaElement.readyState
  const PEER_CONNECTED = 'connected';
  const MEDIA_EVENTS = ['playing', 'pause', 'emptied', 'ended'];
  const FULLSCREEN_EVENTS = ['fullscreenchange', 'webkitfullscreenchange'];
  const OBSERVED_ATTRIBUTES = ['hidden', 'class'];
  const TEXT_PLAIN = 'text/plain';
  const EMPTY_STREAM = Object.freeze({ codec: null, width: null, height: null, fps: null });

  // 키 수식 비트. 원본 입력 프레임의 수식 바이트와 같다.
  const MOD_SHIFT = 1;
  const MOD_CTRL = 2;
  const MOD_ALT = 4;
  const MOD_META = 8;
  const MOD_CAPS = 16;
  const KEY_LOCATION_LEFT = 1;
  const KEY_LOCATION_RIGHT = 2;
  const KEY_LOCATION_NUMPAD = 3;
  const KEY_UNIDENTIFIED = 'Unidentified';
  const LETTER_CODE = /^Key([A-Z])$/;
  const DIGIT_CODE = /^(?:Digit|Numpad)(\d)$/;
  const MODIFIER_CODE = /^(Shift|Control|Alt|Meta)(Left|Right)$/;
  const FUNCTION_KEY_CODE = /^F\d{1,2}$/;
  // code 와 key 가 같은 키.
  const SELF_NAMED_KEYS = new Set([
    'Enter', 'Escape', 'Backspace', 'Tab', 'Delete', 'Insert', 'Home', 'End', 'PageUp', 'PageDown',
    'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight',
    'CapsLock', 'NumLock', 'ScrollLock', 'ContextMenu', 'PrintScreen', 'Pause',
  ]);
  const KEY_BY_CODE = {
    Space: ' ',
    NumpadEnter: 'Enter',
    Minus: '-',
    Equal: '=',
    BracketLeft: '[',
    BracketRight: ']',
    Backslash: '\\',
    Semicolon: ';',
    Quote: "'",
    Backquote: '`',
    Comma: ',',
    Period: '.',
    Slash: '/',
  };

  const PLAYOUT_DELAY_LINE = /^a=extmap:[^\r\n]*\/playout-delay[^\r\n]*(?:\r\n|\n|$)/gm;
  const HTTP_PROTOCOL = /^https?:$/;
  const HTML_CONTENT_TYPE = /^\s*(?:text\/html|application\/xhtml\+xml)\s*(?:;|$)/i;
  const HEVC_CONTENT_TYPE = /^\s*video\/(?:h265|hevc)\s*(?:;|$)/i;
  const VIDEO_MIME_TYPE = /^video\/([\w.+-]+)/i;

  const win = window;
  const doc = win.document;
  const config = win.__TAILPILOT_CONFIG__;
  const features = config && config.features && typeof config.features === 'object' ? config.features : {};
  const isWebKit = Boolean(config) && config.engine === 'webkit';

  let latestPeer = null;
  let streamInfo = EMPTY_STREAM;
  let reportTimer = 0;
  let statsTimer = 0;
  let lastReportKey = null;
  let parsed = doc.readyState !== 'loading'; // DOMContentLoaded 를 지났는가. 읽다 말고 떠나는 문서도 readyState 는 'complete' 가 된다.
  // active: 네이티브 창이 전체 화면이다. element: 페이지가 요청한 요소. pending: 다리 응답을 기다리는 요소.
  const fullscreen = { installed: false, active: false, element: null, pending: null };
  // 작은 창(PIP)용 규칙을 담은 스타일시트. 처음 작은 창이 될 때 만든다.
  let pipSheet = null;
  // 셸이 넣는 키(injectKey)를 보내는 중인가. 전체 화면 단축키(fullscreen-shortcut.js)가 그 키를 듣지 않게 한다.
  let injecting = false;

  try {
    if (!shouldRun()) return;
    start();
  } catch (error) {
    debug('shim failed', error);
  }

  // ---------------------------------------------------------------- 시작과 공통 도구

  function shouldRun() {
    if (!config || typeof config !== 'object') return false;
    // 엔진이 스스로 그린 문서(오류 화면 등)는 http(s) 가 아니다. 설정의 출처가 무엇이든 그런 문서에서는 돌지 않는다.
    if (!HTTP_PROTOCOL.test(win.location.protocol)) return false;
    if (!isSameOrigin(win.location.origin, config.origin)) return false;
    // Windows 는 하위 프레임에도 주입한다. 상태 보고가 겹치지 않게 최상위 문서에서만 돈다.
    if (win.top !== win) return false;
    // HTML 이 아닌 문서(호스트가 페이지 대신 준 JSON 오류 등)는 Viewer 가 아니다. 종류를 알 수 없으면 HTML 로 본다.
    if (doc.contentType && !HTML_CONTENT_TYPE.test(doc.contentType)) return false;
    // 같은 문서에서 두 번째로 실행되면 아무것도 하지 않는다.
    return !win[API_NAME];
  }

  function start() {
    applySwapSetting();
    exposeApi();
    install('peer tracking', installPeerTracking);
    install('state reporting', installStateReporting);
    if (isEnabled('clipboard')) install('clipboard', installClipboard);
    if (isEnabled('fullscreen')) install('fullscreen', installFullscreen);
    if (isWebKit && isEnabled('webkitPatches')) {
      install('webkit offer patch', installOfferPatch);
      install('webkit soft keyboard guard', installSoftKeyboardGuard);
    }
    if (isEnabled('hevcSmoothPatch')) install('hevc smooth patch', installHevcSmoothPatch);
  }

  // 설정(12절 swapCtrlCmd)을 원본의 저장 값으로 적는다. 원본은 그 값을 시작할 때 한 번만 읽으므로 가장 먼저
  // 한다. 키를 바꿔 보내는 일은 원본이 한다. 셸이 값을 주지 않으면(모바일) 원본의 값을 건드리지 않는다.
  function applySwapSetting() {
    const keys = config.keys;
    if (!keys || typeof keys.swapCtrlCmd !== 'boolean') return;
    try {
      win.localStorage.setItem(SWAP_STORAGE_KEY, keys.swapCtrlCmd ? '1' : '0');
    } catch (error) {
      debug('swap setting was not written', error);
    }
  }

  function install(name, installer) {
    try {
      installer();
      debug('installed:', name);
    } catch (error) {
      debug('skipped:', name, error);
    }
  }

  function isEnabled(name) {
    return features[name] === true;
  }

  function debug(...args) {
    if (!config || config.debug !== true) return;
    try {
      win.console.debug(LOG_PREFIX, ...args);
    } catch {
      // 콘솔을 쓸 수 없어도 Viewer 동작에는 영향이 없다.
    }
  }

  // 셸은 포트를 항상 적고(":443"), location.origin 은 기본 포트를 생략한다. 둘을 같게 본다.
  function normalizeOrigin(value) {
    const text = String(value || '').trim().toLowerCase();
    if (text.startsWith('https://') && text.endsWith(':443')) return text.slice(0, -':443'.length);
    if (text.startsWith('http://') && text.endsWith(':80')) return text.slice(0, -':80'.length);
    return text;
  }

  function isSameOrigin(actual, expected) {
    const normalized = normalizeOrigin(actual);
    return normalized !== '' && normalized === normalizeOrigin(expected);
  }

  // 다리는 부를 때마다 새로 찾는다. Tauri 가 자기 스크립트를 shim 보다 늦게 넣어도 된다.
  function hasBridge() {
    try {
      const internals = win.__TAURI_INTERNALS__;
      return Boolean(internals) && typeof internals.invoke === 'function';
    } catch {
      return false;
    }
  }

  /** 네이티브 호출은 이 함수로만 한다. 다리가 없거나 실패하면 거절된 프라미스를 돌려준다. */
  function bridge(command, args) {
    try {
      if (!hasBridge()) return Promise.reject(new Error('TailPilot: native bridge is unavailable'));
      return Promise.resolve(win.__TAURI_INTERNALS__.invoke(command, args === undefined ? {} : args));
    } catch (error) {
      return Promise.reject(error);
    }
  }

  function invokeAsync(fn, args) {
    try {
      return Promise.resolve(fn(...args));
    } catch (error) {
      return Promise.reject(error);
    }
  }

  /** 후보를 차례로 시도해 처음 성공한 결과를 돌려준다. 모두 실패하면 첫 오류로 거절한다. */
  function firstWorking(candidates, args) {
    const available = candidates.filter((candidate) => typeof candidate === 'function');
    const attempt = (index, firstError) => {
      if (index >= available.length) return Promise.reject(firstError);
      return invokeAsync(available[index], args).catch((error) => {
        debug('falling back after', error);
        return attempt(index + 1, index === 0 ? error : firstError);
      });
    };
    return attempt(0, new Error('TailPilot: no implementation available'));
  }

  function boundMethod(target, name) {
    return target && typeof target[name] === 'function' ? target[name].bind(target) : null;
  }

  function defineValue(target, name, value) {
    Object.defineProperty(target, name, { value, writable: true, configurable: true, enumerable: false });
  }

  function defineGetter(target, name, get) {
    Object.defineProperty(target, name, { get, configurable: true, enumerable: true });
  }

  function inheritedGetter(object, name) {
    for (let owner = object; owner; owner = Object.getPrototypeOf(owner)) {
      const descriptor = Object.getOwnPropertyDescriptor(owner, name);
      if (descriptor) return typeof descriptor.get === 'function' ? descriptor.get : null;
    }
    return null;
  }

  // 엔진은 참조가 끊긴 DOM 래퍼 객체를 다시 만들 수 있고, 그러면 객체에 직접 붙인 속성이 사라진다.
  // 그래서 navigator 에 달린 객체는 인터페이스 프로토타입을 고친다.
  // 평범한 객체(프로토타입이 Object.prototype 이라 그 위가 없다)면 객체 자신을 고친다.
  function patchTarget(object) {
    const proto = Object.getPrototypeOf(object);
    return proto && Object.getPrototypeOf(proto) !== null ? proto : object;
  }

  function byId(id) {
    return doc.getElementById(id);
  }

  function exposeApi() {
    const api = Object.freeze({
      version: SHIM_VERSION,
      key: injectKey,
      exit: exitViewer,
      onNativeFullscreen,
      onPictureInPicture,
      get injecting() {
        return injecting;
      },
    });
    Object.defineProperty(win, API_NAME, { value: api, writable: false, configurable: false, enumerable: false });
  }

  function exitViewer() {
    return bridge('viewer_exit').then(
      () => true,
      (error) => {
        debug('viewer_exit failed', error);
        return false;
      },
    );
  }

  // ---------------------------------------------------------------- 상태 보고

  function installStateReporting() {
    if (!parsed) sendEarlyReport();
    win.addEventListener('pagehide', flushReport);
    win.addEventListener('pageshow', (event) => {
      if (!event || !event.persisted) return;
      // 뒤로 가기 캐시에서 되살아난 문서다. 셸은 떠날 때 이 Viewer 를 닫힌 것으로 처리했을 수 있으므로
      // 마지막에 보낸 내용을 잊어서, 같은 상태라도 다시 알린다.
      lastReportKey = null;
      scheduleReport();
    });
    doc.addEventListener('DOMContentLoaded', () => ((parsed = true), sendReport(false))); // 디바운스를 기다리지 않는다.
    // 미디어 이벤트는 버블링하지 않으므로 캡처 단계에서 듣는다. video#screen 이 아직 없어도 된다.
    for (const type of MEDIA_EVENTS) doc.addEventListener(type, scheduleReport, true);
    if (typeof win.MutationObserver === 'function') {
      // 문서 전체를 본다. 원본이 요소를 갈아 끼워도 놓치지 않고, <title> 변경도 여기로 들어온다.
      new win.MutationObserver(scheduleReport).observe(doc, {
        subtree: true,
        childList: true,
        characterData: true,
        attributes: true,
        attributeFilter: OBSERVED_ATTRIBUTES,
      });
    }
    scheduleReport();
  }

  // 문서가 시작될 때 들어왔으면 그 사실만 곧바로 한 번 알린다(early). 데스크톱의 셸은 이때 창을 보여, 원본이 처음
  // 0.4초 동안 애니메이션 프레임으로 화면 주사율을 잴 수 있게 한다. 페이지의 상태는 싣지 않고, 다시 보내지도 않는다.
  function sendEarlyReport() {
    const report = { phase: 'connecting', title: null, ...EMPTY_STREAM, origin: win.location.origin, early: true };
    debug('early report', report);
    bridge('viewer_report', report).catch((error) => debug('early viewer_report failed', error));
  }

  // 요소 자신과 조상 어디에도 hidden 이 없으면 보이는 것으로 친다(원본 CSS 는 [hidden] 을 display:none 으로 둔다).
  function isShown(element) {
    return Boolean(element) && typeof element.closest === 'function' && element.closest('[hidden]') === null;
  }

  function hasLiveStream() {
    if (latestPeer && latestPeer.connectionState === PEER_CONNECTED) return true;
    const video = byId(ID_SCREEN);
    return Boolean(video) && video.paused === false && video.ended !== true && video.readyState >= HAVE_CURRENT_DATA;
  }

  function computePhase() {
    if (isShown(byId(ID_AUTH_FORM))) return 'auth';
    const connection = byId(ID_CONNECTION);
    const overlayShown = isShown(connection);
    if (overlayShown && connection.classList.contains(CLASS_FAILED)) return 'failed';
    if (!overlayShown && hasLiveStream()) return 'connected';
    return 'connecting';
  }

  function scheduleReport() {
    if (reportTimer) return;
    reportTimer = win.setTimeout(() => {
      reportTimer = 0;
      sendReport(false);
    }, REPORT_DEBOUNCE_MS);
  }

  // 문서를 떠날 때는 디바운스를 기다리지 않고 마지막 상태를 한 번 더 보낸다. 도착은 보장되지 않는다.
  function flushReport() {
    if (reportTimer) {
      win.clearTimeout(reportTimer);
      reportTimer = 0;
    }
    sendReport(true);
  }

  function sendReport(force) {
    try {
      if (!parsed) return; // 셸이 첫 보고를 받고 페이지를 보이므로 다 읽은 문서만 알린다. pagehide 때도 같다.
      const phase = computePhase();
      const connected = phase === 'connected';
      syncStatsPolling(connected);
      // origin 은 이 문서 자신의 출처다. 셸이 그 창의 열기에 등록한 출처와 견주어, 떠나는 문서의 보고를 가려낸다.
      const { codec, width, height, fps } = connected ? streamInfo : EMPTY_STREAM;
      const report = { phase, title: doc.title || null, codec, width, height, fps, origin: win.location.origin };
      const key = JSON.stringify(report);
      if (!force && key === lastReportKey) return;
      lastReportKey = key;
      debug('report', report);
      bridge('viewer_report', report).catch((error) => {
        // 실패한 보고는 잊어서, 다음 평가 때 같은 상태라도 다시 보내게 한다.
        if (lastReportKey === key) lastReportKey = null;
        debug('viewer_report failed', error);
      });
    } catch (error) {
      debug('report failed', error);
    }
  }

  // ---------------------------------------------------------------- 스트림 정보

  function installPeerTracking() {
    const Original = win.RTCPeerConnection;
    if (typeof Original !== 'function') return;
    // Proxy 는 prototype, 정적 멤버(generateCertificate), instanceof 를 원래 생성자 그대로 넘긴다.
    const Wrapped = new Proxy(Original, {
      construct(target, args, newTarget) {
        const peer = Reflect.construct(target, args, newTarget === Wrapped ? target : newTarget);
        try {
          trackPeer(peer);
        } catch (error) {
          debug('peer tracking failed', error);
        }
        return peer;
      },
    });
    defineValue(win, 'RTCPeerConnection', Wrapped);
    defineValue(Original.prototype, 'constructor', Wrapped);
  }

  function trackPeer(peer) {
    latestPeer = peer;
    if (typeof peer.addEventListener === 'function') {
      // 원본은 onconnectionstatechange 속성을 쓰므로 리스너를 따로 붙여도 겹치지 않는다.
      peer.addEventListener('connectionstatechange', scheduleReport);
    }
    scheduleReport();
  }

  function syncStatsPolling(connected) {
    const shouldPoll = connected && isEnabled('stats') && Boolean(latestPeer);
    if (shouldPoll && !statsTimer) {
      statsTimer = win.setInterval(pollStats, STATS_INTERVAL_MS);
      pollStats();
    } else if (!shouldPoll && statsTimer) {
      win.clearInterval(statsTimer);
      statsTimer = 0;
    }
    if (!connected) streamInfo = EMPTY_STREAM;
  }

  function pollStats() {
    const peer = latestPeer;
    // 다시 연결하는 동안에는 이전 값을 그대로 둔다.
    if (!peer || peer.connectionState !== PEER_CONNECTED || typeof peer.getStats !== 'function') return;
    invokeAsync(() => peer.getStats(), [])
      .then((stats) => {
        if (peer !== latestPeer || !statsTimer) return;
        const next = readStreamInfo(stats);
        if (!next || isSameStream(next, streamInfo)) return;
        streamInfo = next;
        scheduleReport();
      })
      .catch((error) => debug('getStats failed', error));
  }

  function readStreamInfo(stats) {
    let inbound = null;
    stats.forEach((entry) => {
      const isVideo = entry && (entry.kind === 'video' || entry.mediaType === 'video');
      if (isVideo && entry.type === 'inbound-rtp') inbound = entry;
    });
    if (!inbound) return null;
    const codec = inbound.codecId ? stats.get(inbound.codecId) : null;
    const video = byId(ID_SCREEN);
    return {
      codec: codecName(codec && codec.mimeType),
      width: positiveInteger(inbound.frameWidth) || positiveInteger(video && video.videoWidth),
      height: positiveInteger(inbound.frameHeight) || positiveInteger(video && video.videoHeight),
      fps: Number.isFinite(inbound.framesPerSecond) ? Math.round(inbound.framesPerSecond) : null,
    };
  }

  // reported 는 마지막으로 보고한 값이다. 같다고 판단하면 그 값을 그대로 두므로 조금씩 변해도 놓치지 않는다.
  function isSameStream(next, reported) {
    const sameSize = next.width === reported.width && next.height === reported.height;
    return next.codec === reported.codec && sameSize && isSameFps(next.fps, reported.fps);
  }

  function isSameFps(next, reported) {
    if (next === null || reported === null) return next === reported;
    return Math.abs(next - reported) <= FPS_REPORT_TOLERANCE;
  }

  // 'video/H265' → 'H265', 'video/H264' → 'H264'. 다른 코덱은 대문자 이름을 그대로 넘긴다.
  function codecName(mimeType) {
    const match = VIDEO_MIME_TYPE.exec(String(mimeType || ''));
    if (!match) return null;
    const name = match[1].replace(/[^a-z0-9]/gi, '').toUpperCase();
    if (name === 'HEVC') return 'H265';
    return name || null;
  }

  function positiveInteger(value) {
    return Number.isFinite(value) && value > 0 ? Math.round(value) : null;
  }

  // ---------------------------------------------------------------- 클립보드

  function installClipboard() {
    const nav = win.navigator;
    // 평문 HTTP(LAN 모드)는 보안 컨텍스트가 아니라서 navigator.clipboard 가 없다.
    const existing = nav.clipboard || null;
    const native = {
      readText: boundMethod(existing, 'readText'),
      writeText: boundMethod(existing, 'writeText'),
      read: boundMethod(existing, 'read'),
      write: boundMethod(existing, 'write'),
    };
    const readBridgeText = () =>
      bridge('viewer_clipboard_read').then((value) => (typeof value === 'string' ? value : ''));
    const writeBridgeText = (text) =>
      bridge('viewer_clipboard_write', { text: String(text) }).then(() => undefined);
    const readBridgeItems = () =>
      canBuildClipboardItems() ? readBridgeText().then(toClipboardItems) : Promise.resolve([]);
    const writeBridgeItems = (items) => plainTextOf(items).then(writeBridgeText);
    // WebKit 의 원래 read()/readText() 는 「붙여넣기」 확인 단추를 띄우고, 사용자가 누를 때까지 끝나지 않는다.
    // 원본은 그 프라미스를 기다리는 동안 입력을 모두 미룬다. 그래서 WebKit 에서는 다리가 있는 한 셸이
    // 거절해도(글자가 없음, 창이 뒤에 있음) 원래 구현으로 넘어가지 않고, 다리가 아예 없을 때만 쓴다.
    const nativeReader = (name) => (isWebKit && hasBridge() ? null : native[name]);
    // 다른 엔진의 read() 는 이미지도 읽을 수 있는 원래 구현을 먼저 쓰고, 거절되면 글자만 돌려준다.
    const readSources = () => (isWebKit ? [readBridgeItems, nativeReader('read')] : [native.read, readBridgeItems]);

    const patched = {
      readText: () => firstWorking([readBridgeText, nativeReader('readText')], []),
      writeText: (text) => firstWorking([writeBridgeText, native.writeText], [text]),
      read: (...args) => firstWorking(readSources(), args),
      write: (items) => firstWorking([native.write, writeBridgeItems], [items]),
    };
    if (!existing) {
      defineGetter(patchTarget(nav), 'clipboard', () => patched);
      return;
    }
    const target = patchTarget(existing);
    for (const name of Object.keys(patched)) defineValue(target, name, patched[name]);
  }

  function canBuildClipboardItems() {
    return typeof win.ClipboardItem === 'function' && typeof win.Blob === 'function';
  }

  function toClipboardItems(text) {
    if (!text) return [];
    return [new win.ClipboardItem({ [TEXT_PLAIN]: new win.Blob([text], { type: TEXT_PLAIN }) })];
  }

  function plainTextOf(items) {
    const item = Array.from(items || []).find(
      (entry) => entry && typeof entry.getType === 'function' && Array.from(entry.types || []).includes(TEXT_PLAIN),
    );
    if (!item) {
      return Promise.reject(new Error('TailPilot: only text/plain can be written to the native clipboard'));
    }
    return Promise.resolve(item.getType(TEXT_PLAIN)).then((data) => (typeof data === 'string' ? data : data.text()));
  }

  // ---------------------------------------------------------------- 전체 화면

  function installFullscreen() {
    const elementProto = win.Element.prototype;
    const original = {
      request: elementProto.requestFullscreen,
      webkitRequest: elementProto.webkitRequestFullscreen,
      exit: doc.exitFullscreen,
      webkitExit: doc.webkitExitFullscreen,
      element: inheritedGetter(doc, 'fullscreenElement'),
      webkitElement: inheritedGetter(doc, 'webkitFullscreenElement'),
    };
    // 네이티브 전체 화면이 아닐 때는 원래 값을 따른다(다리가 실패해 요소 전체 화면으로 넘어간 경우).
    const currentElement = (getter) => {
      if (fullscreen.active) return fullscreen.element || doc.documentElement;
      return getter ? getter.call(doc) : null;
    };
    const logFailure = (error) => debug('fullscreen call failed', error);

    defineValue(elementProto, 'requestFullscreen', function requestFullscreen(...args) {
      return enterFullscreen(this, [original.request, original.webkitRequest], args);
    });
    // 접두사가 붙은 옛 메서드는 값을 돌려주지 않는다.
    defineValue(elementProto, 'webkitRequestFullscreen', function webkitRequestFullscreen(...args) {
      enterFullscreen(this, [original.webkitRequest, original.request], args).catch(logFailure);
    });
    defineValue(doc, 'exitFullscreen', () => leaveFullscreen([original.exit, original.webkitExit]));
    defineValue(doc, 'webkitExitFullscreen', () => {
      leaveFullscreen([original.webkitExit, original.exit]).catch(logFailure);
    });
    defineGetter(doc, 'fullscreenElement', () => currentElement(original.element));
    defineGetter(doc, 'webkitFullscreenElement', () => currentElement(original.webkitElement || original.element));
    // 네이티브 창은 언제나 전체 화면이 될 수 있다. 원본은 이 값이 거짓이면 전체 화면 단추를 숨긴다.
    defineGetter(doc, 'fullscreenEnabled', () => true);
    fullscreen.installed = true;
  }

  function enterFullscreen(element, originals, args) {
    fullscreen.pending = element;
    return bridge('viewer_set_fullscreen', { on: true }).then(
      () => {
        fullscreen.pending = null;
        setFullscreen(true, element);
      },
      (error) => {
        fullscreen.pending = null;
        debug('native fullscreen failed, using the original', error);
        return callOriginal(originals, element, args, error);
      },
    );
  }

  function leaveFullscreen(originals) {
    if (!fullscreen.active) return callOriginal(originals, doc, [], null);
    return bridge('viewer_set_fullscreen', { on: false }).then(
      () => setFullscreen(false, null),
      (error) => callOriginal(originals, doc, [], error),
    );
  }

  /** 원래 구현 가운데 있는 것을 부른다. 하나도 없으면 넘겨받은 오류로 거절한다(오류가 없으면 그냥 끝낸다). */
  function callOriginal(originals, target, args, error) {
    const fn = originals.find((candidate) => typeof candidate === 'function');
    if (fn) return invokeAsync(() => fn.apply(target, args), []);
    return error ? Promise.reject(error) : Promise.resolve();
  }

  function setFullscreen(on, element) {
    const next = on ? element || null : null;
    if (fullscreen.active === on && fullscreen.element === next) return;
    const target = on ? next : fullscreen.element;
    fullscreen.active = on;
    fullscreen.element = next;
    dispatchFullscreenChange(target);
  }

  function dispatchFullscreenChange(element) {
    const target = element && element.isConnected ? element : doc;
    for (const type of FULLSCREEN_EVENTS) {
      try {
        target.dispatchEvent(new win.Event(type, { bubbles: true, composed: true }));
      } catch (error) {
        debug('fullscreen event failed', type, error);
      }
    }
  }

  /** 셸이 부른다. OS 가 스스로 전체 화면에 들어가거나 나왔을 때 페이지 상태를 맞춘다. */
  function onNativeFullscreen(on) {
    try {
      const next = Boolean(on);
      // 페이지가 요청해 이미 맞춰진 상태면 이벤트를 다시 내지 않는다.
      if (!fullscreen.installed || next === fullscreen.active) return;
      setFullscreen(next, next ? fullscreen.pending : null);
    } catch (error) {
      debug('onNativeFullscreen failed', error);
    }
  }

  // ---------------------------------------------------------------- 작은 창(PIP)

  /**
   * 셸이 부른다(Android). 앱이 작은 창(PIP)이 됐을 때와 거기서 나왔을 때다.
   * 작은 창인 동안에는 원격 화면 위에 겹쳐 뜨는 것(도구 막대, 터치용 단추)을 가려 화면만 남긴다.
   * 가릴 수 없으면(원본의 구조가 다르다, 엔진이 받지 않는다) 페이지를 그대로 둔다.
   */
  function onPictureInPicture(on) {
    try {
      const root = doc.documentElement;
      if (!on) {
        root.classList.remove(PIP_CLASS);
        return;
      }
      if (!isPictureInsideStage()) return;
      adoptPipSheet();
      root.classList.add(PIP_CLASS);
    } catch (error) {
      debug('onPictureInPicture failed', error);
    }
  }

  /** 원격 화면이 무대 안에 있는가. 밖에 있으면 무대 뒤를 가리는 규칙이 화면까지 가릴 수 있다. */
  function isPictureInsideStage() {
    const stage = byId(ID_STAGE);
    const screen = byId(ID_SCREEN);
    return Boolean(stage && screen && stage.contains(screen));
  }

  /** 가리는 규칙을 문서에 한 번만 붙인다. 페이지에 요소를 넣지 않으려고 스크립트로 만든 스타일시트를 쓴다. */
  function adoptPipSheet() {
    if (pipSheet) return;
    const sheet = new win.CSSStyleSheet();
    sheet.replaceSync(PIP_RULE);
    doc.adoptedStyleSheets = [...doc.adoptedStyleSheets, sheet];
    pipSheet = sheet;
  }

  // ---------------------------------------------------------------- WebKit 보정과 HEVC 보정

  // WebKit 에서 playout-delay 확장과 jitterBufferTarget 변경이 겹치면 영상이 멈출 수 있다.
  // 제안(offer)에서 이 확장 줄만 빼면 호스트도 쓰지 않는다.
  function installOfferPatch() {
    const proto = win.RTCPeerConnection && win.RTCPeerConnection.prototype;
    if (!proto || typeof proto.createOffer !== 'function') return;
    const createOffer = proto.createOffer;
    defineValue(proto, 'createOffer', function patchedCreateOffer(...args) {
      const result = createOffer.apply(this, args);
      if (!result || typeof result.then !== 'function') return result;
      return result.then(withoutPlayoutDelay);
    });
  }

  function withoutPlayoutDelay(offer) {
    if (!offer || typeof offer.sdp !== 'string') return offer;
    const sdp = offer.sdp.replace(PLAYOUT_DELAY_LINE, '');
    return sdp === offer.sdp ? offer : { type: offer.type, sdp };
  }

  // WebKit 은 setSelectionRange 를 부른 입력란에 포커스를 준다. 원본은 #softKeyboard 가 포커스를 잃을 때
  // 이 함수를 부르므로, 막지 않으면 포커스가 #softKeyboard 에 갇히고 붙여넣은 글자가 두 번 입력된다.
  function installSoftKeyboardGuard() {
    const proto = win.HTMLTextAreaElement && win.HTMLTextAreaElement.prototype;
    if (!proto || typeof proto.setSelectionRange !== 'function') return;
    const setSelectionRange = proto.setSelectionRange;
    defineValue(proto, 'setSelectionRange', function guardedSetSelectionRange(...args) {
      if (this && this.id === ID_SOFT_KEYBOARD && doc.activeElement !== this) return undefined;
      return setSelectionRange.apply(this, args);
    });
  }

  // 원본의 자동 코덱 선택은 supported && smooth && powerEfficient 일 때만 HEVC 를 고른다.
  // 하드웨어 디코딩인데도 smooth 만 거짓으로 답하는 엔진에서 H.264 로 떨어지는 것을 막는다.
  function installHevcSmoothPatch() {
    const capabilities = win.navigator.mediaCapabilities;
    if (!capabilities || typeof capabilities.decodingInfo !== 'function') return;
    const decodingInfo = capabilities.decodingInfo;
    defineValue(patchTarget(capabilities), 'decodingInfo', function patchedDecodingInfo(...args) {
      return invokeAsync(() => decodingInfo.apply(this, args), []).then((info) =>
        needsSmoothFix(args[0], info) ? { ...info, smooth: true } : info,
      );
    });
  }

  function needsSmoothFix(query, info) {
    const video = Boolean(query) && query.type === 'webrtc' && query.video;
    const isWebrtcHevc = Boolean(video) && HEVC_CONTENT_TYPE.test(String(video.contentType || ''));
    if (!isWebrtcHevc || !info) return false;
    return info.supported === true && info.powerEfficient === true && info.smooth === false;
  }

  // ---------------------------------------------------------------- 키 주입

  /** 셸이 부른다. #stage 에 키 이벤트를 보낸다. 원본 키 처리기는 isTrusted 를 보지 않는다. */
  function injectKey(code, down, mods) {
    try {
      const stage = byId(ID_STAGE);
      if (!stage || typeof code !== 'string' || code === '') return false;
      const bits = Number(mods) || 0;
      const shift = Boolean(bits & MOD_SHIFT);
      const caps = Boolean(bits & MOD_CAPS);
      const event = new win.KeyboardEvent(down ? 'keydown' : 'keyup', {
        code,
        key: keyForCode(code, shift !== caps),
        location: locationForCode(code),
        shiftKey: shift,
        ctrlKey: Boolean(bits & MOD_CTRL),
        altKey: Boolean(bits & MOD_ALT),
        metaKey: Boolean(bits & MOD_META),
        modifierCapsLock: caps,
        repeat: false,
        bubbles: true,
        cancelable: true,
        composed: true,
        view: win,
      });
      ensureCapsLockState(event, caps);
      injecting = true;
      stage.dispatchEvent(event);
      return true;
    } catch (error) {
      debug('key injection failed', error);
      return false;
    } finally {
      injecting = false;
    }
  }

  // 원본은 code 로 키를 가려낸다. key 는 참고 값이라 알 수 있는 만큼만 채운다.
  function keyForCode(code, upperCase) {
    const letter = LETTER_CODE.exec(code);
    if (letter) return upperCase ? letter[1] : letter[1].toLowerCase();
    const digit = DIGIT_CODE.exec(code);
    if (digit) return digit[1];
    const modifier = MODIFIER_CODE.exec(code);
    if (modifier) return modifier[1];
    if (Object.prototype.hasOwnProperty.call(KEY_BY_CODE, code)) return KEY_BY_CODE[code];
    return SELF_NAMED_KEYS.has(code) || FUNCTION_KEY_CODE.test(code) ? code : KEY_UNIDENTIFIED;
  }

  function locationForCode(code) {
    if (code.startsWith('Numpad')) return KEY_LOCATION_NUMPAD;
    const modifier = MODIFIER_CODE.exec(code);
    if (!modifier) return 0;
    return modifier[2] === 'Left' ? KEY_LOCATION_LEFT : KEY_LOCATION_RIGHT;
  }

  // 엔진이 modifierCapsLock 초기값을 무시해도 getModifierState('CapsLock') 이 caps 비트를 따르게 한다.
  function ensureCapsLockState(event, caps) {
    const hasNative = typeof event.getModifierState === 'function';
    if (hasNative && event.getModifierState('CapsLock') === caps) return;
    const nativeState = hasNative ? event.getModifierState.bind(event) : () => false;
    defineValue(event, 'getModifierState', (name) => (name === 'CapsLock' ? caps : nativeState(name)));
  }
})();
