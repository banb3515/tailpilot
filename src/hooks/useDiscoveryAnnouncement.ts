import { useCallback, useEffect, useRef, useState } from 'react';
import type { Translate } from '../i18n';
import { countByStatus } from '../lib/deviceList';
import type { DiscoveryState } from '../lib/discoveryState';

export interface DiscoveryAnnouncement {
  /** 화면 읽기 프로그램에 들려줄 문장. 보이지 않는 aria-live 영역에 넣는다. */
  message: string;
  /** 사용자가 직접 새로 고쳤음을 알린다. 그 탐색은 결과가 같아도 끝났다고 말해 준다. */
  markManual: () => void;
  announce: (message: string) => void;
}

const NOTHING_ANNOUNCED = -1;

/**
 * 탐색의 시작과 끝을 말로 알린다.
 * 10초마다 도는 자동 탐색까지 매번 읽으면 시끄러우므로, 자동 탐색은 장치 수가 바뀌었을 때만 알린다.
 */
export function useDiscoveryAnnouncement(state: DiscoveryState, t: Translate): DiscoveryAnnouncement {
  const [message, setMessage] = useState('');
  const wasRefreshing = useRef(false);
  const isManual = useRef(false);
  const lastCounts = useRef({ total: NOTHING_ANNOUNCED, online: NOTHING_ANNOUNCED });
  /** 지금 도는 탐색이 시작됐을 때 이미 반영돼 있던 끝난 결과. 끝났을 때도 이 값이면 이번에는 받은 결과가 없다. */
  const completedAtStart = useRef(state.completedStartedAt);

  useEffect(() => {
    const started = state.refreshing && !wasRefreshing.current;
    const finished = !state.refreshing && wasRefreshing.current;
    wasRefreshing.current = state.refreshing;

    if (started) completedAtStart.current = state.completedStartedAt;
    if (started && (isManual.current || !state.settled)) {
      setMessage(t('live.searching'));
      return;
    }
    if (!finished) return;

    const wasManual = isManual.current;
    isManual.current = false;
    if (state.error) {
      setMessage(t('live.failed'));
      return;
    }
    // 이번 탐색에서 끝난 결과를 받지 못했으면 「찾았다」고 할 것이 없다. 셸이 답을 싣지 않은 탐색이 이렇게 끝난다.
    // 화면에 남아 있는 목록은 앞선 탐색의 것이라, 사용자가 직접 새로 고쳤더라도 그 대수를 다시 말하지 않는다.
    if (state.completedStartedAt === completedAtStart.current) return;
    const total = state.devices.length;
    const online = countByStatus(state.devices, 'online');
    const changed = lastCounts.current.total !== total || lastCounts.current.online !== online;
    lastCounts.current = { total, online };
    if (wasManual || changed) setMessage(t('live.done', { count: total, online }));
  }, [state.refreshing, state.settled, state.error, state.devices, state.completedStartedAt, t]);

  const markManual = useCallback(() => {
    isManual.current = true;
  }, []);

  return { message, markManual, announce: setMessage };
}
