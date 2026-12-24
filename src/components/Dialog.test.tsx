import { StrictMode, useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { I18nProvider } from '../i18n';
import { Dialog } from './Dialog';

type HarnessProps = {
  isBusy?: boolean;
  onOpen?: () => void;
  onClose?: () => void;
};

/** 버튼으로 여닫는 대화상자. 실제 화면처럼 여는 버튼이 대화상자 밖에 있다. */
function Harness({ isBusy = false, onOpen, onClose }: HarnessProps) {
  const [isOpen, setIsOpen] = useState(false);
  const open = () => {
    onOpen?.();
    setIsOpen(true);
  };
  const close = () => {
    onClose?.();
    setIsOpen(false);
  };

  return (
    <I18nProvider locale="ko">
      <button type="button" onClick={open}>
        열기
      </button>
      {isOpen && (
        <Dialog title="제목" onClose={close} isBusy={isBusy}>
          <button type="button">첫째</button>
          <button type="button">둘째</button>
        </Dialog>
      )}
    </I18nProvider>
  );
}

async function openHarness(props: HarnessProps = {}) {
  const user = userEvent.setup();
  render(<Harness {...props} />);
  await user.click(screen.getByRole('button', { name: '열기' }));
  return { user, dialog: screen.getByRole('dialog', { name: '제목' }) };
}

function blurActiveElement(): void {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}

describe('Dialog', () => {
  it('closes with Escape even after focus has left the dialog', async () => {
    const onClose = vi.fn();
    const { user } = await openHarness({ onClose });

    blurActiveElement();
    expect(document.body).toHaveFocus();
    await user.keyboard('{Escape}');

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('brings Tab back into the dialog when focus is outside it', async () => {
    const { user } = await openHarness();

    blurActiveElement();
    await user.tab();

    expect(screen.getByRole('button', { name: '닫기' })).toHaveFocus();
  });

  it('does not close with Escape while a command is running', async () => {
    const onClose = vi.fn();
    const { user } = await openHarness({ onClose, isBusy: true });

    await user.keyboard('{Escape}');

    expect(onClose).not.toHaveBeenCalled();
  });

  it('ignores the Escape that only cancels an input method composition', async () => {
    const onClose = vi.fn();
    await openHarness({ onClose });

    fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape', isComposing: true });

    expect(onClose).not.toHaveBeenCalled();
  });

  it('keeps focus where it is when the backdrop is pressed while busy', async () => {
    const { dialog } = await openHarness({ isBusy: true });
    const backdrop = dialog.parentElement;
    if (!backdrop) throw new Error('dialog has no backdrop');

    // 기본 동작을 막아야 브라우저가 포커스를 문서로 옮기지 않는다.
    const wasNotPrevented = fireEvent.mouseDown(backdrop);

    expect(wasNotPrevented).toBe(false);
    expect(screen.getByRole('dialog', { name: '제목' })).toBeInTheDocument();
  });

  it('returns focus to the button that opened it', async () => {
    const { user } = await openHarness();

    await user.keyboard('{Escape}');

    expect(screen.getByRole('button', { name: '열기' })).toHaveFocus();
  });

  it('remembers the opener when effects run twice and the page behind is inert', async () => {
    // 개발 모드(StrictMode)는 효과를 한 번 정리했다가 다시 돌린다. 그 사이 뒤 화면은 inert 라서
    // 여는 버튼으로 포커스를 돌릴 수 없다. jsdom 은 inert 를 모르므로 focus 를 막아 흉내 낸다.
    const user = userEvent.setup();
    let isInert = false;
    render(
      <StrictMode>
        <Harness
          onOpen={() => {
            isInert = true;
          }}
          onClose={() => {
            isInert = false;
          }}
        />
      </StrictMode>,
    );
    const opener = screen.getByRole('button', { name: '열기' });
    const focusOpener = opener.focus.bind(opener);
    opener.focus = () => {
      if (!isInert) focusOpener();
    };

    await user.click(opener);
    expect(screen.getByRole('button', { name: '닫기' })).toHaveFocus();
    await user.keyboard('{Escape}');

    expect(opener).toHaveFocus();
  });
});
