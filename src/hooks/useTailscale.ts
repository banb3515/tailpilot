import { useCallback, useEffect, useRef, useState } from 'react';
import { tailscaleConnect, tailscaleOpenApp, tailscaleStatus, tailscaleSwitchAccount } from '../lib/api';
import type { MessageKey } from '../i18n';
import { commandError, toCommandError } from '../lib/errors';
import type { ReportError } from '../lib/errorText';
import { connectFailureKey, switchFailureKey } from '../lib/tailscaleView';
import type { TailscaleCommand } from '../lib/tailscaleView';
import type { TailscaleAccount, TailscaleStatus } from '../lib/types';
import { useDelayedFlag } from './useDelayedFlag';
import { usePolledStatus } from './usePolledStatus';

/** 지금 진행 중인 일. 한 번에 하나만 돈다. */
export type TailscaleBusy = 'connect' | 'openApp' | 'switch';

export interface TailscaleControls {
  /** 마지막으로 받은 상태. 아직 받지 못했거나, 마지막 읽기가 실패했으면 `null`. */
  status: TailscaleStatus | null;
  /** 상태를 한 번도 받지 못했고 아직 읽는 중이다. */
  isLoading: boolean;
  /** 「연결 중」이 오래 이어지고 있다. 그때부터 Tailscale 앱을 열어 보라고 권한다. */
  isStartingLong: boolean;
  busy: TailscaleBusy | null;
  /** 상태 줄과 설정 안내의 버튼이 부르는 일: 연결, Tailscale 앱 열기, 상태 다시 읽기. */
  runCommand: (command: TailscaleCommand) => void;
  /** 열린 Viewer 가 있을 때 먼저 확인을 받는 일은 부르는 쪽이 한다. */
  switchAccount: (account: TailscaleAccount) => void;
}

interface Dependencies {
  /** 탐색 주기의 횟수(`useDiscovery`). 바뀔 때마다 상태를 다시 읽는다. */
  cycle: number;
  /** 연결하거나 계정을 바꾼 뒤 장치 탐색을 다시 돌린다. tailnet 이 달라졌을 수 있다. */
  refreshDevices: () => void;
  reportError: ReportError;
  /** 사용자가 시킨 연결·전환이 끝났을 때의 상태. 결과를 말로 알리는 데 쓴다. */
  onSettled: (status: TailscaleStatus) => void;
}

/** 「연결 중」이 이만큼 이어지면 Tailscale 앱을 열어 보라고 권한다. */
export const STARTING_HINT_DELAY_MS = 10_000;

/** 일이 거절됐을 때 무엇을 하지 못했는지 알리는 문구. */
const FAILURE_KEYS: Record<TailscaleBusy, MessageKey> = {
  connect: 'tailscale.failed.connect',
  openApp: 'tailscale.failed.openApp',
  switch: 'tailscale.failed.switch',
};

/** 명령이 돌려준 상태를 보고, 뜻대로 되지 않았으면 알릴 문구의 키를 돌려준다. 됐으면 `null`. */
type OutcomeCheck = (after: TailscaleStatus) => MessageKey | null;

/**
 * 이 기기의 Tailscale 상태와, 사용자가 눌렀을 때만 실행하는 일들(연결, 앱 열기, 계정 전환).
 * 상태는 탐색 주기에 맞춰 읽고, 일이 끝난 직후에 한 번 더 읽는다. 더 빠른 타이머는 두지 않는다.
 */
export function useTailscale(dependencies: Dependencies): TailscaleControls {
  const { value: lastRead, error, reload, apply } = usePolledStatus(tailscaleStatus, dependencies.cycle);
  // 마지막 읽기가 실패했으면 그 전의 값을 지금 상태처럼 보여 주지 않는다. 「연결됨」이 화면에 남으면,
  // 목록 쪽의 Tailscale 알림까지 가려져 아무도 문제를 말하지 않게 된다.
  const status = error ? null : lastRead;
  const [busy, setBusy] = useState<TailscaleBusy | null>(null);
  const isRunning = useRef(false);
  const latest = useRef(dependencies);
  const isStartingLong = useDelayedFlag(status?.phase === 'starting', STARTING_HINT_DELAY_MS);

  useEffect(() => {
    latest.current = dependencies;
  });

  const run = useCallback(
    async (kind: TailscaleBusy, command: () => Promise<TailscaleStatus | void>, failureKeyOf?: OutcomeCheck) => {
      // 연결은 30초 넘게 걸릴 수 있다. 그 사이에 겹쳐 누른 것은 무시한다.
      if (isRunning.current) return;
      isRunning.current = true;
      setBusy(kind);
      try {
        const next = await command();
        if (!next) {
          // 앱 열기처럼 상태를 돌려주지 않는 일은 직후의 상태를 직접 읽는다.
          reload();
          return;
        }
        apply(next);
        // 셸은 실패해도 오류 대신 상태를 돌려준다. 그 상태가 누르기 전과 같으면 화면만 봐서는 실패한 줄 모른다.
        const failureKey = failureKeyOf?.(next) ?? null;
        if (failureKey) {
          // Tailscale 이 준 설명이 있으면 알림에 같이 싣는다. 설명이 없으면 무엇을 못 했는지만 말한다.
          latest.current.reportError(commandError('internal', next.detail ?? ''), failureKey);
        } else {
          latest.current.onSettled(next);
        }
        latest.current.refreshDevices();
      } catch (caught: unknown) {
        latest.current.reportError(toCommandError(caught), FAILURE_KEYS[kind]);
        reload();
      } finally {
        isRunning.current = false;
        setBusy(null);
      }
    },
    [apply, reload],
  );

  const runCommand = useCallback(
    (command: TailscaleCommand) => {
      if (command === 'connect') void run('connect', tailscaleConnect, connectFailureKey);
      else if (command === 'openApp') void run('openApp', tailscaleOpenApp);
      else {
        // 「다시 확인」: 상태는 지금 읽고, 장치 탐색도 다시 돌린다. 탐색이 이미 돌고 있어도 상태는 기다리지 않는다.
        reload();
        latest.current.refreshDevices();
      }
    },
    [run, reload],
  );
  const switchAccount = useCallback(
    (account: TailscaleAccount) =>
      void run(
        'switch',
        () => tailscaleSwitchAccount(account.id),
        (after) => switchFailureKey(after, account.id),
      ),
    [run],
  );

  return {
    status,
    isLoading: lastRead === null && error === null,
    isStartingLong,
    busy,
    runCommand,
    switchAccount,
  };
}
