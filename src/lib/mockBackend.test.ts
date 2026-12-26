import { describe, expect, it, vi } from 'vitest';
import { COMMANDS, EVENTS } from './backend';
import type { Backend } from './backend';
import { MOCK_SCENARIOS, createMockBackend, overridesFromSearch, scenarioFromSearch } from './mockBackend';
import type { MockOverrides, MockScenarioName } from './mockBackend';
import type {
  AppInfo,
  Device,
  DiscoveryReport,
  HostDetails,
  LocalHostStatus,
  SetupStatus,
  TailscaleStatus,
  ViewerState,
} from './types';

const DESK_ID = 'https://desk.tail1234.ts.net:7443';
const LAN_ID = 'http://192.168.0.10:7444';
/** 기본 시나리오에서 오프라인으로 보이는 저장된 장치. */
const OFFLINE_ID = 'https://travel-book.tail1234.ts.net:7443';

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
      await expect(backend.invoke<TailscaleStatus>(COMMANDS.tailscaleStatus)).resolves.toHaveProperty('phase');
      await expect(backend.invoke<LocalHostStatus>(COMMANDS.localHostStatus)).resolves.toHaveProperty('phase');
      await expect(backend.invoke<SetupStatus>(COMMANDS.getSetupStatus)).resolves.toHaveProperty('items');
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

describe('scenario overrides', () => {
  it('reads the override parameters and ignores values it does not know', () => {
    expect(overridesFromSearch('?mock=default&ts=needsLogin&host=needsAttention&setup=first&lan=off&lanResult=denied')).toEqual({
      tailscale: 'needsLogin',
      localHost: 'needsAttention',
      onboardingSeen: false,
      lanDiscovery: 'off',
      lanOutcome: 'denied',
    });
    expect(overridesFromSearch('?setup=seen')).toEqual({ onboardingSeen: true });
    expect(overridesFromSearch('?ts=bogus&host=&lan=maybe&setup=later')).toEqual({});
  });

  it('hides tailnet devices when the overridden Tailscale state is not connected', async () => {
    const backend = createMockBackend('default', { timeScale: 0, overrides: { tailscale: 'needsLogin' } });

    const report = await refresh(backend);

    expect(report.tailnet.provider).toEqual({ state: 'notRunning', detail: 'NeedsLogin' });
    expect(report.devices.filter((device) => device.status === 'online').every((device) => device.kind === 'direct')).toBe(true);
    await expect(backend.invoke(COMMANDS.listViewers)).resolves.toEqual([]);
  });
});

