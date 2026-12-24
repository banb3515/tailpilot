import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent, ReactNode } from 'react';
import { CheckIcon, MoreIcon } from './icons';

export interface MenuItem {
  id: string;
  label: string;
  /** 이름 아래에 작게 붙는 설명. */
  detail?: string | null;
  /** 주면 여럿 중 하나를 고르는 항목으로 그리고, 참이면 지금 고른 것으로 표시한다. */
  isChecked?: boolean;
  isDanger?: boolean;
  onSelect: () => void;
}

type Props = {
  /** 버튼의 이름. 아이콘만 보일 때도 읽히도록 꼭 있어야 한다. */
  label: string;
  items: MenuItem[];
  /** 주면 「더 보기」 아이콘 대신 이 내용을 버튼에 그린다. */
  children?: ReactNode;
  /** 버튼의 모양. 주지 않으면 아이콘 버튼이다. */
  buttonClassName?: string;
  /** 참이면 열리지 않는다. 진행 중인 일이 끝날 때까지 막는 데 쓴다. */
  isDisabled?: boolean;
};

const MENU_GAP_PX = 4;
const VIEWPORT_MARGIN_PX = 8;
const ITEM_SELECTOR = '[role="menuitem"], [role="menuitemradio"]';

/**
 * 버튼의 오른쪽 끝에 맞춰 놓되 화면 왼쪽으로 넘치지 않게 한다. 버튼 아래에 공간이 모자라면 위로 연다.
 * 스크롤 영역에 잘리지 않게 화면 기준(fixed)으로 놓는다.
 */
function placeMenu(trigger: DOMRect, menu: { width: number; height: number }): CSSProperties {
  const widestRight = window.innerWidth - menu.width - VIEWPORT_MARGIN_PX;
  const right = Math.max(VIEWPORT_MARGIN_PX, Math.min(window.innerWidth - trigger.right, widestRight));
  const fitsBelow = trigger.bottom + MENU_GAP_PX + menu.height + VIEWPORT_MARGIN_PX <= window.innerHeight;
  const fitsAbove = trigger.top - MENU_GAP_PX - menu.height >= VIEWPORT_MARGIN_PX;
  if (fitsBelow || !fitsAbove) return { top: trigger.bottom + MENU_GAP_PX, right };
  return { bottom: window.innerHeight - trigger.top + MENU_GAP_PX, right };
}

function itemClass(item: MenuItem): string {
  const classes = ['menu__item'];
  if (item.isDanger) classes.push('menu__item--danger');
  if (item.isChecked !== undefined || item.detail) classes.push('menu__item--rich');
  return classes.join(' ');
}

/** 버튼과 그 메뉴. 방향키로 움직이고 Escape 로 닫으면 포커스가 버튼으로 돌아온다. */
export function MenuButton({ label, items, children, buttonClassName = 'icon-button', isDisabled = false }: Props) {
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
    const menu = { width: menuRef.current.offsetWidth, height: menuRef.current.offsetHeight };
    setPosition(placeMenu(triggerRef.current.getBoundingClientRect(), menu));
  }, [isOpen]);

  useLayoutEffect(() => {
    if (position) menuRef.current?.querySelector<HTMLElement>(ITEM_SELECTOR)?.focus();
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
    const entries = Array.from(menuRef.current?.querySelectorAll<HTMLElement>(ITEM_SELECTOR) ?? []);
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
    if (event.key !== 'ArrowDown' || isOpen || isDisabled) return;
    event.preventDefault();
    setIsOpen(true);
  };

  const handleTriggerClick = () => {
    if (isOpen) close(false);
    else if (!isDisabled) setIsOpen(true);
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
        className={buttonClassName}
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        aria-controls={isOpen ? menuId : undefined}
        aria-disabled={isDisabled || undefined}
        onClick={handleTriggerClick}
        onKeyDown={handleTriggerKeyDown}
      >
        {children ?? <MoreIcon />}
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
                role={item.isChecked === undefined ? 'menuitem' : 'menuitemradio'}
                aria-checked={item.isChecked}
                tabIndex={-1}
                className={itemClass(item)}
                onClick={() => handleSelect(item)}
              >
                {/* 고르는 항목은 표시가 없는 줄도 같은 폭을 비워 이름의 왼쪽 끝을 맞춘다. */}
                {item.isChecked !== undefined && (
                  <span className="menu__check">{item.isChecked && <CheckIcon size={14} />}</span>
                )}
                {/* 긴 이름은 폭에 맞춰 줄인다. 설명이 붙는 줄(계정 이름처럼 길 수 있는 것)은 마우스를 올리면 전체가 보이게 한다. */}
                <span className="menu__text" title={item.detail ? `${item.label}\n${item.detail}` : undefined}>
                  <span className="menu__label">{item.label}</span>
                  {item.detail && <span className="menu__detail">{item.detail}</span>}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
