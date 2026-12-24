import { useRef } from 'react';
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { useKeepFocusInRegion } from './useKeepFocusInRegion';

type RowProps = {
  /** 구역 안에 버튼을 그릴지. 상태가 바뀌어 버튼이 사라지는 것을 흉내 낸다. */
  hasAction: boolean;
  /** 구역 자체를 그릴지. */
  isShown?: boolean;
};

/** 상태 줄처럼, 상태에 따라 버튼이 있다가 없어지는 구역. */
function Row({ hasAction, isShown = true }: RowProps) {
  const regionRef = useRef<HTMLElement>(null);
  useKeepFocusInRegion(regionRef);

  return (
    <>
      <button type="button">바깥</button>
      {isShown && (
        <section ref={regionRef} tabIndex={-1} aria-label="상태 줄">
          {hasAction && <button type="button">시작</button>}
        </section>
      )}
    </>
  );
}

/** 사용자가 스스로 포커스를 뗐는지는 그 일이 끝난 뒤(마이크로태스크)에 정해진다. */
async function settle(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
  });
}

describe('useKeepFocusInRegion', () => {
  it('moves focus to the region when the focused button inside it goes away', () => {
    // Tab 으로 버튼에 가서 바로 누르는 흐름이다. 포커스를 준 뒤에 다시 그려진 적이 없어도 알아야 한다.
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();

    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('region', { name: '상태 줄' })).toHaveFocus();
  });

  it('also notices a button that had the focus since before the last redraw', () => {
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();
    rerender(<Row hasAction />);
    rerender(<Row hasAction />);

    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('region', { name: '상태 줄' })).toHaveFocus();
  });

  it('keeps the focus on the region through later redraws, and lets it go when the user moves on', async () => {
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();
    rerender(<Row hasAction={false} />);
    const region = screen.getByRole('region', { name: '상태 줄' });
    expect(region).toHaveFocus();

    rerender(<Row hasAction />);
    expect(region).toHaveFocus();

    screen.getByRole('button', { name: '바깥' }).focus();
    await settle();
    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('button', { name: '바깥' })).toHaveFocus();
  });

  it('leaves the focus alone when it was never inside the region', () => {
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '바깥' }).focus();

    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('button', { name: '바깥' })).toHaveFocus();
  });

  it('leaves the focus alone when it moved from the button to something outside before the button went away', () => {
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();
    screen.getByRole('button', { name: '바깥' }).focus();

    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('button', { name: '바깥' })).toHaveFocus();
  });

  it('does not pull the focus back after the user took it off the button on purpose', async () => {
    // 창의 빈 곳을 누르면 포커스가 문서 바탕으로 간다. 그 뒤에 버튼이 사라져도 구역이 포커스를 가져가면 안 된다.
    const { rerender } = render(<Row hasAction />);
    const start = screen.getByRole('button', { name: '시작' });
    start.focus();

    start.blur();
    await settle();
    rerender(<Row hasAction={false} />);

    expect(document.body).toHaveFocus();
  });

  it('does nothing when the region itself is gone', () => {
    const { rerender } = render(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();

    rerender(<Row hasAction={false} isShown={false} />);

    expect(document.body).toHaveFocus();
  });

  it('works again for a region that comes back', () => {
    const { rerender } = render(<Row hasAction isShown={false} />);
    rerender(<Row hasAction />);
    screen.getByRole('button', { name: '시작' }).focus();

    rerender(<Row hasAction={false} />);

    expect(screen.getByRole('region', { name: '상태 줄' })).toHaveFocus();
  });
});
