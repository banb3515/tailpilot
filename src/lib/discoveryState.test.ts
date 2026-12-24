import { describe, expect, it } from 'vitest';
import { upsertDeviceEdit } from './deviceList';
import { INITIAL_DISCOVERY_STATE, discoveryReducer } from './discoveryState';
import type { DiscoveryState } from './discoveryState';
import { makeDevice, makeReport } from '../test/factories';
import type { DiscoveryReport } from './types';

const desk = makeDevice({ id: 'https://desk.tail1234.ts.net:7443', name: 'Desk' });
const studio = makeDevice({ id: 'https://studio.tail1234.ts.net:7443', name: 'Studio' });

function applyReports(reports: DiscoveryReport[], from: DiscoveryState = INITIAL_DISCOVERY_STATE): DiscoveryState {
  return reports.reduce((state, report) => discoveryReducer(state, { type: 'report', report }), from);
}

describe('discoveryReducer', () => {
  it('replaces the list when a complete report arrives', () => {
    const state = applyReports([
      makeReport({ devices: [desk, studio], startedAt: 1 }),
      makeReport({ devices: [studio], startedAt: 2 }),
    ]);

    expect(state.devices).toEqual([studio]);
    expect(state.settled).toBe(true);
  });

  it('keeps known rows while a later run is still partial', () => {
    const reprobing = { ...desk, status: 'probing' as const };

    const state = applyReports([
      makeReport({ devices: [desk, studio], startedAt: 1 }),
      makeReport({ devices: [reprobing], startedAt: 2, complete: false }),
    ]);

    expect(state.devices).toEqual([desk, studio]);
  });

  it('ignores a report from an older run', () => {
    const state = applyReports([
      makeReport({ devices: [studio], startedAt: 5 }),
      makeReport({ devices: [desk], startedAt: 4 }),
    ]);

    expect(state.devices).toEqual([studio]);
  });

  it('ignores a partial report that arrives after the same run completed', () => {
    const state = applyReports([
      makeReport({ devices: [desk, studio], startedAt: 5 }),
      makeReport({ devices: [], startedAt: 5, complete: false }),
    ]);

    expect(state.devices).toEqual([desk, studio]);
  });

  it('keeps the settled Tailscale state while a later run is partial', () => {
    const settledTailnet = makeReport({ startedAt: 1 }).tailnet;
    const unknownYet = { provider: { state: 'error' as const, detail: 'pending' }, suffix: null, selfName: null, httpsEnabled: null };

    const state = applyReports([
      makeReport({ startedAt: 1 }),
      makeReport({ startedAt: 2, complete: false, tailnet: unknownYet }),
    ]);

    expect(state.tailnet).toEqual(settledTailnet);
  });

  it('uses the Tailscale state of a partial report before anything has settled', () => {
    const state = applyReports([makeReport({ startedAt: 1, complete: false })]);

    expect(state.tailnet?.provider).toEqual({ state: 'ok' });
    expect(state.settled).toBe(false);
  });

  it('clears the error once a complete report arrives', () => {
    const failed = discoveryReducer(INITIAL_DISCOVERY_STATE, {
      type: 'failed',
      error: { code: 'internal', message: 'boom' },
    });

    expect(failed.error).not.toBeNull();
    expect(applyReports([makeReport({ startedAt: 1 })], failed).error).toBeNull();
  });

  it('tracks whether a refresh is running', () => {
    const started = discoveryReducer(INITIAL_DISCOVERY_STATE, { type: 'refreshStarted' });

    expect(started.refreshing).toBe(true);
    expect(discoveryReducer(started, { type: 'refreshSettled' }).refreshing).toBe(false);
  });

  describe('local edits', () => {
    const added = makeDevice({ id: 'http://192.168.0.10:7444', name: 'Just added', saved: true });

    function withEdit(at: number, from: DiscoveryState = INITIAL_DISCOVERY_STATE): DiscoveryState {
      return discoveryReducer(from, { type: 'edit', edit: { at, apply: upsertDeviceEdit(added) } });
    }

    it('applies the edit immediately', () => {
      expect(withEdit(100).devices).toEqual([added]);
    });

    it('survives a complete report from a run that started before the edit', () => {
      const state = applyReports([makeReport({ devices: [desk], startedAt: 50 })], withEdit(100));

      expect(state.devices).toEqual([desk, added]);
    });

    it('is dropped once a run that started after the edit completes', () => {
      const state = applyReports(
        [makeReport({ devices: [desk], startedAt: 50 }), makeReport({ devices: [desk], startedAt: 150 })],
        withEdit(100),
      );

      expect(state.devices).toEqual([desk]);
      expect(state.edits).toEqual([]);
    });
  });
});
