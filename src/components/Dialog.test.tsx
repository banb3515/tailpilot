import { StrictMode, useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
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

/** 입력란이 둘 있는 대화상자. 화면 키보드가 올라오면 본문이 낮아져 아래쪽 입력란이 가려진다. */
function FormHarness() {
  const [isOpen, setIsOpen] = useState(true);

  return (
    <I18nProvider locale="ko">
      <input aria-label="바깥 입력란" />
      {isOpen && (
        <Dialog title="제목" onClose={() => setIsOpen(false)}>
          <div className="dialog__body">
            <div className="field" data-testid="first-field">
              <input aria-label="첫째" />
            </div>
            <div className="field" data-testid="second-field">
              <input aria-label="둘째" />
              <p>설명</p>
            </div>
            <label>
              <input type="checkbox" role="switch" /> 스위치
            </label>
            <button type="button">본문 단추</button>
          </div>
        </Dialog>
      )}
    </I18nProvider>
  );
}

describe('Dialog with fields', () => {
  const scrollIntoView = vi.fn();
  const original = Element.prototype.scrollIntoView;
  /** 스크롤해 보인 요소들. */
  const revealed = () => scrollIntoView.mock.contexts as Element[];

  beforeEach(() => {
    // jsdom 에는 scrollIntoView 가 없다.
    Element.prototype.scrollIntoView = scrollIntoView;
  });

  afterEach(() => {
    Element.prototype.scrollIntoView = original;
    scrollIntoView.mockReset();
  });

  it('brings a field into view when focus moves to it', async () => {
    const user = userEvent.setup();
    render(<FormHarness />);
    scrollIntoView.mockClear();

    await user.click(screen.getByRole('textbox', { name: '둘째' }));

    // 입력란에 붙은 설명까지 보이게 묶음을 먼저 보이고, 그래도 입력란은 반드시 보이게 한다.
    expect(revealed()).toEqual([screen.getByTestId('second-field'), screen.getByRole('textbox', { name: '둘째' })]);
    expect(scrollIntoView).toHaveBeenCalledWith({ block: 'nearest' });
  });

  it('brings the focused field back into view when the window gets shorter', async () => {
    const user = userEvent.setup();
    render(<FormHarness />);
    await user.click(screen.getByRole('textbox', { name: '둘째' }));
    scrollIntoView.mockClear();

    // 화면 키보드가 올라오면 WebView 의 높이가 줄어든다.
    fireEvent(window, new Event('resize'));

    expect(revealed()).toEqual([screen.getByTestId('second-field'), screen.getByRole('textbox', { name: '둘째' })]);
  });

  it('does not move the content under a button or a switch that is being pressed', async () => {
    // 누르는 순간에 본문이 움직이면 손가락 아래의 것이 바뀌어 누른 것이 듣지 않는다. 글자를 넣는 칸만 데려온다.
    const user = userEvent.setup();
    render(<FormHarness />);
    scrollIntoView.mockClear();

    await user.click(screen.getByRole('button', { name: '본문 단추' }));
    await user.click(screen.getByRole('switch'));
    fireEvent(window, new Event('resize'));

    expect(screen.getByRole('switch')).toHaveFocus();
    expect(scrollIntoView).not.toHaveBeenCalled();
  });

  it('leaves the page alone when the focused field is not in the dialog', () => {
    render(<FormHarness />);
    screen.getByRole('textbox', { name: '바깥 입력란' }).focus();
    scrollIntoView.mockClear();

    fireEvent(window, new Event('resize'));

    expect(screen.getByRole('textbox', { name: '바깥 입력란' })).toHaveFocus();
    expect(scrollIntoView).not.toHaveBeenCalled();
  });

  it('stops listening to the window once it is closed', async () => {
    const added = vi.spyOn(window, 'addEventListener');
    const removed = vi.spyOn(window, 'removeEventListener');
    const resizeListeners = (calls: unknown[][]) => calls.filter(([type]) => type === 'resize').map(([, listener]) => listener);
    const user = userEvent.setup();
    render(<FormHarness />);
    const listening = resizeListeners(added.mock.calls);
    expect(listening).toHaveLength(1);

    await user.keyboard('{Escape}');

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(resizeListeners(removed.mock.calls)).toEqual(listening);
  });

  it('works where the browser cannot scroll an element into view', async () => {
    Element.prototype.scrollIntoView = original;
    const user = userEvent.setup();
    render(<FormHarness />);

    await user.click(screen.getByRole('textbox', { name: '둘째' }));

    expect(screen.getByRole('textbox', { name: '둘째' })).toHaveFocus();
  });
});
