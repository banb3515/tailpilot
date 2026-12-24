import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';

function isFocusLost(): boolean {
  const active = document.activeElement;
  return active === null || active === document.body;
}

/**
 * 구역(상태 줄) 안에서 포커스를 갖고 있던 버튼이 상태가 바뀌어 사라지면, 포커스를 그 구역으로 옮긴다.
 *
 * 「시작」이나 「연결」은 누른 결과로 자기 자신이 없어진다. 그대로 두면 포커스가 문서 바탕에 떨어져
 * 화면 읽기 프로그램이 어디에 있는지 잃고, 엔진에 따라서는 다음 Tab 이 창 맨 위에서 다시 시작한다.
 * 구역 요소는 `tabIndex={-1}` 이어야 한다.
 *
 * 포커스가 구역 안에 있는지는 이벤트로 따라간다(Tab 으로 가서 바로 누르면 그 사이에 다시 그려지지 않는다).
 * 포커스가 사라졌는지는 부르는 컴포넌트가 다시 그려질 때마다 본다. 버튼이 없어지는 것이 그때의 일이기 때문이다.
 * 사용자가 스스로 포커스를 뗀 것(창의 빈 곳을 누름)은 되살리지 않는다.
 */
export function useKeepFocusInRegion(regionRef: RefObject<HTMLElement | null>): void {
  const hadFocus = useRef(false);

  // 구역 요소는 없다가 생길 수 있어서(상태를 알기 전에는 그리지 않는다) 그릴 때마다 다시 건다.
  useEffect(() => {
    const region = regionRef.current;
    if (!region) {
      hadFocus.current = false;
      return;
    }
    if (hadFocus.current && isFocusLost()) region.focus({ preventScroll: true });
    hadFocus.current = region.contains(document.activeElement);

    const handleFocusIn = () => {
      hadFocus.current = true;
    };
    const handleFocusOut = (event: FocusEvent) => {
      const left = event.target;
      const next = event.relatedTarget;
      if (next instanceof Node) {
        // 다른 요소로 옮겨 갔다. 구역 밖이면 더는 이 구역의 일이 아니다.
        if (!region.contains(next)) hadFocus.current = false;
        return;
      }
      if (!(left instanceof Node)) return;
      // 요소가 지워지면서 이 이벤트를 내는 엔진이 있다. 그때는 이 일이 끝나면 요소가 문서에 없다.
      // 문서에 남아 있고 포커스도 떠났다면 사용자가 스스로 뗀 것이다. 창이 뒤로 간 것은 포커스가 그대로다.
      queueMicrotask(() => {
        if (left.isConnected && document.activeElement !== left) hadFocus.current = false;
      });
    };
    region.addEventListener('focusin', handleFocusIn);
    region.addEventListener('focusout', handleFocusOut);
    return () => {
      region.removeEventListener('focusin', handleFocusIn);
      region.removeEventListener('focusout', handleFocusOut);
    };
  });
}
