/*
 * TailPilot Viewer shim: 보내는 파일의 이름과 안내
 *
 * 셸이 데스크톱(macOS, Windows, Linux) 어디서나 본체(viewer-shim.js) 뒤에 붙여 넣는다. Android 에는 넣지 않는다.
 * - 계약: docs/ARCHITECTURE.md 7절(「파일 보내기」), upstream/contract.json 의 viewer.files.*
 * - 설명: shim/README.md 의 「보내는 파일의 이름과 안내」
 *
 * 파일을 올리는 것은 원본이다. 이 스크립트는 그 요청이 지나갈 때 두 가지만 한다.
 * 1. macOS 는 파일 이름의 한글을 자모로 풀어서(NFD) 주고, Windows 호스트는 받은 대로 저장해 탐색기에 자모가
 *    따로 보인다. 그래서 이름을 완성형(NFC)으로 바꿔 보낸다.
 * 2. 붙여 넣은 파일은 원본이 진행도 취소도 알리지 않는다. 그래서 화면 위쪽에 짧은 글로 알린다.
 *    끌어 놓은 파일은 원본에 진행 표시가 있으므로 알리지 않는다.
 *
 * 붙여 넣은 폴더는 뒤에 붙는 folder-paste.js 가 올린다. 그 스크립트는 안내를 이 스크립트에 맡긴다(createHook).
 *
 * 안내는 포인터 입력도 포커스도 받지 않는다(원격 화면이 포커스를 잃으면 원본이 붙여넣기를 취소한다).
 * 원본의 요소 안이 아니라 <html> 바로 아래에 두고, 원본의 DOM id 는 쓰지 않는다. 파일의 내용은 보지 않는다.
 */
