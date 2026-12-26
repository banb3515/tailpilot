// 상태 보고: 단계 판정, 디바운스, 중복 제거, 보고에 실리는 출처, 읽는 중인 문서와 이른 보고, pagehide, pageshow.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  HOST_ORIGIN,
  LAN_ORIGIN,
  abandonParsing,
  createViewer,
  disposeViewers,
  finishParsing,
  flushMicrotasks,
  installFakePeer,
  setReadyState,
  setVideoState,
  settle,
} from './harness.js';

const NO_STREAM = { codec: null, width: null, height: null, fps: null };
// 보고마다 실리는, 그 문서 자신의 출처.
const ORIGIN = { origin: HOST_ORIGIN };
// 문서가 시작될 때 들어온 shim 이 곧바로 한 번 보내는 보고.
const EARLY = { phase: 'connecting', title: null, ...NO_STREAM, ...ORIGIN, early: true };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  disposeViewers();
  vi.useRealTimers();
});

async function loadedViewer(options) {
  const viewer = createViewer(options);
  viewer.load();
  await settle();
  return viewer;
}

describe('phase mapping', () => {
  test('reports connecting with the page title once the page starts', async () => {
    const viewer = await loadedViewer();

    expect(viewer.reports()).toEqual([{ phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
  });

  test('reports auth while #authForm is visible, even though #connection is also failed', async () => {
    const viewer = await loadedViewer();

    // 원본 v2.4.0 의 showAuth() 는 #connection 에 failed 를 붙이고 #authForm 을 보인다.
    viewer.byId('connection').classList.add('failed');
    viewer.byId('authForm').hidden = false;
    await settle();

    expect(viewer.lastReport().phase).toBe('auth');
  });

  test('reports auth while #authForm is visible without a failed #connection', async () => {
    const viewer = await loadedViewer();

    // 원본 v2.5.0 의 showAuth() 는 failed 를 붙이지 않는다.
    viewer.byId('authForm').hidden = false;
    await settle();

    expect(viewer.lastReport().phase).toBe('auth');
  });

  test('does not report auth when #authForm is unhidden inside a hidden #connection', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').hidden = true;
    viewer.byId('authForm').hidden = false;
    await settle();

    expect(viewer.lastReport().phase).toBe('connecting');
  });

  test('reports failed while #connection is visible with class "failed"', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').classList.add('failed');
    await settle();
    expect(viewer.lastReport().phase).toBe('failed');

    viewer.byId('connection').classList.remove('failed');
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');
  });

  test('ignores the failed class while #connection is hidden', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').classList.add('failed');
    viewer.byId('connection').hidden = true;
    await settle();

    expect(viewer.lastReport().phase).toBe('connecting');
  });

  test('reports connected only when the peer is connected and #connection is hidden', async () => {
    const viewer = await loadedViewer({ setup: (window) => installFakePeer(window) });
    const peer = new viewer.window.RTCPeerConnection({ iceServers: [] });

    peer.setState('connected');
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');

    viewer.byId('connection').hidden = true;
    await settle();
    expect(viewer.lastReport().phase).toBe('connected');
  });

  test('follows peer connection state changes without any DOM change', async () => {
    const viewer = await loadedViewer({ setup: (window) => installFakePeer(window) });
    const peer = new viewer.window.RTCPeerConnection();
    viewer.byId('connection').hidden = true;
    peer.setState('connected');
    await settle();
    expect(viewer.lastReport().phase).toBe('connected');

    peer.setState('disconnected');
    await settle();

    expect(viewer.lastReport().phase).toBe('connecting');
  });

  test('uses the newest peer connection', async () => {
    const viewer = await loadedViewer({ setup: (window) => installFakePeer(window) });
    viewer.byId('connection').hidden = true;
    const oldPeer = new viewer.window.RTCPeerConnection();
    oldPeer.setState('connected');
    await settle();
    expect(viewer.lastReport().phase).toBe('connected');

    const newPeer = new viewer.window.RTCPeerConnection();
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');

    newPeer.setState('connected');
    await settle();
    expect(viewer.lastReport().phase).toBe('connected');
  });

  test('reports connected when video#screen is playing and #connection is hidden', async () => {
    const viewer = await loadedViewer();
    const video = viewer.byId('screen');

    setVideoState(video, { paused: false, readyState: 4 });
    viewer.byId('connection').hidden = true;
    await settle();
    expect(viewer.lastReport().phase).toBe('connected');

    setVideoState(video, { paused: true, readyState: 4 });
    video.dispatchEvent(new viewer.window.Event('pause'));
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');
  });

  test('notices the video starting to play without any DOM change', async () => {
    const viewer = await loadedViewer();
    const video = viewer.byId('screen');
    viewer.byId('connection').hidden = true;
    await settle();
    expect(viewer.lastReport().phase).toBe('connecting');

    setVideoState(video, { paused: false, readyState: 4 });
    video.dispatchEvent(new viewer.window.Event('playing'));
    await settle();

    expect(viewer.lastReport().phase).toBe('connected');
  });

  test('stays connecting when #connection is hidden but nothing is streaming', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').hidden = true;
    await settle();

    expect(viewer.reports()).toHaveLength(1);
    expect(viewer.lastReport().phase).toBe('connecting');
  });
});

