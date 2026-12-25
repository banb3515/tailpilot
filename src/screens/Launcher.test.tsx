import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS, EVENTS } from '../lib/backend';
import { makeDevice, makeHostDetails, makeLanDevice, makeReport, makeViewer } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac', saved: true, sources: ['tailscale', 'saved'] });
const studio = makeDevice({
  id: 'https://studio.tail1234.ts.net:7443',
  name: 'Studio Mac',
  hostLabel: 'studio.tail1234.ts.net',
  latencyMs: 120,
  networkPath: 'relay:tok',
});
const livingRoom = makeLanDevice({ status: 'needsPairing' });
const checking = makeDevice({
  id: 'https://new.tail1234.ts.net:7443',
  name: 'New box',
  hostLabel: 'new.tail1234.ts.net',
  status: 'probing',
  latencyMs: null,
  networkPath: null,
});
const travel = makeDevice({
  id: 'https://travel.tail1234.ts.net:7443',
  name: 'Travel MacBook',
  hostLabel: 'travel.tail1234.ts.net',
  deviceType: 'laptop',
  status: 'offline',
  latencyMs: null,
  networkPath: null,
  lastSeen: new Date(Date.now() - 3 * 24 * 60 * 60 * 1000).toISOString(),
});

const everyStatus = makeReport({ devices: [travel, checking, livingRoom, studio, desk] });

function namesIn(groupName: RegExp): string[] {
  const group = screen.getByRole('region', { name: groupName });
  return within(group)
    .getAllByRole('heading', { level: 3 })
    .map((heading) => heading.textContent ?? '');
}

function rowOf(name: string): HTMLElement {
  const row = screen.getByRole('heading', { level: 3, name }).closest('li');
  if (!row) throw new Error(`no row for ${name}`);
  return row;
}

describe('device list', () => {
  it('groups devices by status with the Korean group names', async () => {
    renderApp({ report: everyStatus });

    await screen.findByRole('region', { name: /연결 가능/ });

    expect(namesIn(/연결 가능/)).toEqual(['Desk iMac', 'Studio Mac']);
    expect(namesIn(/인증 필요/)).toEqual(['Living room PC']);
    expect(namesIn(/확인 중/)).toEqual(['New box']);
    expect(namesIn(/오프라인/)).toEqual(['Travel MacBook']);
    const groups = within(screen.getByRole('main')).getAllByRole('region');
    expect(groups.map((group) => group.getAttribute('class'))).toEqual([
      'device-group device-group--online',
      'device-group device-group--needsPairing',
      'device-group device-group--probing',
      'device-group device-group--offline',
    ]);
  });

  it('shows the OS, the host label and the network path of a device', async () => {
    renderApp({ report: everyStatus });

    const deskRow = within(await waitFor(() => rowOf('Desk iMac')));
    expect(deskRow.getByText('macOS')).toBeInTheDocument();
    expect(deskRow.getByText('desk.tail1234.ts.net')).toBeInTheDocument();
    expect(deskRow.getByText('직접 연결 · 39ms')).toBeInTheDocument();

    expect(within(rowOf('Studio Mac')).getByText('릴레이 · 120ms')).toBeInTheDocument();
    expect(within(rowOf('Living room PC')).getByText('LAN · 4ms')).toBeInTheDocument();
    expect(within(rowOf('Living room PC')).getByText('코드 필요')).toBeInTheDocument();
    expect(within(rowOf('Travel MacBook')).getByText(/오프라인 · 마지막 접속 (3일 전|그끄저께)/)).toBeInTheDocument();
  });

  it('paints the last known list from get_devices before discovery finishes', async () => {
    renderApp({
      configure: (backend) =>
        backend
          .on(COMMANDS.getDevices, () => makeReport({ devices: [desk], startedAt: 1 }))
          .on(COMMANDS.refreshDevices, () => new Promise(() => undefined)),
    });

    expect(await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
  });
});

describe('connecting', () => {
  it('opens the viewer for the device whose button was pressed', async () => {
    const { backend, user } = renderApp({ report: everyStatus });

    await user.click(await screen.findByRole('button', { name: 'Studio Mac 연결' }));

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([
      { command: 'open_viewer', args: { id: studio.id } },
    ]);
  });

  it('connects when Enter is pressed on a focused row', async () => {
    const { backend, user } = renderApp({ report: everyStatus });
    const row = await waitFor(() => rowOf('Living room PC'));

    row.focus();
    await user.keyboard('{Enter}');

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([
      { command: 'open_viewer', args: { id: livingRoom.id } },
    ]);
  });

  it('moves between rows with the arrow keys', async () => {
    const { user } = renderApp({ report: everyStatus });
    const first = await waitFor(() => rowOf('Desk iMac'));

    first.focus();
    await user.keyboard('{ArrowDown}');
    expect(rowOf('Studio Mac')).toHaveFocus();

    await user.keyboard('{ArrowDown}{ArrowUp}{ArrowUp}');
    expect(first).toHaveFocus();
  });

  it('connects on double click', async () => {
    const { backend, user } = renderApp({ report: everyStatus });

    await user.dblClick(within(await waitFor(() => rowOf('Desk iMac'))).getByText('desk.tail1234.ts.net'));

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: desk.id } }]);
  });

  it('reports a failed open_viewer with the mapped message', async () => {
    const { user } = renderApp({
      report: everyStatus,
      configure: (backend) =>
        backend.on(COMMANDS.openViewer, () => Promise.reject({ code: 'notFound', message: 'gone' })),
    });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 연결' }));

    expect(await screen.findByText(prose('장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.'))).toBeInTheDocument();
  });
});