(function tailpilotFileTransfer() {
  'use strict';

  const API_NAME = '__tailpilot';
  const MARK_NAME = '__tailpilotFileTransfer';
  const LOG_PREFIX = '[tailpilot]';

  // 원본 계약(upstream/contract.json 의 viewer.files.*). 헤더 이름은 소문자로 견준다.
  const METHOD_POST = 'POST';
  const UPLOAD_PATH = '/api/files/upload';
  const COMMIT_PATH = '/api/clipboard';
  const COMMIT_FILES_KEY = '"files"';
  const HEADER_FILENAME = 'x-filename';
  const HEADER_RELATIVE_PATH = 'x-relative-path';
  const HEADER_TRANSFER_ID = 'x-transfer-id';
  const HEADER_DESTINATION = 'x-destination';
  const DESTINATION_CLIPBOARD = 'clipboard';
  // 원본이 스스로 끊는 때. 사용자가 취소한 것과 달리 원본이 오류를 알리므로 우리는 취소라고 하지 않는다.
  const VIEWER_STALL_MS = 10000;
  const VIEWER_COMMIT_TIMEOUT_MS = 5000;
  const CLOCK_SLACK_MS = 100;

  const COMPOSED = 'NFC';
  const ABORT_ERROR = 'AbortError';

  const ANNOUNCE_MS = 250;
  const SENT_MS = 3000;
  const CANCELLED_MS = 4000;
  // 올리기가 끝나면 원본은 곧바로 다음 파일이나 클립보드 요청을 보낸다. 이만큼 아무것도 없으면 안내를 치운다.
  const NEXT_STEP_MS = 1000;
  const NAME_MAX = 40;
  const NAME_TAIL = 12;
  const ELLIPSIS = '…';

  const KOREAN = 'ko';
  const ENGLISH = 'en';
  const TEXT = {
    ko: {
      sending: (name, percent) => `파일을 보내는 중: ${name}${percent}`,
      sentOne: (name) => `파일을 보냈습니다: ${name}`,
      sentMany: (count) => `파일 ${count}개를 보냈습니다`,
      sendingFolder: (name, count) => `폴더를 보내는 중: ${name}${count}`,
      sentFolder: (name) => `폴더를 보냈습니다: ${name}`,
      cancelled: '파일 보내기가 취소됐습니다',
    },
    en: {
      sending: (name, percent) => `Sending ${name}${percent}`,
      sentOne: (name) => `Sent ${name}`,
      sentMany: (count) => `Sent ${count} files`,
      sendingFolder: (name, count) => `Sending folder ${name}${count}`,
      sentFolder: (name) => `Sent folder ${name}`,
      cancelled: 'Sending the file was cancelled',
    },
  };
  // 모두 !important 로 넣는다. 페이지의 스타일이 안내를 키우거나 포인터를 받게 만들지 못한다.
  // top: 원본의 도구 막대는 54px(좁은 창과 터치 화면은 62px), 전체 화면 안내는 58px 에서 끝난다. 그 아래에 둔다.
  const NOTICE_STYLE = [
    ['all', 'initial'],
    ['position', 'fixed'],
    ['top', '72px'],
    ['left', '50%'],
    ['transform', 'translateX(-50%)'],
    ['z-index', '2147483647'],
    ['box-sizing', 'border-box'],
    ['width', 'max-content'],
    ['max-width', '90vw'],
    ['padding', '8px 14px'],
    ['border-radius', '8px'],
    ['background', 'rgba(0, 0, 0, 0.78)'],
    ['color', '#fff'],
    ['font', '13px/1.4 system-ui, sans-serif'],
    ['font-variant-numeric', 'tabular-nums'],
    ['text-align', 'center'],
    ['overflow-wrap', 'anywhere'],
    ['pointer-events', 'none'],
    ['user-select', 'none'],
  ];

  const win = window;
  const doc = win.document;
  const config = win.__TAILPILOT_CONFIG__;

  // 올리기 요청마다 지금까지 붙은 헤더(이름은 소문자). 올리기가 아닌 요청은 들어 있지 않다.
  const uploads = new WeakMap();
  // 지금 보내는 붙여넣기 하나. 원본은 붙여넣기를 하나씩 차례로 보낸다. 없으면 null.
  let paste = null;
  let announceTimer = 0;
  let nextStepTimer = 0;
  let notice = null;
  let noticeTimer = 0;

  attempt(() => {
    if (shouldRun()) start();
  });

  // 본체가 이 문서를 맡았을 때만 돈다(본체가 출처와 최상위 문서인지를 이미 확인했다). 두 번 돌지 않는다.
  function shouldRun() {
    return Boolean(win[API_NAME]) && !win[MARK_NAME];
  }

  function start() {
    // 이름은 올리기와 클립보드 요청에서 똑같이 바뀌어야 한다. 한쪽을 감쌀 수 없으면 둘 다 그대로 둔다.
    if (typeof win.fetch !== 'function' || typeof win.XMLHttpRequest !== 'function') return;
    const hook = createHook();
    Object.defineProperty(win, MARK_NAME, { value: hook, writable: false, configurable: false, enumerable: false });
    wrapUploads(win.XMLHttpRequest.prototype);
    wrapCommit(win.fetch);
  }

  /**
   * folder-paste.js 에 내주는 것. 그 스크립트는 원본이 폴더를 올리려는 요청을 보내지 않고 붙들어 두고, 그 요청에
   * 진행과 결과의 이벤트를 대신 낸다. 그래서 폴더의 안내도 파일과 같은 길로 이어진다.
   */
  function createHook() {
    return Object.freeze({
      /** 올리기 요청에 지금까지 붙은 헤더(이름은 소문자). 올리기가 아니면 undefined. */
      headersOf: (xhr) => uploads.get(xhr),
      /** 붙든 요청의 안내를 시작한다. 보낸 파일의 안내와 같은 때에 뜨고 사라진다. */
      holdFolder: (xhr) => attempt(() => {
        watchUpload(xhr);
        beginUpload(xhr, { count: '' });
      }),
      /** 폴더 안의 것 가운데 몇을 보냈는지. */
      countFolder: (xhr, done, total) => attempt(() => {
        if (!paste || paste.xhr !== xhr) return;
        paste = { ...paste, folder: { count: ` ${done}/${total}` } };
        showSending();
      }),
    });
  }

  function debug(...args) {
    if (!config || config.debug !== true) return;
    try {
      win.console.debug(LOG_PREFIX, ...args);
    } catch {
      // 콘솔을 쓸 수 없어도 Viewer 동작에는 영향이 없다.
    }
  }

  // 우리 일이 실패해도 원본의 요청은 그대로 나가야 한다.
  function attempt(work) {
    try {
      return work();
    } catch (error) {
      debug('file transfer failed', error);
      return undefined;
    }
  }

  // ---------------------------------------------------------------- 지나가는 요청

  // 올리기가 아닌 요청은 인자, 돌려주는 값, 던지는 오류까지 엔진의 것 그대로다.
  function wrapUploads(proto) {
    const { open: nativeOpen, setRequestHeader: nativeSetRequestHeader, send: nativeSend } = proto;
    proto.open = function open(method, url) {
      const result = nativeOpen.apply(this, arguments);
      attempt(() => noteOpen(this, method, url));
      return result;
    };
    proto.setRequestHeader = function setRequestHeader(name, value) {
      const fixed = attempt(() => noteHeader(this, name, value));
      return nativeSetRequestHeader.apply(this, fixed || arguments);
    };
    proto.send = function send() {
      attempt(() => watchUpload(this));
      const result = nativeSend.apply(this, arguments);
      attempt(() => beginUpload(this));
      return result;
    };
  }

  function noteOpen(xhr, method, url) {
    if (method === METHOD_POST && url === UPLOAD_PATH) uploads.set(xhr, {});
    else uploads.delete(xhr);
  }

  /** 헤더를 적어 두고, 이름을 고쳐야 하면 고친 인자를 돌려준다. */
  function noteHeader(xhr, name, value) {
    const headers = uploads.get(xhr);
    if (!headers) return undefined;
    const key = String(name).toLowerCase();
    const isName = key === HEADER_FILENAME || key === HEADER_RELATIVE_PATH;
    const sent = isName ? composeEncoded(value) : value;
    uploads.set(xhr, { ...headers, [key]: sent });
    return sent === value ? undefined : [name, sent];
  }

  /** 퍼센트로 적힌 이름을 완성형으로 바꾼다. 이미 완성형이거나 풀리지 않는 값은 받은 그대로 돌려준다. */
  function composeEncoded(value) {
    const name = decodeName(value);
    const composed = name.normalize(COMPOSED);
    return composed === name ? value : encodeURIComponent(composed);
  }

  function decodeName(value) {
    try {
      return decodeURIComponent(value);
    } catch {
      return String(value);
    }
  }

  function wrapCommit(nativeFetch) {
    win.fetch = function fetch(input, init) {
      const commit = attempt(() => readCommit(input, init));
      if (!commit) return nativeFetch.apply(this, arguments);
      const answer = nativeFetch.apply(this, commit.init ? [input, commit.init] : arguments);
      attempt(() => watchCommit(commit.files, answer));
      return answer;
    };
  }

  /**
   * 올린 파일을 원격의 클립보드에 두는 요청이면 그 목록을 돌려준다. 원본은 끌어 놓은 폴더의 자리를 자기가 가진
   * 이름으로 만들므로, 올릴 때와 똑같이 완성형으로 바꾸지 않으면 호스트가 그 폴더를 찾지 못한다.
   */
  function readCommit(input, init) {
    if (input !== COMMIT_PATH || !init || init.method !== METHOD_POST) return undefined;
    if (typeof init.body !== 'string' || !init.body.includes(COMMIT_FILES_KEY)) return undefined;
    const body = JSON.parse(init.body);
    if (!Array.isArray(body.files)) return undefined;
    const files = body.files.map((entry) => (typeof entry === 'string' ? entry.normalize(COMPOSED) : entry));
    const isChanged = files.some((entry, index) => entry !== body.files[index]);
    return { files, init: isChanged ? { ...init, body: JSON.stringify({ ...body, files }) } : null };
  }

  // ---------------------------------------------------------------- 붙여넣기 하나의 진행

  // 끌어 놓은 파일에는 늘 상대 경로가 붙고, 붙여 넣은 파일에는 붙지 않는다.
  function isPaste(headers) {
    return Boolean(headers) && headers[HEADER_DESTINATION] === DESTINATION_CLIPBOARD && !headers[HEADER_RELATIVE_PATH];
  }

  // 원본의 처리기가 먼저 돌아 다음 파일을 이미 보냈을 수 있다. 지금 보내는 요청의 것만 듣는다.
  function watchUpload(xhr) {
    if (!isPaste(uploads.get(xhr))) return;
    const listen = (target, type, handler) => {
      target.addEventListener(type, (event) => {
        attempt(() => {
          if (paste && paste.xhr === xhr) handler(event);
        });
      });
    };
    listen(xhr.upload, 'progress', onProgress);
    listen(xhr, 'load', () => onAnswer(xhr.status));
    listen(xhr, 'error', giveUp);
    listen(xhr, 'abort', onAbort);
  }

  /** folder 는 붙든 폴더일 때만 있다. count 는 안내에 붙일 「 12/120」이고, 폴더를 다 읽기 전에는 비어 있다. */
  function beginUpload(xhr, folder = null) {
    const headers = uploads.get(xhr);
    if (!isPaste(headers)) return;
    const id = headers[HEADER_TRANSFER_ID];
    // 여러 파일은 같은 id 로 하나씩 간다. 250ms 는 첫 파일부터 센다.
    const isNextFile = paste !== null && paste.id === id;
    win.clearTimeout(nextStepTimer);
    paste = {
      id,
      xhr,
      name: shortName(decodeName(headers[HEADER_FILENAME])),
      percent: null,
      loaded: 0,
      movedAt: null,
      isAnnounced: isNextFile && paste.isAnnounced,
      folder,
    };
    if (isNextFile) {
      showSending();
      return;
    }
    win.clearTimeout(announceTimer);
    announceTimer = win.setTimeout(() => attempt(announce), ANNOUNCE_MS);
  }

  function announce() {
    if (!paste) return;
    paste = { ...paste, isAnnounced: true };
    showSending();
  }

  function onProgress(event) {
    if (event.loaded !== paste.loaded) paste = { ...paste, loaded: event.loaded, movedAt: now() };
    if (!event.lengthComputable || !(event.total > 0)) return;
    paste = { ...paste, percent: Math.min(100, Math.floor((event.loaded / event.total) * 100)) };
    showSending();
  }

  function onAnswer(status) {
    if (status < 200 || status >= 300) {
      giveUp();
      return;
    }
    paste = { ...paste, xhr: null };
    nextStepTimer = win.setTimeout(() => attempt(giveUp), NEXT_STEP_MS);
  }

  /**
   * 창이 포커스를 잃으면 원본이 말없이 끊는다. 전송이 멈춰 스스로 끊을 때는 원본이 오류를 알린다.
   * 한 번도 움직이지 않은 전송은 멈춰서 끊을 때도 말이 없다(원본의 다른 시계가 먼저 끊는다).
   */
  function onAbort() {
    const isStalled = paste.movedAt !== null && hasPassed(paste.movedAt, VIEWER_STALL_MS);
    if (isStalled) giveUp();
    else finish(text().cancelled, CANCELLED_MS);
  }

  function watchCommit(files, answer) {
    if (!paste || !files.some((entry) => String(entry).startsWith(`${paste.id}/`))) return;
    const { id } = paste;
    const message = sentText(paste, files.length);
    const startedAt = now();
    win.clearTimeout(nextStepTimer);
    paste = { ...paste, xhr: null };
    const settle = (work) => attempt(() => {
      if (paste && paste.id === id) work();
    });
    answer.then(
      (response) => settle(() => {
        if (response.ok) finish(message, SENT_MS);
        else giveUp();
      }),
      (error) => settle(() => {
        const isCancelled = error && error.name === ABORT_ERROR && !hasPassed(startedAt, VIEWER_COMMIT_TIMEOUT_MS);
        if (isCancelled) finish(text().cancelled, CANCELLED_MS);
        else giveUp();
      }),
    );
  }

  // 실패는 원본이 자기 안내로 알린다. 우리 것은 치우기만 한다.
  function giveUp() {
    endPaste();
    hideNotice();
  }

  function finish(message, ms) {
    endPaste();
    showNotice(message);
    noticeTimer = win.setTimeout(() => attempt(hideNotice), ms);
  }

  function endPaste() {
    win.clearTimeout(announceTimer);
    win.clearTimeout(nextStepTimer);
    paste = null;
  }

  function now() {
    return win.performance.now();
  }

  function hasPassed(since, ms) {
    return now() - since >= ms - CLOCK_SLACK_MS;
  }

  // ---------------------------------------------------------------- 안내

  function showSending() {
    if (!paste.isAnnounced) return;
    const { name, percent, folder } = paste;
    if (folder) showNotice(text().sendingFolder(name, folder.count));
    else showNotice(text().sending(name, percent === null ? '' : ` ${percent}%`));
  }

  function sentText({ name, folder }, count) {
    if (count > 1) return text().sentMany(count);
    return folder ? text().sentFolder(name) : text().sentOne(name);
  }

  /** 긴 이름은 가운데를 줄여 확장자를 남긴다. 글자 하나가 둘로 쪼개지지 않게 글자 단위로 센다. */
  function shortName(name) {
    const letters = Array.from(name);
    if (letters.length <= NAME_MAX) return name;
    const head = letters.slice(0, NAME_MAX - NAME_TAIL - 1).join('');
    return `${head}${ELLIPSIS}${letters.slice(-NAME_TAIL).join('')}`;
  }

  function showNotice(message) {
    const root = doc.documentElement;
    if (!root) return;
    win.clearTimeout(noticeTimer);
    if (!notice) notice = createNotice();
    if (notice.textContent !== message) notice.textContent = message;
    if (notice.parentNode !== root) root.appendChild(notice);
  }

  function hideNotice() {
    win.clearTimeout(noticeTimer);
    if (notice && notice.parentNode) notice.parentNode.removeChild(notice);
  }

  function createNotice() {
    const element = doc.createElement('div');
    element.setAttribute('role', 'status');
    for (const [name, value] of NOTICE_STYLE) element.style.setProperty(name, value, 'important');
    return element;
  }

  function text() {
    return TEXT[pickLanguage()];
  }

  // 첫 화면과 같은 규칙이다. 화면 언어가 한국어면 한국어, 다른 언어면 영어, 알 수 없으면 한국어.
  function pickLanguage() {
    const tag = String(win.navigator.language || '').trim().toLowerCase();
    if (!tag) return KOREAN;
    return tag === KOREAN || tag.startsWith(`${KOREAN}-`) ? KOREAN : ENGLISH;
  }
})();