describe('tailscale commands', () => {
  const status = (backend: Backend) => backend.invoke<TailscaleStatus>(COMMANDS.tailscaleStatus);

  it.each([
    ['default', 'running'],
    ['tailscale-off', 'stopped'],
    ['not-installed', 'notInstalled'],
    ['error', 'error'],
    ['android', 'unknown'],
  ] as const)('scenario %s starts in phase %s', async (scenario, phase) => {
    await expect(status(instant(scenario))).resolves.toMatchObject({ phase });
  });

  it('offers account switching with two placeholder accounts in the default scenario', async () => {
    const current = await status(instant());

    expect(current.canSwitch).toBe(true);
    expect(current.accounts.map((account) => [account.id, account.current])).toEqual([
      ['1a2b', true],
      ['3c4d', false],
    ]);
    expect(current.downloadUrl).toMatch(/^https:\/\//);
  });

  it('connects from stopped and then finds the tailnet devices', async () => {
    const backend = instant('tailscale-off');

    const connected = await backend.invoke<TailscaleStatus>(COMMANDS.tailscaleConnect);
    const report = await refresh(backend);

    expect(connected).toMatchObject({ phase: 'running', canConnect: false });
    expect(report.tailnet.provider.state).toBe('ok');
    expect(report.devices.some((device) => device.kind === 'tailnet' && device.status === 'online')).toBe(true);
  });

  it('does not connect from a state that needs the Tailscale app', async () => {
    const backend = createMockBackend('default', { timeScale: 0, overrides: { tailscale: 'needsLogin' } });

    await expect(backend.invoke<TailscaleStatus>(COMMANDS.tailscaleConnect)).resolves.toMatchObject({ phase: 'needsLogin' });
  });

  it('switches the account, closes the open viewers and shows the devices of the other tailnet', async () => {
    const backend = instant();
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    const switched = await backend.invoke<TailscaleStatus>(COMMANDS.tailscaleSwitchAccount, { id: '3c4d' });
    const report = await refresh(backend);

    expect(switched.accounts.find((account) => account.current)?.id).toBe('3c4d');
    expect(switched.tailnet).toBe('example-tailnet');
    expect(last(states)).toMatchObject({ id: DESK_ID, phase: 'closed' });
    expect(report.tailnet.suffix).toBe('tail5678.ts.net');
    expect(report.devices.some((device) => device.id === DESK_ID)).toBe(false);

    await backend.invoke(COMMANDS.tailscaleSwitchAccount, { id: '1a2b' });
    expect((await refresh(backend)).devices.some((device) => device.id === DESK_ID)).toBe(true);
  });

  it('rejects switching to an account it does not know', async () => {
    await expect(instant().invoke(COMMANDS.tailscaleSwitchAccount, { id: 'ffff' })).rejects.toMatchObject({
      code: 'notFound',
    });
  });

  it('brings an unreachable Tailscale up, but still disconnected, when the app is opened', async () => {
    const backend = createMockBackend('default', { timeScale: 0, overrides: { tailscale: 'unreachable' } });

    await backend.invoke(COMMANDS.tailscaleOpenApp);

    await expect(status(backend)).resolves.toMatchObject({ phase: 'stopped', canConnect: true });
  });

  it('turns the VPN on when asked on android', async () => {
    const backend = createMockBackend('android', { timeScale: 0, overrides: { tailscale: 'vpnOff' } });

    await expect(backend.invoke<TailscaleStatus>(COMMANDS.tailscaleConnect)).resolves.toMatchObject({
      phase: 'unknown',
      vpnActive: true,
      vpnLooksLikeTailscale: true,
    });
  });

  it('keeps the phase unknown on android when the Tailscale app is missing, and says so only through installed', async () => {
    // 실제 Android 셸도 이렇게 보낸다. 단계가 `notInstalled` 로 바뀌지 않는다.
    const backend = createMockBackend('android', { timeScale: 0, overrides: { tailscale: 'vpnNoApp' } });

    const missing = await status(backend);

    expect(missing).toMatchObject({ phase: 'unknown', installed: false, canConnect: false, canOpenApp: false });
    expect(missing.downloadUrl).toMatch(/^https:\/\/play\.google\.com\//);
  });
});

describe('local host commands', () => {
  const hostStatus = (backend: Backend) => backend.invoke<LocalHostStatus>(COMMANDS.localHostStatus);
  const withHost = (localHost: NonNullable<MockOverrides['localHost']>, scenario: MockScenarioName = 'default') =>
    createMockBackend(scenario, { timeScale: 0, overrides: { localHost } });

  it('has no local host on android and a stopped one in the default scenario', async () => {
    await expect(hostStatus(instant('android'))).resolves.toMatchObject({ phase: 'unsupported' });
    await expect(hostStatus(instant())).resolves.toMatchObject({ phase: 'stopped', needsAdminApproval: false });
    await expect(hostStatus(instant('windows'))).resolves.toMatchObject({ phase: 'stopped', needsAdminApproval: true });
  });

  it('starts a stopped host and reports it as starting meanwhile', async () => {
    const backend = createMockBackend('default', { timeScale: 0.01 });

    const starting = backend.invoke<LocalHostStatus>(COMMANDS.localHostStart);
    await expect(hostStatus(backend)).resolves.toMatchObject({ phase: 'starting' });

    await expect(starting).resolves.toMatchObject({ phase: 'running', version: '2.4.0' });
    await expect(hostStatus(backend)).resolves.toMatchObject({ phase: 'running' });
  });

  it('rejects the start with the error text of the host in the failing variant', async () => {
    const backend = withHost('failing');

    await expect(backend.invoke(COMMANDS.localHostStart)).rejects.toMatchObject({
      code: 'internal',
      message: expect.stringContaining('17581'),
    });
    await expect(hostStatus(backend)).resolves.toMatchObject({ phase: 'stopped' });
  });

  it('lists what needs attention and can open the window of the host', async () => {
    const backend = withHost('needsAttention');

    const attention = await hostStatus(backend);

    expect(attention.issues.map((issue) => issue.kind)).toEqual(['screenRecording', 'accessibility']);
    await expect(backend.invoke(COMMANDS.localHostOpen)).resolves.toBeUndefined();
    await expect(withHost('notInstalled').invoke(COMMANDS.localHostOpen)).rejects.toMatchObject({ code: 'notFound' });
  });

  it('has a running host whose readiness could not be read, as the shell reports it', async () => {
    const unverified = await hostStatus(withHost('unverified'));

    expect(unverified.phase).toBe('running');
    expect(unverified.issues).toEqual([{ kind: 'tailscale', detail: null }]);
    expect(unverified.readinessChecked).toBe(false);
  });

  it('has a running host whose readiness was never asked for, without any problem attached', async () => {
    const unchecked = await hostStatus(withHost('unchecked'));

    expect(unchecked).toMatchObject({ phase: 'running', issues: [], readinessChecked: false, version: '2.4.0' });
  });

  it('says in every state whether the readiness was checked, and leaves nothing to check when the host is down', async () => {
    for (const preset of ['unsupported', 'notInstalled', 'stopped', 'admin', 'starting', 'needsAttention', 'failing'] as const) {
      expect((await hostStatus(withHost(preset))).readinessChecked, preset).toBe(true);
    }
    expect((await hostStatus(withHost('running'))).readinessChecked).toBe(true);
  });

  it('cannot check a running host while Tailscale is off, and checks it once Tailscale connects', async () => {
    // 준비 상태는 이 기기의 tailnet 이름으로 읽는다. Tailscale 이 꺼져 있으면 그 이름을 모른다.
    const backend = createMockBackend('default', { timeScale: 0, overrides: { tailscale: 'stopped', localHost: 'running' } });
    expect(await hostStatus(backend)).toMatchObject({ phase: 'running', issues: [], readinessChecked: false });

    await backend.invoke(COMMANDS.tailscaleConnect);

    expect(await hostStatus(backend)).toMatchObject({ phase: 'running', readinessChecked: true });
  });

  it('ends a start as running but unchecked while Tailscale is off', async () => {
    const backend = createMockBackend('default', { timeScale: 0, overrides: { tailscale: 'stopped' } });

    const started = await backend.invoke<LocalHostStatus>(COMMANDS.localHostStart);

    expect(started).toMatchObject({ phase: 'running', readinessChecked: false });
    await expect(instant().invoke<LocalHostStatus>(COMMANDS.localHostStart)).resolves.toMatchObject({
      phase: 'running',
      readinessChecked: true,
    });
  });
});

describe('replies withheld while a device is being opened on android', () => {
  const WITHHELD = { code: 'withheld', message: expect.any(String) };
  const opening = () => instant('android-opening');

  it('answers normally until a device is opened', async () => {
    const backend = opening();

    const report = await refresh(backend);

    expect(report.devices.length).toBeGreaterThan(0);
    await expect(backend.invoke(COMMANDS.getDevices)).resolves.toEqual(report);
    await expect(backend.invoke<AppInfo>(COMMANDS.appInfo)).resolves.toMatchObject({ platform: 'android' });
  });

  it('withholds the replies that belong to the list screen once a device is opened', async () => {
    const backend = opening();
    const report = await refresh(backend);
    const id = report.devices[0].id;

    await backend.invoke(COMMANDS.openViewer, { id });

    await expect(refresh(backend)).rejects.toEqual(WITHHELD);
    await expect(backend.invoke(COMMANDS.getDevices)).rejects.toEqual(WITHHELD);
    await expect(backend.invoke(COMMANDS.hostDetails, { id })).rejects.toEqual(WITHHELD);
    await expect(backend.invoke(COMMANDS.addHost, { input: 'down.tail1234.ts.net' })).rejects.toEqual(WITHHELD);
    // 답만 싣지 않을 뿐 명령은 끝까지 돈다. 나머지 명령은 그대로 답한다.
    await expect(backend.invoke(COMMANDS.addHost, { input: LAN_ID })).rejects.toEqual(WITHHELD);
    await expect(backend.invoke(COMMANDS.listViewers)).resolves.toHaveLength(1);
    await expect(backend.invoke<TailscaleStatus>(COMMANDS.tailscaleStatus)).resolves.toHaveProperty('phase');
  });

  it('sends no discovery updates to the list screen meanwhile, and keeps the result for later', async () => {
    const backend = opening();
    const id = (await refresh(backend)).devices[0].id;
    await backend.invoke(COMMANDS.openViewer, { id });
    const updates = await collect<DiscoveryReport>(backend, EVENTS.discoveryUpdate);

    await expect(refresh(backend)).rejects.toEqual(WITHHELD);
    expect(updates).toEqual([]);

    await backend.invoke(COMMANDS.closeViewer, { id });

    await expect(backend.invoke<DiscoveryReport | null>(COMMANDS.getDevices)).resolves.toMatchObject({ complete: true });
    await expect(refresh(backend)).resolves.toMatchObject({ complete: true });
    expect(updates.length).toBeGreaterThan(0);
  });

  it('is the only scenario that withholds: the plain android one keeps answering', async () => {
    const backend = instant('android');
    const id = (await refresh(backend)).devices[0].id;

    await backend.invoke(COMMANDS.openViewer, { id });

    await expect(refresh(backend)).resolves.toMatchObject({ complete: true });
  });

  it('tells the list screen only that the host is being checked: after that the row has to show the wait by itself', async () => {
    const backend = opening();
    const id = (await refresh(backend)).devices[0].id;
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id });
    await vi.waitFor(async () =>
      expect(await backend.invoke<ViewerState[]>(COMMANDS.listViewers)).toEqual([expect.objectContaining({ id, phase: 'connected' })]),
    );

    expect(states).toEqual([expect.objectContaining({ id, phase: 'opening' })]);

    await backend.invoke(COMMANDS.closeViewer, { id });

    expect(states.slice(1)).toEqual([expect.objectContaining({ id, phase: 'closed' })]);
  });

  it('keeps answering when the check fails: the host page never took the screen', async () => {
    const backend = createMockBackend('android-opening', { timeScale: 0, overrides: { tailscale: 'vpnOff' } });
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id: DESK_ID });

    expect(states.map((state) => [state.phase, state.reason])).toEqual([
      ['opening', null],
      ['failed', 'tailscaleOff'],
    ]);
    await expect(refresh(backend)).resolves.toMatchObject({ complete: true });
  });
});

