import { StrictMode, useState } from 'react';
import { act, render, renderHook, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Dialog } from '../components/Dialog';
import { MenuButton } from '../components/MenuButton';
import { I18nProvider } from '../i18n';
import { BACK_HOOK_NAME } from '../lib/backButton';
import { useBackButton } from './useBackButton';

/** Android 쪽(MainActivity)이 뒤로 가기를 받았을 때 하는 것과 같은 호출. 화면이 받았으면 참이다. */
function pressBack(): boolean {
  let isHandled = false;
  act(() => {
    isHandled = window[BACK_HOOK_NAME]?.() === true;
  });
  return isHandled;
}

type ScreenProps = {
  isBusy?: boolean;
  onMenuSelect?: () => void;
};

/** 목록 화면처럼, 버튼으로 여는 대화상자와 그 안의 메뉴. */
function Screen({ isBusy = false, onMenuSelect = () => undefined }: ScreenProps) {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <I18nProvider locale="ko">
      <button type="button" onClick={() => setIsOpen(true)}>
        열기
      </button>
      <MenuButton label="바깥 메뉴" items={[{ id: 'a', label: '바깥 항목', onSelect: onMenuSelect }]} />
      {isOpen && (
        <Dialog title="제목" onClose={() => setIsOpen(false)} isBusy={isBusy}>
          <MenuButton label="안쪽 메뉴" items={[{ id: 'b', label: '안쪽 항목', onSelect: onMenuSelect }]} />
        </Dialog>
      )}
    </I18nProvider>
  );
}

describe('useBackButton', () => {
  it('registers only while active and always calls the latest callback', () => {
    const first = vi.fn();
    const second = vi.fn();
    const { rerender, unmount } = renderHook(({ onBack, isActive }) => useBackButton(onBack, isActive), {
      initialProps: { onBack: first, isActive: false },
    });
    expect(pressBack()).toBe(false);

    rerender({ onBack: first, isActive: true });
    rerender({ onBack: second, isActive: true });

    expect(pressBack()).toBe(true);
    expect(second).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();

    unmount();
    expect(pressBack()).toBe(false);
  });

  it('leaves one registration behind in strict mode', () => {
    const onBack = vi.fn();
    const { unmount } = renderHook(() => useBackButton(onBack), { wrapper: StrictMode });

    expect(pressBack()).toBe(true);
    expect(onBack).toHaveBeenCalledTimes(1);

    unmount();
    expect(pressBack()).toBe(false);
  });
});

describe('Android Back on the launcher', () => {
  it('is left to the system when no dialog or menu is open', () => {
    render(<Screen />);

    expect(pressBack()).toBe(false);
  });

  it('closes the open dialog instead of leaving the app', async () => {
    const user = userEvent.setup();
    render(<Screen />);
    await user.click(screen.getByRole('button', { name: '열기' }));
    expect(screen.getByRole('dialog', { name: '제목' })).toBeInTheDocument();

    expect(pressBack()).toBe(true);

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(pressBack()).toBe(false);
  });

  it('keeps a busy dialog open and still keeps the app from closing', async () => {
    const user = userEvent.setup();
    render(<Screen isBusy />);
    await user.click(screen.getByRole('button', { name: '열기' }));

    expect(pressBack()).toBe(true);

    expect(screen.getByRole('dialog', { name: '제목' })).toBeInTheDocument();
  });

  it('closes an open menu without choosing anything and returns focus to its button', async () => {
    const user = userEvent.setup();
    const onMenuSelect = vi.fn();
    render(<Screen onMenuSelect={onMenuSelect} />);
    const trigger = screen.getByRole('button', { name: '바깥 메뉴' });
    await user.click(trigger);
    expect(screen.getByRole('menu', { name: '바깥 메뉴' })).toBeInTheDocument();

    expect(pressBack()).toBe(true);

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
    expect(onMenuSelect).not.toHaveBeenCalled();
    expect(pressBack()).toBe(false);
  });

  it('closes the menu first and the dialog under it on the next Back', async () => {
    const user = userEvent.setup();
    render(<Screen />);
    await user.click(screen.getByRole('button', { name: '열기' }));
    await user.click(screen.getByRole('button', { name: '안쪽 메뉴' }));
    expect(screen.getByRole('menu', { name: '안쪽 메뉴' })).toBeInTheDocument();

    expect(pressBack()).toBe(true);
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(screen.getByRole('dialog', { name: '제목' })).toBeInTheDocument();

    expect(pressBack()).toBe(true);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(pressBack()).toBe(false);
  });
});
