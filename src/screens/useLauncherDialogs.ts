import { useCallback, useState } from 'react';
import { removeDeviceEdit, renameDeviceEdit, upsertDeviceEdit } from '../lib/deviceList';
import type { DeviceEdit } from '../lib/deviceList';
import { needsLanConfirmation } from '../lib/lanTrust';
import type { RefreshRequest } from '../lib/refreshScheduler';
import type { Device, TailscaleAccount } from '../lib/types';

export type DialogState =
  | { kind: 'add' }
  | { kind: 'rename'; device: Device }
  | { kind: 'remove'; device: Device }
  | { kind: 'displays'; device: Device }
  /** 처음 보는 LAN 장치에 연결하기 전의 확인. `displayId` 는 모니터를 골라 온 경우에만 있다. */
  | { kind: 'confirmLan'; device: Device; displayId?: string }
  /** 열린 Viewer 가 있을 때 계정을 바꾸기 전의 확인. */
  | { kind: 'switchAccount'; account: TailscaleAccount }
  /** 권한과 설정 안내. 처음 실행해서 저절로 뜬 것이면 `isFirstRun` 이 참이다. */
  | { kind: 'setup'; isFirstRun: boolean };

interface Dependencies {
  applyEdit: (apply: DeviceEdit) => void;
  refresh: (request?: RefreshRequest) => Promise<void>;
  /** Viewer 를 실제로 연다(`open_viewer`). */
  connect: (device: Device, displayId?: string) => void;
  /** 이 앱이 그 장치에 열어 둔 Viewer 가 있는가. */
  hasViewer: (id: string) => boolean;
  /** 새 장치가 목록에 들어간 직후. 그 줄을 보여 주고 알리는 데 쓴다. */
  onAdded: (device: Device) => void;
}

export interface LauncherDialogs {
  dialog: DialogState | null;
  open: (dialog: DialogState) => void;
  close: () => void;
  /** 연결을 요청한다. 처음 보는 LAN 장치면 Viewer 를 열기 전에 확인 대화상자를 먼저 띄운다. */
  requestConnect: (device: Device, displayId?: string) => void;
  handleAdded: (device: Device) => void;
  handleRenamed: (device: Device, alias: string | null) => void;
  handleRemoved: (device: Device) => void;
  handleDisplayChosen: (device: Device, displayId?: string) => void;
  handleLanConfirmed: (device: Device, displayId?: string) => void;
}

/**
 * 지금 떠 있는 대화상자(한 번에 하나)와, 대화상자의 명령이 성공했을 때 할 일.
 * 성공하면 목록에 먼저 반영하고, 셸의 결과로 맞추려고 탐색을 한 번 더 돌린다.
 */
export function useLauncherDialogs({ applyEdit, refresh, connect, hasViewer, onAdded }: Dependencies): LauncherDialogs {
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const close = useCallback(() => setDialog(null), []);

  const commit = (edit: DeviceEdit) => {
    applyEdit(edit);
    setDialog(null);
    void refresh({ rerun: true });
  };

  const requestConnect = (device: Device, displayId?: string) => {
    // 이미 열어 둔 창을 앞으로 가져오는 것은 새 연결이 아니라서 다시 묻지 않는다.
    if (needsLanConfirmation(device) && !hasViewer(device.id)) {
      setDialog({ kind: 'confirmLan', device, displayId });
      return;
    }
    connect(device, displayId);
  };

  return {
    dialog,
    open: setDialog,
    close,
    requestConnect,
    handleAdded: (device) => {
      commit(upsertDeviceEdit(device));
      onAdded(device);
    },
    handleRenamed: (device, alias) => commit(renameDeviceEdit(device.id, alias)),
    handleRemoved: (device) => commit(removeDeviceEdit(device.id)),
    handleDisplayChosen: (device, displayId) => {
      setDialog(null);
      requestConnect(device, displayId);
    },
    handleLanConfirmed: (device, displayId) => {
      setDialog(null);
      connect(device, displayId);
    },
  };
}
