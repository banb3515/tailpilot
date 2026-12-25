import { useCallback, useEffect, useReducer, useState } from 'react';
import { getDevices, onDiscoveryUpdate, refreshDevices } from '../lib/api';
import type { Unlisten } from '../lib/api';
import type { DeviceEdit } from '../lib/deviceList';
import { INITIAL_DISCOVERY_STATE, discoveryReducer } from '../lib/discoveryState';
import type { DiscoveryState } from '../lib/discoveryState';
import { toCommandError } from '../lib/errors';
import { RefreshScheduler } from '../lib/refreshScheduler';
import type { RefreshRequest } from '../lib/refreshScheduler';

export interface Discovery {
  state: DiscoveryState;
  /** 탐색을 돌린다. 이미 돌고 있으면 그 탐색을 같이 기다린다. */
  refresh: (request?: RefreshRequest) => Promise<void>;
  /** 명령이 성공한 직후 목록에 먼저 반영한다. 다음 탐색 결과가 오면 그 값이 이긴다. */
  applyEdit: (apply: DeviceEdit) => void;
  /**
   * 지금까지 시작한 탐색의 횟수. 탐색이 시작될 때마다 1씩 는다.
   * Tailscale·이 기기의 호스트 같은 다른 상태가 따로 타이머를 두지 않고 같은 박자로 다시 읽는 데 쓴다.
   */
  cycle: number;
}

const STARTING_STATE: DiscoveryState = { ...INITIAL_DISCOVERY_STATE, refreshing: true };

function isWindowVisible(): boolean {
  return document.visibilityState === 'visible';
}

/**
 * 장치 목록과 새로 고침 정책.
 * 마지막 결과(`get_devices`)로 바로 그리고, 화면이 붙을 때·창이 다시 보일 때·보이는 동안 10초마다 탐색한다.
 *
 * 거절은 전부 `failed` 로 리듀서에 넘긴다. 셸이 답을 싣지 않은 거절(`withheld`)은 리듀서가 버리므로
 * 알림이 뜨지 않고, 탐색은 평소 박자대로 이어진다.
 */
export function useDiscovery(): Discovery {
  // 화면이 붙자마자 탐색을 시작하므로 처음부터 「찾는 중」으로 그린다. 첫 프레임이 깜빡이지 않는다.
  const [state, dispatch] = useReducer(discoveryReducer, STARTING_STATE);
  const [cycle, setCycle] = useState(0);

  const [scheduler] = useState(
    () =>
      new RefreshScheduler({
        run: async () => {
          setCycle((count) => count + 1);
          try {
            // 탐색은 한 번에 하나만 돈다. 그래서 방금 기다린 답이 가장 새로운 결과다.
            dispatch({ type: 'report', report: await refreshDevices(), isLatest: true });
          } catch (error: unknown) {
            dispatch({ type: 'failed', error: toCommandError(error) });
          }
        },
        isVisible: isWindowVisible,
        onBusyChange: (busy) => dispatch({ type: busy ? 'refreshStarted' : 'refreshSettled' }),
      }),
  );

  useEffect(() => {
    let active = true;
    let unlisten: Unlisten | null = null;
    const fail = (error: unknown) => dispatch({ type: 'failed', error: toCommandError(error) });

    onDiscoveryUpdate((report) => dispatch({ type: 'report', report }))
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch(fail);

    getDevices()
      .then((report) => {
        if (active && report) dispatch({ type: 'report', report });
      })
      .catch(fail);

    scheduler.start();

    const handleRegain = () => scheduler.handleRegain();
    window.addEventListener('focus', handleRegain);
    document.addEventListener('visibilitychange', handleRegain);

    return () => {
      active = false;
      unlisten?.();
      scheduler.stop();
      window.removeEventListener('focus', handleRegain);
      document.removeEventListener('visibilitychange', handleRegain);
    };
  }, [scheduler]);

  const refresh = useCallback((request?: RefreshRequest) => scheduler.request(request), [scheduler]);
  const applyEdit = useCallback(
    (apply: DeviceEdit) => dispatch({ type: 'edit', edit: { at: Date.now(), apply } }),
    [],
  );

  return { state, refresh, applyEdit, cycle };
}
