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

  it('takes the answer of the run it just waited for even when the clock went backwards', () => {
    // 시작 시각은 벽시계 값이다. 시계가 뒤로 맞춰지면 새 탐색의 시각이 예전 것보다 작아진다.
    // 그렇다고 버리면 시계가 따라잡을 때까지 목록이 멈춘다.
    const before = applyReports([makeReport({ devices: [desk, studio], startedAt: 9_000 })]);

    const after = discoveryReducer(before, {
      type: 'report',
      report: makeReport({ devices: [studio], startedAt: 5_000 }),
      isLatest: true,
    });

    expect(after.devices).toEqual([studio]);
    expect(after.startedAt).toBe(5_000);
    // 그 뒤의 탐색은 새 시각을 기준으로 다시 순서를 가린다.
    const next = applyReports([makeReport({ devices: [desk], startedAt: 5_010, complete: false })], after);
    expect(next.devices).toEqual([studio, desk]);
  });

  it('still ignores an older report that only arrives as an event', () => {
    const before = applyReports([makeReport({ devices: [desk, studio], startedAt: 9_000 })]);

    const after = discoveryReducer(before, { type: 'report', report: makeReport({ devices: [], startedAt: 5_000 }) });

    expect(after).toBe(before);
  });

  it('does not redo the same finished result when the awaited answer repeats what an event already brought', () => {
    const report = makeReport({ devices: [desk], startedAt: 7 });
    const before = applyReports([report]);

    expect(discoveryReducer(before, { type: 'report', report, isLatest: true })).toBe(before);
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

  it('changes nothing when the shell withheld a reply, because that is not a failed discovery', () => {
    const withheld = { code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' } as const;
    const listed = applyReports([makeReport({ devices: [desk], startedAt: 1 })]);
    const failed = discoveryReducer(listed, { type: 'failed', error: { code: 'internal', message: 'boom' } });

    // 같은 객체가 돌아오면 화면도 다시 그리지 않는다.
    expect(discoveryReducer(INITIAL_DISCOVERY_STATE, { type: 'failed', error: withheld })).toBe(INITIAL_DISCOVERY_STATE);
    expect(discoveryReducer(listed, { type: 'failed', error: withheld })).toBe(listed);
    // 이미 보여 주던 실패는 지우지도 바꾸지도 않는다.
    expect(discoveryReducer(failed, { type: 'failed', error: withheld })).toBe(failed);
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
