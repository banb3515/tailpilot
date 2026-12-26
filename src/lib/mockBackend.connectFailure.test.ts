// 가짜 셸이 호스트에 닿지 못한 연결을 진짜 셸처럼 알리는지 본다. (docs/ARCHITECTURE.md 6절 「Viewer 상태」, 「열기의 답」)
// 먼저 `opening` 으로 확인 중임을 알리고, 닿지 못하면 `open_viewer` 를 거절하지 않고 까닭(`reason`)을 실은 실패 기록을 남긴다.

import { describe, expect, it, vi } from 'vitest';
import { COMMANDS, EVENTS } from './backend';
import type { Backend } from './backend';
import { createMockBackend, overridesFromSearch } from './mockBackend';
import type { MockOverrides, MockScenarioName } from './mockBackend';
import type { DiscoveryReport, ViewerState } from './types';

const DESK_ID = 'https://desk.tail1234.ts.net:7443';
const LAN_ID = 'http://192.168.0.10:7444';
/** 기본 시나리오에서 연결 가능으로 보이고 아직 열지 않은 tailnet 장치. (Desk iMac 은 처음부터 열려 있다.) */
const STUDIO_ID = 'https://studio.tail1234.ts.net:7443';
/** 기본 시나리오에서 오프라인으로 보이는 저장된 장치. */
const OFFLINE_ID = 'https://travel-book.tail1234.ts.net:7443';

function instant(scenario: MockScenarioName = 'default'): Backend {
  return createMockBackend(scenario, { timeScale: 0 });
}

async function collect(backend: Backend): Promise<ViewerState[]> {
  const seen: ViewerState[] = [];
  await backend.listen<ViewerState>(EVENTS.viewerState, (state) => seen.push(state));
  return seen;
}

const refresh = (backend: Backend) => backend.invoke<DiscoveryReport>(COMMANDS.refreshDevices);

function last<T>(items: readonly T[]): T | undefined {
  return items[items.length - 1];
}

