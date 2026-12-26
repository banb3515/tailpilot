import { describe, expect, it } from 'vitest';
import { makeFailedOpen, makeViewer } from '../test/factories';
import { isFailedMark, isFailureRecord, isLiveViewer, ownPendingId, rowAction, rowViewer } from './viewerRows';
import type { ViewerPhase, ViewerState } from './types';

const DESK = 'https://desk.tail1234.ts.net:7443';
const LAN = 'http://192.168.0.10:7444';

const DESKTOP = { isMobile: false, isPending: false };
const MOBILE = { isMobile: true, isPending: false };
const MOBILE_PENDING = { isMobile: true, isPending: true };

/** 창(모바일에서는 호스트의 페이지)이 떠 있는 상태. `opening` 은 아직 보이는 것이 없어서 여기에 넣지 않는다. */
const WINDOW_PHASES: readonly ViewerPhase[] = ['connecting', 'connected', 'auth'];
const LIVE_PHASES: readonly ViewerPhase[] = ['opening', ...WINDOW_PHASES];

function mapOf(...states: ViewerState[]): ReadonlyMap<string, ViewerState> {
  return new Map(states.map((state) => [state.id, state]));
}

describe('rowViewer', () => {
  it('gives what the shell reported for the device, or null when it reported nothing', () => {
    const connected = makeViewer({ id: DESK });
    const viewers = mapOf(connected);

    expect(rowViewer(viewers, null, DESK)).toBe(connected);
    expect(rowViewer(viewers, null, LAN)).toBeNull();
  });

  it('shows the device that waits for its host page as opening', () => {
    expect(rowViewer(mapOf(), DESK, DESK)).toEqual({
      id: DESK,
      phase: 'opening',
      title: null,
      codec: null,
      width: null,
      height: null,
      fps: null,
    });
  });

  it('puts the waiting state in place of a failure mark left by an earlier attempt on the same device', () => {
    const stale = makeViewer({ id: DESK, phase: 'failed' });

    expect(rowViewer(mapOf(stale), DESK, DESK)?.phase).toBe('opening');
  });

  it('leaves the other devices as the shell reported them while one is waiting', () => {
    const failedElsewhere = makeViewer({ id: LAN, phase: 'failed' });
    const viewers = mapOf(failedElsewhere);

    expect(rowViewer(viewers, DESK, LAN)).toBe(failedElsewhere);
    expect(rowViewer(viewers, DESK, 'https://studio.tail1234.ts.net:7443')).toBeNull();
  });
});

describe('ownPendingId', () => {
  it('is the waiting device while the shell has said nothing about it, or only what an earlier attempt left', () => {
    expect(ownPendingId(mapOf(), DESK)).toBe(DESK);
    expect(ownPendingId(mapOf(makeFailedOpen('noAnswer', { id: DESK })), DESK)).toBe(DESK);
    expect(ownPendingId(mapOf(makeViewer({ id: LAN, phase: 'opening' })), DESK)).toBe(DESK);
  });

  it('is nothing once the shell reports that it is checking that device: the row shows what the shell said', () => {
    expect(ownPendingId(mapOf(makeViewer({ id: DESK, phase: 'opening' })), DESK)).toBeNull();
  });

  it('is nothing when no device is waiting', () => {
    expect(ownPendingId(mapOf(makeViewer({ id: DESK, phase: 'opening' })), null)).toBeNull();
  });
});

describe('isFailureRecord', () => {
  it('is a failed state that carries the reason why the connect failed', () => {
    expect(isFailureRecord(makeFailedOpen('noAnswer'))).toBe(true);
  });

  it('is not a failed state without a reason, which on desktop is a window that still exists', () => {
    expect(isFailureRecord(makeViewer({ phase: 'failed' }))).toBe(false);
    expect(isFailureRecord(makeViewer({ phase: 'failed', reason: null }))).toBe(false);
  });

  it.each(LIVE_PHASES)('is not a %s viewer, and not a missing one', (phase) => {
    expect(isFailureRecord(makeViewer({ phase }))).toBe(false);
    expect(isFailureRecord(null)).toBe(false);
    expect(isFailureRecord(undefined)).toBe(false);
  });
});

