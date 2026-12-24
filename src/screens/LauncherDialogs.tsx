import { AddDeviceDialog } from '../components/AddDeviceDialog';
import { DisplayPickerDialog } from '../components/DisplayPickerDialog';
import { LanConfirmDialog } from '../components/LanConfirmDialog';
import { RemoveDialog } from '../components/RemoveDialog';
import { RenameDialog } from '../components/RenameDialog';
import { SetupDialog } from '../components/SetupDialog';
import { SwitchAccountDialog } from '../components/SwitchAccountDialog';
import type { SetupControls } from '../hooks/useSetup';
import type { TailscaleControls } from '../hooks/useTailscale';
import type { LauncherDialogs as DialogControls } from './useLauncherDialogs';

type Props = {
  dialogs: DialogControls;
  setup: SetupControls;
  tailscale: TailscaleControls;
  /** 설정 안내를 닫는다. 처음 실행 안내였다면 봤다고 기록하는 일까지 한다. */
  onCloseSetup: () => void;
  /** 장치 탐색과 모든 상태를 지금 다시 읽는다. */
  onRecheck: () => void;
  onOpenExternal: (url: string) => void;
};

/** 지금 떠야 하는 대화상자 하나를 그린다. 없으면 아무것도 그리지 않는다. */
export function LauncherDialogs({ dialogs, setup, tailscale, onCloseSetup, onRecheck, onOpenExternal }: Props) {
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
    case 'confirmLan':
      return (
        <LanConfirmDialog
          device={dialog.device}
          onClose={close}
          onConfirm={() => dialogs.handleLanConfirmed(dialog.device, dialog.displayId)}
        />
      );
    case 'switchAccount':
      return (
        <SwitchAccountDialog
          account={dialog.account}
          onClose={close}
          onConfirm={() => {
            close();
            tailscale.switchAccount(dialog.account);
          }}
        />
      );
    case 'setup':
      return (
        <SetupDialog
          isFirstRun={dialog.isFirstRun}
          setup={setup}
          tailscale={tailscale}
          onRecheck={onRecheck}
          onOpenExternal={onOpenExternal}
          onClose={onCloseSetup}
        />
      );
  }
}
