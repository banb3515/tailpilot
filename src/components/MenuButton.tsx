import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent } from 'react';
import { MoreIcon } from './icons';

export interface MenuItem {
  id: string;
  label: string;
  isDanger?: boolean;
  onSelect: () => void;
}

type Props = {
  /** 버튼의 이름. 아이콘만 보이므로 꼭 있어야 한다. */
  label: string;
  items: MenuItem[];
};

const MENU_GAP_PX = 4;
const VIEWPORT_MARGIN_PX = 8;

/** 버튼 아래에 공간이 모자라면 위로 연다. 스크롤 영역에 잘리지 않게 화면 기준(fixed)으로 놓는다. */
function placeMenu(trigger: DOMRect, menuHeight: number): CSSProperties {
  const right = Math.max(VIEWPORT_MARGIN_PX, window.innerWidth - trigger.right);
  const fitsBelow = trigger.bottom + MENU_GAP_PX + menuHeight + VIEWPORT_MARGIN_PX <= window.innerHeight;
  const fitsAbove = trigger.top - MENU_GAP_PX - menuHeight >= VIEWPORT_MARGIN_PX;
  if (fitsBelow || !fitsAbove) return { top: trigger.bottom + MENU_GAP_PX, right };
  return { bottom: window.innerHeight - trigger.top + MENU_GAP_PX, right };
}

/** 「더 보기」 버튼과 그 메뉴. 방향키로 움직이고 Escape 로 닫으면 포커스가 버튼으로 돌아온다. */
export function MenuButton({ label, items }: Props) {
  const [isOpen, setIsOpen] = useState(false);
  const [position, setPosition] = useState<CSSProperties | null>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLUListElement>(null);
  const menuId = useId();

  const close = (returnFocus: boolean) => {
    setIsOpen(false);
    setPosition(null);
    if (returnFocus) triggerRef.current?.focus();
  };

  // 먼저 보이지 않게 그려 높이를 잰 뒤 자리를 정한다. 같은 프레임 안에서 끝나므로 깜빡이지 않는다.
  useLayoutEffect(() => {
    if (!isOpen || !triggerRef.current || !menuRef.current) return;
    setPosition(placeMenu(triggerRef.current.getBoundingClientRect(), menuRef.current.offsetHeight));
  }, [isOpen]);

  useLayoutEffect(() => {
    if (position) menuRef.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }, [position]);

  useEffect(() => {
    if (!isOpen) return;
    const hide = () => {
      setIsOpen(false);
      setPosition(null);
    };
    const hideIfOutside = (event: Event) => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (menuRef.current?.contains(target) || triggerRef.current?.contains(target)) return;
      hide();
    };
    document.addEventListener('mousedown', hideIfOutside);
    document.addEventListener('focusin', hideIfOutside);
    // 목록이 스크롤되면 메뉴가 버튼에서 떨어지므로 닫는다.
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
    return () => {
      document.removeEventListener('mousedown', hideIfOutside);
      document.removeEventListener('focusin', hideIfOutside);
      window.removeEventListener('scroll', hide, true);
      window.removeEventListener('resize', hide);
    };
  }, [isOpen]);

  const moveFocus = (step: number | 'first' | 'last') => {
    const entries = Array.from(menuRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []);
    if (entries.length === 0) return;
    const current = entries.findIndex((entry) => entry === document.activeElement);
    const next =
      step === 'first' ? 0 : step === 'last' ? entries.length - 1 : (current + step + entries.length) % entries.length;
    entries[next].focus();
  };

  const handleMenuKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    const moves: Record<string, number | 'first' | 'last'> = {
      ArrowDown: 1,
      ArrowUp: -1,
      Home: 'first',
      End: 'last',
    };
    if (event.key in moves) {
      event.preventDefault();
      moveFocus(moves[event.key]);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close(true);
    } else if (event.key === 'Tab') {
      close(false);
    }
  };

  const handleTriggerKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key !== 'ArrowDown' || isOpen) return;
    event.preventDefault();
    setIsOpen(true);
  };

  const handleSelect = (item: MenuItem) => {
    close(true);
    item.onSelect();
  };

  return (
    <div className="menu-anchor">
      <button
        ref={triggerRef}
        type="button"
        className="icon-button"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        aria-controls={isOpen ? menuId : undefined}
        onClick={() => (isOpen ? close(false) : setIsOpen(true))}
        onKeyDown={handleTriggerKeyDown}
      >
        <MoreIcon />
      </button>
      {isOpen && (
        <ul
          ref={menuRef}
          id={menuId}
          className="menu"
          role="menu"
          aria-label={label}
          style={position ?? { visibility: 'hidden' }}
          onKeyDown={handleMenuKeyDown}
        >
          {items.map((item) => (
            <li key={item.id} role="none">
              <button
                type="button"
                role="menuitem"
                tabIndex={-1}
                className={item.isDanger ? 'menu__item menu__item--danger' : 'menu__item'}
                onClick={() => handleSelect(item)}
              >
                {item.label}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
