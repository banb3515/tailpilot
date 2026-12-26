// 폴더 붙여넣기: 원본이 크기가 0인 파일로 보는 폴더를, 끌어 놓은 것과 똑같은 요청으로 올린다.
// 엔진과 원본의 대역은 fake-paste.js 에 있다.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { FOLDER_PASTE_SOURCE, createViewer, disposeViewers, flushMicrotasks } from './harness.js';
import {
  UPLOAD_PATH,
  VIEWER_STALL_MS,
  acceptCommit,
  fail,
  file,
  folder,
  installFakeFetch,
  installFakeXhr,
  installPage,
  move,
  openRequests,
  paste,
  requests,
  respond,
  respondToAll,
  sentRequests,
} from './fake-paste.js';

const ANNOUNCE_MS = 250;
const NFC_FOLDER = '사진';
const NFC_FILE = '바다.jpg';
const NFD_FOLDER = NFC_FOLDER.normalize('NFD');
const NFD_FILE = NFC_FILE.normalize('NFD');

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  disposeViewers();
});

function openViewer({ language = 'ko-KR', hasFolderPaste = true, config } = {}) {
  const viewer = createViewer({
    config,
    setup: (window) => {
      installFakeXhr(window);
      installFakeFetch(window);
      Object.defineProperty(window, 'performance', { configurable: true, value: { now: () => Date.now() } });
      Object.defineProperty(window.navigator, 'language', { configurable: true, get: () => language });
    },
  });
  viewer.load();
  viewer.loadFileTransfer();
  if (hasFolderPaste) viewer.loadFolderPaste();
  viewer.page = installPage(viewer);
  return viewer;
}

const relativePath = (xhr) => decodeURIComponent(xhr.header('X-Relative-Path') ?? '');
const paths = (list) => list.map(relativePath);
const readBody = (viewer, body) =>
  new Promise((resolve) => {
    const reader = new viewer.window.FileReader();
    reader.onload = () => resolve(reader.result);
    reader.readAsText(body);
  });
const noticeText = (viewer) =>
  [...viewer.document.documentElement.children].find((element) => element.getAttribute('role') === 'status')?.textContent;

const NESTED = folder('trip', [
  file('plan.txt', 'day one'),
  folder('day1', [file('a.jpg', 'aa'), folder('raw', [file('a.raw', 'aaaaaaaaa')])]),
  folder('empty'),
]);

