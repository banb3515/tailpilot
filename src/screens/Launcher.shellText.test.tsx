// 셸이 한국어로만 쓴 설명 문구는 영어 화면에 그대로 나오면 안 된다.
// 호스트·Tailscale·OS 가 준 영어 문구는 어느 언어에서나 그대로 보인다.

import { screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { ProviderState, TailnetInfo } from '../lib/types';
import type { FakeBackend } from '../test/fakeBackend';
import { makeDevice, makeLocalHostStatus, makeReport, makeTailscaleStatus } from '../test/factories';
import { paragraphsText, prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const HANGUL = /[\u3131-\u318E\uAC00-\uD7A3]/;

function tailnet(provider: ProviderState): TailnetInfo {
  return { provider, suffix: null, selfName: null, httpsEnabled: null };
}

/** `tailscale_status` 를 읽지 못하는 셸. 상태 줄이 말해 줄 수 없으므로 탐색 결과의 알림이 대신 나온다. */
function withoutTailscaleStatus(backend: FakeBackend): FakeBackend {
  return backend.on(COMMANDS.tailscaleStatus, () => Promise.reject({ code: 'internal', message: 'no such command' }));
}

const failDiscovery = (message: string) => (backend: FakeBackend) =>
  backend.on(COMMANDS.refreshDevices, () => Promise.reject({ code: 'internal', message }));

describe('details the shell wrote in Korean', () => {
  it('are left out of the discovery failure on the English screen', async () => {
    renderApp({ locale: 'en', configure: failDiscovery('탐색 결과가 없습니다') });

    expect(await screen.findByRole('heading', { name: 'Device discovery failed' })).toBeInTheDocument();
    expect(screen.getByText(prose('Something went wrong. Try again in a moment.'))).toBeInTheDocument();
    expect(screen.queryByText(/Details:/)).not.toBeInTheDocument();
    expect(screen.getByRole('main').textContent).not.toMatch(HANGUL);
  });

  it('are shown with the discovery failure on the Korean screen', async () => {
    renderApp({ locale: 'ko', configure: failDiscovery('탐색 결과가 없습니다') });

    expect(await screen.findByText('자세히: 탐색 결과가 없습니다')).toBeInTheDocument();
  });

  it('are left out of a Tailscale notice in the list on the English screen', async () => {
    const detail = 'Tailscale 이 제한 시간 안에 응답하지 않았습니다';
    renderApp({
      locale: 'en',
      report: makeReport({ tailnet: tailnet({ state: 'error', detail }) }),
      configure: withoutTailscaleStatus,
    });

    const main = within(screen.getByRole('main'));
    expect(await main.findByRole('heading', { name: 'The Tailscale device list could not be read' })).toBeInTheDocument();
    expect(main.queryByText(/State:/)).not.toBeInTheDocument();
    expect(screen.getByRole('main').textContent).not.toMatch(HANGUL);
  });

  it('are left out of the Tailscale line on the English screen, together with the button that would reveal them', async () => {
    renderApp({
      locale: 'en',
      report: makeReport({ devices: [desk] }),
      configure: (backend) =>
        backend.on(COMMANDS.tailscaleStatus, () =>
          makeTailscaleStatus({ phase: 'error', detail: 'Tailscale 상태를 해석하지 못했습니다' }),
        ),
    });
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));

    expect(await line.findByText('The Tailscale state could not be read')).toBeInTheDocument();
    expect(line.queryByRole('button', { name: 'Details' })).not.toBeInTheDocument();
    expect(line.getByRole('button', { name: 'Check again' })).toBeInTheDocument();
  });

  it('are left out of the add dialog on the English screen', async () => {
    const { user } = renderApp({
      locale: 'en',
      report: makeReport({ devices: [desk] }),
      configure: (backend) =>
        backend.on(COMMANDS.addHost, () =>
          Promise.reject({ code: 'internal', message: '저장 파일을 읽거나 쓰지 못했습니다(/Users/tester/hosts.json): denied' }),
        ),
    });
    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'Add device' }));
    const dialog = screen.getByRole('dialog', { name: 'Add device' });

    await user.type(within(dialog).getByRole('textbox', { name: 'Device name, address or share URL' }), 'desk{Enter}');

    const alert = await within(dialog).findByRole('alert');
    expect(paragraphsText(alert)).toBe('Something went wrong. Try again in a moment.');
  });

  it('are replaced by the general wording in the list of this device on the English screen', async () => {
    const status = makeLocalHostStatus({
      phase: 'running',
      readinessChecked: false,
      issues: [{ kind: 'other', detail: '호스트가 HTTP 403 으로 답했습니다' }],
    });
    renderApp({ locale: 'en', configure: (backend) => backend.on(COMMANDS.localHostStatus, () => status) });
    const region = within(await screen.findByRole('region', { name: 'This device' }));

    expect(region.getByText('Running')).toBeInTheDocument();
    expect(region.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'TailRemote reported a problem. Open TailRemote to see it.',
    ]);
  });
});

describe('details that came in English', () => {
  it('stay on the English screen: the Tailscale notice in the list and the Tailscale line', async () => {
    const { user } = renderApp({
      locale: 'en',
      report: makeReport({ devices: [desk], tailnet: tailnet({ state: 'error', detail: 'timed out after 8s' }) }),
      configure: (backend) =>
        backend.on(COMMANDS.tailscaleStatus, () =>
          makeTailscaleStatus({ phase: 'inUseOtherUser', canOpenApp: false, detail: 'Tailscale already in use, pid 1234' }),
        ),
    });

    expect(await screen.findByText('State: timed out after 8s')).toBeInTheDocument();
    const line = within(screen.getByRole('region', { name: 'Tailscale' }));
    await user.click(await line.findByRole('button', { name: 'Details' }));
    expect(line.getByText('Tailscale already in use, pid 1234')).toBeInTheDocument();
  });

  it('stay in the toast of a failed command on the English screen', async () => {
    const { user } = renderApp({
      locale: 'en',
      report: makeReport({ devices: [desk] }),
      configure: (backend) => backend.on(COMMANDS.openViewer, () => Promise.reject('open_viewer not allowed by ACL')),
    });

    await user.click(await screen.findByRole('button', { name: 'Connect to Desk iMac' }));

    await waitFor(() =>
      expect(
        screen.getByText(prose('Something went wrong. Try again in a moment. Details: open_viewer not allowed by ACL')),
      ).toBeInTheDocument(),
    );
  });
});
