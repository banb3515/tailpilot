import { useCallback, useState } from 'react';
import { removeDeviceEdit, renameDeviceEdit, upsertDeviceEdit } from '../lib/deviceList';
import type { DeviceEdit } from '../lib/deviceList';
import type { RefreshRequest } from '../lib/refreshScheduler';
import type { Device } from '../lib/types';

export type DialogState =
  | { kind: 'add' }
  | { kind: 'rename'; device: Device }
  | { kind: 'remove'; device: Device }
  | { kind: 'displays'; device: Device };

interface Dependencies {
  applyEdit: (apply: DeviceEdit) => void;
  refresh: (request?: RefreshRequest) => Promise<void>;
  connect: (device: Device, displayId?: string) => void;
  /** 새 장치가 목록에 들어간 직후. 그 줄을 보여 주고 알리는 데 쓴다. */
  onAdded: (device: Device) => void;
}

export interface DeviceDialogs {
  dialog: DialogState | null;
  open: (dialog: DialogState) => void;
  close: () => void;
  handleAdded: (device: Device) => void;
  handleRenamed: (device: Device, alias: string | null) => void;
  handleRemoved: (device: Device) => void;
  handleDisplayChosen: (device: Device, displayId?: string) => void;
}

/**
 * 지금 떠 있는 대화상자와, 대화상자의 명령이 성공했을 때 할 일.
 * 성공하면 목록에 먼저 반영하고, 셸의 결과로 맞추려고 탐색을 한 번 더 돌린다.
 */
export function useDeviceDialogs({ applyEdit, refresh, connect, onAdded }: Dependencies): DeviceDialogs {
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const close = useCallback(() => setDialog(null), []);

  const commit = (edit: DeviceEdit) => {
    applyEdit(edit);
    setDialog(null);
    void refresh({ rerun: true });
  };

  return {
    dialog,
    open: setDialog,
    close,
    handleAdded: (device) => {
      commit(upsertDeviceEdit(device));
      onAdded(device);
    },
    handleRenamed: (device, alias) => commit(renameDeviceEdit(device.id, alias)),
    handleRemoved: (device) => commit(removeDeviceEdit(device.id)),
    handleDisplayChosen: (device, displayId) => {
      setDialog(null);
      connect(device, displayId);
    },
  };
}
