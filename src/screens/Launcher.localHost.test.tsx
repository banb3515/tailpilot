import { act, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { LocalHostStatus } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { TEST_APP_INFO, makeDevice, makeLocalHostStatus, makeReport, makeTailscaleStatus } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });

/** 가짜 셸이 기억하는 호스트 상태. 시작이 끝나면 그 뒤의 `local_host_status` 도 바뀐 값을 돌려준다. */
interface FakeHost {
  status: LocalHostStatus;
  become: (next: LocalHostStatus) => LocalHostStatus;
}

function renderHost(status: Partial<LocalHostStatus>, configure?: (backend: FakeBackend, host: FakeHost) => void) {
  const host: FakeHost = {
    status: makeLocalHostStatus(status),
    become: (next) => {
      host.status = next;
      return next;
    },
  };
  const rendered = renderApp({
    report: makeReport({ devices: [desk] }),
    configure: (backend) => {
      backend.on(COMMANDS.localHostStatus, () => host.status);
      configure?.(backend, host);
    },
  });
  return { ...rendered, host };
}

const card = () => within(screen.getByRole('region', { name: '이 기기' }));
const findCard = async () => within(await screen.findByRole('region', { name: '이 기기' }));
const onWindows = (backend: FakeBackend) => backend.on(COMMANDS.appInfo, () => ({ ...TEST_APP_INFO, platform: 'windows' }));
/** Tailscale 이 꺼져 있으면 이 기기의 tailnet 이름을 알 수 없어, 셸이 호스트의 준비 상태를 읽지 못한다. */
const withTailscaleOff = (backend: FakeBackend) =>
  backend.on(COMMANDS.tailscaleStatus, () => makeTailscaleStatus({ phase: 'stopped', canConnect: true }));
/** 화면 읽기 프로그램에 들려주는 보이지 않는 줄. */
const liveRegion = () => screen.getAllByRole('status').find((region) => region.classList.contains('visually-hidden'));

describe('this device: hidden states', () => {
  it('is not shown where a TailRemote host cannot exist', async () => {
    const { backend } = renderHost({ phase: 'unsupported', version: null });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
    await waitFor(() => expect(backend.callsTo(COMMANDS.localHostStatus).length).toBeGreaterThan(0));

    expect(screen.queryByRole('region', { name: '이 기기' })).not.toBeInTheDocument();
  });

  it('is not shown before the state is known or when the phase is one this build does not know', async () => {
    renderHost({ phase: 'hibernating' as LocalHostStatus['phase'] });

    await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });

    expect(screen.queryByRole('region', { name: '이 기기' })).not.toBeInTheDocument();
  });
});

describe('this device: notInstalled', () => {
  it('says so and links to the download page without offering to start', async () => {
    const downloadUrl = 'https://github.com/LewisOrton/tailremote/releases/latest';
    const { backend, user } = renderHost({ phase: 'notInstalled', version: null, downloadUrl });
    const region = await findCard();

    expect(region.getByText('이 Mac 에 TailRemote 가 설치되어 있지 않습니다')).toBeInTheDocument();
    expect(region.queryByRole('button')).not.toBeInTheDocument();
    await user.click(region.getByRole('link', { name: 'TailRemote 다운로드' }));

    expect(backend.callsTo(COMMANDS.openExternal)).toEqual([{ command: 'open_external', args: { url: downloadUrl } }]);
  });

  it('calls the device "this PC" on Windows', async () => {
    renderHost({ phase: 'notInstalled', version: null }, onWindows);

    expect(await screen.findByText('이 PC 에 TailRemote 가 설치되어 있지 않습니다')).toBeInTheDocument();
  });
});

