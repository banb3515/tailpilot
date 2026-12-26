/*
 * TailPilot Viewer shim: 폴더 붙여넣기
 *
 * 셸이 데스크톱(macOS, Windows, Linux) 어디서나 file-transfer.js 바로 뒤에 붙여 넣는다. Android 에는 넣지 않는다.
 * - 계약: docs/ARCHITECTURE.md 7절(「파일 보내기」), upstream/contract.json 의 viewer.files.*
 * - 설명: shim/README.md 의 「폴더 붙여넣기」
 *
 * 원본은 끌어 놓은 폴더를 안의 파일까지 올리지만, 붙여 넣은 폴더는 크기가 0인 파일로 보고 올린다. 이 스크립트는
 * 붙여 넣은 폴더를 끌어 놓은 것과 똑같은 요청으로 올린다.
 * 1. paste 이벤트를 원본보다 먼저 듣고, 원본이 볼 파일 목록에서 폴더의 자리를 대역 파일로 바꾼다.
 * 2. 원본이 대역을 올리는 요청은 붙들어 두고, 폴더 안의 것을 우리 요청으로 올린다.
 * 3. 다 올리면 붙든 요청에 폴더가 놓인 자리를 답한다. 클립보드에 두는 요청과 V 키는 원본이 평소대로 보낸다.
 *
 * 폴더가 없는 붙여넣기는 건드리지 않는다. 이벤트를 막지도 않고 포커스를 옮기지도 않는다. 파일은 엔진에 그대로
 * 넘기고 내용은 보지 않는다. 이름을 완성형으로 바꾸는 것과 화면의 안내는 file-transfer.js 가 한다.
 */
