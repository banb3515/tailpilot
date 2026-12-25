import { useCallback, useEffect, useRef, useState } from 'react';
import { addHomeWidget, homeWidgetStatus } from '../lib/api';
import { toCommandError } from '../lib/errors';
import type { ReportError } from '../lib/errorText';
import { NOT_POLLED, usePolledStatus } from './usePolledStatus';

export interface HomeWidgetControls {
  /** 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. 아직 모르면 `null`. 읽지 못했으면 놓아 주지 않는 것으로 본다. */
  canPin: boolean | null;
  /** 요청을 보내고 답을 기다리는 중인가. */
  isAdding: boolean;
  /** 홈 화면이 위젯을 놓아 주는지 읽는다. 설정 창에 위젯 칸이 보일 때 부른다. */
  load: () => void;
  /** 홈 화면에 위젯을 놓아 달라고 요청한다. 놓을지는 홈 화면의 확인 창에서 사용자가 정한다. */
  add: () => void;
}

/**
 * Android 의 홈 화면 위젯을 앱 안에서 놓기. (docs/ARCHITECTURE.md 12절)
 * 요청이 받아들여졌는지 앱은 알 수 없으므로 됐다고 알리지 않는다. 요청하지 못했을 때만 알리고,
 * 홈 화면이 무엇을 할 수 있는지를 다시 읽는다(그 사이에 기본 홈 화면이 바뀌었을 수 있다).
 */
export function useHomeWidget(reportError: ReportError): HomeWidgetControls {
  const { value, error, reload } = usePolledStatus(homeWidgetStatus, NOT_POLLED);
  const [isAdding, setIsAdding] = useState(false);
  const isSending = useRef(false);
  const latestReportError = useRef(reportError);

  useEffect(() => {
    latestReportError.current = reportError;
  });

  const add = useCallback(async () => {
    if (isSending.current) return;
    isSending.current = true;
    setIsAdding(true);
    try {
      await addHomeWidget();
    } catch (caught: unknown) {
      latestReportError.current(toCommandError(caught), 'setup.homeWidget.addFailed');
      reload();
    } finally {
      isSending.current = false;
      setIsAdding(false);
    }
  }, [reload]);

  return {
    canPin: value?.canPin ?? (error ? false : null),
    isAdding,
    load: reload,
    add: () => void add(),
  };
}