describe('a connect that cannot reach the host', () => {
  const viewersOf = (backend: Backend) => backend.invoke<ViewerState[]>(COMMANDS.listViewers);
  const phases = (states: readonly ViewerState[]) => states.map((state) => [state.phase, state.reason]);
  const withTailscale = (scenario: MockScenarioName, tailscale: NonNullable<MockOverrides['tailscale']>) =>
    createMockBackend(scenario, { timeScale: 0, overrides: { tailscale } });

  it('says first that it is checking, then leaves a record that the offline host did not answer', async () => {
    const backend = instant();
    const states = await collect(backend);

    await expect(backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID })).resolves.toBeUndefined();

    expect(phases(states)).toEqual([
      ['opening', null],
      ['failed', 'noAnswer'],
    ]);
    // 기록의 제목은 장치의 표시 이름이다. 창이 없으니 창 제목(「… · TailRemote」)이 아니다.
    expect(last(states)).toEqual({
      id: OFFLINE_ID,
      phase: 'failed',
      title: 'Travel MacBook',
      codec: null,
      width: null,
      height: null,
      fps: null,
      reason: 'noAnswer',
    });
    await expect(viewersOf(backend)).resolves.toContainEqual(last(states));
  });

  it.each([
    ['android', 'vpnOff'],
    ['android', 'vpnOther'],
    ['default', 'stopped'],
    ['default', 'needsLogin'],
    ['default', 'unreachable'],
    ['default', 'notInstalled'],
  ] as const)('says in %s with ts=%s that Tailscale is off for a tailnet device', async (scenario, preset) => {
    const backend = withTailscale(scenario, preset);
    const states = await collect(backend);

    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    expect(phases(states)).toEqual([
      ['opening', null],
      ['failed', 'tailscaleOff'],
    ]);
    expect(last(states)?.title).toBe('Desk iMac');
  });

  it('opens a device on the same network as before while Tailscale is off', async () => {
    const backend = withTailscale('android', 'vpnOff');
    const states = await collect(backend);

    await backend.invoke(COMMANDS.openViewer, { id: LAN_ID });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('auth'));

    expect(states.map((state) => state.reason)).toEqual([null, null]);
  });

  it.each(['error', 'starting'] as const)('does not blame Tailscale while its state is not known (ts=%s)', async (preset) => {
    // 셸은 「연결돼 있지 않다」고 아는 때에만 Tailscale 을 까닭으로 든다. 모르면 장치가 응답하지 않은 것으로 남긴다.
    const backend = withTailscale('default', preset);
    const states = await collect(backend);

    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    expect(last(states)).toMatchObject({ id: DESK_ID, phase: 'failed', reason: 'noAnswer' });
  });

  it('connects the same device once Tailscale has been turned on', async () => {
    const backend = withTailscale('android', 'vpnOff');
    const states = await collect(backend);
    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    await backend.invoke(COMMANDS.tailscaleConnect);
    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('connected'));

    expect(states.map((state) => state.phase)).toEqual(['opening', 'failed', 'opening', 'connecting', 'connected']);
    expect(last(states)?.reason).toBeNull();
  });

  it('dismisses the record on close_viewer and tells the list', async () => {
    const backend = instant();
    await backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID });
    const states = await collect(backend);

    await backend.invoke(COMMANDS.closeViewer, { id: OFFLINE_ID });

    expect(states).toEqual([expect.objectContaining({ id: OFFLINE_ID, phase: 'closed' })]);
    expect((await viewersOf(backend)).map((state) => state.id)).not.toContain(OFFLINE_ID);
  });

  it('gives the check up on close_viewer: the open ends with closed and leaves no record', async () => {
    const backend = createMockBackend('default', { timeScale: 0.01 });
    const states = await collect(backend);
    const opened = backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('opening'));

    await backend.invoke(COMMANDS.closeViewer, { id: OFFLINE_ID });

    await expect(opened).resolves.toBeUndefined();
    expect(states.map((state) => state.phase)).toEqual(['opening', 'closed']);
    expect((await viewersOf(backend)).map((state) => state.id)).not.toContain(OFFLINE_ID);
  });

  it('takes a second open of a device that is being checked for the same open', async () => {
    const backend = createMockBackend('default', { timeScale: 0.01 });
    const states = await collect(backend);

    await Promise.all([
      backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID }),
      backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID }),
    ]);
    await vi.waitFor(() => expect(last(states)?.phase).toBe('failed'));

    expect(states.map((state) => state.phase)).toEqual(['opening', 'failed']);
  });

  it('checks one host at a time on android: opening another device gives the first check up', async () => {
    const backend = createMockBackend('android', { timeScale: 0.01 });
    const states = await collect(backend);
    const first = backend.invoke(COMMANDS.openViewer, { id: DESK_ID });
    await vi.waitFor(() => expect(last(states)).toMatchObject({ id: DESK_ID, phase: 'opening' }));

    await backend.invoke(COMMANDS.openViewer, { id: LAN_ID });
    await first;

    expect(states.slice(0, 3).map((state) => [state.id, state.phase])).toEqual([
      [DESK_ID, 'opening'],
      [DESK_ID, 'closed'],
      [LAN_ID, 'opening'],
    ]);
    expect((await viewersOf(backend)).map((state) => state.id)).toEqual([LAN_ID]);
  });

  it('checks every device on its own on desktop', async () => {
    const backend = createMockBackend('default', { timeScale: 0.01 });
    const states = await collect(backend);

    await Promise.all([
      backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID }),
      backend.invoke(COMMANDS.openViewer, { id: LAN_ID }),
    ]);

    expect(states.map((state) => state.phase)).not.toContain('closed');
    expect(states.filter((state) => state.id === OFFLINE_ID).map((state) => state.phase)).toEqual(['opening', 'failed']);
  });

  it('answers the list screen while only a record is left on android', async () => {
    const backend = withTailscale('android-opening', 'vpnOff');
    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    await expect(refresh(backend)).resolves.toMatchObject({ complete: true });
    await expect(viewersOf(backend)).resolves.toEqual([expect.objectContaining({ id: DESK_ID, reason: 'tailscaleOff' })]);
  });
});