describe('a pasted folder goes out exactly as a dropped one', () => {
  test('every file of a nested folder is sent with its path, smallest first, and an empty folder as a directory', async () => {
    const viewer = openViewer();

    paste(viewer, [NESTED]);
    await respondToAll(viewer);

    const encoded = encodeURIComponent;
    const common = [['X-Transfer-Id', 'tr-1'], ['X-Destination', 'clipboard']];
    expect(sentRequests(viewer).map((xhr) => xhr.headers)).toEqual([
      [['X-Filename', 'empty'], ['X-Entry-Type', 'directory'], ['X-Relative-Path', encoded('trip/empty')], ...common],
      [['X-Filename', 'a.jpg'], ['X-Relative-Path', encoded('trip/day1/a.jpg')], ...common],
      [['X-Filename', 'plan.txt'], ['X-Relative-Path', encoded('trip/plan.txt')], ...common],
      [['X-Filename', 'a.raw'], ['X-Relative-Path', encoded('trip/day1/raw/a.raw')], ...common],
    ]);
    expect(sentRequests(viewer).every((xhr) => xhr.opened.join(' ') === `POST ${UPLOAD_PATH}`)).toBe(true);
    expect(sentRequests(viewer)[0].body).toBe(null);
  });

  test('the bodies are the files themselves', async () => {
    const viewer = openViewer();
    paste(viewer, [NESTED]);
    await respondToAll(viewer);

    vi.useRealTimers();
    const sent = sentRequests(viewer).slice(1);

    expect(await Promise.all(sent.map((xhr) => readBody(viewer, xhr.body)))).toEqual(['aa', 'day one', 'aaaaaaaaa']);
  });

  test('the clipboard gets the top folder and the paste key follows once', async () => {
    const viewer = openViewer();
    paste(viewer, [NESTED]);
    await respondToAll(viewer);
    expect(viewer.page.keys).toBe(0);

    const committed = await acceptCommit(viewer);

    expect(committed).toEqual(['tr-1/trip']);
    expect(viewer.window.fetchCalls).toHaveLength(1);
    expect(viewer.page).toMatchObject({ keys: 1, errors: [], cancelled: 0 });
  });

  test('an empty top folder is sent as one directory', async () => {
    const viewer = openViewer();

    paste(viewer, [folder('empty')]);
    await respondToAll(viewer);

    expect(sentRequests(viewer).map((xhr) => xhr.headers)).toEqual([
      [
        ['X-Filename', 'empty'],
        ['X-Entry-Type', 'directory'],
        ['X-Relative-Path', 'empty'],
        ['X-Transfer-Id', 'tr-1'],
        ['X-Destination', 'clipboard'],
      ],
    ]);
    expect(await acceptCommit(viewer)).toEqual(['tr-1/empty']);
  });

  test('decomposed Hangul names are composed from the upload to the commit', async () => {
    const viewer = openViewer();
    paste(viewer, [folder(NFD_FOLDER, [folder(NFD_FOLDER, [file(NFD_FILE, 'x')])])]);
    await respondToAll(viewer);

    const [xhr] = sentRequests(viewer);

    expect(NFD_FOLDER).not.toBe(NFC_FOLDER);
    expect(xhr.header('X-Filename')).toBe(encodeURIComponent(NFC_FILE));
    expect(relativePath(xhr)).toBe(`${NFC_FOLDER}/${NFC_FOLDER}/${NFC_FILE}`);
    expect(await acceptCommit(viewer)).toEqual([`tr-1/${NFC_FOLDER}`]);
  });

  test('.DS_Store is left out, and a folder with nothing else counts as empty', async () => {
    const viewer = openViewer();

    paste(viewer, [folder('trip', [file('.DS_Store', 'x'), file('a.txt', 'a'), folder('sub', [file('.DS_Store', 'x')])])]);
    await respondToAll(viewer);

    expect(paths(sentRequests(viewer))).toEqual(['trip/sub', 'trip/a.txt']);
    expect(sentRequests(viewer)[0].header('X-Entry-Type')).toBe('directory');
  });

  test('no more than two uploads are open at a time', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('many', Array.from({ length: 7 }, (_, index) => file(`${index}.txt`, 'x')))]);
    await flushMicrotasks();
    const open = [];

    while (openRequests(viewer).length > 0) {
      open.push(openRequests(viewer).length);
      await respond(viewer, openRequests(viewer)[0]);
    }

    expect(open).toEqual([2, 2, 2, 2, 2, 2, 1]);
  });

  test('the page request for the folder itself never leaves', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [file('a.txt', 'a')])]);
    await respondToAll(viewer);

    const held = requests(viewer).filter((xhr) => !xhr.isSent);

    expect(held).toHaveLength(1);
    expect(held[0].header('X-Filename')).toBe('trip');
  });
});

describe('several things pasted at once', () => {
  test('files and folders keep their order, one after the other', async () => {
    const viewer = openViewer();

    paste(viewer, [file('first.txt', '1'), folder('trip', [file('a.txt', 'a'), file('b.txt', 'bb')]), file('last.txt', '9')]);
    await respondToAll(viewer);

    expect(sentRequests(viewer).map((xhr) => relativePath(xhr) || xhr.header('X-Filename'))).toEqual([
      'first.txt',
      'trip/a.txt',
      'trip/b.txt',
      'last.txt',
    ]);
    // 원본이 올리는 파일에는 상대 경로가 붙지 않는다.
    expect(sentRequests(viewer)[0].header('X-Relative-Path')).toBeUndefined();
    expect(await acceptCommit(viewer)).toEqual(['tr-1/first.txt', 'tr-1/trip', 'tr-1/last.txt']);
    expect(noticeText(viewer)).toBe('파일 3개를 보냈습니다');
  });

  test('two folders share one transfer and both reach the clipboard', async () => {
    const viewer = openViewer();

    paste(viewer, [folder('one', [file('a.txt', 'a')]), folder('two', [file('b.txt', 'b')])]);
    await respondToAll(viewer);

    expect(paths(sentRequests(viewer))).toEqual(['one/a.txt', 'two/b.txt']);
    expect(new Set(sentRequests(viewer).map((xhr) => xhr.header('X-Transfer-Id')))).toEqual(new Set(['tr-1']));
    expect(await acceptCommit(viewer)).toEqual(['tr-1/one', 'tr-1/two']);
  });
});

