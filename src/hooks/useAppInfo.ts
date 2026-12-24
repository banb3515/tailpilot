import { useEffect, useRef, useState } from 'react';
import { appInfo } from '../lib/api';
import { toCommandError } from '../lib/errors';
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
        if (active) onErrorRef.current(toCommandError(error));
      });
    return () => {
      active = false;
    };
  }, []);

  return info;
}
