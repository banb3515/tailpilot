import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS, EVENTS } from '../lib/backend';
import { TAILSCALE_DNS_ADMIN_URL, TAILSCALE_DOWNLOAD_URL } from '../lib/notices';
import type { DiscoveryReport, ProviderState, TailnetInfo } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import { TAILNET_OK, makeDevice, makeLanDevice, makeReport, makeTailscaleStatus } from '../test/factories';
import type { FakeBackend } from '../test/fakeBackend';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

function tailnet(provider: ProviderState, httpsEnabled: boolean | null = null): TailnetInfo {
  return { provider, suffix: null, selfName: null, httpsEnabled };
}

const desk = makeDevice({ name: 'Desk iMac' });

/** `tailscale_status` 를 읽지 못하는 셸. 상태 줄이 말해 줄 수 없으므로 탐색 결과의 알림이 대신 나온다. */
function withoutTailscaleStatus(backend: FakeBackend): void {
  backend.on(COMMANDS.tailscaleStatus, () => Promise.reject({ code: 'internal', message: 'no such command' }));
}

const tailscaleLine = () => within(screen.getByRole('region', { name: 'Tailscale' }));

describe('before the first results', () => {
  it('says it is still checking Tailscale and looking for devices', () => {
    renderApp({
      configure: (backend) =>
        backend
          .on(COMMANDS.refreshDevices, () => new Promise(() => undefined))
          .on(COMMANDS.tailscaleStatus, () => new Promise(() => undefined)),
    });

    expect(tailscaleLine().getByText('Tailscale 확인 중')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '장치를 찾는 중입니다' })).toBeInTheDocument();
  });
});

