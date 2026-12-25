import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { COMMANDS } from '../lib/backend';
import { TAILSCALE_DNS_ADMIN_URL } from '../lib/notices';
import type { Device, TailnetInfo, TailscaleStatus } from '../lib/types';
import { TAILNET_OK, makeDevice, makeLanDevice, makeReport, makeTailscaleStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

describe('errors from the shell', () => {
  it('adds the raw message to the toast when the cause is unknown', async () => {
    const { user } = renderApp({
      report: makeReport({ devices: [desk] }),
      configure: (backend) =>
        backend.on(COMMANDS.openViewer, () => Promise.reject('open_viewer not allowed by ACL')),
    });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 연결' }));

    expect(
      await screen.findByText(prose('문제가 생겼습니다. 잠시 뒤 다시 시도하세요. 자세히: open_viewer not allowed by ACL')),
    ).toBeInTheDocument();
  });

  it('keeps the screen up when the shell reports a Tailscale state this build does not know', async () => {
    const drifted = { ...TAILNET_OK, provider: { state: 'needsLogin' } } as unknown as TailnetInfo;
    const driftedStatus = { ...makeTailscaleStatus(), phase: 'hibernating' } as unknown as TailscaleStatus;
    renderApp({
      report: makeReport({ devices: [desk], tailnet: drifted }),
      configure: (backend) => backend.on(COMMANDS.tailscaleStatus, () => driftedStatus),
    });

    expect(await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));
    expect(await line.findByText('Tailscale 상태 모름')).toBeInTheDocument();
    // 모르는 상태에서는 아무 일도 시키지 않는다. 다시 읽어 보는 것만 권한다.
    expect(line.getByRole('button', { name: '다시 확인' })).toBeInTheDocument();
  });

  it('shows a device whose OS this build does not know without an OS label', async () => {
    const drifted = { ...desk, os: 'freebsd' } as unknown as Device;
    renderApp({ report: makeReport({ devices: [drifted] }) });

    const row = (await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).closest('li');
    expect(row?.querySelector('.device__os')).toBeNull();
  });

  it('shows a recovery screen instead of a blank window when a report cannot be drawn', async () => {
    // React 가 잡힌 오류를 콘솔에 남긴다. 테스트 출력에는 필요 없다.
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    // 이름이 없는 장치 둘은 이름순으로 놓을 수 없어서 목록을 그리다가 오류가 난다.
    const nameless = (id: string) => ({ ...desk, id, origin: id, name: undefined }) as unknown as Device;
    renderApp({
      report: makeReport({ devices: [nameless('https://a.tail1234.ts.net:7443'), nameless('https://b.tail1234.ts.net:7443')] }),
    });

    expect(await screen.findByRole('heading', { name: '화면을 표시하지 못했습니다' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '다시 불러오기' })).toBeInTheDocument();
  });
});

describe('focus after a dialog closes', () => {
  it('moves to the list when the row that opened the dialog is gone', async () => {
    const savedOnly = makeLanDevice({ sources: ['saved'], status: 'offline', latencyMs: null });
    const { user } = renderApp({
      report: makeReport({ devices: [desk, savedOnly] }),
      configure: (backend) => backend.on(COMMANDS.removeHost, () => undefined),
    });

    await user.click(await screen.findByRole('button', { name: 'Living room PC 더 보기' }));
    await user.click(screen.getByRole('menuitem', { name: '목록에서 삭제…' }));
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: '삭제' }));

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(screen.getByRole('main')).toHaveFocus();
  });

  it('returns to the row menu button when the row is still there', async () => {
    const { user } = renderApp({ report: makeReport({ devices: [desk] }) });

    await user.click(await screen.findByRole('button', { name: 'Desk iMac 더 보기' }));
    await user.click(screen.getByRole('menuitem', { name: '이름 바꾸기…' }));
    await screen.findByRole('dialog', { name: '이름 바꾸기' });
    await user.keyboard('{Escape}');

    expect(screen.getByRole('button', { name: 'Desk iMac 더 보기' })).toHaveFocus();
  });
});

describe('help links', () => {
  it('hands a middle click to open_external instead of letting the window navigate', async () => {
    const { backend } = renderApp({
      report: makeReport({ devices: [desk], tailnet: { ...TAILNET_OK, httpsEnabled: false } }),
    });
    const link = await screen.findByRole('link', { name: 'DNS 설정 열기' });

    const wasNotPrevented = fireEvent(link, new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }));

    expect(wasNotPrevented).toBe(false);
    await waitFor(() =>
      expect(backend.callsTo(COMMANDS.openExternal)).toEqual([
        { command: 'open_external', args: { url: TAILSCALE_DNS_ADMIN_URL } },
      ]),
    );
  });
});

describe('English announcements', () => {
  it('reads correctly for a single device', async () => {
    renderApp({ report: makeReport({ devices: [desk] }), locale: 'en' });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });

    await waitFor(() => expect(screen.getByText('Devices found: 1. Available: 1.')).toBeInTheDocument());
  });
});
