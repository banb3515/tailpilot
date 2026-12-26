// 파일 보내기: 이름을 완성형(NFC)으로 보내는 것과 화면 위쪽의 안내. 셸이 데스크톱 어디서나 본체 뒤에 붙여 넣는 스크립트다.
// 원본은 파일마다 XHR 로 올리고, 클립보드로 보낼 때는 이어서 fetch 로 「이 파일들을 클립보드에 둔다」를 보낸다.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  FILE_TRANSFER_SOURCE,
  createViewer,
  disposeViewers,
  flushMicrotasks,
} from './harness.js';

const UPLOAD_PATH = '/api/files/upload';
const COMMIT_PATH = '/api/clipboard';
const ANNOUNCE_MS = 250;
const SENT_MS = 3000;
const CANCELLED_MS = 4000;
const VIEWER_STALL_MS = 10000;
const VIEWER_COMMIT_TIMEOUT_MS = 5000;

// macOS 의 파일 이름은 한글이 자모로 풀린 꼴(NFD)이다.
const NFC_NAME = '보고서.pdf';
const NFD_NAME = NFC_NAME.normalize('NFD');
const NFC_FOLDER = '회의 자료';
const NFD_FOLDER = NFC_FOLDER.normalize('NFD');

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  disposeViewers();
});

/** 요청을 적어 두기만 하는 가짜 XMLHttpRequest. 언제 어떻게 끝나는지는 테스트가 정한다. */
function installFakeXhr(window) {
  class FakeXhr extends window.EventTarget {
    constructor() {
      super();
      this.upload = new window.EventTarget();
      this.status = 0;
      this.headers = [];
      this.opened = null;
      this.sent = null;
      this.receivers = [];
      FakeXhr.instances.push(this);
    }

    open(...args) {
      this.opened = args;
      this.receivers.push(this);
      return 'open result';
    }

    setRequestHeader(...args) {
      if (args[0] === 'X-Refused') throw new window.TypeError('refused header');
      this.headers.push(args);
      return 'header result';
    }

    send(...args) {
      if (this.refusesToSend) throw new window.TypeError('refused to send');
      this.sent = args;
      return 'send result';
    }

    header(name) {
      return this.headers.find(([key]) => key === name)?.[1];
    }
  }
  FakeXhr.instances = [];
  window.XMLHttpRequest = FakeXhr;
}

/** 부른 것을 적어 두는 가짜 fetch. 답은 테스트가 answer 로 정한다. */
function installFakeFetch(window) {
  const calls = [];
  const fake = function fakeFetch(...args) {
    const call = { args, self: this };
    call.promise = new Promise((resolve, reject) => Object.assign(call, { resolve, reject }));
    calls.push(call);
    return call.promise;
  };
  window.fetch = fake;
  window.fakeFetch = fake;
  window.fetchCalls = calls;
}

function setupPage({ language = 'ko-KR' } = {}) {
  return (window) => {
    installFakeXhr(window);
    installFakeFetch(window);
    // jsdom 창의 performance 는 가짜 시계를 따르지 않는다.
    Object.defineProperty(window, 'performance', { configurable: true, value: { now: () => Date.now() } });
    Object.defineProperty(window.navigator, 'language', { configurable: true, get: () => language });
  };
}

function loadedViewer(options = {}) {
  const viewer = createViewer({ setup: setupPage(options), config: options.config });
  viewer.load();
  viewer.loadFileTransfer();
  return viewer;
}

/** 원본의 sendUploadXhr 가 하는 순서대로 요청 하나를 만들어 보낸다. relPath 는 끌어 놓은 것에만 있다. */
function startUpload(viewer, { name, relPath = '', transferId = 'tr-1', destination = 'clipboard', destPath = '' }) {
  const xhr = new viewer.window.XMLHttpRequest();
  xhr.open('POST', UPLOAD_PATH);
  xhr.setRequestHeader('X-Filename', encodeURIComponent(name));
  if (relPath) xhr.setRequestHeader('X-Relative-Path', encodeURIComponent(relPath));
  xhr.setRequestHeader('X-Transfer-Id', transferId);
  xhr.setRequestHeader('X-Destination', destination);
  if (destPath) xhr.setRequestHeader('X-Destination-Path', encodeURIComponent(destPath));
  xhr.send('file body');
  return xhr;
}

