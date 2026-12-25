import { useCallback } from 'react';
import type { ToastTone } from '../hooks/useToast';
import type { Translate } from '../i18n';
import { closeViewer, openExternal } from '../lib/api';
import { copyText } from '../lib/clipboard';
import { toCommandError } from '../lib/errors';
import type { CommandError, Device } from '../lib/types';

export interface LauncherCommands {
  disconnect: (device: Device) => void;
  copyAddress: (device: Device) => void;
  openLink: (url: string) => void;
}

interface Dependencies {
  t: Translate;
  reportError: (error: CommandError) => void;
  showToast: (text: string, tone?: ToastTone) => void;
}

/** 대화상자 없이 바로 끝나는 명령들. 실패는 전부 `reportError` 로 알린다. Viewer 를 여는 일은 `useOpenViewer` 가 한다. */
export function useLauncherCommands({ t, reportError, showToast }: Dependencies): LauncherCommands {
  const fail = useCallback((error: unknown) => reportError(toCommandError(error)), [reportError]);

  const disconnect = useCallback(
    (device: Device) => {
      closeViewer(device.id).catch(fail);
    },
    [fail],
  );

  const copyAddress = useCallback(
    (device: Device) => {
      copyText(device.origin)
        .then((copied) => {
          if (copied) showToast(t('toast.copied'));
          // 복사하지 못했으면 직접 옮겨 적을 수 있게 주소를 같이 보여 준다.
          else showToast(`${t('toast.copyFailed')}: ${device.origin}`, 'danger');
        })
        .catch(fail);
    },
    [fail, showToast, t],
  );

  const openLink = useCallback(
    (url: string) => {
      openExternal(url).catch(fail);
    },
    [fail],
  );

  return { disconnect, copyAddress, openLink };
}