// 호스트 목록만으로는 꾸밀 수 없는 실패(이름을 찾지 못함, TailRemote 가 아님, 화면을 불러오지 못함)를 `fail=<까닭>` 으로 낸다.
// 값은 호스트를 확인한 결과이고, 알릴 까닭은 셸과 같은 표로 고른다(`src-tauri/src/connect.rs` 의 `failure_reason`).
describe('the fail switch of the mock shell', () => {
  type Switch = NonNullable<MockOverrides['connectFailure']>;
  const failing = (connectFailure: Switch, scenario: MockScenarioName = 'default', tailscale?: MockOverrides['tailscale']) =>
    createMockBackend(scenario, { timeScale: 0, overrides: { connectFailure, ...(tailscale ? { tailscale } : {}) } });

  async function reasonsOf(backend: Backend, id: string) {
    const states = await collect(backend);
    await expect(backend.invoke(COMMANDS.openViewer, { id })).resolves.toBeUndefined();
    return states.map((state) => [state.phase, state.reason]);
  }

  it.each(['notTailRemote', 'pageFailed', 'noAnswer'] as const)(
    'ends the connect of any device with %s, after saying that it is checking',
    async (reason) => {
      await expect(reasonsOf(failing(reason), STUDIO_ID)).resolves.toEqual([
        ['opening', null],
        ['failed', reason],
      ]);
      await expect(reasonsOf(failing(reason), LAN_ID)).resolves.toEqual([
        ['opening', null],
        ['failed', reason],
      ]);
    },
  );

  it('says that the name of a tailnet device was not found, and that a device on the same network did not answer', async () => {
    // 같은 네트워크 장치의 이름은 tailnet 과 상관이 없다. 셸은 그것을 응답이 없는 것으로 알린다.
    await expect(reasonsOf(failing('nameNotFound'), STUDIO_ID)).resolves.toEqual([
      ['opening', null],
      ['failed', 'nameNotFound'],
    ]);
    await expect(reasonsOf(failing('nameNotFound'), LAN_ID)).resolves.toEqual([
      ['opening', null],
      ['failed', 'noAnswer'],
    ]);
  });

  it.each(['nameNotFound', 'noAnswer', 'pageFailed'] as const)(
    'still blames Tailscale for a tailnet device that could not be reached (%s) while Tailscale is off',
    async (reason) => {
      const backend = failing(reason, 'android', 'vpnOff');

      await expect(reasonsOf(backend, DESK_ID)).resolves.toEqual([
        ['opening', null],
        ['failed', 'tailscaleOff'],
      ]);
    },
  );

  it('does not blame Tailscale when something answered that is not TailRemote', async () => {
    await expect(reasonsOf(failing('notTailRemote', 'android', 'vpnOff'), DESK_ID)).resolves.toEqual([
      ['opening', null],
      ['failed', 'notTailRemote'],
    ]);
  });

  it('leaves a viewer that is already open alone', async () => {
    const backend = failing('pageFailed');
    const states = await collect(backend);

    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    expect(states).toEqual([]);
    await expect(backend.invoke<ViewerState[]>(COMMANDS.listViewers)).resolves.toEqual([
      expect.objectContaining({ id: DESK_ID, phase: 'connected' }),
    ]);
  });

  it('is read from the address bar, and a value it does not know is ignored', () => {
    expect(overridesFromSearch('?mock=windows&fail=notTailRemote')).toEqual({ connectFailure: 'notTailRemote' });
    expect(overridesFromSearch('?fail=nameNotFound&ts=stopped')).toEqual({ connectFailure: 'nameNotFound', tailscale: 'stopped' });
    // Tailscale 이 꺼진 것은 `ts=` 로 꾸민다. 까닭으로 직접 고르지 않는다.
    expect(overridesFromSearch('?fail=tailscaleOff')).toEqual({});
    expect(overridesFromSearch('?fail=bogus')).toEqual({});
    expect(overridesFromSearch('?fail=')).toEqual({});
  });
});