describe('viewer state', () => {
  it('marks a device with a connected viewer and offers to show its window', async () => {
    const { backend, user } = renderApp({
      report: everyStatus,
      configure: (fake) => fake.on(COMMANDS.listViewers, () => [makeViewer({ id: desk.id })]),
    });

    const row = within(await waitFor(() => rowOf('Desk iMac')));
    expect(await row.findByText('연결됨')).toBeInTheDocument();
    expect(row.getByText(/H265 · 2560×1440 · 60fps/)).toBeInTheDocument();

    await user.click(row.getByRole('button', { name: 'Desk iMac 창 보기' }));
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: desk.id } }]);
  });

  it('follows viewer://state events', async () => {
    const { backend } = renderApp({ report: everyStatus });
    const row = within(await waitFor(() => rowOf('Studio Mac')));
    await waitFor(() => expect(backend.listenerCount(EVENTS.viewerState)).toBe(1));

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: studio.id, phase: 'connecting', codec: null })));
    expect(row.getByText('연결 중')).toBeInTheDocument();
    expect(row.getByRole('button', { name: 'Studio Mac 창 보기' })).toBeInTheDocument();

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: studio.id, phase: 'connected' })));
    expect(row.getByText('연결됨')).toBeInTheDocument();

    act(() => backend.emit(EVENTS.viewerState, makeViewer({ id: studio.id, phase: 'closed' })));
    expect(row.queryByText('연결됨')).not.toBeInTheDocument();
    expect(row.getByRole('button', { name: 'Studio Mac 연결' })).toBeInTheDocument();
  });
});

