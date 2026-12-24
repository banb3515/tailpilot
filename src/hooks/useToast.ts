import { useCallback, useEffect, useRef, useState } from 'react';

export type ToastTone = 'info' | 'danger';

export interface Toast {
  id: number;
  text: string;
  tone: ToastTone;
}

export interface ToastControls {
  toast: Toast | null;
  showToast: (text: string, tone?: ToastTone) => void;
  dismissToast: () => void;
}

const TOAST_DURATION_MS: Record<ToastTone, number> = {
  info: 3_500,
  // 오류는 읽을 시간이 더 필요하다.
  danger: 8_000,
};

/** 화면 아래에 잠깐 뜨는 알림 하나. 새 알림이 오면 앞의 것을 바꾼다. */
export function useToast(): ToastControls {
  const [toast, setToast] = useState<Toast | null>(null);
  const nextId = useRef(1);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), TOAST_DURATION_MS[toast.tone]);
    return () => clearTimeout(timer);
  }, [toast]);

  const showToast = useCallback((text: string, tone: ToastTone = 'info') => {
    setToast({ id: nextId.current, text, tone });
    nextId.current += 1;
  }, []);
  const dismissToast = useCallback(() => setToast(null), []);

  return { toast, showToast, dismissToast };
}
