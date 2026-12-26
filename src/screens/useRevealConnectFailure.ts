import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import type { ViewerMap } from '../hooks/useViewers';
import { connectFailureKey, connectFailureKeys } from '../lib/connectFailure';
import type { ConnectFailure } from '../lib/connectFailure';

const NONE: ReadonlySet<string> = new Set();

/**
 * 새 실패가 알림에 뜨면 목록(`listRef`, 스크롤되는 영역)을 맨 위로 올려 알림이 보이게 한다. 포커스는 옮기지 않는다.
 *
 * 알림은 목록 맨 위에 생긴다. 목록을 조금이라도 내려 둔 채로 「연결」을 눌렀으면 알림은 보이는 곳 위쪽에 생기고,
 * 엔진은 보이던 줄이 밀리지 않게 그만큼 더 내려 둔다. 그대로 두면 그 줄의 「연결 실패」만 보이고 까닭은 볼 수 없다.
 *
 * 방금 생긴 실패일 때만 움직인다. 같은 실패가 남아 있는 동안과, 나중 실패의 기록이 사라져(닫았다, 그 장치에 다시
 * 연결했다) 앞선 실패의 알림이 다시 드러났을 때는 그대로 둔다. 아래쪽 줄을 누른 사람을 예전 알림으로 끌어올리지 않는다.
 * 부드럽게 움직일지는 CSS(scroll-behavior)가 정한다. 움직임 줄이기 설정을 거기서 따른다.
 */
export function useRevealConnectFailure(
  listRef: RefObject<HTMLElement | null>,
  shown: ConnectFailure | null,
  viewers: ViewerMap,
  pendingId: string | null,
): void {
  // 앞서 그렸을 때 남아 있던 실패들. 알림에 뜬 것이 여기에 있었으면 새 실패가 아니다.
  const known = useRef(NONE);
  const shownKey = shown ? connectFailureKey(shown) : null;

  useEffect(() => {
    const isNew = shownKey !== null && !known.current.has(shownKey);
    known.current = new Set(connectFailureKeys(viewers, pendingId));
    const list = listRef.current;
    if (isNew && list && list.scrollTop !== 0) list.scrollTop = 0;
  }, [listRef, shownKey, viewers, pendingId]);
}
