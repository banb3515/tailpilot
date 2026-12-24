import { useCallback, useEffect, useRef } from 'react';
import { DeviceList } from '../components/DeviceList';
import type { DeviceActions } from '../components/DeviceRow';
import { Footer } from '../components/Footer';
import { Header } from '../components/Header';
import { EmptyState, NoticeBanner } from '../components/Notices';
import type { NoticeHandlers } from '../components/Notices';
import { ToastView } from '../components/ToastView';
import { useAppInfo } from '../hooks/useAppInfo';
import { useDiscovery } from '../hooks/useDiscovery';
import { useDiscoveryAnnouncement } from '../hooks/useDiscoveryAnnouncement';
import { useRevealDevice } from '../hooks/useRevealDevice';
import { useShortcuts } from '../hooks/useShortcuts';
import { useToast } from '../hooks/useToast';
import { useViewers } from '../hooks/useViewers';
import { useI18n } from '../i18n';
import { groupDevices } from '../lib/deviceList';
import { errorDetail, errorMessage } from '../lib/errorText';
import { deriveScreenStatus } from '../lib/notices';
import type { CommandError, Device } from '../lib/types';
import { LauncherDialogs } from './LauncherDialogs';
import { useDeviceDialogs } from './useDeviceDialogs';
import { useLauncherCommands } from './useLauncherCommands';

/** 첫 화면: 연결할 수 있는 장치 목록. */
export function Launcher() {
  const { t } = useI18n();
  const { toast, showToast, dismissToast } = useToast();
  const reportError = useCallback(
    (error: CommandError) => {
      // 원인을 모르는 오류는 셸이 준 문구를 같이 보여 준다. 그래야 무엇이 막혔는지 알 수 있다.
      const detail = errorDetail(t, error);
      const message = errorMessage(t, error);
      showToast(detail ? `${message} ${detail}` : message, 'danger');
    },
    [showToast, t],
  );

  const { state, refresh, applyEdit } = useDiscovery();
  const viewers = useViewers(reportError);
  const appInfo = useAppInfo(reportError);
  const { message: liveMessage, markManual, announce } = useDiscoveryAnnouncement(state, t);
  const commands = useLauncherCommands({ t, reportError, showToast });
  const { highlightedId, revealDevice } = useRevealDevice(state.devices);
  const dialogs = useDeviceDialogs({
    applyEdit,
    refresh,
    connect: commands.connect,
    onAdded: (device: Device) => {
      revealDevice(device.id);
      announce(t('live.added', { name: device.name }));
    },
  });

  const { open: openDialog } = dialogs;
  const openAddDialog = useCallback(() => openDialog({ kind: 'add' }), [openDialog]);
  const refreshManually = useCallback(() => {
    markManual();
    void refresh();
  }, [markManual, refresh]);

  const isDialogOpen = dialogs.dialog !== null;
  useShortcuts({ onRefresh: refreshManually, onAddDevice: openAddDialog }, !isDialogOpen);

  // 대화상자는 닫힐 때 자기를 연 곳으로 포커스를 돌려준다. 그 줄이 사라졌으면(삭제, 묶음 이동)
  // 포커스가 문서 바탕에 떨어지므로 목록으로 옮겨, Tab 이 창 맨 위에서 다시 시작하지 않게 한다.
  const mainRef = useRef<HTMLElement>(null);
  const wasDialogOpen = useRef(false);
  useEffect(() => {
    const justClosed = wasDialogOpen.current && !isDialogOpen;
    wasDialogOpen.current = isDialogOpen;
    if (justClosed && document.activeElement === document.body) mainRef.current?.focus();
  }, [isDialogOpen]);

  const deviceActions: DeviceActions = {
    onConnect: (device) => commands.connect(device),
    onSelectDisplay: (device) => openDialog({ kind: 'displays', device }),
    onRename: (device) => openDialog({ kind: 'rename', device }),
    onCopyAddress: commands.copyAddress,
    onRemove: (device) => openDialog({ kind: 'remove', device }),
    onDisconnect: commands.disconnect,
  };
  const noticeHandlers: NoticeHandlers = {
    onAddDevice: openAddDialog,
    onRetry: refreshManually,
    onOpenExternal: commands.openLink,
  };
  const status = deriveScreenStatus(state);

  return (
    <>
      <div className="app" inert={isDialogOpen}>
        <Header
          tailnet={state.tailnet}
          isRefreshing={state.refreshing}
          platform={appInfo?.platform ?? null}
          onRefresh={refreshManually}
          onAddDevice={openAddDialog}
        />
        {/* 첫 탐색 때만 busy 로 알린다. 10초마다 도는 탐색까지 busy 로 두면 화면 읽기 프로그램이 그때마다 목록을 가린다. */}
        <main ref={mainRef} className="app-main" tabIndex={-1} aria-busy={state.refreshing && !state.settled}>
          <div className="app-main__inner">
            {status.banners.map((notice) => (
              <NoticeBanner key={notice.kind} notice={notice} handlers={noticeHandlers} isRefreshing={state.refreshing} />
            ))}
            {status.empty ? (
              <EmptyState content={status.empty} handlers={noticeHandlers} isRefreshing={state.refreshing} />
            ) : (
              <DeviceList
                groups={groupDevices(state.devices)}
                viewers={viewers}
                highlightedId={highlightedId}
                actions={deviceActions}
              />
            )}
          </div>
        </main>
        <Footer appInfo={appInfo} />
      </div>

      <p className="visually-hidden" role="status" aria-live="polite">
        {liveMessage}
      </p>
      <ToastView toast={toast} onDismiss={dismissToast} />
      <LauncherDialogs dialogs={dialogs} />
    </>
  );
}
