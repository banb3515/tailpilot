import { useEffect, useRef, useState } from 'react';
import { listViewers, onViewerState } from '../lib/api';
import type { Unlisten } from '../lib/api';
import { isWithheld, toCommandError } from '../lib/errors';
import type { CommandError, ViewerState } from '../lib/types';

export type ViewerMap = ReadonlyMap<string, ViewerState>;

const NO_VIEWERS: ViewerMap = new Map();

/**
 * 닫힌 것은 목록에서 빼고, 나머지는 장치 id 로 최신 상태만 남긴다.
 * 방금 알려 온 장치는 맨 뒤로 옮긴다. 그래서 맵의 순서가 셸이 알려 온 순서다(가장 나중의 실패 기록을 고르는 데 쓴다).
 */
export function applyViewerState(viewers: ViewerMap, state: ViewerState): ViewerMap {
  const next = new Map(viewers);
  next.delete(state.id);
  if (state.phase !== 'closed') next.set(state.id, state);
  return next;
}

/**
 * 이 앱의 Viewer 상태. 창뿐 아니라 창이 없는 확인 중인 열기와 실패 기록도 담긴다(docs/ARCHITECTURE.md 6절 「Viewer 상태」).
 * `viewer://state` 를 듣기 시작한 뒤에 `list_viewers` 로 읽고, 그 뒤로는 이벤트로 따라간다.
 * `onState` 는 셸이 이벤트로 상태를 알려 올 때마다 불린다. 처음에 읽는 목록에는 불리지 않는다.
 */
export function useViewers(
  onError: (error: CommandError) => void,
  onState?: (state: ViewerState) => void,
): ViewerMap {
  const [viewers, setViewers] = useState<ViewerMap>(NO_VIEWERS);
  const onErrorRef = useRef(onError);
  const onStateRef = useRef(onState);

  useEffect(() => {
    onErrorRef.current = onError;
    onStateRef.current = onState;
  }, [onError, onState]);

  useEffect(() => {
    let active = true;
    let unlisten: Unlisten | null = null;
    // 목록을 받기 전에 이벤트로 먼저 알게 된 장치. 늦게 온 목록이 더 새로운 상태를 덮지 않게 한다.
    const seenByEvent = new Set<string>();
    const fail = (error: unknown) => {
      const failure = toCommandError(error);
      // 화면이 시키지 않은 읽기다. 셸이 답을 싣지 않은 것까지 알림으로 띄우지 않는다.
      if (active && !isWithheld(failure)) onErrorRef.current(failure);
    };

    const listening = onViewerState((state) => {
      seenByEvent.add(state.id);
      setViewers((current) => applyViewerState(current, state));
      onStateRef.current?.(state);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(fail);

    // 듣기 시작한 뒤에 읽는다. 먼저 읽으면 읽은 뒤부터 듣기 전까지 셸이 남긴 상태(연결 실패 기록)를 놓친다.
    // 듣지 못하게 됐어도 지금 상태는 읽어 보여 준다.
    listening
      .then(() => (active ? listViewers() : []))
      .then((states) => {
        if (!active) return;
        const fresh = states.filter((state) => !seenByEvent.has(state.id));
        if (fresh.length === 0) return;
        // 목록으로 읽은 것은 그사이 이벤트로 알게 된 것보다 먼저 있던 상태다. 순서도 그렇게 둔다.
        setViewers((current) => [...current.values()].reduce(applyViewerState, fresh.reduce(applyViewerState, NO_VIEWERS)));
      })
      .catch(fail);

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return viewers;
}