describe('the failure mark a given-up open leaves on android', () => {
  const WITHHELD = { code: 'withheld', message: expect.any(String) };
  const failed = () => instant('android-failed');
  const viewersOf = (backend: Backend) => backend.invoke<ViewerState[]>(COMMANDS.listViewers);

  async function markedDevice(backend: Backend): Promise<Device> {
    const [mark] = await viewersOf(backend);
    const device = (await refresh(backend)).devices.find((candidate) => candidate.id === mark.id);
    if (!device) throw new Error('the marked device is not in the list');
    return device;
  }

  it('starts with one failed viewer, on a device whose name is as long as a host name can be', async () => {
    const backend = failed();

    await expect(viewersOf(backend)).resolves.toEqual([
      expect.objectContaining({ phase: 'failed', codec: null, reason: 'pageFailed' }),
    ]);
    const device = await markedDevice(backend);
    expect(device.name).toHaveLength(100);
    // 기록의 제목은 셸이 싣는 것처럼 장치의 표시 이름이다. 알림이 그 이름으로 장치를 가리킨다.
    expect((await viewersOf(backend))[0].title).toBe(device.name);
    expect(device.status).toBe('online');
    await expect(backend.invoke<AppInfo>(COMMANDS.appInfo)).resolves.toMatchObject({ platform: 'android', mobile: true });
  });

  it('keeps answering while only the mark is left: no host page is on screen', async () => {
    const backend = failed();
    const updates = await collect<DiscoveryReport>(backend, EVENTS.discoveryUpdate);

    await expect(refresh(backend)).resolves.toMatchObject({ complete: true });
    await expect(backend.invoke(COMMANDS.getDevices)).resolves.toMatchObject({ complete: true });
    expect(updates.length).toBeGreaterThan(0);
  });

  it('starts over when the marked device is opened again, and withholds once the host has answered the check', async () => {
    const backend = failed();
    const { id } = await markedDevice(backend);
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.openViewer, { id });
    await vi.waitFor(async () => expect(await viewersOf(backend)).toEqual([expect.objectContaining({ id, phase: 'connected' })]));

    await expect(refresh(backend)).rejects.toEqual(WITHHELD);
    expect(states).toEqual([expect.objectContaining({ id, phase: 'opening', reason: null })]);
  });

  it('drops the mark when another device is opened, as the shell does', async () => {
    const backend = failed();
    const marked = await markedDevice(backend);
    const other = (await refresh(backend)).devices.find((device) => device.id !== marked.id && device.status === 'online');
    if (!other) throw new Error('no other online device');

    await backend.invoke(COMMANDS.openViewer, { id: other.id });

    expect((await viewersOf(backend)).map((state) => state.id)).toEqual([other.id]);
  });

  it('clears the mark on close_viewer', async () => {
    const backend = failed();
    const { id } = await markedDevice(backend);
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);

    await backend.invoke(COMMANDS.closeViewer, { id });

    expect(states).toEqual([expect.objectContaining({ id, phase: 'closed' })]);
    await expect(viewersOf(backend)).resolves.toEqual([]);
  });

  it('is no window on desktop either: opening a device whose connect failed starts over', async () => {
    const backend = instant();
    const states = await collect<ViewerState>(backend, EVENTS.viewerState);
    await backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID });
    expect(last(states)).toMatchObject({ id: OFFLINE_ID, phase: 'failed', reason: 'noAnswer' });
    const seen = states.length;

    await backend.invoke(COMMANDS.openViewer, { id: OFFLINE_ID });

    expect(states.slice(seen).map((state) => state.phase)).toEqual(['opening', 'failed']);
    await expect(viewersOf(backend)).resolves.toContainEqual(
      expect.objectContaining({ id: OFFLINE_ID, phase: 'failed', reason: 'noAnswer' }),
    );
  });
});