describe('empty and degraded states', () => {
  it('explains that nothing was found and offers the next steps', async () => {
    const { user } = renderApp();

    expect(await screen.findByRole('heading', { name: '연결할 수 있는 장치가 없습니다' })).toBeInTheDocument();
    const main = within(screen.getByRole('main'));
    expect(main.getByRole('button', { name: '다시 찾기' })).toBeInTheDocument();

    await user.click(main.getByRole('button', { name: '장치 추가' }));
    expect(screen.getByRole('dialog', { name: '장치 추가' })).toBeInTheDocument();
  });

  it('leaves the Tailscale state to the status line instead of repeating it in the list', async () => {
    renderApp({
      report: makeReport({ tailnet: tailnet({ state: 'notRunning', detail: 'Stopped' }) }),
      configure: (backend) =>
        backend.on(COMMANDS.tailscaleStatus, () => makeTailscaleStatus({ phase: 'stopped', canConnect: true })),
    });

    expect(await tailscaleLine().findByText('Tailscale 연결이 꺼져 있습니다')).toBeInTheDocument();
    const main = within(screen.getByRole('main'));
    expect(await main.findByRole('heading', { name: '연결할 수 있는 장치가 없습니다' })).toBeInTheDocument();
    expect(main.queryByRole('heading', { name: 'Tailscale 이 실행 중이 아닙니다' })).not.toBeInTheDocument();
    expect(main.getByRole('button', { name: '장치 추가' })).toBeInTheDocument();
  });

  it('explains that Tailscale is not running when the status line cannot say so', async () => {
    renderApp({
      report: makeReport({ tailnet: tailnet({ state: 'notRunning', detail: 'Stopped' }) }),
      configure: withoutTailscaleStatus,
    });

    const main = within(screen.getByRole('main'));
    expect(await main.findByRole('heading', { name: 'Tailscale 이 실행 중이 아닙니다' })).toBeInTheDocument();
    expect(main.getByText(/같은 네트워크의 장치는 주소로 직접 추가할 수 있습니다/)).toBeInTheDocument();
    expect(main.getByText('상태: Stopped')).toBeInTheDocument();
    expect(main.getByRole('button', { name: '장치 추가' })).toBeInTheDocument();
  });

  it('explains that Tailscale is not installed when the status line cannot say so', async () => {
    const { backend, user } = renderApp({
      report: makeReport({ tailnet: tailnet({ state: 'notInstalled' }) }),
      configure: withoutTailscaleStatus,
    });

    const main = within(screen.getByRole('main'));
    expect(await main.findByRole('heading', { name: 'Tailscale 을 찾지 못했습니다' })).toBeInTheDocument();
    expect(main.getByRole('button', { name: '장치 추가' })).toBeInTheDocument();

    await user.click(main.getByRole('link', { name: 'Tailscale 내려받기' }));
    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([
      { command: 'open_external', args: { url: TAILSCALE_DOWNLOAD_URL } },
    ]);
  });

  it('explains on an unsupported platform that one Tailscale device finds the rest', async () => {
    renderApp({ report: makeReport({ tailnet: tailnet({ state: 'unsupported' }), mdns: { state: 'unsupported' } }) });

    const main = within(screen.getByRole('main'));
    expect(
      await main.findByRole('heading', { name: '이 기기에서는 Tailscale 장치 목록을 직접 읽을 수 없습니다' }),
    ).toBeInTheDocument();
    expect(
      main.getByText(prose(/^Tailscale 장치 하나를 전체 이름으로 추가하세요\. 예: desk\.tail1234\.ts\.net 나머지 장치는/)),
    ).toBeInTheDocument();
    expect(main.getByText(/나머지 장치는 그 장치를 통해 찾습니다/)).toBeInTheDocument();
    expect(main.getByRole('button', { name: '장치 추가' })).toBeInTheDocument();
  });

  it('shows the provider error with its detail and a retry', async () => {
    renderApp({ report: makeReport({ tailnet: tailnet({ state: 'error', detail: 'timed out after 8s' }) }) });

    const main = within(screen.getByRole('main'));
    expect(await main.findByRole('heading', { name: 'Tailscale 장치 목록을 읽지 못했습니다' })).toBeInTheDocument();
    expect(main.getByText('상태: timed out after 8s')).toBeInTheDocument();
    expect(main.getByRole('button', { name: '다시 시도' })).toBeInTheDocument();
  });

  it('keeps the list and shows a banner when devices exist', async () => {
    renderApp({
      report: makeReport({
        devices: [makeLanDevice()],
        tailnet: tailnet({ state: 'notRunning', detail: 'NeedsLogin' }),
      }),
      configure: withoutTailscaleStatus,
    });

    expect(await screen.findByRole('heading', { level: 3, name: 'Living room PC' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Tailscale 이 실행 중이 아닙니다' })).toBeInTheDocument();
    expect(screen.getByText('상태: NeedsLogin')).toBeInTheDocument();
  });

  it('shows a discovery failure and retries on request', async () => {
    let attempts = 0;
    const { backend, user } = renderApp({
      configure: (fake) =>
        fake.on(COMMANDS.refreshDevices, () => {
          attempts += 1;
          if (attempts === 1) return Promise.reject({ code: 'internal', message: 'discovery crashed' });
          return makeReport({ devices: [desk] });
        }),
    });

    expect(await screen.findByRole('heading', { name: '장치를 찾지 못했습니다' })).toBeInTheDocument();
    expect(screen.getByText(prose('문제가 생겼습니다. 잠시 뒤 다시 시도하세요.'))).toBeInTheDocument();
    expect(screen.getByText('자세히: discovery crashed')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: '다시 시도' }));

    expect(await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: '장치를 찾지 못했습니다' })).not.toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);
  });

  it('keeps keyboard focus on the retry button while it searches again', async () => {
    // 버튼을 `disabled` 로 막으면 누르는 순간 포커스가 문서 바탕으로 떨어져, 다시 시도하려면 버튼을 다시 찾아가야 한다.
    const second = createDeferred<DiscoveryReport>();
    let attempts = 0;
    const { backend, user } = renderApp({
      configure: (fake) =>
        fake.on(COMMANDS.refreshDevices, () => {
          attempts += 1;
          return attempts === 2 ? second.promise : Promise.reject({ code: 'internal', message: 'discovery crashed' });
        }),
    });
    const retry = await screen.findByRole('button', { name: '다시 시도' });

    retry.focus();
    await user.keyboard('{Enter}');

    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2));
    expect(retry).toHaveAttribute('aria-disabled', 'true');
    expect(retry).toHaveFocus();
    // 찾는 동안 또 눌러도 탐색이 겹치지 않는다.
    await user.keyboard('{Enter}');
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);

    await act(async () => second.reject({ code: 'internal', message: 'discovery crashed again' }));

    expect(await screen.findByText('자세히: discovery crashed again')).toBeInTheDocument();
    const again = screen.getByRole('button', { name: '다시 시도' });
    expect(again).toHaveFocus();
    expect(again).not.toHaveAttribute('aria-disabled', 'true');
  });

  it('moves focus to the list when the retry button that had it goes away after a search that worked', async () => {
    let attempts = 0;
    const { user } = renderApp({
      configure: (fake) =>
        fake.on(COMMANDS.refreshDevices, () => {
          attempts += 1;
          if (attempts === 1) return Promise.reject({ code: 'internal', message: 'discovery crashed' });
          return makeReport({ devices: [desk] });
        }),
    });

    (await screen.findByRole('button', { name: '다시 시도' })).focus();
    await user.keyboard('{Enter}');

    expect(await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '다시 시도' })).not.toBeInTheDocument();
    expect(screen.getByRole('main')).toHaveFocus();
  });

  it('hints at HTTPS certificates and opens the DNS settings through open_external', async () => {
    const { backend, user } = renderApp({
      report: makeReport({ devices: [desk], tailnet: { ...TAILNET_OK, httpsEnabled: false } }),
    });

    expect(await screen.findByRole('heading', { name: 'Tailscale HTTPS 인증서가 꺼져 있습니다' })).toBeInTheDocument();
    await user.click(screen.getByRole('link', { name: 'DNS 설정 열기' }));

    expect(TAILSCALE_DNS_ADMIN_URL).toBe('https://login.tailscale.com/admin/dns');
    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([
      { command: 'open_external', args: { url: TAILSCALE_DNS_ADMIN_URL } },
    ]);
  });

  it('does not show the HTTPS hint when certificates are on or unknown', async () => {
    renderApp({ report: makeReport({ devices: [desk] }) });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    expect(screen.queryByRole('link', { name: 'DNS 설정 열기' })).not.toBeInTheDocument();
  });
});