describe('pasting again', () => {
  test('a folder is sent again even when its own date did not change, so changed contents arrive', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [file('a.txt', 'old')])]);
    await respondToAll(viewer);
    await acceptCommit(viewer);
    await vi.advanceTimersByTimeAsync(1000);

    // 안의 파일만 바뀌면 폴더의 이름, 크기, 날짜는 그대로다.
    paste(viewer, [folder('trip', [file('a.txt', 'new text')])]);
    await respondToAll(viewer);

    expect(sentRequests(viewer).map((xhr) => [xhr.header('X-Transfer-Id'), xhr.body.size])).toEqual([
      ['tr-1', 3],
      ['tr-2', 8],
    ]);
    expect(await acceptCommit(viewer)).toEqual(['tr-2/trip']);
  });

  test('a file pasted twice is still sent once', async () => {
    const viewer = openViewer();
    paste(viewer, [file('a.txt', 'a')]);
    await respondToAll(viewer);
    await acceptCommit(viewer);
    await vi.advanceTimersByTimeAsync(1000);

    paste(viewer, [file('a.txt', 'a')]);
    await flushMicrotasks();

    expect(requests(viewer)).toHaveLength(1);
    expect(viewer.page.keys).toBe(2);
  });
});

describe('cancelling and failing', () => {
  const FOUR_FILES = folder('trip', ['a', 'b', 'c', 'd'].map((name) => file(`${name}.txt`, name)));

  test('when the window loses focus every open upload stops, nothing more is sent and the page sees an abort', async () => {
    const viewer = openViewer();
    paste(viewer, [FOUR_FILES]);
    await flushMicrotasks();
    await respond(viewer, openRequests(viewer)[0]);

    viewer.page.blur();
    await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS * 2);

    expect(sentRequests(viewer).map((xhr) => Boolean(xhr.isAborted))).toEqual([false, true, true]);
    expect(viewer.page).toMatchObject({ cancelled: 1, errors: [], keys: 0 });
    expect(viewer.window.fetchCalls).toHaveLength(0);
  });

  test('the notice says the transfer was cancelled', async () => {
    const viewer = openViewer();
    paste(viewer, [FOUR_FILES]);
    await flushMicrotasks();

    viewer.page.blur();

    expect(noticeText(viewer)).toBe('파일 보내기가 취소됐습니다');
  });

  test('a cancellation while the folder is still being read sends nothing at all', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [], { neverAnswers: true })]);
    await flushMicrotasks();

    viewer.page.blur();
    await flushMicrotasks();

    expect(sentRequests(viewer)).toHaveLength(0);
    expect(viewer.page.cancelled).toBe(1);
  });

  test('a file the host refuses ends the folder with the reason of the host', async () => {
    const viewer = openViewer();
    paste(viewer, [FOUR_FILES]);
    await flushMicrotasks();

    await respond(viewer, openRequests(viewer)[0], { status: 400, body: '{"error":"Invalid relative path."}' });
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(viewer.page).toMatchObject({ errors: ['Invalid relative path.'], cancelled: 0, keys: 0 });
    expect(openRequests(viewer)).toHaveLength(0);
    expect(sentRequests(viewer)).toHaveLength(2);
    expect(viewer.window.fetchCalls).toHaveLength(0);
    // 실패는 원본이 알린다.
    expect(noticeText(viewer)).toBeUndefined();
  });

  test('a lost network is the page\'s own network error', async () => {
    const viewer = openViewer();
    paste(viewer, [FOUR_FILES]);
    await flushMicrotasks();

    await fail(viewer, openRequests(viewer)[1]);

    expect(viewer.page).toMatchObject({ errors: ['network error'], keys: 0 });
    expect(openRequests(viewer)).toHaveLength(0);
  });

  test.each([
    ['file', folder('trip', [file('a.txt', 'a'), file('gone.txt', '', { isUnreadable: true })])],
    ['folder', folder('trip', [file('a.txt', 'a'), folder('gone', [], { isUnreadable: true })])],
  ])('a %s that cannot be read fails the folder instead of sending a part of it', async (_name, node) => {
    const viewer = openViewer();

    paste(viewer, [node]);
    await flushMicrotasks();

    expect(sentRequests(viewer)).toHaveLength(0);
    expect(viewer.page).toMatchObject({ errors: ['upload failed'], cancelled: 0, keys: 0 });
  });

  test('the next paste after a cancelled one works', async () => {
    const viewer = openViewer();
    paste(viewer, [FOUR_FILES]);
    await flushMicrotasks();
    viewer.page.blur();
    await flushMicrotasks();

    paste(viewer, [folder('next', [file('a.txt', 'a')])]);
    await respondToAll(viewer);

    expect(await acceptCommit(viewer)).toEqual(['tr-2/next']);
    expect(viewer.page.keys).toBe(1);
  });
});

