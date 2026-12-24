import { describe, expect, it } from 'vitest';
import { needsLanConfirmation } from './lanTrust';
import type { DeviceSource } from './types';

describe('needsLanConfirmation', () => {
  it('asks for a device that only announced itself on the local network', () => {
    expect(needsLanConfirmation({ saved: false, sources: ['mdns'] })).toBe(true);
  });

  it.each<[string, boolean, DeviceSource[]]>([
    ['it is saved', true, ['mdns']],
    ['it is saved and discovered', true, ['mdns', 'saved']],
    ['Tailscale also knows it', false, ['tailscale', 'mdns']],
    ['it came from Tailscale', false, ['tailscale']],
    ['it came from another host', false, ['peers']],
    ['nothing vouches for it at all', false, []],
  ])('does not ask when %s', (_label, saved, sources) => {
    expect(needsLanConfirmation({ saved, sources })).toBe(false);
  });
});