describe('change detection', () => {
  test('reports a title change', async () => {
    const viewer = await loadedViewer();

    viewer.document.title = 'desk · TailRemote';
    await settle();

    expect(viewer.reports()).toHaveLength(2);
    expect(viewer.lastReport()).toEqual({ phase: 'connecting', title: 'desk · TailRemote', ...NO_STREAM, ...ORIGIN });
  });

  test('sends nothing for DOM changes that leave the state unchanged', async () => {
    const viewer = await loadedViewer();

    viewer.byId('stage').classList.add('cursor-embedded');
    viewer.byId('connectionTitle').textContent = 'Connecting to desk';
    viewer.byId('viewer').append(viewer.document.createElement('div'));
    await settle();
    viewer.byId('stage').classList.remove('cursor-embedded');
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });

  test('sends nothing when the state returns to the reported one within the debounce window', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').classList.add('failed');
    await flushMicrotasks();
    viewer.byId('connection').classList.remove('failed');
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });

  test('coalesces a burst of changes into one report after about 250 ms', async () => {
    const viewer = await loadedViewer();

    viewer.document.title = 'desk · TailRemote';
    await flushMicrotasks();
    viewer.byId('connection').classList.add('failed');
    await settle(200);
    expect(viewer.reports()).toHaveLength(1);

    await settle(100);
    expect(viewer.reports()).toHaveLength(2);
    expect(viewer.lastReport()).toEqual({ phase: 'failed', title: 'desk · TailRemote', ...NO_STREAM, ...ORIGIN });
  });

  test('sends the same state again after a failed report', async () => {
    let bridgeDown = false;
    const viewer = await loadedViewer({
      handlers: {
        viewer_report: () => {
          if (bridgeDown) throw new Error('not ready');
        },
      },
    });
    bridgeDown = true;
    viewer.document.title = 'desk · TailRemote';
    await settle();
    bridgeDown = false;
    expect(viewer.reports()).toHaveLength(2);

    // 상태는 그대로지만 앞선 보고가 실패했으므로 다음 평가 때 다시 보낸다.
    viewer.byId('stage').classList.add('cursor-embedded');
    await settle();

    expect(viewer.reports()).toHaveLength(3);
    expect(viewer.reports()[2]).toEqual(viewer.reports()[1]);
  });
});

describe('origin of the report', () => {
  // 셸은 보고에 실린 출처가 그 창의 열기에 등록된 출처와 같을 때만 받는다. 떠나는 문서(앞 장치)의 보고를 가려내는 값이다.
  test.each([
    ['https://desk.tail1234.ts.net/', 'https://desk.tail1234.ts.net:443', 'https://desk.tail1234.ts.net'],
    [`${LAN_ORIGIN}/display/2`, LAN_ORIGIN, LAN_ORIGIN],
    ['https://desk.tail1234.ts.net:7443/', 'https://DESK.tail1234.ts.net:7443', HOST_ORIGIN],
  ])('a report from %s carries location.origin as it is, not config.origin (%s)', async (url, configOrigin, expected) => {
    const viewer = await loadedViewer({ url, config: { origin: configOrigin } });

    expect(viewer.reports()).toHaveLength(1);
    expect(viewer.lastReport().origin).toBe(expected);
    expect(viewer.lastReport().origin).toBe(viewer.window.location.origin);
  });

  test('every later report carries the origin too: a change, a stream update and the pagehide flush', async () => {
    const viewer = await loadedViewer();

    viewer.document.title = 'desk · TailRemote';
    await settle();
    viewer.byId('connection').classList.add('failed');
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

    expect(viewer.reports()).toHaveLength(3);
    expect(viewer.reports().map((report) => report.origin)).toEqual([HOST_ORIGIN, HOST_ORIGIN, HOST_ORIGIN]);
  });

  test('the origin is no part of what counts as a changed state: the same state is not sent twice', async () => {
    const viewer = await loadedViewer();

    viewer.byId('stage').classList.add('cursor-embedded');
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });
});

