import { useCallback, useEffect, useRef } from 'react';
import type { SetupControls } from '../hooks/useSetup';
import type { LauncherDialogs } from './useLauncherDialogs';

export interface SetupGuide {
  /** 「권한 및 설정」에서 연다. */
  openSetup: () => void;
  /** 안내를 닫는다. 처음 실행 안내를 아직 본 적이 없었다면 봤다고 기록한다. */
  closeSetup: () => void;
}

/**
 * 권한과 설정 안내를 언제 띄울지 정한다. (docs/ARCHITECTURE.md 12절)
 * 처음 실행이면(`onboardingSeen` 이 거짓) 한 번만 저절로 띄운다. 닫으면 다시 뜨지 않고, 그 뒤로는 사용자가 직접 연다.
 */
export function useSetupGuide(setup: SetupControls, dialogs: LauncherDialogs): SetupGuide {
  const hasOffered = useRef(false);
  const isUnseen = setup.status !== null && !setup.status.onboardingSeen;
  const { dialog, open, close } = dialogs;

  useEffect(() => {
    // 다른 대화상자가 떠 있으면 그것이 닫힌 뒤에 띄운다.
    if (!isUnseen || hasOffered.current || dialog !== null) return;
    hasOffered.current = true;
    open({ kind: 'setup', isFirstRun: true });
  }, [isUnseen, dialog, open]);

  const openSetup = useCallback(() => open({ kind: 'setup', isFirstRun: false }), [open]);
  const closeSetup = () => {
    close();
    if (isUnseen) setup.markSeen();
  };

  return { openSetup, closeSetup };
}
