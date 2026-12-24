import { useEffect, useState } from 'react';

/**
 * `isActive` 가 `delayMs` 동안 끊기지 않고 이어졌는지 알려준다. 그 전이나 꺼진 뒤에는 거짓이다.
 * 한 번 재는 타이머라서 상태를 다시 읽는 주기와는 상관이 없다.
 */
export function useDelayedFlag(isActive: boolean, delayMs: number): boolean {
  const [hasElapsed, setHasElapsed] = useState(false);

  useEffect(() => {
    if (!isActive) return;
    const timer = setTimeout(() => setHasElapsed(true), delayMs);
    return () => {
      clearTimeout(timer);
      setHasElapsed(false);
    };
  }, [isActive, delayMs]);

  return isActive && hasElapsed;
}
