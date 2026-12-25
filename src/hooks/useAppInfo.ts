import { useEffect, useRef, useState } from 'react';
import { appInfo } from '../lib/api';
import { isWithheld, toCommandError } from '../lib/errors';
import type { AppInfo, CommandError } from '../lib/types';

/** 앱 버전과 플랫폼. 한 번만 묻는다. 받기 전과 실패했을 때는 `null`. */
export function useAppInfo(onError: (error: CommandError) => void): AppInfo | null {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const onErrorRef = useRef(onError);

  useEffect(() => {
    onErrorRef.current = onError;
  }, [onError]);

  useEffect(() => {
    let active = true;
    appInfo()
      .then((value) => {
        if (active) setInfo(value);
      })
      .catch((error: unknown) => {
        const failure = toCommandError(error);
        // 화면이 시키지 않은 읽기다. 셸이 답을 싣지 않은 것까지 알림으로 띄우지 않는다.
        if (active && !isWithheld(failure)) onErrorRef.current(failure);
      });
    return () => {
      active = false;
    };
  }, []);

  return info;
}
