import { describe, expect, it } from 'vitest';
import { INITIAL_DISCOVERY_STATE } from './discoveryState';
import type { DiscoveryState } from './discoveryState';
import { deriveNotices, deriveScreenStatus } from './notices';
import { TAILNET_OK, makeDevice, makeLanDevice } from '../test/factories';
import type { ProviderState, TailnetInfo } from './types';

function tailnet(provider: ProviderState, httpsEnabled: boolean | null = null): TailnetInfo {
  return { provider, suffix: null, selfName: null, httpsEnabled };
}

function settled(overrides: Partial<DiscoveryState>): DiscoveryState {
  return { ...INITIAL_DISCOVERY_STATE, settled: true, tailnet: TAILNET_OK, mdns: { state: 'ok' }, ...overrides };
}

const kinds = (state: DiscoveryState) => deriveNotices(state).map((notice) => notice.kind);

describe('deriveNotices', () => {
  it('has nothing to say when everything works', () => {
    expect(kinds(settled({ devices: [makeDevice()] }))).toEqual([]);
  });

  it.each([
    [{ state: 'notRunning', detail: 'Stopped' }, 'notRunning', 'Stopped'],
    [{ state: 'notInstalled' }, 'notInstalled', null],
    [{ state: 'unsupported' }, 'unsupported', null],
    [{ state: 'error', detail: 'timed out' }, 'providerError', 'timed out'],
  ] as const)('maps provider %j to the %s notice', (provider, kind, detail) => {
    const [notice] = deriveNotices(settled({ tailnet: tailnet(provider) }));

    expect(notice).toMatchObject({ kind, detail });
  });

  it('stops explaining the unsupported provider once a Tailscale device is known', () => {
    const state = settled({ tailnet: tailnet({ state: 'unsupported' }), devices: [makeDevice()] });

    expect(kinds(state)).toEqual([]);
  });

  it('keeps explaining the unsupported provider when only LAN devices are known', () => {
    const state = settled({ tailnet: tailnet({ state: 'unsupported' }), devices: [makeLanDevice()] });

    expect(kinds(state)).toEqual(['unsupported']);
  });

  it('hints at HTTPS certificates only when they are known to be off', () => {
    expect(kinds(settled({ tailnet: { ...TAILNET_OK, httpsEnabled: false } }))).toEqual(['httpsOff']);
    expect(kinds(settled({ tailnet: { ...TAILNET_OK, httpsEnabled: null } }))).toEqual([]);
  });

  it.each([
    [{ state: 'notRunning', detail: 'Stopped' }],
    [{ state: 'notInstalled' }],
  ] as const)('leaves %j to the Tailscale status line when that line is live', (provider) => {
    const state = settled({ tailnet: tailnet(provider) });

    expect(deriveNotices(state, { tailscalePhase: 'stopped' })).toEqual([]);
    expect(deriveNotices(state, { tailscalePhase: 'running' })).toEqual([]);
    expect(deriveNotices(state, { tailscalePhase: null })).toHaveLength(1);
    expect(deriveScreenStatus(state, { tailscalePhase: 'needsLogin' }).empty).toEqual({ kind: 'none' });
  });

  it('says only once that the Tailscale state could not be read', () => {
    const state = settled({ tailnet: tailnet({ state: 'error', detail: 'timed out' }) });

    expect(deriveNotices(state, { tailscalePhase: 'error' })).toEqual([]);
    expect(deriveNotices(state, { tailscalePhase: 'running' }).map((n) => n.kind)).toEqual(['providerError']);
  });

  it('still explains what the status line does not cover', () => {
    const line = { tailscalePhase: 'running' } as const;

    expect(deriveNotices(settled({ tailnet: tailnet({ state: 'unsupported' }) }), line).map((n) => n.kind)).toEqual([
      'unsupported',
    ]);
    expect(
      deriveNotices(settled({ tailnet: tailnet({ state: 'error', detail: 'timed out' }) }), line).map((n) => n.kind),
    ).toEqual(['providerError']);
    expect(deriveNotices(settled({ tailnet: { ...TAILNET_OK, httpsEnabled: false } }), line).map((n) => n.kind)).toEqual([
      'httpsOff',
    ]);
  });

  it('has nothing to say about a provider state this build does not know', () => {
    const drifted = tailnet({ state: 'needsLogin' } as unknown as ProviderState);

    expect(deriveNotices(settled({ tailnet: drifted }), { tailscalePhase: 'running' })).toEqual([]);
    expect(deriveNotices(settled({ tailnet: drifted }))).toEqual([]);
  });

  it('reports a failed refresh first, then an mDNS error last', () => {
    const state = settled({
      error: { code: 'internal', message: 'boom' },
      tailnet: tailnet({ state: 'notRunning', detail: 'Stopped' }),
      mdns: { state: 'error', detail: 'socket' },
    });

    expect(kinds(state)).toEqual(['refreshFailed', 'notRunning', 'mdnsError']);
  });
});

describe('deriveScreenStatus', () => {
  it('shows searching before the first discovery has finished', () => {
    expect(deriveScreenStatus(INITIAL_DISCOVERY_STATE).empty).toEqual({ kind: 'searching' });
  });

  it('shows the generic empty state when nothing was found', () => {
    expect(deriveScreenStatus(settled({})).empty).toEqual({ kind: 'none' });
  });

  it('makes the provider problem the empty state when there are no devices', () => {
    const status = deriveScreenStatus(settled({ tailnet: tailnet({ state: 'notInstalled' }, false) }));

    expect(status.empty).toMatchObject({ kind: 'notice', notice: { kind: 'notInstalled' } });
    expect(status.banners.map((notice) => notice.kind)).toEqual(['httpsOff']);
  });

  it('shows the failure instead of searching when the first refresh failed', () => {
    const status = deriveScreenStatus({ ...INITIAL_DISCOVERY_STATE, error: { code: 'internal', message: 'boom' } });

    expect(status.empty).toMatchObject({ kind: 'notice', notice: { kind: 'refreshFailed' } });
  });

  it('shows problems as banners above the list when there are devices', () => {
    const status = deriveScreenStatus(
      settled({ tailnet: tailnet({ state: 'notRunning', detail: 'Stopped' }), devices: [makeLanDevice()] }),
    );

    expect(status.empty).toBeNull();
    expect(status.banners.map((notice) => notice.kind)).toEqual(['notRunning']);
  });
});
