import { afterEach, describe, expect, it, vi } from 'vitest';
import * as api from './api';
import { COMMANDS, EVENTS } from './backend';
import { isWithheld, toCommandError } from './errors';
import { FakeBackend } from '../test/fakeBackend';
import { makeDevice, makeReport, makeViewer } from '../test/factories';

function install(): FakeBackend {
  const backend = new FakeBackend();
  api.setBackend(backend);
  return backend;
}

afterEach(() => {
  api.setBackend(null);
  vi.unstubAllEnvs();
});

describe('commands', () => {
  it('sends each command with the name and camelCase arguments from the spec', async () => {
    const backend = install();
    for (const command of Object.values(COMMANDS)) backend.on(command, () => null);

    await api.appInfo();
    await api.getDevices();
    await api.refreshDevices();
    await api.addHost('desk.tail1234.ts.net', 'Desk');
    await api.addHost('192.168.0.10');
    await api.removeHost('id-1');
    await api.renameHost('id-1', 'Studio');
    await api.renameHost('id-1', null);
    await api.hostDetails('id-1');
    await api.openViewer('id-1');
    await api.openViewer('id-1', '2');
    await api.closeViewer('id-1');
    await api.listViewers();
    await api.openExternal('https://login.tailscale.com/admin/dns');

    expect(backend.calls).toEqual([
      { command: 'app_info', args: undefined },
      { command: 'get_devices', args: undefined },
      { command: 'refresh_devices', args: undefined },
      { command: 'add_host', args: { input: 'desk.tail1234.ts.net', alias: 'Desk' } },
      { command: 'add_host', args: { input: '192.168.0.10' } },
      { command: 'remove_host', args: { id: 'id-1' } },
      { command: 'rename_host', args: { id: 'id-1', alias: 'Studio' } },
      { command: 'rename_host', args: { id: 'id-1', alias: null } },
      { command: 'host_details', args: { id: 'id-1' } },
      { command: 'open_viewer', args: { id: 'id-1' } },
      { command: 'open_viewer', args: { id: 'id-1', displayId: '2' } },
      { command: 'close_viewer', args: { id: 'id-1' } },
      { command: 'list_viewers', args: undefined },
      { command: 'open_external', args: { url: 'https://login.tailscale.com/admin/dns' } },
    ]);
  });

  it('sends the Tailscale, local host and setup commands with the names and argument keys from the spec', async () => {
    const backend = install();
    for (const command of Object.values(COMMANDS)) backend.on(command, () => null);

    await api.tailscaleStatus();
    await api.tailscaleConnect();
    await api.tailscaleSwitchAccount('1a2b');
    await api.tailscaleOpenApp();
    await api.localHostStatus();
    await api.localHostStart();
    await api.localHostOpen();
    await api.getSetupStatus();
    await api.setLanDiscovery('on');
    await api.setViewerWindow('maximized');
    await api.setPictureInPicture(false);
    await api.setSwapCtrlCmd(false);
    await api.setInputSourceKey(true);
    await api.markOnboardingSeen();
    await api.openSettingsTarget('localNetwork');
    await api.homeWidgetStatus();
    await api.addHomeWidget();

    expect(backend.calls).toEqual([
      { command: 'tailscale_status', args: undefined },
      { command: 'tailscale_connect', args: undefined },
      { command: 'tailscale_switch_account', args: { id: '1a2b' } },
      { command: 'tailscale_open_app', args: undefined },
      { command: 'local_host_status', args: undefined },
      { command: 'local_host_start', args: undefined },
      { command: 'local_host_open', args: undefined },
      { command: 'get_setup_status', args: undefined },
      { command: 'set_lan_discovery', args: { mode: 'on' } },
      { command: 'set_viewer_window', args: { mode: 'maximized' } },
      { command: 'set_picture_in_picture', args: { enabled: false } },
      { command: 'set_swap_ctrl_cmd', args: { enabled: false } },
      { command: 'set_input_source_key', args: { enabled: true } },
      { command: 'mark_onboarding_seen', args: undefined },
      { command: 'open_settings_target', args: { target: 'localNetwork' } },
      { command: 'home_widget_status', args: undefined },
      { command: 'add_home_widget', args: undefined },
    ]);
  });

  it('has a wrapper for every command name', () => {
    expect(Object.values(COMMANDS)).toHaveLength(28);
    expect(new Set(Object.values(COMMANDS)).size).toBe(28);
  });

  it('returns what the command resolved with', async () => {
    const device = makeDevice();
    install().on(COMMANDS.addHost, () => device);

    await expect(api.addHost('desk')).resolves.toEqual(device);
  });

  it('passes a CommandError rejection through unchanged', async () => {
    install().on(COMMANDS.addHost, () => Promise.reject({ code: 'unreachable', message: 'no answer' }));

    await expect(api.addHost('desk')).rejects.toEqual({ code: 'unreachable', message: 'no answer' });
  });

  it('keeps the code of a reply the shell withheld, so that callers can tell it from a failure', async () => {
    const withheld = { code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' };
    install().on(COMMANDS.refreshDevices, () => Promise.reject(withheld));

    await expect(api.refreshDevices()).rejects.toEqual(withheld);
  });

  it.each([
    ['a string', 'command add_host not allowed', 'command add_host not allowed'],
    ['an Error', new Error('boom'), 'boom'],
    ['an object with an unknown code', { code: 'teapot', message: 'short and stout' }, 'short and stout'],
    ['nothing', undefined, 'Unknown error'],
  ])('normalises a rejection with %s to an internal error', async (_label, rejection, message) => {
    install().on(COMMANDS.addHost, () => Promise.reject(rejection));

    await expect(api.addHost('desk')).rejects.toEqual({ code: 'internal', message });
  });
});

describe('events', () => {
  it('delivers discovery://update payloads until unsubscribed', async () => {
    const backend = install();
    const seen: unknown[] = [];

    const unlisten = await api.onDiscoveryUpdate((report) => seen.push(report));
    const report = makeReport({ complete: false });
    backend.emit(EVENTS.discoveryUpdate, report);
    unlisten();
    backend.emit(EVENTS.discoveryUpdate, makeReport());

    expect(seen).toEqual([report]);
  });

  it('delivers viewer://state payloads', async () => {
    const backend = install();
    const seen: unknown[] = [];

    await api.onViewerState((state) => seen.push(state));
    const state = makeViewer({ phase: 'connecting' });
    backend.emit(EVENTS.viewerState, state);

    expect(seen).toEqual([state]);
  });
});

describe('toCommandError', () => {
  it('copies a well-formed error', () => {
    const original = { code: 'notFound' as const, message: 'gone', extra: true };

    expect(toCommandError(original)).toEqual({ code: 'notFound', message: 'gone' });
  });

  it('describes values it cannot read as internal errors', () => {
    expect(toCommandError(42)).toEqual({ code: 'internal', message: '42' });
    expect(toCommandError({ reason: 'x' })).toEqual({ code: 'internal', message: '{"reason":"x"}' });
  });
});

describe('isWithheld', () => {
  it('is true only for the code the shell uses when it does not deliver a reply', () => {
    expect(isWithheld({ code: 'withheld', message: '' })).toBe(true);
    expect(isWithheld({ code: 'internal', message: 'withheld' })).toBe(false);
    expect(isWithheld({ code: 'notFound', message: '' })).toBe(false);
  });
});

describe('runtime selection', () => {
  it('uses the mock backend outside Tauri on the dev server', async () => {
    api.setBackend(null);

    expect(api.isTauriRuntime()).toBe(false);
    await expect(api.appInfo()).resolves.toMatchObject({ testedUpstream: 'v2.4.0' });
  });

  it('never shows mock devices in a production build: commands fail instead', async () => {
    vi.stubEnv('DEV', false);
    api.setBackend(null);

    await expect(api.refreshDevices()).rejects.toEqual({
      code: 'internal',
      message: expect.stringContaining('TailPilot shell'),
    });
    await expect(api.onDiscoveryUpdate(() => undefined)).rejects.toMatchObject({ code: 'internal' });
  });
});
