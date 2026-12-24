import { useEffect, useRef } from 'react';

export interface ShortcutHandlers {
  /** Cmd/Ctrl+R */
  onRefresh: () => void;
  /** Cmd/Ctrl+N */
  onAddDevice: () => void;
}

type ShortcutAction = keyof ShortcutHandlers;

/**
 * 누른 키가 어떤 단축키인지 고른다.
 * 한글 입력 상태에서는 `key` 가 'ㄱ' 처럼 나올 수 있어서 자판 위치(`code`)도 같이 본다.
 */
export function matchShortcut(event: KeyboardEvent): ShortcutAction | null {
  const hasModifier = event.metaKey || event.ctrlKey;
  if (!hasModifier || event.altKey || event.shiftKey) return null;
  const key = event.key.toLowerCase();
  if (key === 'r' || event.code === 'KeyR') return 'onRefresh';
  if (key === 'n' || event.code === 'KeyN') return 'onAddDevice';
  return null;
}

/** 창 전체에서 듣는 단축키. `isAddEnabled` 가 거짓이면(대화상자가 열려 있을 때) 「장치 추가」는 무시한다. */
export function useShortcuts(handlers: ShortcutHandlers, isAddEnabled: boolean): void {
  const latest = useRef({ handlers, isAddEnabled });

  useEffect(() => {
    latest.current = { handlers, isAddEnabled };
  }, [handlers, isAddEnabled]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      const action = matchShortcut(event);
      if (!action) return;
      // 새로 고침은 페이지 다시 불러오기를, 새 창 단축키는 빈 창이 뜨는 것을 막는다.
      event.preventDefault();
      if (action === 'onAddDevice' && !latest.current.isAddEnabled) return;
      latest.current.handlers[action]();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);
}
