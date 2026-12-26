// 붙여넣기 테스트의 대역: 엔진(클립보드의 파일과 폴더, XMLHttpRequest, fetch)과 원본이 붙여 넣은 파일을 올리는 차례.
// 원본의 차례는 v2.5.0(v2.4.0 도 같다)의 web/clipboard-data.js, web/transfer-clipboard.js, web/transfer-queue.js 를 줄여 옮긴 것이다.
// 원본의 그 코드가 바뀌면 여기도 같이 고친다(upstream/CONTRACT.md).
import { flushMicrotasks } from './harness.js';

export const UPLOAD_PATH = '/api/files/upload';
export const COMMIT_PATH = '/api/clipboard';
export const VIEWER_STALL_MS = 10000;

// 엔진은 폴더의 목록을 나눠서 준다. 한 번만 읽고 마는 코드를 잡아낸다.
const READ_BATCH = 2;

/** 복사한 파일. 이름은 엔진이 주는 그대로(macOS 는 자모로 풀린 꼴)다. */
export const file = (name, content = '', extra = {}) => ({ name, content, lastModified: 1000, ...extra });

/** 복사한 폴더. */
export const folder = (name, children = [], extra = {}) => ({ name, children, lastModified: 1000, ...extra });

function createEntry(window, node) {
  if (!node.children) {
    return {
      name: node.name,
      isFile: true,
      isDirectory: false,
      file: (resolve, reject) => {
        if (node.isUnreadable) reject(new window.DOMException('gone', 'NotFoundError'));
        else resolve(createFile(window, node));
      },
    };
  }
  return {
    name: node.name,
    isFile: false,
    isDirectory: true,
    createReader: () => {
      let at = 0;
      return {
        readEntries: (resolve, reject) => {
          if (node.isUnreadable) return reject(new window.DOMException('gone', 'NotFoundError'));
          if (node.neverAnswers) return undefined;
          const batch = node.children.slice(at, at + READ_BATCH);
          at += batch.length;
          return resolve(batch.map((child) => createEntry(window, child)));
        },
      };
    },
  };
}

// 엔진은 폴더를 크기가 0인 파일로도 준다.
function createFile(window, node) {
  const options = { lastModified: node.lastModified, type: node.type ?? '' };
  return new window.File(node.children ? [] : [node.content], node.name, options);
}

/** paste 이벤트를 낸다. files 와 items 는 엔진처럼 원형(prototype)의 접근자이고, 폴더의 자리는 이벤트 동안에만 준다. */
export function paste(viewer, nodes, { hasEntries = true, text = '' } = {}) {
  const { window } = viewer;
  let isLive = true;
  const engineFiles = nodes.map((node) => createFile(window, node));
  const items = nodes.map((node, index) => ({
    kind: 'file',
    type: node.type ?? '',
    getAsFile: () => (isLive ? engineFiles[index] : null),
    ...(hasEntries ? { webkitGetAsEntry: () => (isLive ? createEntry(window, node) : null) } : {}),
  }));
  if (text) items.push({ kind: 'string', type: 'text/plain', getAsFile: () => null, webkitGetAsEntry: () => null });
  class DataTransfer {
    get files() {
      return engineFiles;
    }

    get items() {
      return items;
    }

    getData(type) {
      return type === 'text/plain' ? text : '';
    }
  }
  const data = new DataTransfer();
  const event = new window.Event('paste', { bubbles: true, cancelable: true });
  Object.defineProperty(event, 'clipboardData', { value: data });
  viewer.byId('stage').dispatchEvent(event);
  isLive = false;
  return { data, engineFiles };
}

/** 엔진처럼 도는 가짜 XMLHttpRequest. 답은 테스트가 respond·fail·move 로 정한다. */
export function installFakeXhr(window) {
  class FakeXhr extends window.EventTarget {
    constructor() {
      super();
      this.upload = new window.EventTarget();
      this.headers = [];
      this.opened = null;
      this.isSent = false;
      this.isDone = false;
      handlerAttributes(this, ['load', 'error', 'abort']);
      handlerAttributes(this.upload, ['progress']);
      FakeXhr.instances.push(this);
    }

    get status() {
      return this.answer?.status ?? 0;
    }

    get responseText() {
      return this.answer?.body ?? '';
    }

    open(...args) {
      this.opened = args;
    }

    setRequestHeader(...args) {
      this.headers.push(args);
    }

    send(body) {
      this.isSent = true;
      this.body = body;
    }

    // 보내지 않은 요청을 끊으면 엔진은 아무 이벤트도 내지 않는다.
    abort() {
      if (!this.isSent || this.isDone) return;
      this.isDone = true;
      this.isAborted = true;
      this.dispatchEvent(new window.ProgressEvent('abort'));
    }

    header(name) {
      return this.headers.find(([key]) => key === name)?.[1];
    }
  }
  FakeXhr.instances = [];
  window.XMLHttpRequest = FakeXhr;
}

/** 엔진의 on* 속성. 붙인 때의 차례로 다른 처리기와 함께 불린다. */
function handlerAttributes(target, types) {
  for (const type of types) {
    let handler = null;
    Object.defineProperty(target, `on${type}`, {
      get: () => handler,
      set: (next) => {
        if (!handler) target.addEventListener(type, (event) => handler?.(event));
        handler = next;
      },
    });
  }
}

export function installFakeFetch(window) {
  window.fetchCalls = [];
  window.fetch = (...args) => {
    const call = { args };
    const answer = new Promise((resolve, reject) => Object.assign(call, { resolve, reject }));
    window.fetchCalls.push(call);
    return answer;
  };
}

