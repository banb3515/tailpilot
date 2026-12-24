import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { MenuButton } from './MenuButton';

function renderMenu(onSelect: () => void = () => undefined) {
  render(
    <>
      <MenuButton label="더 보기" items={[{ id: 'rename', label: '이름 바꾸기', onSelect }]} />
      <button type="button">바깥</button>
    </>,
  );
  return { trigger: screen.getByRole('button', { name: '더 보기' }) };
}

describe('MenuButton', () => {
  it('gives the focus back to its button when the window is resized under the open menu', async () => {
    // 메뉴가 닫히면 포커스를 갖고 있던 항목이 사라진다. 버튼으로 돌려주지 않으면 포커스가 문서 바탕에 떨어진다.
    const user = userEvent.setup();
    const { trigger } = renderMenu();
    await user.click(trigger);
    expect(screen.getByRole('menuitem', { name: '이름 바꾸기' })).toHaveFocus();

    act(() => {
      window.dispatchEvent(new Event('resize'));
    });

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });

  it('gives the focus back to its button when the list scrolls under the open menu', async () => {
    const user = userEvent.setup();
    const { trigger } = renderMenu();
    await user.click(trigger);

    fireEvent.scroll(document.body);

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });

  it('gives the focus back to its button when the menu is dismissed by pressing an empty part of the window', async () => {
    const user = userEvent.setup();
    const { trigger } = renderMenu();
    await user.click(trigger);

    // 누른 곳이 포커스를 받지 않는 자리다. 포커스를 갖고 있던 항목이 사라지므로 버튼이 대신 받는다.
    fireEvent.mouseDown(document.body);

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });

  it('leaves the focus where the user put it when the menu closes because focus moved away', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const { trigger } = renderMenu(onSelect);
    await user.click(trigger);

    await user.click(screen.getByRole('button', { name: '바깥' }));

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: '바깥' })).toHaveFocus();
    expect(onSelect).not.toHaveBeenCalled();
  });

  describe('in a window too short for the whole menu', () => {
    const WINDOW_HEIGHT = 360;
    const MENU_HEIGHT = 400;

    /** jsdom 은 배치를 계산하지 않는다. 메뉴의 높이와 버튼의 자리를 정해 준다. */
    function placeTriggerAt(top: number, bottom: number) {
      vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(WINDOW_HEIGHT);
      vi.spyOn(window, 'innerWidth', 'get').mockReturnValue(360);
      vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(MENU_HEIGHT);
      vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(176);
      vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(300, top, 44, bottom - top));
    }

    it('opens on the side with more room and limits its height to that room, so every item can be scrolled to', async () => {
      const user = userEvent.setup();
      placeTriggerAt(150, 194);
      const { trigger } = renderMenu();

      await user.click(trigger);

      const menu = screen.getByRole('menu');
      // 아래: 360 - 194 - 간격 4 - 여백 8 = 154, 위: 150 - 4 - 8 = 138. 아래가 더 넓다.
      expect(menu.style.top).toBe('198px');
      expect(menu.style.maxHeight).toBe('154px');
    });

    it('opens upwards when there is more room above the button', async () => {
      const user = userEvent.setup();
      placeTriggerAt(300, 344);
      const { trigger } = renderMenu();

      await user.click(trigger);

      const menu = screen.getByRole('menu');
      // 위: 300 - 4 - 8 = 288, 아래: 360 - 344 - 4 - 8 = 4.
      expect(menu.style.bottom).toBe('64px');
      expect(menu.style.maxHeight).toBe('288px');
    });

    it('stays open while the menu itself is scrolled', async () => {
      const user = userEvent.setup();
      placeTriggerAt(150, 194);
      const { trigger } = renderMenu();
      await user.click(trigger);

      fireEvent.scroll(screen.getByRole('menu'));

      expect(screen.getByRole('menu')).toBeInTheDocument();
    });
  });

  it('does not limit its height when the whole menu fits under the button', async () => {
    const user = userEvent.setup();
    const { trigger } = renderMenu();

    await user.click(trigger);

    expect(screen.getByRole('menu').style.maxHeight).toBe('');
  });

  it('does not open while it is disabled', async () => {
    const user = userEvent.setup();
    render(<MenuButton label="더 보기" items={[{ id: 'a', label: '항목', onSelect: () => undefined }]} isDisabled />);

    await user.click(screen.getByRole('button', { name: '더 보기' }));

    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
  });
});
