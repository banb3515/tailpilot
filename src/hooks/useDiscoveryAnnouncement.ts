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

  useEffect(() => {
    const started = state.refreshing && !wasRefreshing.current;
    const finished = !state.refreshing && wasRefreshing.current;
    wasRefreshing.current = state.refreshing;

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
    const total = state.devices.length;
    const online = countByStatus(state.devices, 'online');
    const changed = lastCounts.current.total !== total || lastCounts.current.online !== online;
    lastCounts.current = { total, online };
    if (wasManual || changed) setMessage(t('live.done', { count: total, online }));
  }, [state.refreshing, state.settled, state.error, state.devices, t]);

  const markManual = useCallback(() => {
    isManual.current = true;
  }, []);

  return { message, markManual, announce: setMessage };
}