(function tailpilotFolderPaste() {
  'use strict';

  // file-transfer.js 가 내주는 것: headersOf, holdFolder, countFolder.
  const TRANSFER_NAME = '__tailpilotFileTransfer';
  const MARK_NAME = '__tailpilotFolderPaste';
  const LOG_PREFIX = '[tailpilot]';

  // 원본 계약(upstream/contract.json 의 viewer.files.upload, viewer.files.folderUpload).
  const METHOD_POST = 'POST';
  const UPLOAD_PATH = '/api/files/upload';
  const HEADER_FILENAME = 'X-Filename';
  const HEADER_ENTRY_TYPE = 'X-Entry-Type';
  const HEADER_RELATIVE_PATH = 'X-Relative-Path';
  const HEADER_TRANSFER_ID = 'X-Transfer-Id';
  const HEADER_DESTINATION = 'X-Destination';
  const ENTRY_DIRECTORY = 'directory';
  // 원본이 끌어 놓은 것을 한꺼번에 올리는 수.
  const MAX_CONCURRENT_UPLOADS = 2;

  const STATUS_OK = 200;
  const STATUS_REDIRECT = 300;
  const FILE_KIND = 'file';
  const COMPOSED = 'NFC';
  // Finder 가 폴더마다 남기는 보기 설정. 다른 컴퓨터에서는 쓸모가 없다.
  const SKIPPED_NAMES = ['.DS_Store'];

  // 붙든 요청에 줄 답. 폴더를 읽지 못했을 때는 원본이 「업로드 실패」라고 알리는 답을 준다.
  const NETWORK_FAILURE = { type: 'error' };
  const UNREADABLE = { type: 'load', status: 0, responseText: '' };

  const win = window;
  const config = win.__TAILPILOT_CONFIG__;
  const transfer = win[TRANSFER_NAME];

  // 원본에 준 대역 파일이 어느 폴더인지.
  const folders = new WeakMap();
  // 붙든 요청마다 그 폴더를 보내는 일 하나.
  const jobs = new WeakMap();

  attempt(() => {
    if (shouldRun()) start();
  });

  // file-transfer.js 가 이 문서에서 돌고 있을 때만 돈다. 두 번 돌지 않는다.
  function shouldRun() {
    return Boolean(transfer) && !win[MARK_NAME] && typeof win.File === 'function';
  }

  function start() {
    Object.defineProperty(win, MARK_NAME, { value: true, writable: false, configurable: false, enumerable: false });
    wrapRequests(win.XMLHttpRequest.prototype);
    win.addEventListener('paste', (event) => attempt(() => replaceFolders(event.clipboardData)), true);
  }

  function debug(...args) {
    if (!config || config.debug !== true) return;
    try {
      win.console.debug(LOG_PREFIX, ...args);
    } catch {
      // 콘솔을 쓸 수 없어도 Viewer 동작에는 영향이 없다.
    }
  }

  // 우리 일이 실패해도 원본의 붙여넣기는 그대로 간다.
  function attempt(work) {
    try {
      return work();
    } catch (error) {
      debug('folder paste failed', error);
      return undefined;
    }
  }

  // ---------------------------------------------------------------- paste 이벤트

  /**
   * 폴더가 들어 있으면 이 이벤트의 파일 목록을, 폴더의 자리만 대역으로 바꾼 것으로 덮는다. 엔진은 어느 것이 폴더인지를
   * 이벤트 동안에만 알려 준다. 목록을 읽어 두었다가 나중에 견주지 않는 까닭은, 엔진이 부를 때마다 같은 File 을
   * 준다고 믿을 수 없어서다.
   */
  function replaceFolders(data) {
    if (!data || !data.items) return;
    const pasted = Array.from(data.items)
      .filter((item) => item.kind === FILE_KIND)
      .map((item) => ({ item, entry: entryOf(item) }));
    if (!pasted.some(({ entry }) => isFolder(entry))) return;
    const files = pasted.map(({ item, entry }) => (isFolder(entry) ? createStandIn(entry) : item.getAsFile()));
    Object.defineProperty(data, 'files', { value: files.filter(Boolean), configurable: true });
  }

  function entryOf(item) {
    return typeof item.webkitGetAsEntry === 'function' ? item.webkitGetAsEntry() : null;
  }

  function isFolder(entry) {
    return Boolean(entry) && entry.isDirectory;
  }

  /**
   * 원본은 이름, 크기, 날짜가 지난번과 같으면 다시 보내지 않는다. 폴더의 날짜는 안의 파일이 바뀌어도 그대로일 수
   * 있으므로, 붙여 넣은 때를 날짜로 적어 언제나 다시 보내게 한다.
   */
  function createStandIn(entry) {
    const standIn = new win.File([], entry.name, { lastModified: Date.now() });
    folders.set(standIn, entry);
    return standIn;
  }

  // ---------------------------------------------------------------- 붙든 요청

  function wrapRequests(proto) {
    const { send: previousSend, abort: previousAbort } = proto;
    proto.send = function send(body) {
      const entry = folders.get(body);
      if (!entry) return previousSend.apply(this, arguments);
      holdRequest(this, entry);
      return undefined;
    };
    // 보내지 않은 요청을 끊으면 엔진은 아무것도 알리지 않는다. 원본이 취소를 알아차리게 우리가 알린다.
    proto.abort = function abort() {
      const job = jobs.get(this);
      if (!job || job.isOver) return previousAbort.apply(this, arguments);
      settle(job, { type: 'abort' });
      return undefined;
    };
  }

  function holdRequest(xhr, entry) {
    const headers = transfer.headersOf(xhr) || {};
    // 두 요청과 원본의 취소가 같은 상태를 봐야 하므로 이 객체는 자리에서 바꾼다.
    const job = {
      xhr,
      name: entry.name,
      transferId: headers[HEADER_TRANSFER_ID.toLowerCase()],
      destination: headers[HEADER_DESTINATION.toLowerCase()],
      uploads: new Set(),
      beats: 0,
      isOver: false,
    };
    jobs.set(xhr, job);
    transfer.holdFolder(xhr);
    sendFolder(job, entry).then(
      () => settle(job, storedAnswer(job)),
      (error) => {
        debug('folder was not sent', error);
        settle(job, (error && error.answer) || UNREADABLE);
      },
    );
  }

  /** 붙든 요청을 끝낸다. 원본의 처리기가 읽는 것(status, responseText)만 채우고 이벤트를 낸다. */
  function settle(job, { type, ...fields }) {
    if (job.isOver) return;
    job.isOver = true;
    for (const request of job.uploads) attempt(() => request.abort());
    job.uploads.clear();
    for (const [name, value] of Object.entries(fields)) {
      Object.defineProperty(job.xhr, name, { value, configurable: true });
    }
    job.xhr.dispatchEvent(new win.ProgressEvent(type));
  }

  /** 끌어 놓은 폴더를 원본이 클립보드에 둘 때와 같은 자리다. 호스트가 빈 폴더 요청에 주는 답의 꼴로 적는다. */
  function storedAnswer({ name, transferId, destination }) {
    const stored = name.normalize(COMPOSED);
    const answer = { name: stored, path: `${transferId}/${stored}`, destination, size: 0 };
    return { type: 'load', status: STATUS_OK, responseText: JSON.stringify(answer) };
  }

  /**
   * 원본의 시계는 진행 이벤트의 loaded 가 달라질 때마다 다시 간다(10초). 바이트가 아니라 움직인 횟수를 적는다.
   * 그래야 빈 파일이 이어지거나 폴더를 읽는 동안에도 멈춘 것으로 보이지 않는다.
   */
  function beat(job) {
    if (job.isOver) return;
    job.beats += 1;
    job.xhr.upload.dispatchEvent(new win.ProgressEvent('progress', { loaded: job.beats }));
  }

  // ---------------------------------------------------------------- 폴더 하나 보내기

  async function sendFolder(job, entry) {
    const found = [];
    await collect(job, entry, '', found);
    // 원본의 차례와 같다. 작은 것부터, 크기가 같으면 찾은 차례대로.
    const items = found.sort((a, b) => a.size - b.size);
    const progress = { next: 0, done: 0 };
    const count = () => attempt(() => transfer.countFolder(job.xhr, progress.done, items.length));
    count();
    const work = async () => {
      while (progress.next < items.length && !job.isOver) {
        const item = items[progress.next];
        progress.next += 1;
        await upload(job, item);
        progress.done += 1;
        beat(job);
        count();
      }
    };
    await Promise.all(Array.from({ length: MAX_CONCURRENT_UPLOADS }, work));
  }

  /** 폴더 안의 파일과 빈 폴더를 found 에 더한다. 이름과 경로를 짓는 법은 원본의 walkEntry 와 같다. */
  async function collect(job, entry, parentPath, found) {
    const path = parentPath ? `${parentPath}/${entry.name}` : entry.name;
    if (!isFolder(entry)) {
      const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
      beat(job);
      found.push({ name: entry.name, path, file, size: file.size });
      return;
    }
    const children = await readChildren(job, entry);
    if (children.length === 0) found.push({ name: entry.name, path, file: null, size: 0 });
    for (const child of children) {
      if (job.isOver) return;
      await collect(job, child, path, found);
    }
  }

  /** 엔진은 목록을 나눠서 준다. 빈 것을 줄 때까지 읽는다. */
  async function readChildren(job, folder) {
    const reader = folder.createReader();
    let children = [];
    for (;;) {
      const batch = await new Promise((resolve, reject) => reader.readEntries(resolve, reject));
      beat(job);
      if (batch.length === 0 || job.isOver) return children;
      children = children.concat(batch.filter(({ name }) => !SKIPPED_NAMES.includes(name)));
    }
  }

  function upload(job, item) {
    return new Promise((resolve, reject) => {
      const xhr = new win.XMLHttpRequest();
      let lastLoaded = 0;
      xhr.open(METHOD_POST, UPLOAD_PATH);
      for (const [name, value] of headersFor(job, item)) xhr.setRequestHeader(name, value);
      xhr.upload.onprogress = ({ loaded }) => {
        if (loaded === lastLoaded) return;
        lastLoaded = loaded;
        beat(job);
      };
      xhr.onload = () => {
        const { status, responseText } = xhr;
        if (status >= STATUS_OK && status < STATUS_REDIRECT) resolve();
        else reject(createFailure({ type: 'load', status, responseText }));
      };
      xhr.onerror = () => reject(createFailure(NETWORK_FAILURE));
      xhr.onabort = () => reject(createFailure(NETWORK_FAILURE));
      xhr.onloadend = () => job.uploads.delete(xhr);
      job.uploads.add(xhr);
      xhr.send(item.file);
    });
  }

  function headersFor(job, { name, path, file }) {
    return [
      [HEADER_FILENAME, encodeURIComponent(name)],
      ...(file ? [] : [[HEADER_ENTRY_TYPE, ENTRY_DIRECTORY]]),
      [HEADER_RELATIVE_PATH, encodeURIComponent(path)],
      [HEADER_TRANSFER_ID, job.transferId],
      [HEADER_DESTINATION, job.destination],
    ];
  }

  function createFailure(answer) {
    return Object.assign(new Error('upload failed'), { answer });
  }
})();