function commit(viewer, body, init = {}) {
  viewer.window.fetch(COMMIT_PATH, {
    method: 'POST',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    ...init,
  }).catch(() => {});
  return viewer.window.fetchCalls.at(-1);
}

const sentBody = (call) => JSON.parse(call.args[1].body);
const fire = (viewer, target, type, fields = {}) => target.dispatchEvent(Object.assign(new viewer.window.Event(type), fields));

function progress(viewer, xhr, loaded, total) {
  fire(viewer, xhr.upload, 'progress', { loaded, total, lengthComputable: total !== undefined });
}

function respond(viewer, xhr, status = 200) {
  xhr.status = status;
  fire(viewer, xhr, 'load');
}

/** 엔진이 낸 오류 가운데 AbortError. fetch 를 그만뒀을 때 온다. */
const abortError = () => Object.assign(new Error('aborted'), { name: 'AbortError' });

/** 이 스크립트가 붙이는 자리(<html> 바로 아래)의 안내. 없으면 undefined. */
const noticeOf = (viewer) =>
  [...viewer.document.documentElement.children].find((element) => element.getAttribute('role') === 'status');
const noticeText = (viewer) => noticeOf(viewer)?.textContent;

describe('file names are sent composed (NFC)', () => {
  test('a decomposed Hangul name leaves in its composed form, in both headers', () => {
    const viewer = loadedViewer();

    const xhr = startUpload(viewer, { name: NFD_NAME, relPath: `${NFD_FOLDER}/${NFD_NAME}`, destination: 'downloads' });

    expect(NFD_NAME).not.toBe(NFC_NAME);
    expect(xhr.header('X-Filename')).toBe(encodeURIComponent(NFC_NAME));
    expect(xhr.header('X-Relative-Path')).toBe(encodeURIComponent(`${NFC_FOLDER}/${NFC_NAME}`));
  });

  test('the path of a folder on the remote computer is left as it is', () => {
    const viewer = loadedViewer();
    const destPath = `/Users/tester/${NFD_FOLDER}`;

    const xhr = startUpload(viewer, { name: NFD_NAME, relPath: NFD_NAME, destination: 'folder', destPath });

    expect(xhr.header('X-Destination-Path')).toBe(encodeURIComponent(destPath));
  });

  test.each([
    ['a composed Hangul name', encodeURIComponent(NFC_NAME)],
    ['a plain name', 'report.pdf'],
    // encodeURIComponent 와 다르게 적힌 값도 다시 적지 않는다.
    ['a composed name with other escapes', '%7e%2Dreport.pdf'],
    ['a value that does not decode', '%E0%A4%A'],
  ])('%s goes out byte for byte', (_name, value) => {
    const viewer = loadedViewer();
    const xhr = new viewer.window.XMLHttpRequest();
    xhr.open('POST', UPLOAD_PATH);

    const result = xhr.setRequestHeader('X-Filename', value);

    expect(xhr.headers).toEqual([['X-Filename', value]]);
    expect(result).toBe('header result');
  });

  test('a dropped folder is committed under the same name its files were stored under', () => {
    const viewer = loadedViewer();
    startUpload(viewer, { name: NFD_NAME, relPath: `${NFD_FOLDER}/${NFD_NAME}` });

    // 원본은 폴더의 자리를 자기가 가진(풀린) 이름으로 만든다.
    const call = commit(viewer, { files: [`tr-1/${NFD_FOLDER}`, 'tr-1/report.pdf'], paste: true, x: 0.25, y: 0.5 });

    expect(sentBody(call)).toEqual({ files: [`tr-1/${NFC_FOLDER}`, 'tr-1/report.pdf'], paste: true, x: 0.25, y: 0.5 });
  });

  test('a commit that needs a change keeps the signal and the other options', () => {
    const viewer = loadedViewer();
    const { signal } = new viewer.window.AbortController();

    const call = commit(viewer, { files: [`tr-1/${NFD_NAME}`] }, { signal });

    const { body, ...rest } = call.args[1];
    expect(rest).toEqual({ method: 'POST', cache: 'no-store', headers: { 'Content-Type': 'application/json' }, signal });
    expect(rest.signal).toBe(signal);
    expect(JSON.parse(body)).toEqual({ files: [`tr-1/${NFC_NAME}`] });
  });
});

