// shim 테스트 공용 도구.
// 테스트마다 새 jsdom 창을 만들고, 설정과 가짜 Tauri 다리를 넣은 뒤 shim 원문을 그 창 안에서 실행한다.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { JSDOM } from 'jsdom';
import { vi } from 'vitest';

// jsdom 환경에서는 전역 URL 이 jsdom 것으로 바뀌므로 new URL() 대신 문자열을 그대로 넘긴다.
const TESTS_DIR = path.dirname(fileURLToPath(import.meta.url));
export const SHIM_PATH = path.join(TESTS_DIR, '..', 'viewer-shim.js');
export const SHIM_SOURCE = readFileSync(SHIM_PATH, 'utf8');
// 셸이 Windows 와 Linux 에서만 본체 뒤에 붙여 넣는 스크립트(전체 화면 단축키와 안내).
export const SHORTCUT_PATH = path.join(TESTS_DIR, '..', 'fullscreen-shortcut.js');
export const SHORTCUT_SOURCE = readFileSync(SHORTCUT_PATH, 'utf8');
// 셸이 Windows 에서만, 설정이 켜져 있을 때만 본체 뒤에 붙여 넣는 스크립트(Mac 의 입력 소스 전환 키).
export const KEY_REMAP_PATH = path.join(TESTS_DIR, '..', 'key-remap.js');
export const KEY_REMAP_SOURCE = readFileSync(KEY_REMAP_PATH, 'utf8');

// 실제 장치 주소가 아닌 자리 표시용 값이다.
export const HOST_ORIGIN = 'https://desk.tail1234.ts.net:7443';
export const LAN_ORIGIN = 'http://192.168.0.10:7444';

export const REPORT_WAIT_MS = 300;
export const STATS_INTERVAL_MS = 2000;

const FEATURES_OFF = {
  clipboard: false,
  fullscreen: false,
  webkitPatches: false,
  hevcSmoothPatch: false,
  stats: false,
};

// 원본 index.html 에서 shim 이 보는 요소만 남긴 뼈대.
export const VIEWER_HTML = `<!doctype html>
<html>
  <head><title>TailRemote</title></head>
  <body>
    <main id="viewer">
      <div id="stage" tabindex="0"><video id="screen"></video></div>
      <div id="connection" role="status">
        <div id="connectionTitle">Connecting</div>
        <form id="authForm" hidden><input id="authToken" type="password" /></form>
      </div>
      <textarea id="softKeyboard"></textarea>
      <textarea id="otherField"></textarea>
    </main>
  </body>
</html>`;

export const EMPTY_HTML = '<!doctype html><html><head></head><body></body></html>';

const openDoms = [];

/**
 * @param {object} [options]
 * @param {string} [options.url] 문서 주소
 * @param {string} [options.html] 문서 내용
 * @param {object} [options.config] __TAILPILOT_CONFIG__ 에 덮어쓸 값
 * @param {object} [options.features] 켤 기능
 * @param {Record<string, (args: unknown) => unknown>} [options.handlers] 명령별 가짜 응답
 * @param {boolean} [options.bridge] false 면 __TAURI_INTERNALS__ 를 넣지 않는다
 * @param {(window: Window) => void} [options.setup] shim 실행 전에 창을 손보는 함수
 */
