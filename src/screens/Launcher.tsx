import { useCallback, useEffect, useRef } from 'react';
import { DeviceList } from '../components/DeviceList';
import type { DeviceActions } from '../components/DeviceRow';
import { Footer } from '../components/Footer';
import { Header } from '../components/Header';
import { LocalHostCard } from '../components/LocalHostCard';
import { EmptyState, NoticeBanner } from '../components/Notices';
import type { NoticeHandlers } from '../components/Notices';
import { TailscaleBar } from '../components/TailscaleBar';
import { ToastView } from '../components/ToastView';
import { useAppInfo } from '../hooks/useAppInfo';
import { useDiscovery } from '../hooks/useDiscovery';
import { useDiscoveryAnnouncement } from '../hooks/useDiscoveryAnnouncement';
import { useKeepFocusInRegion } from '../hooks/useKeepFocusInRegion';
import { useLocalHost } from '../hooks/useLocalHost';
import { useRevealDevice } from '../hooks/useRevealDevice';
import { useSetup } from '../hooks/useSetup';
import { useShortcuts } from '../hooks/useShortcuts';
import { useTailscale } from '../hooks/useTailscale';
import { useToast } from '../hooks/useToast';
import { useViewers } from '../hooks/useViewers';
import { useI18n } from '../i18n';
import { groupDevices } from '../lib/deviceList';
import { describeFailure } from '../lib/errorText';
import type { ReportError } from '../lib/errorText';
import { startedAnnouncementKey } from '../lib/localHostView';
import { deriveScreenStatus } from '../lib/notices';
import { summarizeTailscale } from '../lib/tailscaleView';
import type { Device, LocalHostStatus, TailscaleAccount, TailscaleStatus } from '../lib/types';
import { LauncherDialogs } from './LauncherDialogs';
import { useLauncherCommands } from './useLauncherCommands';
import { useLauncherDialogs } from './useLauncherDialogs';
import { useOpenViewer } from './useOpenViewer';
import { useSetupGuide } from './useSetupGuide';

/** 사용자가 시킨 일이 끝난 뒤의 상태를 말로 옮길 때의 조건. 읽는 중도 아니고, 오래 기다린 것도 아니다. */
const SETTLED = { isLoading: false, isStartingLong: false };