describe('setup commands', () => {
  const setup = (backend: Backend) => backend.invoke<SetupStatus>(COMMANDS.getSetupStatus);
  const ids = (status: SetupStatus) => status.items.map((item) => item.id);

  it('lists the items of each platform in the order of the spec', async () => {
    expect(ids(await setup(instant()))).toEqual(['tailscale', 'lanDiscovery', 'downloads', 'paste']);
    expect(ids(await setup(instant('windows')))).toEqual(['tailscale', 'lanDiscovery']);
    expect(ids(await setup(instant('android')))).toEqual(['tailscale']);
  });

  it.each(['first-run', 'windows-first-run', 'android-first-run'] as const)(
    'has not shown the guide yet in %s, and remembers that it was seen',
    async (scenario) => {
      const backend = instant(scenario);
      expect(await setup(backend)).toMatchObject({ onboardingSeen: false, lanDiscovery: 'ask' });

      await backend.invoke(COMMANDS.markOnboardingSeen);

      expect((await setup(backend)).onboardingSeen).toBe(true);
    },
  );

  it('searches the local network only after it was turned on', async () => {
    const backend = instant('first-run');
    const MAC_MINI = 'http://192.168.0.24:7444';
    expect((await refresh(backend)).devices.some((device) => device.id === MAC_MINI)).toBe(false);

    const on = await backend.invoke<SetupStatus>(COMMANDS.setLanDiscovery, { mode: 'on' });

    expect(on.lanDiscovery).toBe('on');
    expect(on.items.find((item) => item.id === 'lanDiscovery')?.state).toBe('ok');
    expect((await refresh(backend)).devices.find((device) => device.id === MAC_MINI)).toMatchObject({
      sources: ['mdns'],
      saved: false,
    });

    await backend.invoke(COMMANDS.setLanDiscovery, { mode: 'off' });
    expect((await refresh(backend)).devices.some((device) => device.id === MAC_MINI)).toBe(false);
  });

  it('reports a denied or unknown outcome and finds nothing in that case', async () => {
    for (const lanOutcome of ['denied', 'unknown'] as const) {
      const backend = createMockBackend('first-run', { timeScale: 0, overrides: { lanOutcome } });

      const on = await backend.invoke<SetupStatus>(COMMANDS.setLanDiscovery, { mode: 'on' });

      expect(on.items.find((item) => item.id === 'lanDiscovery')?.state).toBe(lanOutcome);
      expect((await refresh(backend)).devices.some((device) => device.sources.includes('mdns'))).toBe(false);
    }
  });

  it('turns the search on when a LAN address is added by hand', async () => {
    const backend = instant('first-run');

    await backend.invoke(COMMANDS.addHost, { input: '192.168.0.50' });

    expect((await setup(backend)).lanDiscovery).toBe('on');
  });

  it('never claims to know the permissions the system does not report', async () => {
    const status = await setup(instant());

    expect(status.items.filter((item) => item.id === 'downloads' || item.id === 'paste').map((item) => item.state)).toEqual([
      'unknown',
      'unknown',
    ]);
  });

  it.each(MOCK_SCENARIOS)(
    'opens remote screen windows maximized on desktop until told otherwise in %s',
    async (scenario) => {
      const backend = instant(scenario);
      const { mobile } = await backend.invoke<AppInfo>(COMMANDS.appInfo);

      expect((await setup(backend)).viewerWindow).toBe(mobile ? 'window' : 'maximized');
    },
  );

  it('remembers how remote screen windows should open and changes nothing else', async () => {
    const backend = instant();
    const before = await setup(backend);

    const changed = await backend.invoke<SetupStatus>(COMMANDS.setViewerWindow, { mode: 'window' });

    expect(changed).toEqual({ ...before, viewerWindow: 'window' });
    expect(await setup(backend)).toEqual(changed);

    await backend.invoke(COMMANDS.setViewerWindow, { mode: 'fullscreen' });
    expect(await setup(backend)).toEqual({ ...before, viewerWindow: 'fullscreen' });

    await backend.invoke(COMMANDS.setViewerWindow, { mode: 'maximized' });
    expect(await setup(backend)).toEqual(before);
  });

  it('accepts only the settings targets and modes of the spec', async () => {
    const backend = instant();

    await expect(backend.invoke(COMMANDS.openSettingsTarget, { target: 'localNetwork' })).resolves.toBeUndefined();
    await expect(backend.invoke(COMMANDS.openSettingsTarget, { target: 'https://example.com' })).rejects.toMatchObject({
      code: 'internal',
    });
    await expect(backend.invoke(COMMANDS.setLanDiscovery, { mode: 'always' })).rejects.toMatchObject({ code: 'internal' });
    for (const mode of ['minimized', 'Maximized', 'Window', '', undefined]) {
      await expect(backend.invoke(COMMANDS.setViewerWindow, { mode })).rejects.toMatchObject({ code: 'internal' });
    }
    expect((await setup(backend)).viewerWindow).toBe('maximized');
  });
});
