import { describe, expect, it, vi } from 'vitest';
import { COMMANDS, EVENTS } from './backend';
import type { Backend } from './backend';
import { MOCK_SCENARIOS, createMockBackend, scenarioFromSearch } from './mockBackend';
import type { MockScenarioName } from './mockBackend';
import type { AppInfo, Device, DiscoveryReport, HostDetails, ViewerState } from './types';

const DESK_ID = 'https://desk.tail1234.ts.net:7443';
const LAN_ID = 'http://192.168.0.10:7444';

function instant(scenario: MockScenarioName = 'default'): Backend {
  return createMockBackend(scenario, { timeScale: 0 });
}

async function collect<T>(backend: Backend, event: 'discovery://update' | 'viewer://state'): Promise<T[]> {
  const seen: T[] = [];
  await backend.listen<T>(event, (payload) => seen.push(payload));
  return seen;
}

const refresh = (backend: Backend) => backend.invoke<DiscoveryReport>(COMMANDS.refreshDevices);

function last<T>(items: readonly T[]): T | undefined {
  return items[items.length - 1];
}

describe('scenario selection', () => {
  it.each(['default', 'empty', 'tailscale-off', 'android', 'many', 'error'] as const)(
    'reads ?mock=%s',
    (name) => {
      expect(scenarioFromSearch(`?mock=${name}`)).toBe(name);
    },
  );

  it('falls back to the default scenario for a missing or unknown name', () => {
    expect(scenarioFromSearch('')).toBe('default');
    expect(scenarioFromSearch('?mock=nope')).toBe('default');
  });

  it('answers the first-screen commands in every scenario', async () => {
    for (const name of MOCK_SCENARIOS) {
      const backend = instant(name);

      await expect(backend.invoke<AppInfo>(COMMANDS.appInfo)).resolves.toMatchObject({ testedUpstream: 'v2.4.0' });
      await expect(backend.invoke(COMMANDS.getDevices)).resolves.toBeNull();
      await expect(backend.invoke(COMMANDS.listViewers)).resolves.toBeInstanceOf(Array);
    }
  });
});

describe('discovery', () => {
  it('streams partial reports and then a complete one', async () => {
    const backend = instant();
    const updates = await collect<DiscoveryReport>(backend, EVENTS.discoveryUpdate);

    const report = await refresh(backend);

    expect(updates.length).toBeGreaterThanOrEqual(4);
    expect(updates.slice(0, -1).every((update) => !update.complete)).toBe(true);
    expect(last(updates)).toEqual(report);
    expect(report.complete).toBe(true);
  });

  it('first reports only saved hosts, as probing', async () => {
    const backend = instant();
    const updates = await collect<DiscoveryReport>(backend, EVENTS.discoveryUpdate);

    await refresh(backend);

    expect(updates[0].devices.length).toBeGreaterThan(0);
    expect(updates[0].devices.every((device) => device.saved && device.status === 'probing')).toBe(true);
  });

  it('sorts the final list by status and then by name', async () => {
    const report = await refresh(instant());

    const statuses = report.devices.map((device) => device.status);
    expect(statuses).toEqual([...statuses].sort((a, b) => rank(a) - rank(b)));
    expect(report.devices.every((device) => device.id === device.origin)).toBe(true);
  });

  it('shares one run between overlapping refresh calls', async () => {
    const backend = instant();
    const updates = await collect<DiscoveryReport>(backend, EVENTS.discoveryUpdate);

    const [first, second] = await Promise.all([refresh(backend), refresh(backend)]);

    expect(second).toBe(first);
    expect(updates.filter((update) => update.complete)).toHaveLength(1);
  });

  it('returns the last report from get_devices', async () => {
    const backend = instant();

    const report = await refresh(backend);

    await expect(backend.invoke(COMMANDS.getDevices)).resolves.toEqual(report);
  });

  it.each([
    ['empty', 'ok'],
    ['tailscale-off', 'notRunning'],
    ['not-installed', 'notInstalled'],
    ['android', 'unsupported'],
    ['error', 'error'],
  ] as const)('scenario %s reports the Tailscale provider as %s', async (scenario, state) => {
    const report = await refresh(instant(scenario));

    expect(report.tailnet.provider.state).toBe(state);
  });

  it('reports an android app in the android scenario', async () => {
    await expect(instant('android').invoke<AppInfo>(COMMANDS.appInfo)).resolves.toMatchObject({
      platform: 'android',
      mobile: true,
    });
  });

  it('rejects refresh in the fail scenario', async () => {
    await expect(refresh(instant('fail'))).rejects.toMatchObject({ code: 'internal' });
  });
});

function rank(status: Device['status']): number {
  return ['online', 'needsPairing', 'probing', 'offline'].indexOf(status);
}

