import { useCallback, useEffect, useRef, useState } from 'react';
import { isWithheld, toCommandError } from '../lib/errors';
import type { CommandError } from '../lib/types';

export interface PolledStatus<T> {
  /** 마지막으로 받은 값. 아직 받지 못했으면 `null`. */
  value: T | null;
  /** 마지막 읽기가 실패했을 때의 오류. 값을 다시 받으면 지워진다. */
  error: CommandError | null;
  /** 지금 다시 읽는다. */
  reload: () => void;
  /** 명령이 돌려준 새 값을 바로 반영한다. 그보다 먼저 출발한 읽기의 결과는 버린다. */
  apply: (value: T) => void;
}

/** 아직 한 번도 읽지 않았음을 뜻하는 `pollKey`. */
export const NOT_POLLED = 0;

/**
 * 셸의 상태 하나를 읽어 둔다. `pollKey` 가 바뀔 때마다(0 은 제외) 다시 읽는다.
 * 따로 타이머를 두지 않으므로, 탐색 주기의 횟수를 `pollKey` 로 주면 탐색과 같은 박자로 읽는다.
 * 늦게 도착한 옛 결과가 새 값을 덮지 않도록 가장 마지막 요청의 결과만 받는다.
 */
export function usePolledStatus<T>(read: () => Promise<T>, pollKey: number): PolledStatus<T> {
  const [value, setValue] = useState<T | null>(null);
  const [error, setError] = useState<CommandError | null>(null);
  const latestTicket = useRef(0);
  const isMounted = useRef(false);

  useEffect(() => {
    isMounted.current = true;
    return () => {
      isMounted.current = false;
    };
  }, []);

  const reload = useCallback(() => {
    latestTicket.current += 1;
    const ticket = latestTicket.current;
    const isCurrent = () => isMounted.current && ticket === latestTicket.current;
    read()
      .then((next) => {
        if (!isCurrent()) return;
        setValue(next);
        setError(null);
      })
      .catch((caught: unknown) => {
        const failure = toCommandError(caught);
        // 셸이 답을 싣지 않은 것은 읽기에 실패한 것이 아니다. 값도 오류도 그대로 두고 다음 읽기를 기다린다.
        if (isCurrent() && !isWithheld(failure)) setError(failure);
      });
  }, [read]);

  const apply = useCallback((next: T) => {
    latestTicket.current += 1;
    if (!isMounted.current) return;
    setValue(next);
    setError(null);
  }, []);

  useEffect(() => {
    if (pollKey !== NOT_POLLED) reload();
  }, [pollKey, reload]);

  return { value, error, reload, apply };
}
