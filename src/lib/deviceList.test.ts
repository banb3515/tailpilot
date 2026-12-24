import { describe, expect, it } from 'vitest';
import {
  groupDevices,
  mergePartial,
  removeDeviceEdit,
  renameDeviceEdit,
  upsertDeviceEdit,
} from './deviceList';
import { makeDevice } from '../test/factories';

const online = makeDevice({ id: 'https://b.tail1234.ts.net:7443', name: 'Bravo' });
const onlineFirst = makeDevice({ id: 'https://a.tail1234.ts.net:7443', name: 'alpha' });
const pairing = makeDevice({ id: 'http://192.168.0.10:7444', name: 'Pairing', status: 'needsPairing' });
const probing = makeDevice({ id: 'https://c.tail1234.ts.net:7443', name: 'Checking', status: 'probing' });
const offline = makeDevice({ id: 'https://d.tail1234.ts.net:7443', name: 'Gone', status: 'offline' });

describe('groupDevices', () => {
  it('groups by status in the order online, needsPairing, probing, offline', () => {
    const groups = groupDevices([offline, probing, pairing, online]);

    expect(groups.map((group) => group.status)).toEqual(['online', 'needsPairing', 'probing', 'offline']);
  });

  it('sorts each group by name without regard to case', () => {
    const groups = groupDevices([online, onlineFirst]);

    expect(groups[0].devices.map((device) => device.name)).toEqual(['alpha', 'Bravo']);
  });

  it('sorts numbered names in natural order', () => {
    const node10 = makeDevice({ id: 'https://n10.tail1234.ts.net:7443', name: 'node-10' });
    const node2 = makeDevice({ id: 'https://n2.tail1234.ts.net:7443', name: 'node-2' });

    const groups = groupDevices([node10, node2]);

    expect(groups[0].devices.map((device) => device.name)).toEqual(['node-2', 'node-10']);
  });

  it('leaves out groups that have no devices', () => {
    expect(groupDevices([offline]).map((group) => group.status)).toEqual(['offline']);
    expect(groupDevices([])).toEqual([]);
  });

  it('does not reorder the array it was given', () => {
    const input = [online, onlineFirst];

    groupDevices(input);

    expect(input).toEqual([online, onlineFirst]);
  });
});

describe('mergePartial', () => {
  it('keeps a known device in place while the new run still reports it as probing', () => {
    const reprobing = { ...online, status: 'probing' as const, latencyMs: null };

    expect(mergePartial([online], [reprobing])).toEqual([online]);
  });

  it('takes the new result once the probe has finished', () => {
    const nowOffline = { ...online, status: 'offline' as const, latencyMs: null };

    expect(mergePartial([online], [nowOffline])).toEqual([nowOffline]);
  });

  it('keeps devices the partial report has not reached yet', () => {
    expect(mergePartial([online, offline], [online])).toEqual([online, offline]);
  });

  it('appends devices seen for the first time', () => {
    expect(mergePartial([online], [online, probing])).toEqual([online, probing]);
  });

  it('shows a first-time probing device as probing', () => {
    expect(mergePartial([], [probing])).toEqual([probing]);
  });
});

describe('local edits', () => {
  it('upsert replaces a known device and appends an unknown one', () => {
    const renamed = { ...online, name: 'Renamed' };

    expect(upsertDeviceEdit(renamed)([online, offline])).toEqual([renamed, offline]);
    expect(upsertDeviceEdit(probing)([online])).toEqual([online, probing]);
  });

  it('rename sets the alias and the shown name', () => {
    const [result] = renameDeviceEdit(online.id, 'Studio')([online]);

    expect(result).toMatchObject({ alias: 'Studio', name: 'Studio' });
  });

  it('clearing the alias keeps the current name until discovery reports the real one', () => {
    const aliased = { ...online, alias: 'Studio', name: 'Studio' };

    const [result] = renameDeviceEdit(online.id, null)([aliased]);

    expect(result).toMatchObject({ alias: null, name: 'Studio' });
  });

  it('remove drops a device that was only saved', () => {
    const savedOnly = makeDevice({ sources: ['saved'], saved: true });

    expect(removeDeviceEdit(savedOnly.id)([savedOnly])).toEqual([]);
  });

  it('remove keeps a device that discovery still finds, without the saved mark', () => {
    const discovered = makeDevice({ sources: ['tailscale', 'saved'], saved: true, alias: 'Mine' });

    const [result] = removeDeviceEdit(discovered.id)([discovered]);

    expect(result).toMatchObject({ saved: false, alias: null, sources: ['tailscale'] });
  });
});
