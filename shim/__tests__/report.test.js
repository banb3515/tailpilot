// 상태 보고: 단계 판정, 디바운스, 중복 제거, pagehide.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  createViewer,
  disposeViewers,
  flushMicrotasks,
  installFakePeer,
  setVideoState,
  settle,
} from './harness.js';

const NO_STREAM = { codec: null, width: null, height: null, fps: null };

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

    expect(viewer.reports()).toEqual([{ phase: 'connecting', title: 'TailRemote', ...NO_STREAM }]);
  });

  test('reports auth while #authForm is visible, even though #connection is also failed', async () => {
    const viewer = await loadedViewer();

    // 원본 showAuth() 는 #connection 에 failed 를 붙이고 #authForm 을 보인다.
    viewer.byId('connection').classList.add('failed');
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
    expect(viewer.lastReport()).toEqual({ phase: 'connecting', title: 'desk · TailRemote', ...NO_STREAM });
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
    expect(viewer.lastReport()).toEqual({ phase: 'failed', title: 'desk · TailRemote', ...NO_STREAM });
  });

  test('sends the same state again after a failed report', async () => {
    let attempts = 0;
    const viewer = createViewer({
      handlers: {
        viewer_report: () => {
          attempts += 1;
          if (attempts === 1) throw new Error('not ready');
        },
      },
    });
    viewer.load();
    await settle();
    expect(viewer.reports()).toHaveLength(1);

    // 상태는 그대로지만 첫 보고가 실패했으므로 다음 평가 때 다시 보낸다.
    viewer.byId('stage').classList.add('cursor-embedded');
    await settle();

    expect(viewer.reports()).toHaveLength(2);
    expect(viewer.reports()[1]).toEqual(viewer.reports()[0]);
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
    expect(viewer.lastReport()).toEqual({ phase: 'connecting', title: 'TailRemote', ...NO_STREAM });
  });

  test('the ordinary pageshow of a fresh load adds no report', async () => {
    const viewer = await loadedViewer();

    pageshow(viewer, false);
    await settle();

    expect(viewer.reports()).toHaveLength(1);
  });
});
