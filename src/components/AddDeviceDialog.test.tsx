import { act, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { COMMANDS } from '../lib/backend';
import type { CommandError, Device } from '../lib/types';
import { createDeferred } from '../test/fakeBackend';
import type { FakeBackend } from '../test/fakeBackend';
import { makeDevice, makeLanDevice, makeReport } from '../test/factories';
import { prose } from '../test/prose';
import { renderApp } from '../test/renderApp';

const desk = makeDevice({ name: 'Desk iMac' });
const added = makeLanDevice({ name: 'Garage PC', origin: 'http://192.168.0.77:7444', hostLabel: '192.168.0.77:7444' });

const INPUT_LABEL = '장치 이름, 주소 또는 공유 URL';

async function openDialog(configure?: (backend: FakeBackend) => void) {
  const rendered = renderApp({ report: makeReport({ devices: [desk] }), configure });
  await screen.findByRole('heading', { level: 3, name: 'Desk iMac' });
  await rendered.user.click(within(screen.getByRole('banner')).getByRole('button', { name: '장치 추가' }));
  const dialog = screen.getByRole('dialog', { name: '장치 추가' });
  return { ...rendered, dialog, input: within(dialog).getByRole('textbox', { name: INPUT_LABEL }) };
}

describe('AddDeviceDialog', () => {
  const scrollIntoView = vi.fn();
  const original = Element.prototype.scrollIntoView;

  beforeEach(() => {
    // jsdom 에는 scrollIntoView 가 없다.
    Element.prototype.scrollIntoView = scrollIntoView;
  });

  afterEach(() => {
    Element.prototype.scrollIntoView = original;
    scrollIntoView.mockReset();
  });

  it('focuses the address field and shows the example formats', async () => {
    const { dialog, input } = await openDialog();

    expect(input).toHaveFocus();
    expect(input).toHaveAttribute('placeholder', 'desk.tail1234.ts.net');
    expect(
      within(within(dialog).getByRole('list', { name: '예' }))
        .getAllByRole('listitem')
        .map((example) => example.textContent),
    ).toEqual(['desk.tail1234.ts.net', '192.168.0.10', 'http://192.168.0.10:7444/t/ABC123']);
    expect(within(dialog).getByRole('textbox', { name: '표시 이름 (선택)' })).toBeInTheDocument();
    expect(dialog).toHaveAttribute('aria-modal', 'true');
  });

  it.each([
    ['invalidAddress', '주소를 알아볼 수 없습니다. 장치 이름, IP 주소 또는 공유 URL 을 입력하세요.'],
    ['invalidToken', '코드 형식이 올바르지 않습니다. 공유 URL 의 코드 6자를 다시 확인하세요.'],
    ['unreachable', '장치가 응답하지 않습니다. 장치가 켜져 있고 같은 네트워크나 tailnet 에 있는지 확인하세요.'],
    ['notTailRemote', '응답은 왔지만 TailRemote 호스트가 아닙니다. 그 장치에서 TailRemote 가 실행 중인지 확인하세요.'],
    ['notFound', '장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.'],
    ['internal', '문제가 생겼습니다. 잠시 뒤 다시 시도하세요.'],
  ] as const)('shows the message for %s inline and keeps the dialog open', async (code, message) => {
    const error: CommandError = { code, message: `raw ${code}` };
    const { user, dialog, input } = await openDialog((backend) =>
      backend.on(COMMANDS.addHost, () => Promise.reject(error)),
    );

    await user.type(input, 'somewhere{Enter}');

    const alert = await within(dialog).findByRole('alert');
    expect(within(alert).getByText(prose(message))).toBeInTheDocument();
    expect(input).toHaveAttribute('aria-invalid', 'true');
    expect(input).toHaveAccessibleDescription(expect.stringContaining(message));
    expect(input).toHaveFocus();
    expect(screen.getByRole('dialog', { name: '장치 추가' })).toBeInTheDocument();
  });

  it('adds the raw message only for an internal error', async () => {
    const { user, dialog, input } = await openDialog((backend) =>
      backend.on(COMMANDS.addHost, () => Promise.reject('command add_host not allowed')),
    );

    await user.type(input, 'desk{Enter}');

    expect(await within(dialog).findByRole('alert')).toHaveTextContent('자세히: command add_host not allowed');
  });

  it('asks for an address instead of calling the shell with an empty input', async () => {
    const { backend, user, dialog, input } = await openDialog();

    await user.type(input, '   ');
    await user.click(within(dialog).getByRole('button', { name: '추가' }));

    expect(within(dialog).getByRole('alert')).toHaveTextContent('장치 이름이나 주소를 입력하세요.');
    expect(backend.callsTo(COMMANDS.addHost)).toEqual([]);
  });

  it('sends the trimmed input and the optional display name', async () => {
    const { backend, user, dialog, input } = await openDialog((fake) => fake.on(COMMANDS.addHost, () => added));

    await user.type(input, '  http://192.168.0.77:7444/t/ABC123 ');
    await user.type(within(dialog).getByRole('textbox', { name: '표시 이름 (선택)' }), ' Garage PC ');
    await user.click(within(dialog).getByRole('button', { name: '추가' }));

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(backend.callsTo(COMMANDS.addHost)).toEqual([
      { command: 'add_host', args: { input: 'http://192.168.0.77:7444/t/ABC123', alias: 'Garage PC' } },
    ]);
  });

  it('leaves out the alias when no display name was typed', async () => {
    const { backend, user, input } = await openDialog((fake) => fake.on(COMMANDS.addHost, () => added));

    await user.type(input, '192.168.0.77{Enter}');

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(backend.callsTo(COMMANDS.addHost)).toEqual([{ command: 'add_host', args: { input: '192.168.0.77' } }]);
  });

  it('closes on success, shows the new device and scrolls to it', async () => {
    const { backend, user, input } = await openDialog((fake) => fake.on(COMMANDS.addHost, () => added));
    const refreshesBefore = backend.callsTo(COMMANDS.refreshDevices).length;

    await user.type(input, '192.168.0.77{Enter}');

    const heading = await screen.findByRole('heading', { level: 3, name: 'Garage PC' });
    const row = heading.closest('li');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await waitFor(() => expect(row).toHaveFocus());
    expect(scrollIntoView).toHaveBeenCalledTimes(1);
    expect(scrollIntoView.mock.contexts[0]).toBe(row);
    expect(row).toHaveClass('device--highlighted');
    await waitFor(() =>
      expect(backend.callsTo(COMMANDS.refreshDevices).length).toBeGreaterThan(refreshesBefore),
    );
  });

  it('is busy while add_host runs and cannot be dismissed or submitted twice', async () => {
    const pending = createDeferred<Device>();
    const { backend, user, dialog, input } = await openDialog((fake) =>
      fake.on(COMMANDS.addHost, () => pending.promise),
    );

    await user.type(input, '192.168.0.77{Enter}');

    const submit = within(dialog).getByRole('button', { name: '확인 중…' });
    expect(submit).toHaveAttribute('aria-busy', 'true');
    expect(within(dialog).getByRole('button', { name: '취소' })).toBeDisabled();
    expect(input).toHaveAttribute('readonly');

    await user.click(submit);
    await user.keyboard('{Escape}');
    expect(screen.getByRole('dialog', { name: '장치 추가' })).toBeInTheDocument();
    expect(backend.callsTo(COMMANDS.addHost)).toHaveLength(1);

    await act(async () => pending.resolve(added));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('keeps Tab inside the dialog', async () => {
    const { user, dialog, input } = await openDialog();
    const closeButton = within(dialog).getByRole('button', { name: '닫기' });
    const submit = within(dialog).getByRole('button', { name: '추가' });

    submit.focus();
    await user.tab();
    expect(closeButton).toHaveFocus();

    await user.tab({ shift: true });
    expect(submit).toHaveFocus();

    await user.tab({ shift: true });
    await user.tab({ shift: true });
    await user.tab({ shift: true });
    expect(input).toHaveFocus();
  });

  it('closes with Escape, the close button and Cancel', async () => {
    const { user } = await openDialog();
    const reopen = () => user.click(within(screen.getByRole('banner')).getByRole('button', { name: '장치 추가' }));

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    await reopen();
    await user.click(screen.getByRole('button', { name: '닫기' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    await reopen();
    await user.click(screen.getByRole('button', { name: '취소' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('makes the screen behind the dialog inert', async () => {
    await openDialog();

    expect(screen.getByRole('banner').closest('.app')).toHaveAttribute('inert');
  });
});
