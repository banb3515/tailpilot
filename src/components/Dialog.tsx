import { useEffect, useId, useRef } from 'react';
import type { MouseEvent, ReactNode, RefObject } from 'react';
import { useBackButton } from '../hooks/useBackButton';
import { useI18n } from '../i18n';
import { CloseIcon } from './icons';

type Props = {
  title: string;
  /** 제목 아래에 작게 붙는 설명(예: 장치 이름). */
  subtitle?: string;
  onClose: () => void;
  /** 명령이 진행 중이면 참. Escape 와 바깥 클릭으로 닫히지 않는다. */
  isBusy?: boolean;
  /** 열릴 때 포커스를 줄 요소. 없으면 대화상자 안의 첫 조작 요소다. */
  initialFocusRef?: RefObject<HTMLElement | null>;
  /** 읽을 것이 많은 대화상자는 `wide` 로 폭과 높이를 더 쓴다. */
  size?: 'default' | 'wide';
  children: ReactNode;
};

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

/** 입력기가 글자를 조합하는 동안의 키는 keyCode 가 이 값으로 온다(WebKit 은 isComposing 을 늦게 올린다). */
const IME_PROCESSING_KEY_CODE = 229;

function focusableIn(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
}

function isComposing(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === IME_PROCESSING_KEY_CODE;
}

/** Tab 이 대화상자 밖으로 나가지 않게 처음과 끝을 잇는다. 포커스가 밖에 있으면 안으로 데려온다. */
function trapTab(event: KeyboardEvent, container: HTMLElement): void {
  const focusable = focusableIn(container);
  if (focusable.length === 0) {
    event.preventDefault();
    container.focus();
    return;
  }
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const current = document.activeElement;
  const isOutside = !container.contains(current);

  if (event.shiftKey && (current === first || current === container || isOutside)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (current === last || isOutside)) {
    event.preventDefault();
    first.focus();
  }
}

function currentlyFocused(): HTMLElement | null {
  const active = document.activeElement;
  return active instanceof HTMLElement && active !== document.body ? active : null;
}

/**
 * 모달 대화상자. 열리면 포커스를 안으로 옮기고 가두며, 닫히면 원래 있던 곳으로 돌려준다.
 * 뒤의 화면을 못 쓰게 막는 일(`inert`)은 대화상자를 띄우는 쪽이 한다.
 * 돌아갈 곳이 사라졌을 때(예: 그 줄을 지웠을 때) 포커스를 어디에 둘지도 띄우는 쪽이 정한다.
 */
export function Dialog({
  title,
  subtitle,
  onClose,
  isBusy = false,
  initialFocusRef,
  size = 'default',
  children,
}: Props) {
  const { t } = useI18n();
  const titleId = useId();
  const panelRef = useRef<HTMLDivElement>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const latest = useRef({ onClose, isBusy });

  useEffect(() => {
    latest.current = { onClose, isBusy };
  }, [onClose, isBusy]);

  useEffect(() => {
    // 연 곳은 처음 한 번만 기억한다. 개발 모드는 이 효과를 정리했다가 다시 돌리는데,
    // 그때는 포커스가 이미 대화상자 안에 있어서 다시 읽으면 돌아갈 곳을 잃는다.
    openerRef.current ??= currentlyFocused();
    const panel = panelRef.current;
    const target = initialFocusRef?.current ?? (panel ? focusableIn(panel)[0] : null) ?? panel;
    target?.focus();
    return () => {
      if (openerRef.current?.isConnected) openerRef.current.focus();
    };
    // 열릴 때 한 번만 포커스를 옮긴다. 그래서 의존성을 비워 둔다.
  }, []);

  // 키는 문서에서 듣는다. 포커스가 대화상자 밖(문서 바탕, 알림)으로 나가도 Escape 와 Tab 가두기가 듣는다.
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      const panel = panelRef.current;
      if (!panel) return;
      if (event.key === 'Escape') {
        // 한글 조합을 취소하는 Escape 는 입력기의 몫이다.
        if (isComposing(event) || latest.current.isBusy) return;
        latest.current.onClose();
      } else if (event.key === 'Tab') {
        trapTab(event, panel);
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, []);

  // Android 의 뒤로 가기는 Escape 처럼 대화상자를 닫는다. 명령이 진행 중이면 닫지 않지만,
  // 그때도 뒤로 가기는 여기서 받는다. 받지 않으면 앱이 닫힌다.
  useBackButton(() => {
    if (!isBusy) onClose();
  });

  const handleBackdropMouseDown = (event: MouseEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return;
    // 바탕을 눌러도 포커스가 문서로 빠져나가지 않게 한다.
    event.preventDefault();
    if (!isBusy) onClose();
  };

  return (
    <div
      className={size === 'wide' ? 'dialog-backdrop dialog-backdrop--wide' : 'dialog-backdrop'}
      onMouseDown={handleBackdropMouseDown}
    >
      <div
        ref={panelRef}
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
      >
        <div className="dialog__header">
          <div className="dialog__titles">
            <h2 id={titleId} className="dialog__title">
              {title}
            </h2>
            {subtitle && <p className="dialog__subtitle">{subtitle}</p>}
          </div>
          <button
            type="button"
            className="icon-button"
            aria-label={t('common.close')}
            disabled={isBusy}
            onClick={onClose}
          >
            <CloseIcon />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}
