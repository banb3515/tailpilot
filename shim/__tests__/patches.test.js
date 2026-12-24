// WebKit 보정(SDP playout-delay 줄 제거, #softKeyboard 선택 범위 보호)과 HEVC 보정(decodingInfo).
import { afterEach, describe, expect, test, vi } from 'vitest';
import { createViewer, disposeViewers, installFakePeer, outcome } from './harness.js';

const PLAYOUT_DELAY_LINE = 'a=extmap:5 http://www.webrtc.org/experiments/rtp-hdrext/playout-delay';
const SDP_LINES = [
  'v=0',
  'm=video 9 UDP/TLS/RTP/SAVPF 96',
  'a=extmap:1 urn:ietf:params:rtp-hdrext:sdes:mid',
  PLAYOUT_DELAY_LINE,
  'a=extmap:6 http://www.webrtc.org/experiments/rtp-hdrext/video-content-type',
  'a=rtpmap:96 H264/90000',
  '',
];

afterEach(() => {
  disposeViewers();
});

function viewerWithPeer({ engine, webkitPatches }) {
  const viewer = createViewer({
    config: { engine },
    features: { webkitPatches },
    setup: (window) => {
      installFakePeer(window);
    },
  });
  viewer.load();
  return viewer;
}

describe('WebKit patch: playout-delay header extension', () => {
  test.each([
    ['CRLF', '\r\n'],
    ['LF', '\n'],
  ])('removes the playout-delay extmap line from createOffer SDP (%s)', async (_name, newline) => {
    const viewer = viewerWithPeer({ engine: 'webkit', webkitPatches: true });
    const peer = new viewer.window.RTCPeerConnection();
    peer.offer = { type: 'offer', sdp: SDP_LINES.join(newline) };

    const offer = await peer.createOffer();

    expect(offer.type).toBe('offer');
    expect(offer.sdp).toBe(SDP_LINES.filter((line) => line !== PLAYOUT_DELAY_LINE).join(newline));
  });

  test('removes the line from every media section', async () => {
    const viewer = viewerWithPeer({ engine: 'webkit', webkitPatches: true });
    const peer = new viewer.window.RTCPeerConnection();
    peer.offer = { type: 'offer', sdp: [...SDP_LINES.slice(0, -1), ...SDP_LINES.slice(1)].join('\r\n') };

    const offer = await peer.createOffer();

    expect(offer.sdp).not.toContain('playout-delay');
    expect(offer.sdp.match(/a=extmap:1 /g)).toHaveLength(2);
  });

  test('returns an SDP without the extension unchanged', async () => {
    const viewer = viewerWithPeer({ engine: 'webkit', webkitPatches: true });
    const peer = new viewer.window.RTCPeerConnection();
    const sdp = SDP_LINES.filter((line) => line !== PLAYOUT_DELAY_LINE).join('\r\n');
    peer.offer = { type: 'offer', sdp };

    await expect(peer.createOffer()).resolves.toEqual({ type: 'offer', sdp });
  });

  test('passes through results that are not an offer and rejections', async () => {
    const viewer = viewerWithPeer({ engine: 'webkit', webkitPatches: true });
    const peer = new viewer.window.RTCPeerConnection();

    peer.offer = undefined;
    await expect(peer.createOffer()).resolves.toBeUndefined();

    const failure = new Error('closed');
    peer.offer = failure;
    expect(await outcome(peer.createOffer())).toEqual({ status: 'rejected', reason: failure });
  });

  test.each([
    ['chromium', true],
    ['webkit', false],
  ])('is not applied for engine %s with webkitPatches %s', async (engine, webkitPatches) => {
    const viewer = viewerWithPeer({ engine, webkitPatches });
    const peer = new viewer.window.RTCPeerConnection();
    const original = { type: 'offer', sdp: SDP_LINES.join('\r\n') };
    peer.offer = original;

    await expect(peer.createOffer()).resolves.toBe(original);
  });
});

describe('WebKit patch: #softKeyboard selection guard', () => {
  function viewerWithSpy({ engine = 'webkit', webkitPatches = true } = {}) {
    let spy;
    const viewer = createViewer({
      config: { engine },
      features: { webkitPatches },
      setup: (window) => {
        const original = window.HTMLTextAreaElement.prototype.setSelectionRange;
        spy = vi.fn(function setSelectionRange(...args) {
          return original.apply(this, args);
        });
        window.HTMLTextAreaElement.prototype.setSelectionRange = spy;
      },
    });
    viewer.load();
    return { viewer, spy };
  }

  test('ignores setSelectionRange while #softKeyboard is not the active element', () => {
    const { viewer, spy } = viewerWithSpy();
    const field = viewer.byId('softKeyboard');
    field.value = 'ab';

    field.setSelectionRange(0, 0);

    expect(spy).not.toHaveBeenCalled();
    expect(field.selectionEnd).toBe(2);
  });

  test('applies setSelectionRange once #softKeyboard has focus', () => {
    const { viewer, spy } = viewerWithSpy();
    const field = viewer.byId('softKeyboard');
    field.value = 'ab';
    field.focus();

    field.setSelectionRange(0, 1);

    expect(viewer.document.activeElement).toBe(field);
    expect(spy).toHaveBeenCalledTimes(1);
    expect([field.selectionStart, field.selectionEnd]).toEqual([0, 1]);
  });

  test('does not affect other text areas', () => {
    const { viewer, spy } = viewerWithSpy();
    const other = viewer.byId('otherField');
    other.value = 'ab';

    other.setSelectionRange(0, 1);

    expect(spy).toHaveBeenCalledTimes(1);
    expect([other.selectionStart, other.selectionEnd]).toEqual([0, 1]);
  });

  test.each([
    ['chromium', true],
    ['webkit', false],
  ])('is not applied for engine %s with webkitPatches %s', (engine, webkitPatches) => {
    const { viewer, spy } = viewerWithSpy({ engine, webkitPatches });

    expect(viewer.window.HTMLTextAreaElement.prototype.setSelectionRange).toBe(spy);
  });
});