describe('document still loading', () => {
  // 셸은 이른 보고가 아닌 첫 보고를 「호스트의 문서가 다 떴다」로 본다(Android 는 그때 가림 화면을 내린다).
  // 그래서 상태 보고는 다 읽은 문서에서만 나간다. 읽는 중에 나가는 것은 이른 보고 하나뿐이다.
  function loadingViewer(options = {}) {
    const viewer = createViewer({
      ...options,
      setup: (window) => {
        setReadyState(window, 'loading');
        options.setup?.(window);
      },
    });
    viewer.load();
    return viewer;
  }

  describe('early report', () => {
    // 데스크톱의 셸은 받아들인 첫 보고에 숨겨 둔 창을 보인다. 원본은 처음 0.4초 동안 애니메이션 프레임으로 화면 주사율을
    // 재는데, 보이지 않는 창의 페이지에는 그 프레임이 오지 않는다. 그래서 문서가 시작되자마자 한 번 알린다.
    test('a shim installed at the start of a document sends one early report at once, before DOMContentLoaded', () => {
      const viewer = loadingViewer();

      // 시계를 돌리지 않았다. 설치하는 그 자리에서 나간다.
      expect(viewer.document.readyState).toBe('loading');
      expect(viewer.reports()).toEqual([EARLY]);
    });

    test('the early report says nothing about the page: connecting, no title, no stream, whatever the document holds', () => {
      const viewer = loadingViewer({
        setup: (window) => {
          window.document.title = 'desk · TailRemote';
          window.document.getElementById('connection').classList.add('failed');
        },
      });

      expect(viewer.reports()).toEqual([EARLY]);
    });

    test.each([
      ['https://desk.tail1234.ts.net/', 'https://desk.tail1234.ts.net:443', 'https://desk.tail1234.ts.net'],
      [`${LAN_ORIGIN}/`, LAN_ORIGIN, LAN_ORIGIN],
    ])('the early report from %s carries location.origin as it is (config.origin %s)', (url, configOrigin, expected) => {
      const viewer = loadingViewer({ url, config: { origin: configOrigin } });

      expect(viewer.reports()).toEqual([{ ...EARLY, origin: expected }]);
    });

    test('is sent once per document: a second evaluation of the shim adds none', async () => {
      const viewer = loadingViewer();

      viewer.load();
      await settle();

      expect(viewer.reports()).toEqual([EARLY]);
    });

    test('is never repeated: not by changes, DOMContentLoaded, pagehide or a return from the back/forward cache', async () => {
      const viewer = loadingViewer();
      viewer.document.title = 'desk · TailRemote';
      await settle();
      finishParsing(viewer.window);
      viewer.byId('connection').classList.add('failed');
      await settle();
      viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
      viewer.window.dispatchEvent(new viewer.window.PageTransitionEvent('pageshow', { persisted: true }));
      await settle();

      const early = viewer.reports().filter((report) => report.early === true);

      expect(early).toEqual([EARLY]);
      expect(viewer.reports()[0]).toEqual(EARLY);
    });

    test('every report after the early one carries the origin and is not early', async () => {
      const viewer = loadingViewer();
      finishParsing(viewer.window);
      viewer.document.title = 'desk · TailRemote';
      await settle();
      viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

      const later = viewer.reports().slice(1);

      expect(later).toEqual([
        { phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN },
        { phase: 'connecting', title: 'desk · TailRemote', ...NO_STREAM, ...ORIGIN },
        { phase: 'connecting', title: 'desk · TailRemote', ...NO_STREAM, ...ORIGIN },
      ]);
      for (const report of later) expect(report).not.toHaveProperty('early');
    });

    test('does not stand in for the first state report: the same state is still sent at DOMContentLoaded', () => {
      // 본문이 빈 문서다. 다 읽었을 때의 상태(connecting, 제목 없음)가 이른 보고와 같아도 그 보고는 나가야 한다.
      const viewer = loadingViewer({ html: '<!doctype html><html><head></head><body></body></html>' });

      finishParsing(viewer.window);

      expect(viewer.reports()).toEqual([EARLY, { phase: 'connecting', title: null, ...NO_STREAM, ...ORIGIN }]);
    });

    test('a shim that enters an already parsed document sends no early report', async () => {
      const viewer = await loadedViewer();
      viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

      expect(viewer.reports()).toHaveLength(2);
      for (const report of viewer.reports()) expect(report).not.toHaveProperty('early');
    });

    test('an early report the shell refused is not sent again, and the state report still goes out', async () => {
      const viewer = loadingViewer({
        handlers: {
          viewer_report: (report) => {
            if (report.early) throw new Error('not ready');
          },
        },
      });
      await settle();
      finishParsing(viewer.window);
      await settle();

      expect(viewer.reports()).toEqual([EARLY, { phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
    });

    test('never throws into the page when there is no bridge yet, and reporting starts once there is one', async () => {
      const viewer = createViewer({ bridge: false, setup: (window) => setReadyState(window, 'loading') });

      expect(() => viewer.load()).not.toThrow();
      viewer.window.__TAURI_INTERNALS__ = {
        invoke(command, args) {
          viewer.calls.push({ command, args });
          return Promise.resolve();
        },
      };
      finishParsing(viewer.window);

      expect(viewer.reports()).toEqual([{ phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
    });

    test('a document left while it was still loading has sent the early report and nothing else', async () => {
      const viewer = loadingViewer();
      await settle(100);

      abandonParsing(viewer.window);
      viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
      await settle();

      expect(viewer.reports()).toEqual([EARLY]);
    });
  });

  test('sends no state report while the document is still loading, whatever changes in it', async () => {
    const viewer = loadingViewer();
    await settle();

    viewer.document.title = 'desk · TailRemote';
    viewer.byId('connection').classList.add('failed');
    await settle();

    expect(viewer.reports()).toEqual([EARLY]);
  });

  test('the pagehide flush sends nothing while the document is still loading', async () => {
    const viewer = loadingViewer();
    await settle();

    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
    await settle();

    expect(viewer.reports()).toEqual([EARLY]);
  });

  // 읽다 만 문서를 떠나면 엔진은 그 문서의 readyState 를 'complete' 로 바꾼 채 pagehide 를 낸다. 본문도 없는 문서다.
  // 그 값만 보고 보내면 셸이 「호스트의 문서가 떴다」고 여기고, 뒤이어 뜨는 것(엔진의 오류 화면일 수도 있다)을 사용자에게 보인다.
  test('a document left while it was still loading sends no state report, though the engine then calls it complete', async () => {
    const viewer = loadingViewer();
    await settle();

    abandonParsing(viewer.window);
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
    await settle();

    expect(viewer.document.readyState).toBe('complete');
    expect(viewer.reports()).toEqual([EARLY]);
  });

  test('a document left while it was still loading sends no state report from a debounce that was waiting either', async () => {
    // 다음 문서의 답이 늦으면 떠나는 문서가 한동안 살아 있다. 그동안 걸려 있던 평가가 돈다.
    const viewer = loadingViewer();
    await settle(100);

    abandonParsing(viewer.window);
    viewer.document.title = 'desk · TailRemote';
    await settle();
    await settle();

    expect(viewer.reports()).toEqual([EARLY]);
  });

  test('sends exactly one state report at DOMContentLoaded, without waiting for the debounce', async () => {
    const viewer = loadingViewer();
    await settle();
    expect(viewer.reports()).toEqual([EARLY]);

    finishParsing(viewer.window);

    expect(viewer.reports()).toEqual([EARLY, { phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
    await settle();
    expect(viewer.reports()).toHaveLength(2);
  });

  test('a debounced report still waiting at DOMContentLoaded adds no second state report', async () => {
    const viewer = loadingViewer();
    await settle(100);

    finishParsing(viewer.window);
    expect(viewer.reports()).toHaveLength(2);
    await settle();

    expect(viewer.reports()).toHaveLength(2);
  });

  test('a first state report that failed at DOMContentLoaded is sent again by the debounce still waiting', async () => {
    let attempts = 0;
    const viewer = loadingViewer({
      handlers: {
        viewer_report: (report) => {
          if (report.early) return;
          attempts += 1;
          if (attempts === 1) throw new Error('not ready');
        },
      },
    });
    await settle(100);

    finishParsing(viewer.window);
    expect(viewer.reports()).toHaveLength(2);
    await settle();

    expect(viewer.reports()).toHaveLength(3);
    expect(viewer.reports()[2]).toEqual(viewer.reports()[1]);
  });

  test('reports at DOMContentLoaded even when the shim started in an already parsed document', () => {
    // 문서는 다 읽었고 뒤로 미룬 스크립트가 도는 동안이다(readyState 가 'interactive'). 시계는 돌리지 않는다.
    const viewer = createViewer();
    viewer.load();

    viewer.document.dispatchEvent(new viewer.window.Event('DOMContentLoaded', { bubbles: true }));

    expect(viewer.reports()).toEqual([{ phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
  });

  test('adds no second report at DOMContentLoaded when the debounce has already reported the same state', async () => {
    // 문서를 다 읽은 뒤에 들어온 shim 이 먼저 보고했고, 뒤로 미룬 스크립트가 끝나 DOMContentLoaded 가 그다음에 왔다.
    const viewer = createViewer();
    viewer.load();
    await vi.advanceTimersByTimeAsync(0);
    viewer.calls.length = 0;
    viewer.document.title = 'desk · TailRemote';
    await settle();
    expect(viewer.reports()).toHaveLength(1);

    viewer.document.dispatchEvent(new viewer.window.Event('DOMContentLoaded', { bubbles: true }));
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });

  test('sends a first state report of failed like any other', async () => {
    // 원본은 자기 안내(같은 장치, 화면 없음, 화면 기록 권한 없음)를 failed 로 띄우고, 문서를 다 읽기 전에 띄울 수도 있다.
    const viewer = loadingViewer({
      setup: (window) => window.document.getElementById('connection').classList.add('failed'),
    });
    await settle();
    expect(viewer.reports()).toEqual([EARLY]);

    finishParsing(viewer.window);

    expect(viewer.reports()).toEqual([EARLY, { phase: 'failed', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
  });

  test('sends a first report of failed from a document that was already parsed', async () => {
    const viewer = await loadedViewer({
      setup: (window) => window.document.getElementById('connection').classList.add('failed'),
    });

    expect(viewer.reports()).toEqual([{ phase: 'failed', title: 'TailRemote', ...NO_STREAM, ...ORIGIN }]);
  });

  test('reports changes and the pagehide flush as usual once the document is parsed', async () => {
    const viewer = loadingViewer();
    await settle();
    finishParsing(viewer.window);

    viewer.document.title = 'desk · TailRemote';
    await settle();
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

    expect(viewer.reports().map((report) => report.title)).toEqual([
      null,
      'TailRemote',
      'desk · TailRemote',
      'desk · TailRemote',
    ]);
  });
});

describe('pagehide', () => {
  test('sends a final report immediately, including a change still waiting in the debounce', async () => {
    const viewer = await loadedViewer();

    viewer.byId('connection').classList.add('failed');
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

    expect(viewer.reports()).toHaveLength(2);
    expect(viewer.lastReport().phase).toBe('failed');

    await settle();
    expect(viewer.reports()).toHaveLength(2);
  });

  test('sends the final report even when nothing changed', async () => {
    const viewer = await loadedViewer();

    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));

    expect(viewer.reports()).toHaveLength(2);
    expect(viewer.reports()[1]).toEqual(viewer.reports()[0]);
  });

  test('a pagehide report never throws when the bridge is gone', async () => {
    const viewer = await loadedViewer();
    delete viewer.window.__TAURI_INTERNALS__;

    expect(() => viewer.window.dispatchEvent(new viewer.window.Event('pagehide'))).not.toThrow();
    await settle();
  });
});

describe('pageshow', () => {
  function pageshow(viewer, persisted) {
    viewer.window.dispatchEvent(new viewer.window.PageTransitionEvent('pageshow', { persisted }));
  }

  test('announces the unchanged state again when the document returns from the back/forward cache', async () => {
    // 셸은 페이지를 떠날 때 이 Viewer 를 닫힌 것으로 처리했을 수 있다. 같은 상태라도 다시 알려야 한다.
    const viewer = await loadedViewer();
    viewer.window.dispatchEvent(new viewer.window.Event('pagehide'));
    const reportsBefore = viewer.reports().length;

    pageshow(viewer, true);
    await settle();

    expect(viewer.reports()).toHaveLength(reportsBefore + 1);
    expect(viewer.lastReport()).toEqual({ phase: 'connecting', title: 'TailRemote', ...NO_STREAM, ...ORIGIN });
  });

  test('the ordinary pageshow of a fresh load adds no report', async () => {
    const viewer = await loadedViewer();

    pageshow(viewer, false);
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });
});