describe('row menu', () => {
  async function openMenu(user: ReturnType<typeof renderApp>['user'], name: string) {
    await user.click(await screen.findByRole('button', { name: `${name} 더 보기` }));
    return screen.getByRole('menu');
  }

  const itemNames = (menu: HTMLElement) =>
    within(menu)
      .getAllByRole('menuitem')
      .map((item) => item.textContent);

  it('offers removal only for saved devices and disconnect only with a viewer', async () => {
    const { user } = renderApp({
      report: everyStatus,
      configure: (fake) => fake.on(COMMANDS.listViewers, () => [makeViewer({ id: desk.id })]),
    });
    await within(await waitFor(() => rowOf('Desk iMac'))).findByText('연결됨');

    expect(itemNames(await openMenu(user, 'Desk iMac'))).toEqual([
      '모니터 선택…',
      '이름 바꾸기…',
      '주소 복사',
      '연결 끊기',
      '목록에서 삭제…',
    ]);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Desk iMac 더 보기' })).toHaveFocus();

    expect(itemNames(await openMenu(user, 'Studio Mac'))).toEqual(['모니터 선택…', '이름 바꾸기…', '주소 복사']);
  });

  it('passes the chosen display to open_viewer', async () => {
    const { backend, user } = renderApp({
      report: everyStatus,
      configure: (fake) => fake.on(COMMANDS.hostDetails, () => makeHostDetails()),
    });

    await openMenu(user, 'Desk iMac');
    await user.click(screen.getByRole('menuitem', { name: '모니터 선택…' }));

    const dialog = await screen.findByRole('dialog', { name: '모니터 선택' });
    expect(backend.callsTo(COMMANDS.hostDetails)).toEqual([{ command: 'host_details', args: { id: desk.id } }]);
    expect(await within(dialog).findByText('5120×2880 · 60Hz')).toBeInTheDocument();
    expect(within(dialog).getByText('주 모니터')).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: /Side Monitor/ }));

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([
      { command: 'open_viewer', args: { id: desk.id, displayId: '2' } },
    ]);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('offers the default display when the display list cannot be loaded', async () => {
    const { backend, user } = renderApp({
      report: everyStatus,
      configure: (fake) =>
        fake.on(COMMANDS.hostDetails, () => Promise.reject({ code: 'unreachable', message: 'timeout' })),
    });

    await openMenu(user, 'Desk iMac');
    await user.click(screen.getByRole('menuitem', { name: '모니터 선택…' }));
    const dialog = await screen.findByRole('dialog', { name: '모니터 선택' });

    expect(await within(dialog).findByRole('alert')).toHaveTextContent('장치가 응답하지 않습니다.');
    await user.click(within(dialog).getByRole('button', { name: '기본 모니터로 연결' }));

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: desk.id } }]);
  });

  it('renames a device and shows the new name right away', async () => {
    const { backend, user } = renderApp({
      report: everyStatus,
      configure: (fake) => fake.on(COMMANDS.renameHost, () => undefined),
    });

    await openMenu(user, 'Desk iMac');
    await user.click(screen.getByRole('menuitem', { name: '이름 바꾸기…' }));
    const input = await screen.findByRole('textbox', { name: '표시 이름' });
    expect(input).toHaveValue('Desk iMac');

    await user.clear(input);
    await user.type(input, '작업실{Enter}');

    expect(await screen.findByRole('heading', { level: 3, name: '작업실' })).toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.renameHost)).toEqual([
      { command: 'rename_host', args: { id: desk.id, alias: '작업실' } },
    ]);
  });

  it('removes a saved device after confirmation', async () => {
    const savedOnly = makeLanDevice({ sources: ['saved'], status: 'offline', latencyMs: null });
    const { backend, user } = renderApp({
      report: makeReport({ devices: [desk, savedOnly] }),
      configure: (fake) => fake.on(COMMANDS.removeHost, () => undefined),
    });

    await openMenu(user, 'Living room PC');
    await user.click(screen.getByRole('menuitem', { name: '목록에서 삭제…' }));
    const dialog = await screen.findByRole('dialog', { name: '목록에서 삭제' });
    expect(within(dialog).getByRole('button', { name: '취소' })).toHaveFocus();

    await user.click(within(dialog).getByRole('button', { name: '삭제' }));

    await waitFor(() => expect(screen.queryByRole('heading', { level: 3, name: 'Living room PC' })).not.toBeInTheDocument());
    expect(backend.callsTo(COMMANDS.removeHost)).toEqual([
      { command: 'remove_host', args: { id: savedOnly.id } },
    ]);
  });

  it('copies the address of a device', async () => {
    const { user } = renderApp({ report: everyStatus });

    await openMenu(user, 'Studio Mac');
    await user.click(screen.getByRole('menuitem', { name: '주소 복사' }));

    expect(await screen.findByText('주소를 복사했습니다')).toBeInTheDocument();
    await expect(navigator.clipboard.readText()).resolves.toBe(studio.origin);
  });

  it('closes the viewer from the menu', async () => {
    const { backend, user } = renderApp({
      report: everyStatus,
      configure: (fake) => fake.on(COMMANDS.listViewers, () => [makeViewer({ id: desk.id })]),
    });
    await within(await waitFor(() => rowOf('Desk iMac'))).findByText('연결됨');

    await openMenu(user, 'Desk iMac');
    await user.click(screen.getByRole('menuitem', { name: '연결 끊기' }));

    expect(backend.callsTo(COMMANDS.closeViewer)).toEqual([{ command: 'close_viewer', args: { id: desk.id } }]);
  });

  it('moves through the menu with the arrow keys', async () => {
    const { user } = renderApp({ report: everyStatus });

    await openMenu(user, 'Studio Mac');
    expect(screen.getByRole('menuitem', { name: '모니터 선택…' })).toHaveFocus();

    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('menuitem', { name: '이름 바꾸기…' })).toHaveFocus();
    await user.keyboard('{End}');
    expect(screen.getByRole('menuitem', { name: '주소 복사' })).toHaveFocus();
    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('menuitem', { name: '모니터 선택…' })).toHaveFocus();
  });
});

describe('language', () => {
  it('renders the English screen', async () => {
    renderApp({ report: everyStatus, locale: 'en' });

    expect(await screen.findByRole('region', { name: /Available/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Add device' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Connect to Desk iMac' })).toHaveTextContent('Connect');
  });
});