describe('viewers', () => {
  it('starts the default scenario with one connected viewer', async () => {
    const viewers = await instant().invoke<ViewerState[]>(COMMANDS.listViewers);

    expect(viewers).toEqual([expect.objectContaining({ id: DESK_ID, phase: 'connected', codec: 'H265' })]);
  });

  it('walks a new viewer through opening, connecting and connected', async () => {
    const backend = instant('tailscale-off');
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id: 'http://192.168.0.24:7444' });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('connected'));

    expect(states.map((state) => state.phase)).toEqual(['opening', 'connecting', 'connected']);
    expect(last(states)).toMatchObject({ width: 5120, height: 2880, fps: 60 });
  });

  it('stops at the auth phase for a host that needs pairing', async () => {
    const backend = instant();
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id: LAN_ID });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('auth'));
  });

  it('opens the chosen display', async () => {
    const backend = instant();
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID, displayId: '2' });
    await vi.waitFor(() => expect(last(states)?.phase).toBe('connected'));

    expect(last(states)).toMatchObject({ width: 3840, height: 2160, title: 'Desk iMac · DELL U2720Q · TailRemote' });
  });

  it('emits closed and forgets the viewer on close_viewer', async () => {
    const backend = instant();
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.closeViewer, { id: DESK_ID });

    expect(last(states)).toMatchObject({ id: DESK_ID, phase: 'closed' });
    await expect(backend.invoke(COMMANDS.listViewers)).resolves.toEqual([]);
  });

  it('rejects open_viewer for an unknown device', async () => {
    await expect(instant().invoke(COMMANDS.openViewer, { id: 'https://nope.tail1234.ts.net:7443' })).rejects.toMatchObject({
      code: 'notFound',
    });
  });
});

describe('add_host', () => {
  const add = (backend: Backend, input: string, alias?: string) =>
    backend.invoke<Device>(COMMANDS.addHost, alias ? { input, alias } : { input });

  it('expands a short name with the tailnet suffix', async () => {
    const device = await add(instant('empty'), 'newbox', 'New box');

    expect(device).toMatchObject({
      id: 'https://newbox.tail1234.ts.net:7443',
      kind: 'tailnet',
      name: 'New box',
      alias: 'New box',
      saved: true,
      sources: ['saved'],
    });
  });

  it('treats an IP address as a LAN host that needs pairing', async () => {
    const device = await add(instant('empty'), '192.168.0.50');

    expect(device).toMatchObject({ origin: 'http://192.168.0.50:7444', kind: 'direct', status: 'needsPairing' });
  });

  it('accepts a share URL with a token', async () => {
    const device = await add(instant('empty'), 'HTTP://192.168.0.50:7444/T/ABC123');

    expect(device).toMatchObject({ origin: 'http://192.168.0.50:7444', status: 'online' });
  });

  it.each([
    ['', 'invalidAddress'],
    ['ftp://192.168.0.10', 'invalidAddress'],
    ['user@192.168.0.10', 'invalidAddress'],
    ['http://192.168.0.10:7444/t/ab', 'invalidToken'],
    ['down.tail1234.ts.net', 'unreachable'],
    ['printer.tail1234.ts.net', 'notTailRemote'],
  ])('rejects %j with %s', async (input, code) => {
    await expect(add(instant('empty'), input)).rejects.toMatchObject({ code });
  });

  it('shows the added host in the next discovery', async () => {
    const backend = instant('empty');

    const device = await add(backend, '192.168.0.50');
    const report = await refresh(backend);

    expect(report.devices.map((found) => found.id)).toEqual([device.id]);
  });

  it('finds the other devices once one Tailscale device is known on android', async () => {
    const backend = instant('android-empty');

    await add(backend, 'desk.tail1234.ts.net');
    const report = await refresh(backend);

    expect(report.devices.filter((device) => device.sources.includes('peers'))).toHaveLength(2);
  });
});

describe('saved hosts', () => {
  it('renames and restores the reported name', async () => {
    const backend = instant();

    await backend.invoke(COMMANDS.renameHost, { id: DESK_ID, alias: 'Mine' });
    const renamed = await refresh(backend);
    await backend.invoke(COMMANDS.renameHost, { id: DESK_ID, alias: null });
    const restored = await refresh(backend);

    expect(renamed.devices.find((device) => device.id === DESK_ID)).toMatchObject({ name: 'Mine', alias: 'Mine' });
    expect(restored.devices.find((device) => device.id === DESK_ID)).toMatchObject({ name: 'Desk iMac', alias: null });
  });

  it('keeps a removed host that discovery still finds, as not saved', async () => {
    const backend = instant();

    await backend.invoke(COMMANDS.removeHost, { id: DESK_ID });
    const report = await refresh(backend);

    expect(report.devices.find((device) => device.id === DESK_ID)).toMatchObject({ saved: false });
  });

  it('rejects removing a host that is not saved', async () => {
    await expect(
      instant().invoke(COMMANDS.removeHost, { id: 'https://studio.tail1234.ts.net:7443' }),
    ).rejects.toMatchObject({ code: 'notFound' });
  });
});

describe('host_details and open_external', () => {
  it('lists the displays of an online host', async () => {
    const details = await instant().invoke<HostDetails>(COMMANDS.hostDetails, { id: DESK_ID });

    expect(details.displays.map((display) => display.id)).toEqual(['1', '2', '4001']);
    expect(details.connections).toBe(1);
  });

  it('rejects details for an offline host', async () => {
    await expect(
      instant().invoke(COMMANDS.hostDetails, { id: 'https://travel-book.tail1234.ts.net:7443' }),
    ).rejects.toMatchObject({ code: 'unreachable' });
  });

  it('opens http(s) links in a new tab and refuses anything else', async () => {
    const open = vi.spyOn(window, 'open').mockReturnValue(null);
    const backend = instant();

    await backend.invoke(COMMANDS.openExternal, { url: 'https://login.tailscale.com/admin/dns' });
    await expect(backend.invoke(COMMANDS.openExternal, { url: 'javascript:alert(1)' })).rejects.toMatchObject({
      code: 'internal',
    });

    expect(open).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenCalledWith('https://login.tailscale.com/admin/dns', '_blank', 'noopener,noreferrer');
  });
});
