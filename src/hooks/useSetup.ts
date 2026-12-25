import { useCallback, useEffect, useRef, useState } from 'react';
import {
  getSetupStatus,
  markOnboardingSeen,
  openSettingsTarget,
  setLanDiscovery,
  setViewerWindow,
} from '../lib/api';
import { toCommandError } from '../lib/errors';
import type { ReportError } from '../lib/errorText';
import type { LanDiscovery, SettingsTarget, SetupStatus, ViewerWindowMode } from '../lib/types';
import { usePolledStatus } from './usePolledStatus';

export interface SetupControls {
  /** 마지막으로 받은 상태. 아직 받지 못했거나 읽지 못했으면 `null`. */
  status: SetupStatus | null;
  /** 상태를 한 번도 받지 못했고 아직 읽는 중이다. */
  isLoading: boolean;
  /** 같은 네트워크 검색을 바꾸는 중이면 바꾸려는 값. */
  lanBusy: LanDiscovery | null;
  /** 같은 네트워크 검색을 켜거나 끄고, 이어서 장치 탐색을 다시 돌린다. 켤 때 OS 가 권한을 묻는다. */
  changeLanDiscovery: (mode: LanDiscovery) => void;
  /** 원격 화면 창을 여는 방식을 저장하는 중이면 마지막으로 고른 값. 저장이 끝나기 전에도 고른 쪽을 보여 주는 데 쓴다. */
  viewerWindowPending: ViewerWindowMode | null;
  /** 원격 화면 창을 여는 방식을 바로 저장한다. 다음에 여는 창부터 쓰인다. */
  changeViewerWindow: (mode: ViewerWindowMode) => void;
  openSettings: (target: SettingsTarget) => void;
  /** 처음 실행 안내를 봤다고 기록한다. */
  markSeen: () => void;
  reload: () => void;
}

interface Dependencies {
  /** 탐색 주기의 횟수(`useDiscovery`). */
  cycle: number;
  /** 안내 창이 열려 있는가. 열려 있는 동안에만 다시 읽는다. */
  isOpen: boolean;
  /** 장치 탐색이 돌고 있는가. 탐색이 끝나는 순간을 아는 데 쓴다. */
  isRefreshing: boolean;
  refreshDevices: () => void;
  reportError: ReportError;
}

const FIRST_CYCLE = 1;

/**
 * 권한과 설정 안내의 상태. (docs/ARCHITECTURE.md 12절)
 * 첫 탐색이 시작될 때 한 번 읽는다(처음 실행 안내를 띄울지 빨리 알아야 한다).
 * 그 뒤로는 안내 창이 열려 있는 동안에만 읽는다: 열 때 한 번, 그리고 탐색이 끝날 때마다 한 번.
 * 닫혀 있을 때는 볼 사람이 없는데, 셸이 권한 상태를 알아내는 일은 가볍지 않을 수 있어서다.
 */
export function useSetup(dependencies: Dependencies): SetupControls {
  const { isOpen, isRefreshing } = dependencies;
  const firstReadKey = Math.min(dependencies.cycle, FIRST_CYCLE);
  const { value: status, error, reload, apply } = usePolledStatus(getSetupStatus, firstReadKey);
  const [lanBusy, setLanBusy] = useState<LanDiscovery | null>(null);
  const isLanChanging = useRef(false);
  const [viewerWindowPending, setViewerWindowPending] = useState<ViewerWindowMode | null>(null);
  const viewerWindowSaves = useRef<{ isSending: boolean; next: ViewerWindowMode | null }>({
    isSending: false,
    next: null,
  });
  const wasOpen = useRef(false);
  const wasRefreshing = useRef(false);
  const latest = useRef({ ...dependencies, status });

  useEffect(() => {
    latest.current = { ...dependencies, status };
  });

  // 같은 네트워크 검색이 허용됐는지는 「끝난 탐색」의 결과로 정해진다. 탐색이 시작될 때 읽으면
  // 방금 켠 검색의 결과가 한 주기(10초) 늦게 보이므로, 열려 있는 동안에는 탐색이 끝났을 때 읽는다.
  useEffect(() => {
    const justOpened = isOpen && !wasOpen.current;
    const justSettled = isOpen && wasRefreshing.current && !isRefreshing;
    wasOpen.current = isOpen;
    wasRefreshing.current = isRefreshing;
    if (justOpened || justSettled) reload();
  }, [isOpen, isRefreshing, reload]);

  const changeLanDiscovery = useCallback(
    async (mode: LanDiscovery) => {
      if (isLanChanging.current) return;
      isLanChanging.current = true;
      setLanBusy(mode);
      try {
        apply(await setLanDiscovery(mode));
        // 설정이 바뀐 뒤의 탐색이어야 한다. 켰다면 이 탐색에서 OS 가 권한을 묻는다.
        latest.current.refreshDevices();
      } catch (caught: unknown) {
        latest.current.reportError(toCommandError(caught), 'setup.lan.changeFailed');
        reload();
      } finally {
        isLanChanging.current = false;
        setLanBusy(null);
      }
    },
    [apply, reload],
  );

  const changeViewerWindow = useCallback(
    async (mode: ViewerWindowMode) => {
      const saves = viewerWindowSaves.current;
      // 라디오는 저장하는 중에도 다시 고를 수 있다(막으면 키보드 포커스를 잃는다). 그때는 마지막으로 고른 값만
      // 기억해 두고 앞선 저장이 끝난 뒤에 보낸다. 두 저장의 답이 뒤바뀌어 도착하는 일이 없다.
      saves.next = mode;
      setViewerWindowPending(mode);
      if (saves.isSending) return;
      saves.isSending = true;
      try {
        while (saves.next !== null) {
          const wanted = saves.next;
          saves.next = null;
          apply(await setViewerWindow(wanted));
        }
      } catch (caught: unknown) {
        saves.next = null;
        latest.current.reportError(toCommandError(caught), 'setup.viewerWindow.changeFailed');
        reload();
      } finally {
        saves.isSending = false;
        // 실패했으면 화면은 저장돼 있는 값으로 돌아간다.
        setViewerWindowPending(null);
      }
    },
    [apply, reload],
  );

  const openSettings = useCallback((target: SettingsTarget) => {
    openSettingsTarget(target).catch((caught: unknown) => {
      // 설정 화면을 여는 주소는 OS 판에 따라 듣지 않을 수 있다. 그때는 적어 둔 경로로 직접 가게 한다.
      latest.current.reportError(toCommandError(caught), 'setup.openSettingsFailed');
    });
  }, []);

  const markSeen = useCallback(() => {
    const current = latest.current.status;
    // 기록이 늦거나 실패해도 이번 실행에서 안내가 다시 뜨지 않게 화면의 값을 먼저 바꾼다.
    if (current) apply({ ...current, onboardingSeen: true });
    markOnboardingSeen().catch((caught: unknown) => latest.current.reportError(toCommandError(caught)));
  }, [apply]);

  return {
    status,
    isLoading: status === null && error === null,
    lanBusy,
    changeLanDiscovery: (mode) => void changeLanDiscovery(mode),
    viewerWindowPending,
    changeViewerWindow: (mode) => void changeViewerWindow(mode),
    openSettings,
    markSeen,
    reload,
  };
}