describe('this device: stopped and starting', () => {
  it('starts the host on request and shows it as ready with its version', async () => {
    const pending = createDeferred<LocalHostStatus>();
    const { backend, user, host } = renderHost({ phase: 'stopped' }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => pending.promise),
    );
    const region = await findCard();
    expect(region.getByText('TailRemote 가 실행 중이 아닙니다')).toBeInTheDocument();

    const start = region.getByRole('button', { name: 'TailRemote 시작' });
    expect(start).toHaveTextContent('시작');
    await user.click(start);

    expect(backend.callsTo(COMMANDS.localHostStart)).toEqual([{ command: 'local_host_start', args: undefined }]);
    expect(await region.findByText('TailRemote 시작 중…')).toBeInTheDocument();
    expect(region.queryByRole('button')).not.toBeInTheDocument();

    const ready = host.become(makeLocalHostStatus({ phase: 'running', version: '2.4.0' }));
    await act(async () => pending.resolve(ready));

    expect(await region.findByText('준비됨')).toBeInTheDocument();
    expect(region.getByText('TailRemote 2.4.0')).toBeInTheDocument();
    expect(region.queryByRole('button')).not.toBeInTheDocument();
  });

  it('moves keyboard focus to the row when the pressed button goes away, instead of dropping it', async () => {
    // 「시작」은 누르자마자 사라진다. 포커스가 문서 바탕으로 떨어지면 다음 Tab 이 창 맨 위에서 다시 시작한다.
    const pending = createDeferred<LocalHostStatus>();
    const { user, host } = renderHost({ phase: 'stopped' }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => pending.promise),
    );
    const region = await findCard();
    const row = screen.getByRole('region', { name: '이 기기' });

    region.getByRole('button', { name: 'TailRemote 시작' }).focus();
    await user.keyboard('{Enter}');

    expect(await region.findByText('TailRemote 시작 중…')).toBeInTheDocument();
    expect(row).toHaveFocus();

    const ready = host.become(makeLocalHostStatus({ phase: 'running', version: '2.4.0' }));
    await act(async () => pending.resolve(ready));

    expect(await region.findByText('준비됨')).toBeInTheDocument();
    expect(row).toHaveFocus();
  });

  it('does not start anything on its own', async () => {
    const { backend } = renderHost({ phase: 'stopped' });

    await findCard();

    expect(backend.callsTo(COMMANDS.localHostStart)).toEqual([]);
    expect(backend.callsTo(COMMANDS.localHostOpen)).toEqual([]);
  });

  it('warns that Windows may ask for administrator approval, before and while starting', async () => {
    const pending = createDeferred<LocalHostStatus>();
    const { user } = renderHost({ phase: 'stopped', needsAdminApproval: true }, (fake) =>
      onWindows(fake).on(COMMANDS.localHostStart, () => pending.promise),
    );
    const region = await findCard();
    const hint = 'Windows 에서 관리자 승인을 요청할 수 있습니다.';
    expect(region.getByText(hint)).toBeInTheDocument();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    expect(await region.findByText('TailRemote 시작 중…')).toBeInTheDocument();
    expect(region.getByText(hint)).toBeInTheDocument();
  });

  it('keeps the rest of the screen usable during a long start, and follows the state read meanwhile', async () => {
    const { backend, user, host } = renderHost({ phase: 'stopped' }, (fake) =>
      // 관리자 승인 창이 떠 있는 동안처럼 끝나지 않는 시작.
      fake.on(COMMANDS.localHostStart, () => new Promise(() => undefined)),
    );
    const region = await findCard();
    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));
    expect(await region.findByText('TailRemote 시작 중…')).toBeInTheDocument();
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    host.become(makeLocalHostStatus({ phase: 'running' }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.refreshDevices)).toHaveLength(refreshesBefore + 1));
    expect(await region.findByText('준비됨')).toBeInTheDocument();
  });

  it('shows a host that is already starting as in progress, without a button', async () => {
    renderHost({ phase: 'starting', version: null });
    const region = await findCard();

    expect(region.getByText('TailRemote 시작 중…')).toBeInTheDocument();
    expect(region.queryByRole('button')).not.toBeInTheDocument();
  });

  it('shows the error text of the host when starting is rejected', async () => {
    const message = 'Timed out waiting for TailRemote host on 127.0.0.1:17581.';
    const { user } = renderHost({ phase: 'stopped' }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => Promise.reject({ code: 'internal', message })),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    const alert = await region.findByRole('alert');
    expect(alert).toHaveTextContent('TailRemote 를 시작하지 못했습니다');
    expect(alert).toHaveTextContent(message);
    expect(region.getByRole('button', { name: 'TailRemote 시작' })).toBeInTheDocument();
  });

  it('does not call a start failed, or show the text of the shell, when only the reply was withheld', async () => {
    const message = '화면이 바뀌어 결과를 전달하지 않습니다';
    const { backend, user } = renderHost({ phase: 'stopped' }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => Promise.reject({ code: 'withheld', message })),
    );
    const region = await findCard();
    const readsBefore = backend.callsTo(COMMANDS.localHostStatus).length;

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    // 답을 받지 못했으므로 상태를 직접 다시 읽는다. 실패했는지는 그 상태가 말한다.
    await waitFor(() => expect(backend.callsTo(COMMANDS.localHostStatus).length).toBeGreaterThan(readsBefore));
    expect(await region.findByRole('button', { name: 'TailRemote 시작' })).toBeInTheDocument();
    expect(region.queryByRole('alert')).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(message);
  });

  it('says in Korean that the administrator approval was cancelled', async () => {
    const message = 'Error: Administrator approval was cancelled while starting the TailRemote service.';
    const { user } = renderHost({ phase: 'stopped', needsAdminApproval: true }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => Promise.reject({ code: 'internal', message })),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    expect(await region.findByRole('alert')).toHaveTextContent('관리자 승인이 취소되었습니다.');
  });

  it('treats a start that leaves the host stopped as a failure and shows what the host reported', async () => {
    const { user } = renderHost({ phase: 'stopped' }, (fake, host) =>
      fake.on(COMMANDS.localHostStart, () =>
        host.become(makeLocalHostStatus({ phase: 'stopped', issues: [{ kind: 'other', detail: 'port 17581 is in use' }] })),
      ),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    const alert = await region.findByRole('alert');
    expect(alert).toHaveTextContent('TailRemote 를 시작하지 못했습니다');
    expect(alert).toHaveTextContent('port 17581 is in use');
  });

  it('clears the failure when the next start works', async () => {
    let attempts = 0;
    const { user } = renderHost({ phase: 'stopped' }, (fake, host) =>
      fake.on(COMMANDS.localHostStart, () => {
        attempts += 1;
        if (attempts === 1) return Promise.reject({ code: 'internal', message: 'first try failed' });
        return host.become(makeLocalHostStatus({ phase: 'running' }));
      }),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));
    await region.findByRole('alert');
    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    expect(await region.findByText('준비됨')).toBeInTheDocument();
    expect(region.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('this device: running and needsAttention', () => {
  it('shows a running host as ready, without its address or code', async () => {
    renderHost({ phase: 'running', version: '2.4.0' });
    const region = await findCard();

    expect(region.getByText('준비됨')).toBeInTheDocument();
    expect(region.getByText('TailRemote 2.4.0')).toBeInTheDocument();
    expect(region.queryByRole('button')).not.toBeInTheDocument();
    expect(region.queryByRole('link')).not.toBeInTheDocument();
  });

  it('lists what needs attention and opens the window of the host', async () => {
    const { backend, user } = renderHost({
      phase: 'needsAttention',
      issues: [
        { kind: 'screenRecording', detail: null },
        { kind: 'accessibility', detail: null },
        { kind: 'tailscale', detail: 'tailnet HTTPS is disabled' },
        { kind: 'noDisplay', detail: null },
        { kind: 'other', detail: 'The virtual display driver is missing.' },
        { kind: 'other', detail: null },
      ],
    });
    const region = await findCard();

    expect(region.getByText('설정 필요')).toBeInTheDocument();
    expect(region.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      '화면 기록 권한이 꺼져 있습니다. TailRemote 를 열고 「허용」을 누르세요.',
      '손쉬운 사용 권한이 꺼져 있습니다. TailRemote 를 열고 「허용」을 누르세요.',
      'Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있습니다.',
      '디스플레이를 찾지 못했습니다.',
      'The virtual display driver is missing.',
      'TailRemote 가 문제를 알렸습니다. TailRemote 를 열어 확인하세요.',
    ]);

    await user.click(region.getByRole('button', { name: 'TailRemote 열기' }));

    expect(backend.callsTo(COMMANDS.localHostOpen)).toEqual([{ command: 'local_host_open', args: undefined }]);
    expect(card().getByText('설정 필요')).toBeInTheDocument();
  });

  it('reports a window that could not be opened', async () => {
    const { user } = renderHost({ phase: 'needsAttention', issues: [{ kind: 'screenRecording', detail: null }] }, (fake) =>
      fake.on(COMMANDS.localHostOpen, () => Promise.reject({ code: 'notFound', message: 'gone' })),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 열기' }));

    // 셸의 `notFound` 는 여기서 「TailRemote 가 없다」는 뜻이다. 장치를 못 찾았다고 말하지 않는다.
    expect(await screen.findByText(prose('TailRemote 를 열지 못했습니다.'))).toBeInTheDocument();
    expect(screen.queryByText(/장치를 찾을 수 없습니다/)).not.toBeInTheDocument();
  });

  it('does not call a running host ready when it came with a problem, and still lets the user open it', async () => {
    const { backend, user } = renderHost({
      phase: 'running',
      version: '2.4.0',
      issues: [{ kind: 'tailscale', detail: null }],
    });
    const region = await findCard();

    expect(region.getByText('실행 중')).toBeInTheDocument();
    expect(region.queryByText('준비됨')).not.toBeInTheDocument();
    expect(region.getByText('TailRemote 2.4.0')).toBeInTheDocument();
    expect(region.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있습니다.',
    ]);

    await user.click(region.getByRole('button', { name: 'TailRemote 열기' }));

    expect(backend.callsTo(COMMANDS.localHostOpen)).toHaveLength(1);
  });

  it('calls a host whose readiness was not read "running", not "ready", and says why while Tailscale is off', async () => {
    renderHost({ phase: 'running', version: '2.4.0', readinessChecked: false }, withTailscaleOff);
    const region = await findCard();

    expect(await region.findByText('실행 중')).toBeInTheDocument();
    expect(region.queryByText('준비됨')).not.toBeInTheDocument();
    expect(region.getByText('TailRemote 2.4.0')).toBeInTheDocument();
    expect(await region.findByText('Tailscale 이 연결되면 준비 상태를 확인합니다.')).toBeInTheDocument();
    // 호스트 쪽에서 손볼 것은 없다. 연결은 위쪽 Tailscale 줄에서 한다.
    expect(region.queryByRole('button')).not.toBeInTheDocument();
    expect(region.queryByRole('listitem')).not.toBeInTheDocument();
  });

  it('gives no reason for the missing check while Tailscale is connected, because it will be read on the next round', async () => {
    renderHost({ phase: 'running', version: '2.4.0', readinessChecked: false });
    const region = await findCard();

    expect(await region.findByText('실행 중')).toBeInTheDocument();
    expect(region.queryByText('준비됨')).not.toBeInTheDocument();
    await screen.findByText('Tailscale 연결됨');
    expect(region.queryByText('Tailscale 이 연결되면 준비 상태를 확인합니다.')).not.toBeInTheDocument();
  });

  it('turns "running" into "ready" once the readiness was read', async () => {
    const { user, host } = renderHost({ phase: 'running', readinessChecked: false }, withTailscaleOff);
    const region = await findCard();
    expect(await region.findByText('실행 중')).toBeInTheDocument();

    host.become(makeLocalHostStatus({ phase: 'running', readinessChecked: true }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    expect(await region.findByText('준비됨')).toBeInTheDocument();
    expect(region.queryByText('Tailscale 이 연결되면 준비 상태를 확인합니다.')).not.toBeInTheDocument();
  });

  it('says in English that the host is running, with the same reason', async () => {
    const host = makeLocalHostStatus({ phase: 'running', readinessChecked: false });
    renderApp({
      locale: 'en',
      configure: (backend) => withTailscaleOff(backend).on(COMMANDS.localHostStatus, () => host),
    });
    const region = within(await screen.findByRole('region', { name: 'This device' }));

    expect(await region.findByText('Running')).toBeInTheDocument();
    expect(region.queryByText('Ready')).not.toBeInTheDocument();
    expect(await region.findByText('Readiness is checked once Tailscale is connected.')).toBeInTheDocument();
  });

  it('announces a start that ends unchecked as running, never as ready', async () => {
    const { user } = renderHost({ phase: 'stopped' }, (fake, host) =>
      withTailscaleOff(fake).on(COMMANDS.localHostStart, () =>
        host.become(makeLocalHostStatus({ phase: 'running', readinessChecked: false })),
      ),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    expect(await region.findByText('실행 중')).toBeInTheDocument();
    await waitFor(() => expect(liveRegion()).toHaveTextContent('이 기기의 TailRemote 가 실행 중입니다.'));
    expect(liveRegion()).not.toHaveTextContent('준비됐습니다');
    expect(region.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('announces a start that ends checked as ready', async () => {
    const { user } = renderHost({ phase: 'stopped' }, (fake, host) =>
      fake.on(COMMANDS.localHostStart, () => host.become(makeLocalHostStatus({ phase: 'running' }))),
    );
    const region = await findCard();

    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));

    await waitFor(() => expect(liveRegion()).toHaveTextContent('이 기기의 TailRemote 가 준비됐습니다.'));
  });

  it('forgets an old start failure once the host has been seen running', async () => {
    const { user, host } = renderHost({ phase: 'stopped' }, (fake) =>
      fake.on(COMMANDS.localHostStart, () => Promise.reject({ code: 'internal', message: 'first try failed' })),
    );
    const region = await findCard();
    await user.click(region.getByRole('button', { name: 'TailRemote 시작' }));
    await region.findByRole('alert');

    // 사용자가 호스트를 직접 켰다가, 나중에 다시 끈 경우.
    host.become(makeLocalHostStatus({ phase: 'running' }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));
    expect(await region.findByText('준비됨')).toBeInTheDocument();
    host.become(makeLocalHostStatus({ phase: 'stopped' }));
    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    expect(await region.findByText('TailRemote 가 실행 중이 아닙니다')).toBeInTheDocument();
    expect(region.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('reads the state together with each device refresh', async () => {
    const { backend, user } = renderHost({ phase: 'running' });
    await findCard();
    const readsBefore = backend.callsTo(COMMANDS.localHostStatus).length;

    await user.click(screen.getByRole('button', { name: '새로 고침' }));

    await waitFor(() => expect(backend.callsTo(COMMANDS.localHostStatus)).toHaveLength(readsBefore + 1));
  });
});
