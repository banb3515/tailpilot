import { useEffect, useRef } from 'react';
import type { ViewerMap } from '../hooks/useViewers';
import { isTailscaleConnected, tailscaleFailureIds } from '../lib/connectFailure';
import type { TailscaleStatus } from '../lib/types';

/**
 * Tailscale 이 연결돼 있지 않아서 못 한 연결의 기록이 남아 있는 동안 Tailscale 이 연결되면, 그 기록들을 지운다(`onDismiss`).
 * 까닭이 사라졌는데 알림과 줄의 「연결 실패」가 남아 있지 않게 하려는 것이다. 연결은 하지 않는다. 사용자가 다시 누른다.
 *
 * 알림에 떠 있는 기록만이 아니라 그런 기록을 모두 지운다. 꺼진 채로 두 장치를 눌렀으면 기록도 둘이고 알림은 나중 것 하나다.
 * 떠 있는 것만 지우면, 그 자리에 앞 장치의 「Tailscale 이 연결돼 있지 않아…」가 이미 연결된 뒤에 다시 뜬다.
 *
 * 연결돼 있지 않은 것을 목록 화면이 본 뒤에 연결됐을 때만 지운다. 목록 화면의 Tailscale 상태는 탐색 주기만큼 늦어서,
 * 방금 꺼진 것을 아직 모를 수 있다. 「연결돼 있다」는 것만으로 지우면 알림이 뜨자마자 사라진다.
 *
 * 목록 화면이 다시 연결을 보내고 기다리는 장치(`pendingId`)의 기록은 건드리지 않는다. 닫으면 방금 보낸 연결까지 그만둔다.
 */
export function useDismissTailscaleFailures(
  viewers: ViewerMap,
  pendingId: string | null,
  status: TailscaleStatus | null,
  onDismiss: (deviceId: string) => void,
): void {
  const sawDisconnected = useRef(false);

  useEffect(() => {
    if (status === null) return;
    if (!isTailscaleConnected(status)) {
      sawDisconnected.current = true;
      return;
    }
    if (!sawDisconnected.current) return;
    // 한 번만 닫는다. 셸이 `closed` 를 알려 오기 전에 상태를 다시 읽어도 되풀이하지 않는다.
    sawDisconnected.current = false;
    for (const deviceId of tailscaleFailureIds(viewers, pendingId)) onDismiss(deviceId);
  }, [viewers, pendingId, status, onDismiss]);
}