describe('refresh policy', () => {
  function pendingRefresh() {
    const pending: Array<ReturnType<typeof createDeferred<DiscoveryReport>>> = [];
    const rendered = renderApp({
      configure: (backend) =>
        backend.on(COMMANDS.refreshDevices, () => {
          const deferred = createDeferred<DiscoveryReport>();
          pending.push(deferred);
          return deferred.promise;
        }),
    });
    return { ...rendered, pending };
  }

  it('refreshes on mount and never overlaps with a run in flight', async () => {
    const { backend, user, pending } = pendingRefresh();
    await waitFor(() => expect(pending).toHaveLength(1));

    await user.click(screen.getByRole('button', { name: '장치 찾는 중' }));
    await user.keyboard('{Control>}r{/Control}');
    fireEvent.focus(window);
    fireEvent(document, new Event('visibilitychange'));
    // 겹친 요청이 있었다면 셸 호출은 한 박자 뒤에 나간다. 그만큼 기다린 뒤에 센다.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(1);
    expect(screen.getByRole('button', { name: '장치 찾는 중' })).toHaveAttribute('aria-busy', 'true');

    await act(async () => pending[0].resolve(makeReport({ devices: [desk] })));
    await user.click(await screen.findByRole('button', { name: '새로 고침' }));

    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);
  });

  it('refreshes with Cmd/Ctrl+R, also while a Korean input method is active', async () => {
    const { backend, user, pending } = pendingRefresh();
    await waitFor(() => expect(pending).toHaveLength(1));
    await act(async () => pending[0].resolve(makeReport()));
    await screen.findByRole('button', { name: '새로 고침' });

    await user.keyboard('{Meta>}r{/Meta}');
    expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(2);

    await act(async () => pending[1].resolve(makeReport()));
    await screen.findByRole('button', { name: '새로 고침' });
    fireEvent.keyDown(window, { key: 'ㄱ', code: 'KeyR', ctrlKey: true });
    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(3));
  });

  it('keeps rows in place while a later discovery streams in', async () => {
    const { backend, pending } = pendingRefresh();
    await waitFor(() => expect(pending).toHaveLength(1));
    await act(async () => pending[0].resolve(makeReport({ devices: [desk], startedAt: 1 })));
    await screen.findByRole('region', { name: /연결 가능/ });

    act(() =>
      backend.emit(
        EVENTS.discoveryUpdate,
        makeReport({ devices: [{ ...desk, status: 'probing' }], complete: false, startedAt: 2 }),
      ),
    );

    expect(within(screen.getByRole('region', { name: /연결 가능/ })).getByText('Desk iMac')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: /확인 중/ })).not.toBeInTheDocument();

    act(() =>
      backend.emit(
        EVENTS.discoveryUpdate,
        makeReport({ devices: [{ ...desk, status: 'offline' }], complete: true, startedAt: 2 }),
      ),
    );

    expect(within(screen.getByRole('region', { name: /오프라인/ })).getByText('Desk iMac')).toBeInTheDocument();
  });

  it('shows devices as they are found during the first discovery', async () => {
    const { backend, pending } = pendingRefresh();
    await waitFor(() => expect(pending).toHaveLength(1));
    await waitFor(() => expect(backend.listenerCount(EVENTS.discoveryUpdate)).toBe(1));

    act(() => backend.emit(EVENTS.discoveryUpdate, makeReport({ devices: [desk], complete: false, startedAt: 5 })));

    expect(await screen.findByRole('heading', { level: 3, name: 'Desk iMac' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '장치 찾는 중' })).toBeInTheDocument();
  });

  it('announces discovery progress in a live region', async () => {
    const { pending } = pendingRefresh();
    await waitFor(() => expect(pending).toHaveLength(1));
    const live = screen.getAllByRole('status').find((region) => region.classList.contains('visually-hidden'));

    expect(live).toHaveAttribute('aria-live', 'polite');
    await waitFor(() => expect(live).toHaveTextContent('장치를 찾는 중입니다.'));

    await act(async () => pending[0].resolve(makeReport({ devices: [desk, makeLanDevice({ status: 'offline' })] })));
    await waitFor(() => expect(live).toHaveTextContent('장치 2대를 찾았습니다. 연결 가능 1대.'));
  });
});