describe('the clocks of the page', () => {
  test('moving bytes and finished empty files both keep a long transfer alive', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [file('empty1'), file('empty2'), file('empty3'), file('empty4'), file('big.bin', 'xxxx')])]);
    await flushMicrotasks();

    for (let step = 0; step < 4; step += 1) {
      await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS - 1000);
      await respond(viewer, openRequests(viewer)[0]);
    }
    for (const loaded of [1, 2, 3]) {
      await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS - 1000);
      move(viewer, openRequests(viewer)[0], loaded);
    }
    await respondToAll(viewer);

    expect(viewer.page).toMatchObject({ errors: [], cancelled: 0 });
    expect(await acceptCommit(viewer)).toEqual(['tr-1/trip']);
  });

  test('a transfer that stands still for 10 s is given up by the page, and our uploads stop with it', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [file('a.txt', 'a'), file('b.txt', 'b')])]);
    await flushMicrotasks();
    move(viewer, openRequests(viewer)[0], 1);
    await vi.advanceTimersByTimeAsync(5000);
    // 같은 자리를 다시 알리는 것은 움직인 것이 아니다.
    move(viewer, openRequests(viewer)[0], 1);

    await vi.advanceTimersByTimeAsync(VIEWER_STALL_MS - 5000);

    expect(viewer.page.errors).toEqual(['network error']);
    expect(openRequests(viewer)).toHaveLength(0);
    expect(noticeText(viewer)).toBeUndefined();
  });
});

describe('the notice for a pasted folder', () => {
  test.each([
    ['ko-KR', '폴더를 보내는 중: 사진 1/3', '폴더를 보냈습니다: 사진'],
    ['en-US', 'Sending folder 사진 1/3', 'Sent folder 사진'],
  ])('counts what has arrived (%s)', async (language, sending, sent) => {
    const viewer = openViewer({ language });
    paste(viewer, [folder(NFD_FOLDER, [file('a', 'a'), file('b', 'b'), folder('empty')])]);
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    await respond(viewer, openRequests(viewer)[0]);
    move(viewer, openRequests(viewer)[0], 500);

    expect(noticeText(viewer)).toBe(sending);
    await respondToAll(viewer);
    await acceptCommit(viewer);
    expect(noticeText(viewer)).toBe(sent);
  });

  test('shows only the name while the folder is still being read', async () => {
    const viewer = openViewer();
    paste(viewer, [folder('trip', [], { neverAnswers: true })]);

    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);

    expect(noticeText(viewer)).toBe('폴더를 보내는 중: trip');
  });

  test('the focus never moves', async () => {
    const viewer = openViewer();
    viewer.byId('stage').focus();
    let moves = 0;
    for (const type of ['focusin', 'focusout']) viewer.document.addEventListener(type, () => (moves += 1));

    paste(viewer, [NESTED]);
    await vi.advanceTimersByTimeAsync(ANNOUNCE_MS);
    await respondToAll(viewer);
    await acceptCommit(viewer);

    expect(moves).toBe(0);
    expect(viewer.document.activeElement).toBe(viewer.byId('stage'));
  });
});

