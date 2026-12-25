import { useEffect, useRef, useState } from 'react';
import { listViewers, onViewerState } from '../lib/api';
import type { Unlisten } from '../lib/api';
import { isWithheld, toCommandError } from '../lib/errors';
import type { CommandError, ViewerState } from '../lib/types';

export type ViewerMap = ReadonlyMap<string, ViewerState>;

const NO_VIEWERS: ViewerMap = new Map();

/** 닫힌 창은 목록에서 빼고, 나머지는 장치 id 로 최신 상태만 남긴다. */
export function applyViewerState(viewers: ViewerMap, state: ViewerState): ViewerMap {
  const next = new Map(viewers);
  if (state.phase === 'closed') next.delete(state.id);
  else next.set(state.id, state);
  return next;
}

/**
 * 이 앱이 열어 둔 Viewer 창의 상태. `list_viewers` 로 시작하고 `viewer://state` 로 따라간다.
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

    onViewerState((state) => {
      seenByEvent.add(state.id);
      setViewers((current) => applyViewerState(current, state));
      onStateRef.current?.(state);
    })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(fail);

    listViewers()
      .then((states) => {
        if (!active) return;
        const fresh = states.filter((state) => !seenByEvent.has(state.id));
        setViewers((current) => fresh.reduce(applyViewerState, current));
      })
      .catch(fail);

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return viewers;
}
