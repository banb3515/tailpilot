import { useEffect, useRef, useState } from 'react';
import { listViewers, onViewerState } from '../lib/api';
import type { Unlisten } from '../lib/api';
import { toCommandError } from '../lib/errors';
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

/** 이 앱이 열어 둔 Viewer 창의 상태. `list_viewers` 로 시작하고 `viewer://state` 로 따라간다. */
export function useViewers(onError: (error: CommandError) => void): ViewerMap {
  const [viewers, setViewers] = useState<ViewerMap>(NO_VIEWERS);
  const onErrorRef = useRef(onError);

  useEffect(() => {
    onErrorRef.current = onError;
  }, [onError]);

  useEffect(() => {
    let active = true;
    let unlisten: Unlisten | null = null;
    // 목록을 받기 전에 이벤트로 먼저 알게 된 장치. 늦게 온 목록이 더 새로운 상태를 덮지 않게 한다.
    const seenByEvent = new Set<string>();
    const fail = (error: unknown) => {
      if (active) onErrorRef.current(toCommandError(error));
    };

    onViewerState((state) => {
      seenByEvent.add(state.id);
      setViewers((current) => applyViewerState(current, state));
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