describe('a paste without a folder is left alone', () => {
  async function pasteFiles(hasFolderPaste) {
    const viewer = openViewer({ hasFolderPaste });
    const { data, engineFiles } = paste(viewer, [file('a.txt', 'a'), file(NFD_FILE, 'bb')], { text: 'a.txt' });
    await respondToAll(viewer);
    await acceptCommit(viewer);
    return { viewer, data, engineFiles };
  }

  test('files go out with the same requests, bodies and commit as without the script', async () => {
    const [withScript, without] = [await pasteFiles(true), await pasteFiles(false)];

    const wire = ({ viewer }) => ({
      uploads: requests(viewer).map(({ opened, headers, isSent }) => ({ opened, headers, isSent })),
      commits: viewer.window.fetchCalls.map(({ args }) => args),
      keys: viewer.page.keys,
    });
    expect(wire(withScript)).toEqual(wire(without));
    // 원본은 엔진이 준 바로 그 파일을 올린다.
    expect(requests(withScript.viewer).map((xhr) => xhr.body)).toEqual(withScript.engineFiles);
    requests(withScript.viewer).forEach((xhr, index) => expect(xhr.body).toBe(withScript.engineFiles[index]));
    expect(Object.keys(withScript.data)).toEqual([]);
    expect(withScript.data.files).toBe(withScript.engineFiles);
  });

  test('text is not touched', () => {
    const viewer = openViewer();

    const { data } = paste(viewer, [], { text: 'hello' });

    expect(Object.getOwnPropertyNames(data)).toEqual([]);
    expect(requests(viewer)).toHaveLength(0);
  });

  test('an engine that does not say what is a folder keeps the behaviour of the page', async () => {
    const viewer = openViewer();

    const { engineFiles } = paste(viewer, [folder('trip', [file('a.txt', 'a')])], { hasEntries: false });
    await flushMicrotasks();

    expect(viewer.page.seen).toEqual(engineFiles);
    expect(sentRequests(viewer)).toHaveLength(1);
  });

  test('another request that is aborted is the engine\'s own', () => {
    const viewer = openViewer();
    const xhr = new viewer.window.XMLHttpRequest();
    xhr.open('POST', '/api/other');
    xhr.send('body');

    xhr.abort();

    expect(xhr.isAborted).toBe(true);
  });
});

describe('where the folder paste script does nothing', () => {
  test('without the file transfer script, or in a document the main shim did not accept', () => {
    const viewer = createViewer({ setup: installFakeXhr });
    viewer.load();
    const { send } = viewer.window.XMLHttpRequest.prototype;

    viewer.loadFolderPaste();

    expect(viewer.window.XMLHttpRequest.prototype.send).toBe(send);
    expect(openViewer({ config: { origin: 'https://other.tail1234.ts.net:7443' } }).window.__tailpilotFolderPaste).toBeUndefined();
  });

  test('running twice in one document wraps only once', () => {
    const viewer = openViewer();
    const { send, abort } = viewer.window.XMLHttpRequest.prototype;

    viewer.loadFolderPaste();

    expect(viewer.window.XMLHttpRequest.prototype.send).toBe(send);
    expect(viewer.window.XMLHttpRequest.prototype.abort).toBe(abort);
  });
});

describe('folder paste source constraints', () => {
  test('is one classic script without module syntax, console output or features newer than ES2020', () => {
    expect(() => new Function(FOLDER_PASTE_SOURCE)).not.toThrow();
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/^\s*(import|export)\s/m);
    expect(FOLDER_PASTE_SOURCE).toMatch(/^\(function /m);
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/console\.(log|info|warn|error)\b/);
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/\?\?=|\|\|=|&&=/);
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/\.replaceAll\(|\.at\(|Object\.hasOwn\(|Promise\.any\(|structuredClone\(/);
  });

  test('uses none of the upstream page ids, never stops the event and never reads the contents of a file', () => {
    for (const id of ['stage', 'connection', 'authForm', 'softKeyboard', 'screen', 'viewer', 'toolbar', 'transferToast']) {
      expect(FOLDER_PASTE_SOURCE).not.toMatch(new RegExp(`['"\`#]${id}['"\`]`));
    }
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/preventDefault|stopPropagation|stopImmediatePropagation|focus\(/);
    expect(FOLDER_PASTE_SOURCE).not.toMatch(/FileReader|arrayBuffer|\.text\(\)|\.stream\(|innerHTML/);
  });
});