describe('isFailedMark', () => {
  it('is a mark without a window on mobile, with or without a reason', () => {
    expect(isFailedMark(makeViewer({ id: DESK, phase: 'failed' }), true)).toBe(true);
    expect(isFailedMark(makeFailedOpen('pageFailed', { id: DESK }), true)).toBe(true);
  });

  it('is a mark without a window on desktop only when it carries a reason', () => {
    expect(isFailedMark(makeFailedOpen('noAnswer', { id: DESK }), false)).toBe(true);
    // 까닭이 없는 `failed` 는 실패를 보여 주는 창이 아직 떠 있는 것이다.
    expect(isFailedMark(makeViewer({ id: DESK, phase: 'failed' }), false)).toBe(false);
    expect(isFailedMark(makeViewer({ id: DESK, phase: 'failed', reason: null }), false)).toBe(false);
  });

  it.each(LIVE_PHASES)('does not call a %s viewer a failure mark', (phase) => {
    expect(isFailedMark(makeViewer({ id: DESK, phase }), true)).toBe(false);
    expect(isFailedMark(makeViewer({ id: DESK, phase }), false)).toBe(false);
  });

  it('is false without a viewer', () => {
    expect(isFailedMark(null, true)).toBe(false);
  });
});

describe('isLiveViewer', () => {
  it.each(LIVE_PHASES)('counts a %s viewer as open or being opened', (phase) => {
    expect(isLiveViewer(makeViewer({ phase }), false)).toBe(true);
    expect(isLiveViewer(makeViewer({ phase }), true)).toBe(true);
  });

  it('counts a failed window on desktop, but not a failure mark that has nothing behind it', () => {
    expect(isLiveViewer(makeViewer({ phase: 'failed' }), false)).toBe(true);
    expect(isLiveViewer(makeFailedOpen('noAnswer'), false)).toBe(false);
    expect(isLiveViewer(makeViewer({ phase: 'failed' }), true)).toBe(false);
  });

  it('is false without a viewer', () => {
    expect(isLiveViewer(undefined, false)).toBe(false);
    expect(isLiveViewer(null, true)).toBe(false);
  });
});

describe('rowAction', () => {
  it('connects when nothing is open', () => {
    expect(rowAction(null, DESKTOP)).toBe('connect');
    expect(rowAction(null, MOBILE)).toBe('connect');
  });

  it('is connecting while the shell checks the host or loads its page out of sight: no window can be shown yet', () => {
    expect(rowAction(makeViewer({ id: DESK, phase: 'opening' }), DESKTOP)).toBe('connecting');
    expect(rowAction(makeViewer({ id: DESK, phase: 'opening' }), MOBILE)).toBe('connecting');
  });

  it.each([...WINDOW_PHASES, 'failed'] as const)('shows the window of a %s viewer on desktop', (phase) => {
    expect(rowAction(makeViewer({ id: DESK, phase }), DESKTOP)).toBe('showWindow');
  });

  it('connects again on desktop when only a failure record is left, because no window is behind it', () => {
    expect(rowAction(makeFailedOpen('noAnswer', { id: DESK }), DESKTOP)).toBe('connect');
  });

  it('connects again on mobile when only a failure mark is left, because no window is behind it', () => {
    expect(rowAction(makeViewer({ id: DESK, phase: 'failed' }), MOBILE)).toBe('connect');
    expect(rowAction(makeFailedOpen('tailscaleOff', { id: DESK }), MOBILE)).toBe('connect');
  });

  it.each(WINDOW_PHASES)('shows the window of a %s viewer the shell reported on mobile', (phase) => {
    expect(rowAction(makeViewer({ id: DESK, phase }), MOBILE)).toBe('showWindow');
  });

  it('is connecting while the device waits for its host page', () => {
    expect(rowAction(rowViewer(mapOf(), DESK, DESK), MOBILE_PENDING)).toBe('connecting');
    expect(rowAction(null, MOBILE_PENDING)).toBe('connecting');
  });
});
