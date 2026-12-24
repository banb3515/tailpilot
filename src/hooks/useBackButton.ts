import { useEffect, useRef } from 'react';
import { registerBackHandler } from '../lib/backButton';

/**
 * `isActive` 인 동안 Android 의 뒤로 가기를 `onBack` 이 받는다. 여럿이 걸려 있으면 가장 나중에
 * 켜진 것(맨 위에 뜬 것)만 불린다. 데스크톱에서는 아무 일도 하지 않는다.
 */
export function useBackButton(onBack: () => void, isActive = true): void {
  const latest = useRef(onBack);

  useEffect(() => {
    latest.current = onBack;
  }, [onBack]);

  // 켜질 때 한 번만 등록한다. 다시 그릴 때마다 등록하면 쌓인 순서가 바뀐다.
  useEffect(() => {
    if (!isActive) return;
    return registerBackHandler(() => latest.current());
  }, [isActive]);
}
