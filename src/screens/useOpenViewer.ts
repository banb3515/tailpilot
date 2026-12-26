import { useCallback, useRef, useState } from 'react';
import { openViewer } from '../lib/api';
import { toCommandError } from '../lib/errors';
import type { CommandError, Device, ViewerState } from '../lib/types';

export interface OpenViewer {
  /** Viewer 를 열거나 이미 열린 창을 앞으로 가져온다. `displayId` 를 주면 그 모니터로 연다. */
  connect: (device: Device, displayId?: string) => void;
  /** 모바일에서 「연결」을 누른 뒤 호스트의 페이지를 기다리는 장치의 id. 없으면 `null`. 데스크톱에서는 늘 `null` 이다. */
  pendingId: string | null;
  /**
   * 셸이 장치의 Viewer 상태를 알려 왔다. 그 장치를 기다리던 중이면 기다림을 끝낸다.
   * 호스트를 확인하는 중(`opening`)이라는 것은 아직 기다리는 중이라는 뜻이라 끝내지 않는다.
   */
  handleViewerState: (state: ViewerState) => void;
}

interface Dependencies {
  /** 창이 하나뿐인 모바일인가. 플랫폼을 아직 모르면 거짓으로 준다. */
  isMobile: boolean;
  reportError: (error: CommandError) => void;
  /** 모바일에서 새 연결을 보낸 직후. 기다리는 중임을 말로 알리는 데 쓴다. */
  onConnecting: (device: Device) => void;
}

/**
 * `open_viewer` 를 보내고, 모바일에서는 그 뒤 기다리는 장치를 기억한다.
 *
 * 모바일은 `main` WebView 하나가 목록 화면과 호스트의 페이지를 오간다. 셸은 먼저 호스트가 답하는지 확인하고
 * (docs/ARCHITECTURE.md 6절 「Viewer 상태」), 그동안은 `opening` 을 알려 온다. 호스트가 답해서 `main` 을 보낸 뒤로는
 * 목록 화면에 줄 답과 이벤트를 막으므로(6절 「Android 의 이벤트」), 호스트의 페이지가 뜨거나 셸이 포기할 때까지
 * (7절 「열기 감시」, 20초) 그 줄에 일어나는 일을 목록 화면이 알 길이 없다. 그래서 「기다리는 중」은 여기서만 기억한다.
 * 셸에 묻지 않는다. 그동안의 `list_viewers` 답이 곧 뜰 호스트의 문서로 들어갈 수 있어서다.
 *
 * 기다림은 `open_viewer` 가 거절되거나, 다른 장치를 열거나, 셸이 그 장치에 `opening` 이 아닌 상태를 알려 오면 끝난다.
 * 연결하지 못했으면 `failed`, 확인을 그만뒀으면 `closed` 가 온다. `opening` 은 기다림의 한가운데라서 끝내지 않는다.
 * 끝내면 같은 장치를 다시 눌렀을 때 막을 것이 없어진다.
 * 그 밖에는 이 문서가 사라질 때 끝난다. 호스트의 페이지가 뜨면 이 문서가 사라지고, 셸이 포기하면 목록 화면을
 * 다시 부르기 때문이다. 그래서 시간을 재서 거두는 장치는 두지 않는다.
 */
export function useOpenViewer({ isMobile, reportError, onConnecting }: Dependencies): OpenViewer {
  const [pendingId, setPendingId] = useState<string | null>(null);
  // 그리기를 기다리지 않고 바로 읽는 값. 같은 장치를 잇달아 두 번 눌러도 두 번째를 막는다.
  const pendingRef = useRef<string | null>(null);

  const setPending = useCallback((id: string | null) => {
    pendingRef.current = id;
    setPendingId(id);
  }, []);

  /** 그 장치를 기다리던 중일 때만 거둔다. 그 사이 다른 장치로 넘어갔으면 그대로 둔다. */
  const endPending = useCallback(
    (id: string) => {
      if (pendingRef.current === id) setPending(null);
    },
    [setPending],
  );

  const connect = useCallback(
    (device: Device, displayId?: string) => {
      if (isMobile) {
        // 이미 그 장치의 화면을 기다리고 있다. 한 번 더 보내면 셸이 같은 열기를 처음부터 다시 시작한다.
        if (pendingRef.current === device.id) return;
        setPending(device.id);
        onConnecting(device);
      }
      openViewer(device.id, displayId).catch((error: unknown) => {
        endPending(device.id);
        reportError(toCommandError(error));
      });
    },
    [isMobile, setPending, endPending, onConnecting, reportError],
  );

  const handleViewerState = useCallback(
    (state: ViewerState) => {
      if (state.phase !== 'opening') endPending(state.id);
    },
    [endPending],
  );

  return { connect, pendingId, handleViewerState };
}