describe('HEVC patch: mediaCapabilities.decodingInfo', () => {
  const HEVC_QUERY = {
    type: 'webrtc',
    video: {
      contentType: 'video/H265;profile-id=1;tx-mode=SRST;level-id=120',
      width: 1920,
      height: 1080,
      framerate: 60,
      bitrate: 10000000,
    },
  };

  function viewerWithCapabilities({ hevcSmoothPatch, engine = 'webkit', result }) {
    const decodingInfo = vi.fn(() =>
      result instanceof Error ? Promise.reject(result) : Promise.resolve(result),
    );
    const viewer = createViewer({
      config: { engine },
      features: { hevcSmoothPatch },
      setup: (window) => {
        Object.defineProperty(window.navigator, 'mediaCapabilities', {
          value: { decodingInfo },
          configurable: true,
        });
      },
    });
    viewer.load();
    return { viewer, decodingInfo };
  }

  test('reports smooth for WebRTC H.265 that is supported and power efficient but not smooth', async () => {
    const result = { supported: true, smooth: false, powerEfficient: true };
    const { viewer, decodingInfo } = viewerWithCapabilities({ hevcSmoothPatch: true, result });

    const info = await viewer.window.navigator.mediaCapabilities.decodingInfo(HEVC_QUERY);

    expect(info).toEqual({ supported: true, smooth: true, powerEfficient: true });
    expect(result.smooth).toBe(false);
    expect(decodingInfo).toHaveBeenCalledWith(HEVC_QUERY);
  });

  test('accepts a bare video/H265 content type and works on any engine', async () => {
    const { viewer } = viewerWithCapabilities({
      hevcSmoothPatch: true,
      engine: 'chromium',
      result: { supported: true, smooth: false, powerEfficient: true },
    });

    const info = await viewer.window.navigator.mediaCapabilities.decodingInfo({
      type: 'webrtc',
      video: { contentType: 'video/H265' },
    });

    expect(info.smooth).toBe(true);
  });

  const NOT_SMOOTH = { supported: true, smooth: false, powerEfficient: true };

  test.each([
    ['H.264 query', { type: 'webrtc', video: { contentType: 'video/H264;packetization-mode=1' } }, NOT_SMOOTH],
    ['file query', { type: 'file', video: { contentType: 'video/H265' } }, NOT_SMOOTH],
    ['audio-only query', { type: 'webrtc', audio: { contentType: 'audio/opus' } }, NOT_SMOOTH],
    ['unsupported result', HEVC_QUERY, { supported: false, smooth: false, powerEfficient: true }],
    ['software decode result', HEVC_QUERY, { supported: true, smooth: false, powerEfficient: false }],
    ['already smooth result', HEVC_QUERY, { supported: true, smooth: true, powerEfficient: true }],
  ])('returns the original result untouched for %s', async (_name, query, result) => {
    const { viewer } = viewerWithCapabilities({ hevcSmoothPatch: true, result });

    await expect(viewer.window.navigator.mediaCapabilities.decodingInfo(query)).resolves.toBe(result);
  });

  test('patches the prototype, so a capabilities object the engine re-creates stays patched', async () => {
    class EngineMediaCapabilities {
      decodingInfo() {
        return Promise.resolve({ supported: true, smooth: false, powerEfficient: true });
      }
    }
    const viewer = createViewer({
      features: { hevcSmoothPatch: true },
      setup: (window) => {
        Object.defineProperty(window.navigator, 'mediaCapabilities', {
          configurable: true,
          get: () => new EngineMediaCapabilities(),
        });
      },
    });
    viewer.load();

    const info = await viewer.window.navigator.mediaCapabilities.decodingInfo(HEVC_QUERY);

    expect(info.smooth).toBe(true);
  });

  test('passes rejections through', async () => {
    const failure = new TypeError('invalid configuration');
    const { viewer } = viewerWithCapabilities({ hevcSmoothPatch: true, result: failure });

    expect(await outcome(viewer.window.navigator.mediaCapabilities.decodingInfo(HEVC_QUERY))).toEqual({
      status: 'rejected',
      reason: failure,
    });
  });

  test('is not installed when features.hevcSmoothPatch is off', async () => {
    const result = { supported: true, smooth: false, powerEfficient: true };
    const { viewer, decodingInfo } = viewerWithCapabilities({ hevcSmoothPatch: false, result });

    expect(viewer.window.navigator.mediaCapabilities.decodingInfo).toBe(decodingInfo);
    await expect(viewer.window.navigator.mediaCapabilities.decodingInfo(HEVC_QUERY)).resolves.toBe(result);
  });

  test('does not throw when mediaCapabilities is missing', () => {
    const viewer = createViewer({ features: { hevcSmoothPatch: true } });

    expect(() => viewer.load()).not.toThrow();
    expect(viewer.window.__tailpilot).toBeDefined();
  });
});