/** 첫 화면: 이 기기의 Tailscale 상태, 연결할 수 있는 장치 목록, 이 기기의 TailRemote 호스트. */
export function Launcher() {
  const i18n = useI18n();
  const { t } = i18n;
  const { toast, showToast, dismissToast } = useToast();
  const reportError = useCallback<ReportError>(
    (error, summaryKey) => showToast(describeFailure(i18n, error, summaryKey), 'danger'),
    [showToast, i18n],
  );

  const { state, refresh, applyEdit, cycle } = useDiscovery();
  const appInfo = useAppInfo(reportError);
  const { message: liveMessage, markManual, announce } = useDiscoveryAnnouncement(state, t);
  // 모바일은 창이 하나라서, 「연결」을 누른 뒤의 「연결 중」을 목록 화면이 스스로 보이고 말로도 한 번 알린다.
  const isMobile = appInfo?.mobile ?? false;
  const announceConnecting = useCallback(
    (device: Device) => announce(t('live.connecting', { name: device.name })),
    [announce, t],
  );
  const opener = useOpenViewer({ isMobile, reportError, onConnecting: announceConnecting });
  const viewers = useViewers(reportError, opener.handleViewerState);
  const commands = useLauncherCommands({ t, reportError, showToast });
  const { highlightedId, revealDevice } = useRevealDevice(state.devices);
  // 방금 바꾼 것(연결, 계정, 같은 네트워크 검색)이 결과에 담기도록, 돌고 있는 탐색이 있으면 끝난 뒤 한 번 더 돌린다.
  const refreshAfterChange = useCallback(() => void refresh({ rerun: true }), [refresh]);

  const tailscale = useTailscale({
    cycle,
    refreshDevices: refreshAfterChange,
    reportError,
    onSettled: (status: TailscaleStatus) => announce(t(summarizeTailscale(status, SETTLED).titleKey)),
  });
  const localHost = useLocalHost({
    cycle,
    reportError,
    onStarted: (status: LocalHostStatus) => {
      const key = startedAnnouncementKey(status);
      if (key) announce(t(key));
    },
  });
  const dialogs = useLauncherDialogs({
    applyEdit,
    refresh,
    connect: opener.connect,
    hasViewer: (id: string) => viewers.has(id),
    onAdded: (device: Device) => {
      revealDevice(device.id);
      announce(t('live.added', { name: device.name }));
    },
  });
  const setup = useSetup({
    cycle,
    isOpen: dialogs.dialog?.kind === 'setup',
    isRefreshing: state.refreshing,
    refreshDevices: refreshAfterChange,
    reportError,
  });
  const { openSetup, closeSetup } = useSetupGuide(setup, dialogs);

  const { open: openDialog } = dialogs;
  const openAddDialog = useCallback(() => openDialog({ kind: 'add' }), [openDialog]);
  const refreshManually = useCallback(() => {
    markManual();
    void refresh();
  }, [markManual, refresh]);
  const recheckEverything = () => {
    // 탐색이 이미 돌고 있으면 새 주기가 시작되지 않는다. 그래도 상태는 지금 읽는다.
    tailscale.runCommand('recheck');
    setup.reload();
    refreshManually();
  };
  const requestAccountSwitch = (account: TailscaleAccount) => {
    // 계정을 바꾸면 tailnet 이 달라져 열려 있는 Viewer 가 끊긴다. 열린 것이 있으면 먼저 묻는다.
    if (viewers.size > 0) openDialog({ kind: 'switchAccount', account });
    else tailscale.switchAccount(account);
  };

  const isDialogOpen = dialogs.dialog !== null;
  useShortcuts({ onRefresh: refreshManually, onAddDevice: openAddDialog }, !isDialogOpen);

  // 대화상자는 닫힐 때 자기를 연 곳으로 포커스를 돌려준다. 그 줄이 사라졌으면(삭제, 묶음 이동)
  // 포커스가 문서 바탕에 떨어지므로 목록으로 옮겨, Tab 이 창 맨 위에서 다시 시작하지 않게 한다.
  const mainRef = useRef<HTMLElement>(null);
  // 목록 안에서 포커스를 갖고 있던 것(「다시 시도」, 탐색에서 빠진 줄)이 사라졌을 때도 같은 자리로 옮긴다.
  useKeepFocusInRegion(mainRef);
  const wasDialogOpen = useRef(false);
  useEffect(() => {
    const justClosed = wasDialogOpen.current && !isDialogOpen;
    wasDialogOpen.current = isDialogOpen;
    if (justClosed && document.activeElement === document.body) mainRef.current?.focus();
  }, [isDialogOpen]);

  const deviceActions: DeviceActions = {
    onConnect: (device) => dialogs.requestConnect(device),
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
  const platform = appInfo?.platform ?? null;
  const tailscalePhase = tailscale.status?.phase ?? null;
  // Tailscale 상태 줄이 실제 상태를 보여 주는 동안에는, 같은 내용의 알림을 목록 쪽에서 되풀이하지 않는다.
  const status = deriveScreenStatus(state, { tailscalePhase });

  return (
    <>
      <div className="app" inert={isDialogOpen}>
        <Header
          isRefreshing={state.refreshing}
          platform={platform}
          onRefresh={refreshManually}
          onAddDevice={openAddDialog}
        />
        <TailscaleBar
          tailscale={tailscale}
          platform={platform}
          fallbackTailnet={state.tailnet?.suffix ?? null}
          onSwitchAccount={requestAccountSwitch}
          onOpenExternal={commands.openLink}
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
                pendingId={opener.pendingId}
                isMobile={isMobile}
                highlightedId={highlightedId}
                actions={deviceActions}
              />
            )}
          </div>
        </main>
        <LocalHostCard
          localHost={localHost}
          platform={platform}
          tailscalePhase={tailscalePhase}
          onOpenExternal={commands.openLink}
        />
        <Footer appInfo={appInfo} onOpenSetup={openSetup} />
      </div>

      <p className="visually-hidden" role="status" aria-live="polite">
        {liveMessage}
      </p>
      <ToastView toast={toast} onDismiss={dismissToast} />
      <LauncherDialogs
        dialogs={dialogs}
        setup={setup}
        tailscale={tailscale}
        onCloseSetup={closeSetup}
        onRecheck={recheckEverything}
        onOpenExternal={commands.openLink}
      />
    </>
  );
}