/** 원본의 sendUploadXhr. */
function sendUploadXhr(window, { file: body, transferId, signal, timeoutMs, onActivity }) {
  return new Promise((resolve, reject) => {
    const xhr = new window.XMLHttpRequest();
    let isTimedOut = false;
    let stallTimer = null;
    let lastLoaded = -1;
    const cleanup = () => clearTimeout(stallTimer);
    const armStall = () => {
      clearTimeout(stallTimer);
      stallTimer = setTimeout(() => {
        isTimedOut = true;
        xhr.abort();
      }, timeoutMs);
    };
    signal.addEventListener('abort', () => xhr.abort(), { once: true });
    xhr.open('POST', UPLOAD_PATH);
    xhr.setRequestHeader('X-Filename', encodeURIComponent(body.name));
    xhr.setRequestHeader('X-Transfer-Id', transferId);
    xhr.setRequestHeader('X-Destination', 'clipboard');
    xhr.upload.onprogress = (event) => {
      if (event.loaded === lastLoaded) return;
      lastLoaded = event.loaded;
      armStall();
      onActivity();
    };
    xhr.onload = () => {
      cleanup();
      if (xhr.status >= 200 && xhr.status < 300) resolve(JSON.parse(xhr.responseText));
      else reject(new Error(refusalOf(xhr.responseText)));
    };
    xhr.onerror = () => {
      cleanup();
      reject(new Error('network error'));
    };
    xhr.onabort = () => {
      cleanup();
      reject(Object.assign(new Error(isTimedOut ? 'network error' : 'cancelled'), { isCancelled: !isTimedOut }));
    };
    armStall();
    xhr.send(body);
  });
}

function refusalOf(body) {
  try {
    return JSON.parse(body).error;
  } catch {
    return 'upload failed';
  }
}

/** 원본의 uploadPastedFiles. */
async function uploadPastedFiles(window, files, options) {
  const paths = [];
  for (const body of files) {
    options.onActivity();
    const answer = await sendUploadXhr(window, { ...options, file: body });
    options.onActivity();
    paths.push(answer.path);
  }
  const answer = await window.fetch(COMMIT_PATH, { method: 'POST', body: JSON.stringify({ files: paths }) });
  if (!answer.ok) throw new Error('commit failed');
}

const signatureOf = (files) => files.map((entry) => `${entry.name}:${entry.size}:${entry.lastModified}`).join('|');

/**
 * 원본이 paste 이벤트에 하는 일. 같은 것(서명이 같은 것)을 다시 붙여 넣으면 올리지 않고 V 만 보낸다.
 * 돌려주는 것: 보낸 V 의 수(keys), 사용자에게 알린 오류(errors), 취소의 수(cancelled), 창이 포커스를 잃게 하는 blur.
 */
export function installPage(viewer) {
  const { window } = viewer;
  const page = { keys: 0, errors: [], cancelled: 0, activity: 0, blur: () => page.controller?.abort() };
  let lastSignature = null;
  let transfers = 0;
  window.addEventListener('paste', (event) => {
    event.preventDefault();
    const files = Array.from(event.clipboardData.files || []);
    const signature = signatureOf(files);
    page.seen = files;
    if (files.length === 0) return;
    if (signature === lastSignature) {
      page.keys += 1;
      return;
    }
    transfers += 1;
    page.controller = new AbortController();
    const options = {
      transferId: `tr-${transfers}`,
      signal: page.controller.signal,
      timeoutMs: VIEWER_STALL_MS,
      onActivity: () => {
        page.activity += 1;
      },
    };
    uploadPastedFiles(window, files, options).then(
      () => {
        lastSignature = signature;
        page.keys += 1;
      },
      (error) => {
        if (error.isCancelled) page.cancelled += 1;
        else page.errors.push(error.message);
      },
    );
  });
  return page;
}

export const requests = (viewer) => viewer.window.XMLHttpRequest.instances;
/** 실제로 나간 요청만. 붙들린 요청은 보내지지 않는다. */
export const sentRequests = (viewer) => requests(viewer).filter((xhr) => xhr.isSent);
export const openRequests = (viewer) => sentRequests(viewer).filter((xhr) => !xhr.isDone);

/** 호스트의 답. 자리는 `<전송 id>/<상대 경로나 이름>` 이다. */
export async function respond(viewer, xhr, { status = 200, body } = {}) {
  const stored = decodeURIComponent(xhr.header('X-Relative-Path') ?? xhr.header('X-Filename'));
  const answer = body ?? JSON.stringify({ path: `${xhr.header('X-Transfer-Id')}/${stored}` });
  xhr.isDone = true;
  xhr.answer = { status, body: answer };
  xhr.dispatchEvent(new viewer.window.ProgressEvent('load'));
  await flushMicrotasks();
}

export async function fail(viewer, xhr) {
  xhr.isDone = true;
  xhr.dispatchEvent(new viewer.window.ProgressEvent('error'));
  await flushMicrotasks();
}

export function move(viewer, xhr, loaded, total = 1000) {
  xhr.upload.dispatchEvent(new viewer.window.ProgressEvent('progress', { lengthComputable: true, loaded, total }));
}

/** 나간 요청에 모두 답해 끝까지 보낸다. 이미 답한 것은 건너뛴다. */
export async function respondToAll(viewer) {
  await flushMicrotasks();
  while (openRequests(viewer).length > 0) await respond(viewer, openRequests(viewer)[0]);
}

/** 클립보드에 두는 요청에 답하고, 그 요청이 부른 자리들을 돌려준다. */
export async function acceptCommit(viewer) {
  const call = viewer.window.fetchCalls.at(-1);
  call.resolve({ ok: true });
  await flushMicrotasks();
  return JSON.parse(call.args[1].body).files;
}
