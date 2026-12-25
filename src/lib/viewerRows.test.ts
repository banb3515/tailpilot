import { describe, expect, it } from 'vitest';
import { makeViewer } from '../test/factories';
import { isFailedMark, rowAction, rowViewer } from './viewerRows';
import type { ViewerPhase, ViewerState } from './types';

const DESK = 'https://desk.tail1234.ts.net:7443';
const LAN = 'http://192.168.0.10:7444';

const DESKTOP = { isMobile: false, isPending: false };
const MOBILE = { isMobile: true, isPending: false };
const MOBILE_PENDING = { isMobile: true, isPending: true };

const LIVE_PHASES: readonly ViewerPhase[] = ['opening', 'connecting', 'connected', 'auth'];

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

describe('isFailedMark', () => {
  it('is a mark without a window only on mobile', () => {
    const failed = makeViewer({ id: DESK, phase: 'failed' });

    expect(isFailedMark(failed, true)).toBe(true);
    expect(isFailedMark(failed, false)).toBe(false);
  });

  it.each(LIVE_PHASES)('does not call a %s viewer a failure mark', (phase) => {
    expect(isFailedMark(makeViewer({ id: DESK, phase }), true)).toBe(false);
  });

  it('is false without a viewer', () => {
    expect(isFailedMark(null, true)).toBe(false);
  });
});

describe('rowAction', () => {
  it('connects when nothing is open', () => {
    expect(rowAction(null, DESKTOP)).toBe('connect');
    expect(rowAction(null, MOBILE)).toBe('connect');
  });

  it.each([...LIVE_PHASES, 'failed'] as const)('shows the window of a %s viewer on desktop', (phase) => {
    expect(rowAction(makeViewer({ id: DESK, phase }), DESKTOP)).toBe('showWindow');
  });

  it('connects again on mobile when only a failure mark is left, because no window is behind it', () => {
    expect(rowAction(makeViewer({ id: DESK, phase: 'failed' }), MOBILE)).toBe('connect');
  });

  it.each(LIVE_PHASES)('shows the window of a %s viewer the shell reported on mobile', (phase) => {
    expect(rowAction(makeViewer({ id: DESK, phase }), MOBILE)).toBe('showWindow');
  });

  it('is connecting while the device waits for its host page', () => {
    expect(rowAction(rowViewer(mapOf(), DESK, DESK), MOBILE_PENDING)).toBe('connecting');
    expect(rowAction(null, MOBILE_PENDING)).toBe('connecting');
  });
});
