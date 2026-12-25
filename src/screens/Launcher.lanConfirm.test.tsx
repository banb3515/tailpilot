import { screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import { makeDevice, makeHostDetails, makeLanDevice, makeReport, makeViewer } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

/** 같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치. */
const stranger = makeLanDevice({
  origin: 'http://192.168.0.24:7444',
  name: 'Mac mini',
  hostLabel: '192.168.0.24:7444',
  sources: ['mdns'],
  saved: false,
});
const savedLan = makeLanDevice({ sources: ['mdns', 'saved'], saved: true });
const desk = makeDevice({ name: 'Desk iMac' });
const report = makeReport({ devices: [desk, stranger, savedLan] });

const confirmDialog = () => screen.findByRole('dialog', { name: '처음 보는 장치에 연결' });

describe('first connection to a device found only on the local network', () => {
  it('shows its name and address and opens the viewer only after confirmation', async () => {
    const { backend, user } = renderApp({ report });

    await user.click(await screen.findByRole('button', { name: 'Mac mini 연결' }));

    const dialog = await confirmDialog();
    expect(within(dialog).getByText(prose(/^「Mac mini」 장치는 같은 네트워크에서 스스로 알린 것만으로/))).toBeInTheDocument();
    expect(within(dialog).getByText('http://192.168.0.24:7444')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: '취소' })).toHaveFocus();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([]);

    await user.click(within(dialog).getByRole('button', { name: '연결' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: stranger.id } }]);
  });

  it('keeps the address and the buttons in view when the device announces a very long name', async () => {
    // 이 이름은 그 장치가 스스로 정한다. 길게 지어서 확인할 주소를 화면 밖으로 밀어내지 못하게 줄여서 보여 준다.
    const loud = makeLanDevice({
      origin: 'http://192.168.0.66:7444',
      name: `\u202E${'W'.repeat(400)}`,
      hostLabel: '192.168.0.66:7444',
      sources: ['mdns'],
      saved: false,
    });
    const { user } = renderApp({ report: makeReport({ devices: [loud] }) });

    await user.click(await screen.findByRole('button', { name: /연결$/ }));

    const dialog = await confirmDialog();
    const shown = `${'W'.repeat(64)}…`;
    expect(within(dialog).getByText(prose(new RegExp(`^「${shown}」 장치는`)))).toBeInTheDocument();
    expect(within(dialog).getByText(shown)).toBeInTheDocument();
    expect(within(dialog).queryByText(/W{65}/)).not.toBeInTheDocument();
    expect(dialog.textContent).not.toContain('\u202E');
    expect(within(dialog).getByText('http://192.168.0.66:7444')).toBeInTheDocument();
  });

  it('does not connect when the confirmation is cancelled', async () => {
    const { backend, user } = renderApp({ report });

    await user.click(await screen.findByRole('button', { name: 'Mac mini 연결' }));
    await user.click(within(await confirmDialog()).getByRole('button', { name: '취소' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([]);
  });

  it('also asks when the connection starts from the keyboard', async () => {
    const { backend, user } = renderApp({ report });
    const row = (await screen.findByRole('heading', { level: 3, name: 'Mac mini' })).closest('li');

    row?.focus();
    await user.keyboard('{Enter}');

    expect(await confirmDialog()).toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([]);
  });

  it('asks after a display was chosen and passes that display on', async () => {
    const { backend, user } = renderApp({
      report,
      configure: (fake) => fake.on(COMMANDS.hostDetails, () => makeHostDetails({ name: 'Mac mini' })),
    });

    await user.click(await screen.findByRole('button', { name: 'Mac mini 더 보기' }));
    await user.click(screen.getByRole('menuitem', { name: '모니터 선택…' }));
    await user.click(await within(await screen.findByRole('dialog', { name: '모니터 선택' })).findByRole('button', { name: /Side Monitor/ }));

    const dialog = await confirmDialog();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([]);
    await user.click(within(dialog).getByRole('button', { name: '연결' }));

    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([
      { command: 'open_viewer', args: { id: stranger.id, displayId: '2' } },
    ]);
  });

  it.each([
    ['a saved device found on the local network', 'Living room PC', savedLan.id],
    ['a device found through Tailscale', 'Desk iMac', desk.id],
  ])('connects to %s without asking', async (_label, name, id) => {
    const { backend, user } = renderApp({ report });

    await user.click(await screen.findByRole('button', { name: `${name} 연결` }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id } }]);
  });

  it('does not ask again to bring an already open window to the front', async () => {
    const { backend, user } = renderApp({
      report,
      configure: (fake) => fake.on(COMMANDS.listViewers, () => [makeViewer({ id: stranger.id })]),
    });

    await user.click(await screen.findByRole('button', { name: 'Mac mini 창 보기' }));

    await waitFor(() =>
      expect(backend.callsTo(COMMANDS.openViewer)).toEqual([{ command: 'open_viewer', args: { id: stranger.id } }]),
    );
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});
