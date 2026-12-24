import { AddDeviceDialog } from '../components/AddDeviceDialog';
import { DisplayPickerDialog } from '../components/DisplayPickerDialog';
import { RemoveDialog } from '../components/RemoveDialog';
import { RenameDialog } from '../components/RenameDialog';
import type { DeviceDialogs } from './useDeviceDialogs';

type Props = {
  dialogs: DeviceDialogs;
};

/** 지금 떠야 하는 대화상자 하나를 그린다. 없으면 아무것도 그리지 않는다. */
export function LauncherDialogs({ dialogs }: Props) {
  const { dialog, close } = dialogs;
  if (!dialog) return null;

  switch (dialog.kind) {
    case 'add':
      return <AddDeviceDialog onClose={close} onAdded={dialogs.handleAdded} />;
    case 'rename':
      return <RenameDialog device={dialog.device} onClose={close} onRenamed={dialogs.handleRenamed} />;
    case 'remove':
      return <RemoveDialog device={dialog.device} onClose={close} onRemoved={dialogs.handleRemoved} />;
    case 'displays':
      return <DisplayPickerDialog device={dialog.device} onClose={close} onChoose={dialogs.handleDisplayChosen} />;
  }
}
