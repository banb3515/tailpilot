// RTCPeerConnection 감싸기와 스트림 정보(코덱·해상도·fps) 보고.
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  HOST_ORIGIN,
  STATS_INTERVAL_MS,
  createViewer,
  deferred,
  disposeViewers,
  installFakePeer,
  setVideoState,
  settle,
  videoStats,
} from './harness.js';

const NO_STREAM = { codec: null, width: null, height: null, fps: null };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  disposeViewers();
  vi.useRealTimers();
});

async function connectedViewer({ features = { stats: true }, stats = videoStats() } = {}) {
  let OriginalPeer;
  const viewer = createViewer({
    features,
    setup: (window) => {
      OriginalPeer = installFakePeer(window);
    },
  });
  viewer.load();
  const peer = new viewer.window.RTCPeerConnection({ iceServers: [] });
  peer.stats = stats;
  viewer.byId('connection').hidden = true;
  peer.setState('connected');
  await settle();
  await settle();
  return { viewer, peer, OriginalPeer };
}

describe('RTCPeerConnection wrapper', () => {
  test('keeps instanceof, prototype, name and static members', () => {
    let OriginalPeer;
    const viewer = createViewer({
      setup: (window) => {
        OriginalPeer = installFakePeer(window);
      },
    });

    viewer.load();
    const Wrapped = viewer.window.RTCPeerConnection;
    const peer = new Wrapped({ iceServers: [] });

    expect(Wrapped).not.toBe(OriginalPeer);
    expect(peer instanceof Wrapped).toBe(true);
    expect(peer instanceof OriginalPeer).toBe(true);
    expect(Wrapped.prototype).toBe(OriginalPeer.prototype);
    expect(Object.getPrototypeOf(peer)).toBe(OriginalPeer.prototype);
    expect(peer.constructor).toBe(Wrapped);
    expect(Wrapped.name).toBe('FakePeerConnection');
    expect(Wrapped.generateCertificate).toBe(OriginalPeer.generateCertificate);
    expect(peer.configuration).toEqual({ iceServers: [] });
  });

  test('static generateCertificate still works through the wrapper', async () => {
    const viewer = createViewer({ setup: (window) => installFakePeer(window) });

    viewer.load();
    const certificate = await viewer.window.RTCPeerConnection.generateCertificate({ name: 'ECDSA' });

    expect(certificate).toEqual({ algorithm: { name: 'ECDSA' } });
  });

  test('subclasses of the wrapper construct normally', () => {
    const viewer = createViewer({ setup: (window) => installFakePeer(window) });

    viewer.load();
    class Custom extends viewer.window.RTCPeerConnection {}
    const peer = new Custom();

    expect(peer instanceof Custom).toBe(true);
    expect(peer instanceof viewer.window.RTCPeerConnection).toBe(true);
    expect(peer.connectionState).toBe('new');
  });

  test('errors thrown by the original constructor still reach the page', () => {
    const viewer = createViewer({
      setup: (window) => {
        window.RTCPeerConnection = class ThrowingPeer {
          constructor() {
            throw new TypeError('bad configuration');
          }
        };
      },
    });

    viewer.load();

    expect(() => new viewer.window.RTCPeerConnection()).toThrow('bad configuration');
  });

  test('leaves the page alone when RTCPeerConnection does not exist', async () => {
    const viewer = createViewer({ features: { stats: true } });

    expect(() => viewer.load()).not.toThrow();
    await settle();

    expect(viewer.window.RTCPeerConnection).toBeUndefined();
    expect(viewer.lastReport().phase).toBe('connecting');
  });
});

