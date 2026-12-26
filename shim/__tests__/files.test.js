// 파일 보내기(계약 문서 7절). 파일을 원격으로 보내는 것은 원본이고, 셸이 넣는 스크립트는 그 두 길을 막지 않는다.
// - 붙여넣기: 원본은 이 컴퓨터의 붙여넣기 단축키를 막지 않고 엔진의 paste 이벤트를 기다린다.
// - 끌어 놓기: 원본이 window 의 dragenter·dragover·drop 으로 받는다.
// 스크립트가 그 키나 이벤트를 삼키면 글자는 계속 넘어가는데 파일만 조용히 넘어가지 않는다.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  FILE_TRANSFER_SOURCE,
  FOLDER_PASTE_SOURCE,
  KEY_REMAP_SOURCE,
  SHIM_SOURCE,
  SHORTCUT_SOURCE,
  createViewer,
  disposeViewers,
  flushMicrotasks,
} from './harness.js';

const SCRIPTS = [
  ['viewer-shim.js', SHIM_SOURCE],
  ['key-remap.js', KEY_REMAP_SOURCE],
  ['fullscreen-shortcut.js', SHORTCUT_SOURCE],
];
const TRANSFER_EVENTS = ['paste', 'copy', 'cut', 'dragenter', 'dragover', 'dragleave', 'drop'];
const ALL_FEATURES = { clipboard: true, fullscreen: true, stats: true };

// 데스크톱 어디서나 넣는 셋. 폴더 붙여넣기는 paste 이벤트를 듣지만 막지 않아야 한다.
const COMMON = [SHIM_SOURCE, FILE_TRANSFER_SOURCE, FOLDER_PASTE_SOURCE];
// 플랫폼마다 셸이 넣는 스크립트 묶음과, 그 컴퓨터의 붙여넣기 단축키.
const VIEWERS = [
  ['a Mac (⌘V)', { platform: 'macos', engine: 'webkit', sources: COMMON, chord: { metaKey: true } }],
  [
    'a Windows PC controlling a Mac, with every script (Ctrl+V)',
    { platform: 'windows', engine: 'chromium', sources: [...COMMON, KEY_REMAP_SOURCE, SHORTCUT_SOURCE], chord: { ctrlKey: true } },
  ],
  [
    'a Linux PC (Ctrl+V)',
    { platform: 'linux', engine: 'chromium', sources: [...COMMON, SHORTCUT_SOURCE], chord: { ctrlKey: true } },
  ],
];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  disposeViewers();
});

/** 셸처럼 스크립트를 한 번에 넣는다. 호스트는 Mac 이라고 답한다(key-remap.js 가 키를 듣는 상태). */
async function loadedViewer({ platform, engine, sources }) {
  const viewer = createViewer({
    features: ALL_FEATURES,
    config: { platform, engine, keys: { swapCtrlCmd: true } },
    setup: (window) => {
      window.fetch = () => Promise.resolve({ ok: true, json: () => Promise.resolve({ platform: 'macos' }) });
    },
  });
  viewer.window.eval(sources.join('\n'));
  await flushMicrotasks();
  return viewer;
}

/** 스크립트보다 늦게 붙는 원본의 처리기 자리. 도착한 이벤트와 그때 기본 동작이 막혀 있었는지를 적는다. */
function recordPage(viewer, types) {
  const seen = [];
  for (const type of types) {
    viewer.window.addEventListener(type, (event) => seen.push(`${type}:${event.defaultPrevented ? 'prevented' : 'allowed'}`));
  }
  return seen;
}

describe('file sending is left to the page', () => {
  test.each(SCRIPTS)('%s listens for no clipboard or drag event and reads no transferred data', (_name, source) => {
    for (const type of TRANSFER_EVENTS) {
      expect(source, type).not.toMatch(new RegExp(`['"\`]${type}['"\`]`));
    }
    expect(source).not.toMatch(/clipboardData|dataTransfer|DataTransfer|FileReader|webkitGetAsEntry/);
  });

  test.each(VIEWERS)('on %s the paste shortcut reaches the page with its default action intact', async (_name, options) => {
    const viewer = await loadedViewer(options);
    const seen = recordPage(viewer, ['keydown', 'keyup']);
    const stage = viewer.byId('stage');
    const key = { code: 'KeyV', key: 'v', bubbles: true, cancelable: true, composed: true, ...options.chord };

    const allowed = [
      stage.dispatchEvent(new viewer.window.KeyboardEvent('keydown', key)),
      stage.dispatchEvent(new viewer.window.KeyboardEvent('keyup', key)),
    ];

    // 막히면 엔진이 paste 이벤트를 내지 않고, 원본은 글자만 읽는 길로 간다.
    expect(allowed).toEqual([true, true]);
    expect(seen).toEqual(['keydown:allowed', 'keyup:allowed']);
  });

  test.each(VIEWERS)('on %s paste and drop events reach the page untouched', async (_name, options) => {
    const viewer = await loadedViewer(options);
    const seen = recordPage(viewer, TRANSFER_EVENTS);
    const stage = viewer.byId('stage');

    const allowed = TRANSFER_EVENTS.map((type) =>
      stage.dispatchEvent(new viewer.window.Event(type, { bubbles: true, cancelable: true, composed: true })),
    );

    expect(allowed).toEqual(TRANSFER_EVENTS.map(() => true));
    expect(seen).toEqual(TRANSFER_EVENTS.map((type) => `${type}:allowed`));
  });
});
