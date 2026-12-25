import { useCallback, useEffect, useRef, useState } from 'react';
import { localHostOpen, localHostStart, localHostStatus } from '../lib/api';
import { isWithheld, toCommandError } from '../lib/errors';
import type { ReportError } from '../lib/errorText';
import type { LocalHostStatus } from '../lib/types';
import { usePolledStatus } from './usePolledStatus';

/** 「시작」이 실패했을 때 호스트나 셸이 준 설명. 설명이 없으면 `detail` 이 `null` 이다. */
export interface StartFailure {
  detail: string | null;
}

export interface LocalHostControls {
  /** 마지막으로 받은 상태. 아직 받지 못했거나 읽지 못했으면 `null`. */
  status: LocalHostStatus | null;
  /** `local_host_start` 가 진행 중이다. Windows 에서는 관리자 승인 창 때문에 2분까지 걸릴 수 있다. */
  isStarting: boolean;
  isOpening: boolean;
  startFailure: StartFailure | null;
  start: () => void;
  open: () => void;
}

interface Dependencies {
  /** 탐색 주기의 횟수(`useDiscovery`). 바뀔 때마다 상태를 다시 읽는다. */
  cycle: number;
  reportError: ReportError;
  /** 「시작」이 끝나 셸이 상태를 돌려줬을 때. 결과를 말로 알리는 데 쓴다. */
  onStarted: (status: LocalHostStatus) => void;
}

function isDown(status: LocalHostStatus): boolean {
  return status.phase === 'stopped' || status.phase === 'notInstalled';
}

/** 시작을 시켰는데도 호스트가 떠 있지 않으면 실패로 본다. 호스트가 알려준 문제 설명을 같이 보여 준다. */
function failureOf(status: LocalHostStatus): StartFailure | null {
  if (!isDown(status)) return null;
  return { detail: status.issues.find((issue) => issue.detail)?.detail ?? null };
}

/**
 * 이 기기에 설치된 TailRemote 호스트의 상태와 「시작」·「열기」. (docs/ARCHITECTURE.md 11절)
 * 상태는 탐색 주기에 맞춰 읽는다. 시작을 기다리는 동안에도 화면은 멈추지 않고, 주기마다 읽은 상태가 먼저 반영된다.
 */
export function useLocalHost(dependencies: Dependencies): LocalHostControls {
  const { value: status, reload, apply } = usePolledStatus(localHostStatus, dependencies.cycle);
  const [isStarting, setIsStarting] = useState(false);
  const [isOpening, setIsOpening] = useState(false);
  const [startFailure, setStartFailure] = useState<StartFailure | null>(null);
  const isStartRunning = useRef(false);
  const isOpenRunning = useRef(false);
  const latest = useRef(dependencies);

  useEffect(() => {
    latest.current = dependencies;
  });

  // 호스트가 뜬 것을 한 번이라도 봤으면 예전의 실패 설명은 지운다.
  // 남겨 두면 한참 뒤에 호스트가 다시 꺼졌을 때, 누르지도 않은 「시작」이 실패했다고 나온다.
  useEffect(() => {
    if (status && !isDown(status)) setStartFailure(null);
  }, [status]);

  const start = useCallback(async () => {
    if (isStartRunning.current) return;
    isStartRunning.current = true;
    setIsStarting(true);
    setStartFailure(null);
    try {
      const next = await localHostStart();
      apply(next);
      setStartFailure(failureOf(next));
      latest.current.onStarted(next);
    } catch (caught: unknown) {
      const failure = toCommandError(caught);
      // 셸이 답을 싣지 않았을 뿐이면 켜지 못한 것이 아니다. 실패라고 하지 않고, 다시 읽은 상태가 말하게 둔다.
      // 그 밖에는 호스트가 준 오류 문구를 그대로 보여 준다. 무엇이 막혔는지 알 수 있는 유일한 단서다.
      if (!isWithheld(failure)) setStartFailure({ detail: failure.message || null });
      reload();
    } finally {
      isStartRunning.current = false;
      setIsStarting(false);
    }
  }, [apply, reload]);

  const open = useCallback(async () => {
    if (isOpenRunning.current) return;
    isOpenRunning.current = true;
    setIsOpening(true);
    try {
      await localHostOpen();
    } catch (caught: unknown) {
      latest.current.reportError(toCommandError(caught), 'localHost.openFailed');
    } finally {
      isOpenRunning.current = false;
      setIsOpening(false);
      reload();
    }
  }, [reload]);

  return {
    status,
    isStarting,
    isOpening,
    startFailure,
    start: () => void start(),
    open: () => void open(),
  };
}