describe('every other request passes through untouched', () => {
  test.each([
    ['a composed commit', COMMIT_PATH, { method: 'POST', body: JSON.stringify({ files: ['tr-1/report.pdf'] }) }],
    ['clipboard text that talks about files', COMMIT_PATH, { method: 'POST', body: JSON.stringify({ text: `{"files":["${NFD_NAME}"]}` }) }],
    ['clipboard html', COMMIT_PATH, { method: 'POST', body: JSON.stringify({ html: `<b>${NFD_NAME}</b>`, text: NFD_NAME }) }],
    ['files that are not a list', COMMIT_PATH, { method: 'POST', body: '{"files":"x"}' }],
    ['a body that is not JSON', COMMIT_PATH, { method: 'POST', body: '{"files":' }],
    ['a clipboard read', COMMIT_PATH, { method: 'GET' }],
    ['another API', '/api/status', { method: 'POST', body: JSON.stringify({ files: [NFD_NAME] }) }],
    ['a call without options', '/api/status', undefined],
  ])('fetch: %s', (_name, input, init) => {
    const viewer = loadedViewer();
    const args = init === undefined ? [input] : [input, init];

    const result = viewer.window.fetch(...args);

    const [call] = viewer.window.fetchCalls;
    expect(call.args).toHaveLength(args.length);
    args.forEach((arg, index) => expect(call.args[index]).toBe(arg));
    expect(result).toBe(call.promise);
  });

  test('fetch: the receiver, a thrown error and a rejection are the engine\'s own', async () => {
    const viewer = loadedViewer();
    const receiver = {};
    const failure = new Error('offline');

    const result = viewer.window.fetch.call(receiver, '/api/status');
    viewer.window.fetchCalls[0].reject(failure);

    expect(viewer.window.fetchCalls[0].self).toBe(receiver);
    await expect(result).rejects.toBe(failure);
  });

  test('XMLHttpRequest: another address keeps its arguments and return values', () => {
    const viewer = loadedViewer();
    const xhr = new viewer.window.XMLHttpRequest();
    const body = { any: 'object' };

    const results = [
      xhr.open('POST', '/api/other', true, 'user'),
      xhr.setRequestHeader('X-Filename', encodeURIComponent(NFD_NAME)),
      xhr.send(body),
    ];

    expect(results).toEqual(['open result', 'header result', 'send result']);
    expect(xhr.opened).toEqual(['POST', '/api/other', true, 'user']);
    expect(xhr.header('X-Filename')).toBe(encodeURIComponent(NFD_NAME));
    expect(xhr.sent[0]).toBe(body);
    expect(xhr.receivers).toEqual([xhr]);
  });

  test('XMLHttpRequest: a request reopened for another address is no longer an upload', () => {
    const viewer = loadedViewer();
    const xhr = new viewer.window.XMLHttpRequest();
    xhr.open('POST', UPLOAD_PATH);
    xhr.open('POST', '/api/other');

    xhr.setRequestHeader('X-Filename', encodeURIComponent(NFD_NAME));

    expect(xhr.header('X-Filename')).toBe(encodeURIComponent(NFD_NAME));
  });

  test('XMLHttpRequest: what the engine throws reaches the page, and leaves no notice behind', async () => {
    const viewer = loadedViewer();
    const xhr = new viewer.window.XMLHttpRequest();
    xhr.open('POST', UPLOAD_PATH);
    xhr.setRequestHeader('X-Filename', 'report.pdf');
    xhr.setRequestHeader('X-Destination', 'clipboard');
    xhr.refusesToSend = true;

    expect(() => xhr.setRequestHeader('X-Refused', '1')).toThrow('refused header');
    expect(() => xhr.send('file body')).toThrow('refused to send');
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeOf(viewer)).toBeUndefined();
  });
});

