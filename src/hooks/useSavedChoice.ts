import { useCallback, useEffect, useRef, useState } from 'react';

export interface SavedChoice<T> {
  /** 저장하는 중이면 마지막으로 고른 값. 저장이 끝나기 전에도 고른 쪽을 보여 주는 데 쓴다. */
  pending: T | null;
  /** 고른 값을 바로 저장한다. */
  change: (value: T) => void;
}

/**
 * 고르면 바로 저장하는 설정 하나(원격 화면 창을 여는 방식, 작은 창으로 이어 보기).
 * 고르는 것은 저장하는 중에도 막지 않는다(막으면 키보드 포커스를 잃는다). 그때는 마지막으로 고른 값만 기억해 두고
 * 앞선 저장이 끝난 뒤에 보낸다. 두 저장의 답이 뒤바뀌어 도착하는 일이 없다.
 * 저장하지 못하면 `onFailed` 를 부르고, 기다리던 값은 보내지 않는다. 화면은 저장돼 있는 값으로 돌아간다.
 */
export function useSavedChoice<T>(save: (value: T) => Promise<void>, onFailed: (error: unknown) => void): SavedChoice<T> {
  const [pending, setPending] = useState<T | null>(null);
  const queue = useRef<{ isSending: boolean; next: T | null }>({ isSending: false, next: null });
  const latest = useRef({ save, onFailed });

  useEffect(() => {
    latest.current = { save, onFailed };
  });

  const change = useCallback(async (value: T) => {
    const saves = queue.current;
    saves.next = value;
    setPending(value);
    if (saves.isSending) return;
    saves.isSending = true;
    try {
      while (saves.next !== null) {
        const wanted = saves.next;
        saves.next = null;
        await latest.current.save(wanted);
      }
    } catch (caught: unknown) {
      // 기다리던 값은 보내지 않는다. 다음에 고를 때 그 자리를 새 값이 덮어쓴다.
      latest.current.onFailed(caught);
    } finally {
      saves.isSending = false;
      setPending(null);
    }
  }, []);

  return { pending, change: (value) => void change(value) };
}