describe('stream info', () => {
  test('reports codec, size and rounded fps of the inbound video while connected', async () => {
    const { viewer } = await connectedViewer({ stats: videoStats({ mimeType: 'video/H265', fps: 59.6 }) });

    expect(viewer.lastReport()).toEqual({
      phase: 'connected',
      title: 'TailRemote',
      codec: 'H265',
      width: 1920,
      height: 1080,
      fps: 60,
      origin: HOST_ORIGIN,
    });
  });

  test.each([
    ['video/H264', 'H264'],
    ['video/h264', 'H264'],
    ['video/H265', 'H265'],
    ['video/HEVC', 'H265'],
  ])('maps codec mime type %s to %s', async (mimeType, expected) => {
    const { viewer } = await connectedViewer({ stats: videoStats({ mimeType }) });

    expect(viewer.lastReport().codec).toBe(expected);
  });

  test('polls every 2 s and reports only when the values change', async () => {
    const { viewer, peer } = await connectedViewer();
    const reportsBefore = viewer.reports().length;
    const pollsBefore = peer.getStatsCalls;

    await settle(STATS_INTERVAL_MS * 2);
    expect(peer.getStatsCalls).toBe(pollsBefore + 2);
    expect(viewer.reports()).toHaveLength(reportsBefore);

    peer.stats = videoStats({ width: 2560, height: 1440, fps: 30 });
    await settle(STATS_INTERVAL_MS + 300);

    expect(viewer.reports()).toHaveLength(reportsBefore + 1);
    expect(viewer.lastReport()).toMatchObject({ codec: 'H265', width: 2560, height: 1440, fps: 30 });
  });

  test('ignores fps jitter of a frame or two, so a steady stream is not reported on every poll', async () => {
    const { viewer, peer } = await connectedViewer({ stats: videoStats({ fps: 60 }) });
    const reportsBefore = viewer.reports().length;

    for (const fps of [59, 61, 58, 62, 60]) {
      peer.stats = videoStats({ fps });
      await settle(STATS_INTERVAL_MS);
    }
    await settle();

    expect(viewer.reports()).toHaveLength(reportsBefore);
    expect(viewer.lastReport().fps).toBe(60);
  });

  test('reports a slow fps drift once it leaves the tolerance around the last reported value', async () => {
    const { viewer, peer } = await connectedViewer({ stats: videoStats({ fps: 60 }) });
    const reportsBefore = viewer.reports().length;

    // 한 번에 1 씩만 떨어져도, 비교 기준은 직전 표본이 아니라 마지막으로 보고한 값이다.
    for (const fps of [59, 58, 57]) {
      peer.stats = videoStats({ fps });
      await settle(STATS_INTERVAL_MS);
    }
    await settle();

    expect(viewer.reports()).toHaveLength(reportsBefore + 1);
    expect(viewer.lastReport().fps).toBe(57);
  });

  test('reports fps becoming known even when the number is small', async () => {
    const stats = videoStats();
    delete stats.get('inbound-video').framesPerSecond;
    const { viewer, peer } = await connectedViewer({ stats });
    expect(viewer.lastReport().fps).toBeNull();

    peer.stats = videoStats({ fps: 1 });
    await settle(STATS_INTERVAL_MS + 300);

    expect(viewer.lastReport().fps).toBe(1);
  });

  test('clears the stream info and stops polling when the connection is lost', async () => {
    const { viewer, peer } = await connectedViewer();

    viewer.byId('connection').hidden = false;
    peer.setState('disconnected');
    await settle();
    const pollsAfterLoss = peer.getStatsCalls;
    await settle(STATS_INTERVAL_MS * 3);

    expect(viewer.lastReport()).toEqual({ phase: 'connecting', title: 'TailRemote', ...NO_STREAM, origin: HOST_ORIGIN });
    expect(peer.getStatsCalls).toBe(pollsAfterLoss);
  });

  test('polls once per interval after the connection comes back, because the old timer was really stopped', async () => {
    const { viewer, peer } = await connectedViewer();

    viewer.byId('connection').hidden = false;
    await settle();
    viewer.byId('connection').hidden = true;
    await settle();
    const pollsAfterReturn = peer.getStatsCalls;
    await settle(STATS_INTERVAL_MS * 3);

    expect(viewer.lastReport().phase).toBe('connected');
    expect(peer.getStatsCalls).toBe(pollsAfterReturn + 3);
  });

  test.each([
    ['codec', { mimeType: 'video/H264' }, { codec: 'H264', width: 1920, height: 1080, fps: 60 }],
    ['width', { width: 1280 }, { codec: 'H265', width: 1280, height: 1080, fps: 60 }],
    ['height', { height: 720 }, { codec: 'H265', width: 1920, height: 720, fps: 60 }],
  ])('reports a change of %s alone', async (_name, change, expected) => {
    const { viewer, peer } = await connectedViewer();
    const reportsBefore = viewer.reports().length;

    peer.stats = videoStats(change);
    await settle(STATS_INTERVAL_MS + 300);

    expect(viewer.reports()).toHaveLength(reportsBefore + 1);
    expect(viewer.lastReport()).toMatchObject(expected);
  });

  test('drops a getStats answer that arrives after a newer peer took over', async () => {
    const { viewer, peer } = await connectedViewer();
    const slowAnswer = deferred();
    peer.getStats = () => slowAnswer.promise;
    await settle(STATS_INTERVAL_MS);

    const nextPeer = new viewer.window.RTCPeerConnection();
    nextPeer.stats = videoStats({ mimeType: 'video/H264', width: 1280, height: 720, fps: 30 });
    nextPeer.setState('connected');
    await settle(STATS_INTERVAL_MS + 300);
    expect(viewer.lastReport()).toMatchObject({ phase: 'connected', codec: 'H264', width: 1280, height: 720 });
    const reportsBefore = viewer.reports().length;

    slowAnswer.resolve(videoStats({ mimeType: 'video/H265', width: 3840, height: 2160, fps: 60 }));
    await settle();
    await settle();

    expect(viewer.reports()).toHaveLength(reportsBefore);
    expect(viewer.lastReport()).toMatchObject({ codec: 'H264', width: 1280, height: 720 });
  });

  test('keeps the last stream info while a new peer connects behind a still-playing video', async () => {
    // 원본은 화면이 남아 있는 채로 다시 연결할 때 안내 화면을 바로 띄우지 않는다.
    const { viewer } = await connectedViewer();
    setVideoState(viewer.byId('screen'), { paused: false, readyState: 4 });
    const reportsBefore = viewer.reports().length;

    const nextPeer = new viewer.window.RTCPeerConnection();
    await settle(STATS_INTERVAL_MS * 2);

    expect(nextPeer.getStatsCalls).toBe(0);
    expect(viewer.reports()).toHaveLength(reportsBefore);
    expect(viewer.lastReport()).toMatchObject({ phase: 'connected', codec: 'H265', width: 1920, height: 1080 });
  });

  test('does not carry stream info over to the next connection', async () => {
    const { viewer, peer } = await connectedViewer();
    viewer.byId('connection').hidden = false;
    peer.setState('closed');
    await settle();
    const reportsBefore = viewer.reports().length;

    const nextPeer = new viewer.window.RTCPeerConnection();
    nextPeer.stats = videoStats({ mimeType: 'video/H264', width: 1280, height: 720, fps: 30 });
    viewer.byId('connection').hidden = true;
    nextPeer.setState('connected');
    await settle();
    await settle();

    const afterReconnect = viewer.reports().slice(reportsBefore);
    expect(afterReconnect.map((report) => report.codec)).toEqual([null, 'H264']);
    expect(viewer.lastReport()).toMatchObject({ phase: 'connected', codec: 'H264', width: 1280, height: 720, fps: 30 });
  });

  test('falls back to the video element size when the stats have no frame size', async () => {
    const stats = videoStats();
    delete stats.get('inbound-video').frameWidth;
    delete stats.get('inbound-video').frameHeight;
    delete stats.get('inbound-video').framesPerSecond;
    const viewer = createViewer({ features: { stats: true }, setup: (window) => installFakePeer(window) });
    viewer.load();
    setVideoState(viewer.byId('screen'), { videoWidth: 1280, videoHeight: 720 });
    const peer = new viewer.window.RTCPeerConnection();
    peer.stats = stats;
    viewer.byId('connection').hidden = true;
    peer.setState('connected');
    await settle();
    await settle();

    expect(viewer.lastReport()).toMatchObject({
      phase: 'connected',
      codec: 'H265',
      width: 1280,
      height: 720,
      fps: null,
    });
  });

  test('keeps reporting connected when getStats rejects', async () => {
    const viewer = createViewer({ features: { stats: true }, setup: (window) => installFakePeer(window) });
    viewer.load();
    const peer = new viewer.window.RTCPeerConnection();
    peer.getStats = () => Promise.reject(new Error('closed'));
    viewer.byId('connection').hidden = true;
    peer.setState('connected');
    await settle();
    await settle(STATS_INTERVAL_MS);

    expect(viewer.lastReport()).toMatchObject({ phase: 'connected', ...NO_STREAM });
  });

  test('does not call getStats when features.stats is off', async () => {
    const { viewer, peer } = await connectedViewer({ features: { stats: false } });

    await settle(STATS_INTERVAL_MS * 2);

    expect(peer.getStatsCalls).toBe(0);
    expect(viewer.lastReport()).toMatchObject({ phase: 'connected', ...NO_STREAM });
  });
});