describe('the notice for a pasted file', () => {
  test('appears after 250 ms and follows the progress', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });

    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS - 1);
    expect(noticeOf(viewer)).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    // 아직 얼마나 갔는지 모른다.
    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf');

    progress(viewer, xhr, 429, 1000);
    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf 42%');
    progress(viewer, xhr, 1000, 1000);
    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf 100%');
  });

  test('shows no percentage while the total is unknown', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    progress(viewer, xhr, 429);
    progress(viewer, xhr, 0, 0);

    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf');
  });

  test('shows the composed name', async () => {
    const viewer = loadedViewer();
    startUpload(viewer, { name: NFD_NAME });

    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeText(viewer)).toBe(`파일을 보내는 중: ${NFC_NAME}`);
  });

  test('says the file was sent once the clipboard commit answers, for 3 s', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    respond(viewer, xhr);
    const call = commit(viewer, { files: ['tr-1/report.pdf'] });
    await flushMicrotasks();
    // 올리기는 끝났지만 아직 원격의 클립보드에 있지 않다.
    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf');

    call.resolve({ ok: true });
    await flushMicrotasks();
    expect(noticeText(viewer)).toBe('파일을 보냈습니다: report.pdf');

    await vi.advanceTimersByTimeAsync(SENT_MS - 1);
    expect(noticeOf(viewer)).toBeDefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(noticeOf(viewer)).toBeUndefined();
  });

  test('a small file that is through before 250 ms only gets the sent notice', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    respond(viewer, xhr);
    commit(viewer, { files: ['tr-1/report.pdf'] }).resolve({ ok: true });
    await flushMicrotasks();

    expect(noticeText(viewer)).toBe('파일을 보냈습니다: report.pdf');
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    expect(noticeText(viewer)).toBe('파일을 보냈습니다: report.pdf');
  });

  test('several files show the current one, then how many were sent', async () => {
    const viewer = loadedViewer();
    const names = ['a.pdf', 'b.pdf', 'c.pdf'];
    const seen = [];
    for (const name of names) {
      const xhr = startUpload(viewer, { name });
      await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
      progress(viewer, xhr, 1, 2);
      seen.push(noticeText(viewer));
      respond(viewer, xhr);
    }
    commit(viewer, { files: names.map((name) => `tr-1/${name}`) }).resolve({ ok: true });
    await flushMicrotasks();

    expect(seen).toEqual(names.map((name) => `파일을 보내는 중: ${name} 50%`));
    expect(noticeText(viewer)).toBe('파일 3개를 보냈습니다');
  });

  test('the 250 ms count from the first of several files', async () => {
    const viewer = loadedViewer();
    respond(viewer, startUpload(viewer, { name: 'a.pdf' }));
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS - 50);
    const second = startUpload(viewer, { name: 'b.pdf' });
    await vi.advanceTimersByTimeAsync(50);

    expect(noticeText(viewer)).toBe('파일을 보내는 중: b.pdf');
    respond(viewer, second);
  });

  test('an answer that reaches the script after the page has moved on changes nothing', async () => {
    const viewer = loadedViewer();
    const first = startUpload(viewer, { name: 'a.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    // 원본의 처리기가 먼저 돌아 다음 파일을 이미 보냈고, 앞 파일의 이벤트가 그 뒤에 온다.
    startUpload(viewer, { name: 'b.pdf' });
    respond(viewer, first);
    progress(viewer, first, 1, 2);
    await vi.advanceTimersByTimeAsync(VIEWER_COMMIT_TIMEOUT_MS);

    expect(noticeText(viewer)).toBe('파일을 보내는 중: b.pdf');
  });

  test('a new transfer replaces what is shown, and the old timer does not take it away', async () => {
    const viewer = loadedViewer();
    respond(viewer, startUpload(viewer, { name: 'a.pdf' }));
    commit(viewer, { files: ['tr-1/a.pdf'] }).resolve({ ok: true });
    await vi.advanceTimersByTimeAsync(SENT_MS - ANNOUNCE_MS - 100);

    startUpload(viewer, { name: 'b.pdf', transferId: 'tr-2' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    expect(noticeText(viewer)).toBe('파일을 보내는 중: b.pdf');

    await vi.advanceTimersByTimeAsync(SENT_MS);
    expect(noticeText(viewer)).toBe('파일을 보내는 중: b.pdf');
  });

  test('goes away when the page never commits what it uploaded', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    respond(viewer, xhr);

    await vi.advanceTimersByTimeAsync(1000);

    expect(noticeOf(viewer)).toBeUndefined();
  });
});

describe('a cancelled or failed transfer', () => {
  test('an aborted upload says it was cancelled, for 4 s', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    progress(viewer, xhr, 1, 2);

    fire(viewer, xhr, 'abort');
    expect(noticeText(viewer)).toBe('파일 보내기가 취소됐습니다');

    await vi.advanceTimersByTimeAsync(CANCELLED_MS - 1);
    expect(noticeOf(viewer)).toBeDefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(noticeOf(viewer)).toBeUndefined();
  });

  test('an upload aborted before 250 ms says so too', async () => {
    const viewer = loadedViewer();

    fire(viewer, startUpload(viewer, { name: 'report.pdf' }), 'abort');
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeText(viewer)).toBe('파일 보내기가 취소됐습니다');
  });

  test('a commit the page gave up on because of the window says it was cancelled', async () => {
    const viewer = loadedViewer();
    respond(viewer, startUpload(viewer, { name: 'report.pdf' }));

    commit(viewer, { files: ['tr-1/report.pdf'] }).reject(abortError());
    await flushMicrotasks();

    expect(noticeText(viewer)).toBe('파일 보내기가 취소됐습니다');
  });

  test.each([
    ['the host refuses the file', (viewer, xhr) => respond(viewer, xhr, 500)],
    ['the network fails', (viewer, xhr) => fire(viewer, xhr, 'error')],
  ])('leaves the message to the page when %s', async (_name, fail) => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    fail(viewer, xhr);

    expect(noticeOf(viewer)).toBeUndefined();
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    expect(noticeOf(viewer)).toBeUndefined();
  });

  test.each([
    ['the host refuses it', (call) => call.resolve({ ok: false })],
    ['the network fails', (call) => call.reject(new TypeError('Failed to fetch'))],
  ])('leaves the message to the page when the commit fails because %s', async (_name, fail) => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    respond(viewer, xhr);

    fail(commit(viewer, { files: ['tr-1/report.pdf'] }));
    await flushMicrotasks();

    expect(noticeOf(viewer)).toBeUndefined();
  });

  test('an upload the page itself timed out is a failure, not a cancellation', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    progress(viewer, xhr, 1, 2);

    // 원본은 전송이 10초 멈추면 스스로 끊고 네트워크 오류라고 알린다.
    await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS);
    fire(viewer, xhr, 'abort');

    expect(noticeOf(viewer)).toBeUndefined();
  });

  test('an upload that never moved is cancelled without a word from the page, so the notice says it', async () => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, { name: 'report.pdf' });

    await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS);
    fire(viewer, xhr, 'abort');

    expect(noticeText(viewer)).toBe('파일 보내기가 취소됐습니다');
  });

  test('a commit the page timed out is a failure, not a cancellation', async () => {
    const viewer = loadedViewer();
    respond(viewer, startUpload(viewer, { name: 'report.pdf' }));
    const call = commit(viewer, { files: ['tr-1/report.pdf'] });
    await vi.advanceTimersByTimeAsync(VIEWER_COMMIT_TIMEOUT_MS);

    call.reject(abortError());
    await flushMicrotasks();

    expect(noticeOf(viewer)).toBeUndefined();
  });
});

