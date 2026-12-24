import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AUTO_REFRESH_INTERVAL_MS, REGAIN_MIN_GAP_MS, RefreshScheduler } from './refreshScheduler';
import { createDeferred } from '../test/fakeBackend';
import type { Deferred } from '../test/fakeBackend';

interface Harness {
  scheduler: RefreshScheduler;
  runs: Array<Deferred<void>>;
  busy: boolean[];
  setVisible: (visible: boolean) => void;
  /** 가장 최근 탐색을 끝낸다. */
  finish: () => Promise<void>;
}

function createHarness(): Harness {
  const runs: Array<Deferred<void>> = [];
  const busy: boolean[] = [];
  let visible = true;
  const scheduler = new RefreshScheduler({
    run: () => {
      const deferred = createDeferred<void>();
      runs.push(deferred);
      return deferred.promise;
    },
    isVisible: () => visible,
    onBusyChange: (value) => busy.push(value),
  });
  return {
    scheduler,
    runs,
    busy,
    setVisible: (value) => {
      visible = value;
    },
    finish: async () => {
      runs[runs.length - 1].resolve();
      await vi.advanceTimersByTimeAsync(0);
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('RefreshScheduler', () => {
  it('runs once on start', () => {
    const { scheduler, runs, busy } = createHarness();

    scheduler.start();

    expect(runs).toHaveLength(1);
    expect(busy).toEqual([true]);
  });

  it('never overlaps: requests made during a run join it', async () => {
    const harness = createHarness();
    harness.scheduler.start();

    const first = harness.scheduler.request();
    const second = harness.scheduler.request();
    harness.scheduler.handleRegain();

    expect(second).toBe(first);
    expect(harness.runs).toHaveLength(1);

    await harness.finish();
    expect(harness.busy).toEqual([true, false]);
  });

  it('runs again every interval while visible and idle', async () => {
    const harness = createHarness();
    harness.scheduler.start();
    await harness.finish();

    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS - 1);
    expect(harness.runs).toHaveLength(1);

    await vi.advanceTimersByTimeAsync(1);
    expect(harness.runs).toHaveLength(2);
  });

  it('counts the interval from the end of the previous run', async () => {
    const harness = createHarness();
    harness.scheduler.start();

    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS * 3);
    expect(harness.runs).toHaveLength(1);

    await harness.finish();
    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS);
    expect(harness.runs).toHaveLength(2);
  });

  it('skips interval runs while hidden and resumes when visible again', async () => {
    const harness = createHarness();
    harness.scheduler.start();
    await harness.finish();

    harness.setVisible(false);
    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS * 3);
    expect(harness.runs).toHaveLength(1);

    harness.setVisible(true);
    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS);
    expect(harness.runs).toHaveLength(2);
  });

  it('runs when the window is regained, unless a run just finished', async () => {
    const harness = createHarness();
    harness.scheduler.start();
    await harness.finish();

    harness.scheduler.handleRegain();
    expect(harness.runs).toHaveLength(1);

    await vi.advanceTimersByTimeAsync(REGAIN_MIN_GAP_MS);
    harness.scheduler.handleRegain();
    expect(harness.runs).toHaveLength(2);
  });

  it('does not run on regain while hidden', async () => {
    const harness = createHarness();
    harness.scheduler.start();
    await harness.finish();
    await vi.advanceTimersByTimeAsync(REGAIN_MIN_GAP_MS);

    harness.setVisible(false);
    harness.scheduler.handleRegain();

    expect(harness.runs).toHaveLength(1);
  });

  it('runs once more after the current run when a rerun was requested', async () => {
    const harness = createHarness();
    harness.scheduler.start();

    const pending = harness.scheduler.request({ rerun: true });
    await harness.finish();
    expect(harness.runs).toHaveLength(2);
    expect(harness.busy).toEqual([true]);

    await harness.finish();
    await pending;
    expect(harness.busy).toEqual([true, false]);
  });

  it('stops scheduling after stop', async () => {
    const harness = createHarness();
    harness.scheduler.start();
    await harness.finish();

    harness.scheduler.stop();
    await vi.advanceTimersByTimeAsync(AUTO_REFRESH_INTERVAL_MS * 2);
    harness.scheduler.handleRegain();

    expect(harness.runs).toHaveLength(1);
  });

  it('joins the run in flight when started again after a stop', () => {
    const harness = createHarness();
    harness.scheduler.start();

    harness.scheduler.stop();
    harness.scheduler.start();

    expect(harness.runs).toHaveLength(1);
  });
});