describe('shortcuts and chrome', () => {
  it('opens the add dialog with Cmd/Ctrl+N and from the header button', async () => {
    const { user } = renderApp();
    await screen.findByRole('button', { name: '새로 고침' });

    await user.keyboard('{Control>}n{/Control}');
    expect(screen.getByRole('dialog', { name: '장치 추가' })).toBeInTheDocument();

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    const addButton = within(screen.getByRole('banner')).getByRole('button', { name: '장치 추가' });
    await user.click(addButton);
    expect(screen.getByRole('dialog', { name: '장치 추가' })).toBeInTheDocument();

    await user.keyboard('{Escape}');
    expect(addButton).toHaveFocus();
  });

  it('shows the app name, version and the verified upstream version', async () => {
    renderApp();

    expect(screen.getByRole('heading', { level: 1, name: 'TailPilot' })).toBeInTheDocument();
    const footer = within(screen.getByRole('contentinfo'));
    expect(await footer.findByText('TailPilot 0.1.1')).toBeInTheDocument();
    expect(footer.getByText('TailRemote v2.4.0 기준 확인')).toBeInTheDocument();
  });

  it('shows the platform shortcut in the refresh tooltip', async () => {
    renderApp();

    await waitFor(() => expect(screen.getByRole('button', { name: '새로 고침' })).toHaveAttribute('title', '새로 고침 (⌘R)'));
  });
});