describe('what gets no notice', () => {
  test.each([
    ['a file dropped on the clipboard zone', { name: 'report.pdf', relPath: 'report.pdf' }],
    ['a file dropped on the downloads zone', { name: 'report.pdf', relPath: 'report.pdf', destination: 'downloads' }],
  ])('%s', async (_name, file) => {
    const viewer = loadedViewer();
    const xhr = startUpload(viewer, file);
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    progress(viewer, xhr, 1, 2);
    respond(viewer, xhr);
    commit(viewer, { files: ['tr-1/report.pdf'] }).resolve({ ok: true });
    await flushMicrotasks();

    expect(noticeOf(viewer)).toBeUndefined();
  });

  test('a commit of dropped files does not end the notice of a paste that is still running', async () => {
    const viewer = loadedViewer();
    startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    commit(viewer, { files: ['tr-drop/other.pdf'], paste: true }).resolve({ ok: true });
    await flushMicrotasks();

    expect(noticeText(viewer)).toBe('파일을 보내는 중: report.pdf');
  });

  test('pasted text', async () => {
    const viewer = loadedViewer();

    commit(viewer, { text: 'hello' }).resolve({ ok: true });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeOf(viewer)).toBeUndefined();
  });
});

describe('the wording and the look of the notice', () => {
  /** 한 언어에서 나올 수 있는 글을 차례로 모은다. */
  async function everyText(language) {
    const viewer = loadedViewer({ language });
    const texts = [];
    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    progress(viewer, xhr, 42, 100);
    texts.push(noticeText(viewer));
    respond(viewer, xhr);
    commit(viewer, { files: ['tr-1/report.pdf'] }).resolve({ ok: true });
    await flushMicrotasks();
    texts.push(noticeText(viewer));
    respond(viewer, startUpload(viewer, { name: 'a', transferId: 'tr-2' }));
    commit(viewer, { files: ['tr-2/a', 'tr-2/b', 'tr-2/c'] }).resolve({ ok: true });
    await flushMicrotasks();
    texts.push(noticeText(viewer));
    fire(viewer, startUpload(viewer, { name: 'a', transferId: 'tr-3' }), 'abort');
    texts.push(noticeText(viewer));
    return texts;
  }

  const KOREAN = [
    '파일을 보내는 중: report.pdf 42%',
    '파일을 보냈습니다: report.pdf',
    '파일 3개를 보냈습니다',
    '파일 보내기가 취소됐습니다',
  ];
  const ENGLISH = ['Sending report.pdf 42%', 'Sent report.pdf', 'Sent 3 files', 'Sending the file was cancelled'];

  test.each([
    ['ko-KR', KOREAN],
    ['ko', KOREAN],
    ['', KOREAN],
    ['en-US', ENGLISH],
    ['ja-JP', ENGLISH],
  ])('follows the display language %j', async (language, texts) => {
    expect(await everyText(language)).toEqual(texts);
  });

  test('a long name is cut in the middle and keeps its extension', async () => {
    const viewer = loadedViewer();
    startUpload(viewer, { name: `${'가'.repeat(60)}-최종본.pdf` });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    const name = noticeText(viewer).replace('파일을 보내는 중: ', '');

    expect(Array.from(name)).toHaveLength(40);
    expect(name).toMatch(/^가+….*-최종본\.pdf$/);
  });

  test('a name of 40 characters is shown whole, and a cut never splits one character in two', async () => {
    const viewer = loadedViewer({ language: 'en' });
    const whole = `${'a'.repeat(36)}.pdf`;
    respond(viewer, startUpload(viewer, { name: whole }));
    commit(viewer, { files: [`tr-1/${whole}`] }).resolve({ ok: true });
    await flushMicrotasks();
    expect(noticeText(viewer)).toBe(`Sent ${whole}`);

    startUpload(viewer, { name: '😀'.repeat(50), transferId: 'tr-2' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    expect(noticeText(viewer)).toMatch(/^Sending (?:😀)+…(?:😀)+$/u);
  });

  test('a name is only ever text', async () => {
    const viewer = loadedViewer();
    startUpload(viewer, { name: '<img src=x>.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeOf(viewer).children).toHaveLength(0);
    expect(noticeText(viewer)).toContain('<img src=x>.pdf');
  });

  test('takes no pointer input and no focus, and stays out of the page layout', async () => {
    const viewer = loadedViewer();
    viewer.byId('stage').focus();
    startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    const notice = noticeOf(viewer);
    for (const [name, value] of [
      ['pointer-events', 'none'],
      ['position', 'fixed'],
      ['user-select', 'none'],
      // 원본의 도구 막대(아래 끝 54px, 좁은 창과 터치 화면에서는 62px)와 전체 화면 안내(58px)보다 아래다.
      ['top', '72px'],
    ]) {
      expect(notice.style.getPropertyValue(name)).toBe(value);
      expect(notice.style.getPropertyPriority(name)).toBe('important');
    }
    expect(notice.hasAttribute('tabindex')).toBe(false);
    // 원격 화면이 포커스를 잃으면 원본이 붙여넣기를 취소한다.
    expect(viewer.document.activeElement).toBe(viewer.byId('stage'));
    expect(notice.parentNode).toBe(viewer.document.documentElement);
    expect(viewer.document.body.contains(notice)).toBe(false);
  });

  test('stands beside the full-screen hint, below it', async () => {
    const viewer = createViewer({ setup: setupPage(), features: { fullscreen: true }, config: { platform: 'windows' } });
    viewer.load();
    viewer.loadFileTransfer();
    viewer.loadShortcut();
    viewer.window.__tailpilot.onNativeFullscreen(true);
    startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    const tops = [...viewer.document.documentElement.children]
      .filter((element) => element.getAttribute('role') === 'status')
      .map((element) => [element.textContent, element.style.getPropertyValue('top')]);

    expect(tops).toEqual([
      ['Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다', '24px'],
      ['파일을 보내는 중: report.pdf', '72px'],
    ]);
  });

  test('showing and changing the notice sends no state report', async () => {
    const viewer = loadedViewer();
    await vi.advanceTimersByTimeAsync(300);
    const before = viewer.reports().length;

    const xhr = startUpload(viewer, { name: 'report.pdf' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    progress(viewer, xhr, 1, 2);
    fire(viewer, xhr, 'abort');
    await vi.advanceTimersByTimeAsync(CANCELLED_MS + 300);

    expect(viewer.reports()).toHaveLength(before);
  });
});

describe('where the file transfer script does nothing', () => {
  test('a document the main shim did not accept keeps the engine\'s own requests', () => {
    const viewer = loadedViewer({ config: { origin: 'https://other.tail1234.ts.net:7443' } });

    const xhr = startUpload(viewer, { name: NFD_NAME });

    expect(viewer.window.__tailpilot).toBeUndefined();
    expect(viewer.window.__tailpilotFileTransfer).toBeUndefined();
    expect(viewer.window.fetch).toBe(viewer.window.fakeFetch);
    expect(xhr.header('X-Filename')).toBe(encodeURIComponent(NFD_NAME));
  });

  test('running twice in one document wraps only once', () => {
    const viewer = loadedViewer();
    const { fetch } = viewer.window;
    const { send } = viewer.window.XMLHttpRequest.prototype;

    viewer.loadFileTransfer();

    expect(viewer.window.fetch).toBe(fetch);
    expect(viewer.window.XMLHttpRequest.prototype.send).toBe(send);
  });

  test.each(['fetch', 'XMLHttpRequest'])('an engine without %s keeps everything as it was', (missing) => {
    const viewer = createViewer({
      setup: (window) => {
        setupPage()(window);
        window[missing] = undefined;
      },
    });
    viewer.load();

    expect(() => viewer.loadFileTransfer()).not.toThrow();

    // 이름을 한쪽만 고치면 폴더를 끌어 놓을 때 자리가 어긋난다. 둘 다 고치거나 둘 다 두어야 한다.
    if (missing === 'fetch') {
      expect(startUpload(viewer, { name: NFD_NAME }).header('X-Filename')).toBe(encodeURIComponent(NFD_NAME));
    } else {
      expect(viewer.window.fetch).toBe(viewer.window.fakeFetch);
    }
  });
});

describe('file transfer source constraints', () => {
  test('is one classic script without module syntax', () => {
    expect(() => new Function(FILE_TRANSFER_SOURCE)).not.toThrow();
    expect(FILE_TRANSFER_SOURCE).not.toMatch(/^\s*(import|export)\s/m);
    expect(FILE_TRANSFER_SOURCE).toMatch(/^\(function /m);
  });

  test('leaves no console.log and avoids features newer than ES2020', () => {
    expect(FILE_TRANSFER_SOURCE).not.toMatch(/console\.(log|info|warn|error)\b/);
    expect(FILE_TRANSFER_SOURCE).not.toMatch(/\?\?=|\|\|=|&&=/);
    expect(FILE_TRANSFER_SOURCE).not.toMatch(/\.replaceAll\(|\.at\(|Object\.hasOwn\(|Promise\.any\(|structuredClone\(/);
  });

  test('uses none of the upstream page ids, and never touches the files or the events that carry them', () => {
    for (const id of ['stage', 'connection', 'authForm', 'softKeyboard', 'screen', 'viewer', 'toolbar', 'transferToast']) {
      expect(FILE_TRANSFER_SOURCE).not.toMatch(new RegExp(`['"\`#]${id}['"\`]`));
    }
    for (const type of ['paste', 'copy', 'cut', 'dragenter', 'dragover', 'dragleave', 'drop', 'keydown', 'keyup']) {
      expect(FILE_TRANSFER_SOURCE, type).not.toMatch(new RegExp(`['"\`]${type}['"\`]`));
    }
    expect(FILE_TRANSFER_SOURCE).not.toMatch(/clipboardData|dataTransfer|DataTransfer|FileReader|webkitGetAsEntry|innerHTML/);
  });
});