export function createViewer(options = {}) {
  const url = options.url ?? `${HOST_ORIGIN}/`;
  const dom = new JSDOM(options.html ?? VIEWER_HTML, {
    url,
    runScripts: 'outside-only',
    pretendToBeVisual: true,
  });
  openDoms.push(dom);
  const { window } = dom;
  const calls = [];
  const handlers = { ...(options.handlers ?? {}) };

  if (options.bridge !== false) {
    window.__TAURI_INTERNALS__ = {
      invoke(command, args) {
        calls.push({ command, args });
        const handler = handlers[command];
        try {
          return Promise.resolve(handler ? handler(args) : undefined);
        } catch (error) {
          return Promise.reject(error);
        }
      },
    };
  }

  const origin = new URL(url).origin;
  window.__TAILPILOT_CONFIG__ = {
    origin,
    deviceId: origin,
    platform: 'macos',
    engine: 'webkit',
    ...(options.config ?? {}),
    features: { ...FEATURES_OFF, ...(options.features ?? {}) },
  };
  options.setup?.(window);

  return {
    dom,
    window,
    document: window.document,
    calls,
    handlers,
    load: () => window.eval(SHIM_SOURCE),
    loadShortcut: () => window.eval(SHORTCUT_SOURCE),
    loadKeyRemap: () => window.eval(KEY_REMAP_SOURCE),
    argsFor: (command) => calls.filter((call) => call.command === command).map((call) => call.args),
    reports: () => calls.filter((call) => call.command === 'viewer_report').map((call) => call.args),
    lastReport: () => calls.filter((call) => call.command === 'viewer_report').at(-1)?.args,
    byId: (id) => window.document.getElementById(id),
  };
}

export function disposeViewers() {
  while (openDoms.length > 0) openDoms.pop().window.close();
}

/** 디바운스 창이 지나도록 가짜 시계를 돌린다. */
export async function settle(ms = REPORT_WAIT_MS) {
  await vi.advanceTimersByTimeAsync(ms);
}

/** 대기 중인 프라미스 콜백만 비운다(시계는 그대로). */
export async function flushMicrotasks() {
  await vi.advanceTimersByTimeAsync(0);
}

/** 프라미스가 어떻게 끝났는지 값으로 돌려준다. jsdom 쪽 Error 는 다른 realm 이라 instanceof 를 쓰지 않는다. */
export function outcome(promise) {
  return Promise.resolve(promise).then(
    (value) => ({ status: 'fulfilled', value }),
    (reason) => ({ status: 'rejected', reason }),
  );
}

/** 바깥에서 끝낼 수 있는 프라미스. 다리 응답 시점을 테스트가 정할 때 쓴다. */
export function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** jsdom 에는 RTCPeerConnection 이 없으므로 shim 이 감쌀 가짜를 넣는다. */
export function installFakePeer(window) {
  class FakePeerConnection extends window.EventTarget {
    constructor(configuration) {
      super();
      this.configuration = configuration;
      this.connectionState = 'new';
      this.stats = new Map();
      this.offer = { type: 'offer', sdp: '' };
      this.getStatsCalls = 0;
      FakePeerConnection.instances.push(this);
    }

    static generateCertificate(algorithm) {
      return Promise.resolve({ algorithm });
    }

    createOffer() {
      return this.offer instanceof Error ? Promise.reject(this.offer) : Promise.resolve(this.offer);
    }

    getStats() {
      this.getStatsCalls += 1;
      return Promise.resolve(this.stats);
    }

    setState(state) {
      this.connectionState = state;
      this.dispatchEvent(new window.Event('connectionstatechange'));
    }
  }
  FakePeerConnection.instances = [];
  window.RTCPeerConnection = FakePeerConnection;
  return FakePeerConnection;
}

export function videoStats({ mimeType = 'video/H265', width = 1920, height = 1080, fps = 60 } = {}) {
  return new Map([
    ['codec-1', { id: 'codec-1', type: 'codec', mimeType }],
    [
      'inbound-audio',
      { id: 'inbound-audio', type: 'inbound-rtp', kind: 'audio', codecId: 'codec-audio' },
    ],
    [
      'inbound-video',
      {
        id: 'inbound-video',
        type: 'inbound-rtp',
        kind: 'video',
        codecId: 'codec-1',
        frameWidth: width,
        frameHeight: height,
        framesPerSecond: fps,
      },
    ],
  ]);
}

/** jsdom 의 video 는 재생 상태를 흉내 내지 않으므로 필요한 속성만 덮어쓴다. */
export function setVideoState(video, { paused, readyState, videoWidth, videoHeight }) {
  const define = (name, value) => {
    if (value !== undefined) Object.defineProperty(video, name, { value, configurable: true });
  };
  define('paused', paused);
  define('readyState', readyState);
  define('videoWidth', videoWidth);
  define('videoHeight', videoHeight);
}
