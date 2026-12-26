// 첫 화면이 셸을 부르는 유일한 입구.
// Tauri 안에서는 invoke/listen 을, 그 밖(브라우저의 `pnpm dev`)에서는 가짜 구현을 쓴다.
// 가짜 구현은 개발 서버에서만 쓴다. 배포용 빌드에는 실리지 않고, 앱 창 밖에서 열면 명령이 오류로 끝난다.

import { COMMANDS, EVENTS } from './backend';
import type { Backend, CommandArgs, CommandName, EventName, Unlisten } from './backend';
import { commandError, toCommandError } from './errors';
import type {
  AppInfo,
  Device,
  DiscoveryReport,
  HomeWidgetStatus,
  HostDetails,
  LanDiscovery,
  LocalHostStatus,
  SettingsTarget,
  SetupStatus,
  TailscaleStatus,
  ViewerState,
  ViewerWindowMode,
} from './types';

export type { Backend, Unlisten } from './backend';

const TAURI_MARKER = '__TAURI_INTERNALS__';
const NO_SHELL_MESSAGE = 'TailPilot shell is not available: this build only works inside the app window';

let backendPromise: Promise<Backend> | null = null;

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && TAURI_MARKER in window;
}

async function loadTauriBackend(): Promise<Backend> {
  const [core, event] = await Promise.all([
    import('@tauri-apps/api/core'),
    import('@tauri-apps/api/event'),
  ]);
  return {
    invoke: <T>(command: CommandName, args?: CommandArgs) => core.invoke<T>(command, args),
    listen: <T>(name: EventName, handler: (payload: T) => void) =>
      event.listen<T>(name, (received) => handler(received.payload)),
  };
}

async function loadMockBackend(): Promise<Backend> {
  const mock = await import('./mockBackend');
  return mock.createMockBackendFromLocation();
}

function loadBackend(): Promise<Backend> {
  if (isTauriRuntime()) return loadTauriBackend();
  // 배포용 빌드가 가짜 장치를 진짜처럼 보여 주는 일이 없게 한다. 이 갈래는 빌드할 때 통째로 빠진다.
  if (import.meta.env.DEV) return loadMockBackend();
  return Promise.reject(commandError('internal', NO_SHELL_MESSAGE));
}

function getBackend(): Promise<Backend> {
  backendPromise ??= loadBackend();
  return backendPromise;
}

/** 테스트가 가짜 셸을 끼우는 자리. `null` 을 주면 다음 호출에서 다시 고른다. */
export function setBackend(backend: Backend | null): void {
  backendPromise = backend ? Promise.resolve(backend) : null;
}

async function call<T>(command: CommandName, args?: CommandArgs): Promise<T> {
  try {
    const backend = await getBackend();
    return await backend.invoke<T>(command, args);
  } catch (error: unknown) {
    throw toCommandError(error);
  }
}

async function subscribe<T>(event: EventName, handler: (payload: T) => void): Promise<Unlisten> {
  try {
    const backend = await getBackend();
    return await backend.listen<T>(event, handler);
  } catch (error: unknown) {
    throw toCommandError(error);
  }
}

export function appInfo(): Promise<AppInfo> {
  return call<AppInfo>(COMMANDS.appInfo);
}

/** 마지막 탐색 결과. 아직 한 번도 탐색하지 않았으면 `null`. */
export function getDevices(): Promise<DiscoveryReport | null> {
  return call<DiscoveryReport | null>(COMMANDS.getDevices);
}

/** 탐색을 돌린다. 셸 쪽에서 이미 진행 중이면 같은 결과를 기다린다. */
export function refreshDevices(): Promise<DiscoveryReport> {
  return call<DiscoveryReport>(COMMANDS.refreshDevices);
}

export function addHost(input: string, alias?: string): Promise<Device> {
  const args: CommandArgs = alias ? { input, alias } : { input };
  return call<Device>(COMMANDS.addHost, args);
}

export function removeHost(id: string): Promise<void> {
  return call<void>(COMMANDS.removeHost, { id });
}

/** `alias` 가 `null` 이면 별칭을 지우고 호스트가 알려준 이름으로 돌아간다. */
export function renameHost(id: string, alias: string | null): Promise<void> {
  return call<void>(COMMANDS.renameHost, { id, alias });
}

export function hostDetails(id: string): Promise<HostDetails> {
  return call<HostDetails>(COMMANDS.hostDetails, { id });
}

/** Viewer 창을 열거나 이미 있는 창을 앞으로 가져온다. */
export function openViewer(id: string, displayId?: string): Promise<void> {
  const args: CommandArgs = displayId ? { id, displayId } : { id };
  return call<void>(COMMANDS.openViewer, args);
}

export function closeViewer(id: string): Promise<void> {
  return call<void>(COMMANDS.closeViewer, { id });
}

export function listViewers(): Promise<ViewerState[]> {
  return call<ViewerState[]>(COMMANDS.listViewers);
}

/** 도움말 링크를 기본 브라우저로 연다. */
export function openExternal(url: string): Promise<void> {
  return call<void>(COMMANDS.openExternal, { url });
}

/** 이 기기의 Tailscale 상태와 계정 목록. */
export function tailscaleStatus(): Promise<TailscaleStatus> {
  return call<TailscaleStatus>(COMMANDS.tailscaleStatus);
}

/** 꺼져 있을 때만 연결을 시도하고, 끝난 뒤의 상태를 돌려준다. 오래 걸릴 수 있다. */
export function tailscaleConnect(): Promise<TailscaleStatus> {
  return call<TailscaleStatus>(COMMANDS.tailscaleConnect);
}

/** 계정을 바꾸고, 꺼져 있으면 이어서 연결한다. `id` 는 `TailscaleAccount.id` 다. */
export function tailscaleSwitchAccount(id: string): Promise<TailscaleStatus> {
  return call<TailscaleStatus>(COMMANDS.tailscaleSwitchAccount, { id });
}

export function tailscaleOpenApp(): Promise<void> {
  return call<void>(COMMANDS.tailscaleOpenApp);
}

/** 이 기기에 설치된 TailRemote 호스트의 상태. */
export function localHostStatus(): Promise<LocalHostStatus> {
  return call<LocalHostStatus>(COMMANDS.localHostStatus);
}

/** 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다. Windows 에서는 2분까지 걸릴 수 있다. */
export function localHostStart(): Promise<LocalHostStatus> {
  return call<LocalHostStatus>(COMMANDS.localHostStart);
}

/** 호스트의 자체 창을 연다. 권한 부여는 그 창에서 한다. */
export function localHostOpen(): Promise<void> {
  return call<void>(COMMANDS.localHostOpen);
}

export function getSetupStatus(): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.getSetupStatus);
}

/** `on` 으로 바꾸면 다음 탐색부터 같은 네트워크 검색을 한다. 그때 OS 가 권한을 묻는다. */
export function setLanDiscovery(mode: LanDiscovery): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.setLanDiscovery, { mode });
}

/** 데스크톱에서 새 원격 화면 창을 전체 화면, 최대화한 창, 보통 창 가운데 무엇으로 열지 정한다. 다음에 여는 창부터 쓰인다. */
export function setViewerWindow(mode: ViewerWindowMode): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.setViewerWindow, { mode });
}

/** Android 에서 원격 화면을 보다가 앱을 벗어났을 때 작은 창(PIP)으로 이어 보여 줄지 정한다. */
export function setPictureInPicture(enabled: boolean): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.setPictureInPicture, { enabled });
}

/** 데스크톱에서 Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지 정한다. 다음에 여는 창부터 쓰인다. */
export function setSwapCtrlCmd(enabled: boolean): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.setSwapCtrlCmd, { enabled });
}

/** Windows 에서 Mac 을 조종할 때 Caps Lock 과 한/영 키로 Mac 의 입력 소스를 바꿀지 정한다. 다음에 여는 창부터 쓰인다. */
export function setInputSourceKey(enabled: boolean): Promise<SetupStatus> {
  return call<SetupStatus>(COMMANDS.setInputSourceKey, { enabled });
}

export function markOnboardingSeen(): Promise<void> {
  return call<void>(COMMANDS.markOnboardingSeen);
}

/** OS 설정의 해당 화면을 연다. 주소는 셸이 고정 목록에서 고른다. */
export function openSettingsTarget(target: SettingsTarget): Promise<void> {
  return call<void>(COMMANDS.openSettingsTarget, { target });
}

/** Android: 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. 다른 플랫폼에서는 늘 아니다. */
export function homeWidgetStatus(): Promise<HomeWidgetStatus> {
  return call<HomeWidgetStatus>(COMMANDS.homeWidgetStatus);
}

/** Android: 홈 화면에 위젯을 놓아 달라고 요청한다. 놓을지는 홈 화면이 띄우는 확인 창에서 사용자가 정한다. */
export function addHomeWidget(): Promise<void> {
  return call<void>(COMMANDS.addHomeWidget);
}

export function onDiscoveryUpdate(handler: (report: DiscoveryReport) => void): Promise<Unlisten> {
  return subscribe<DiscoveryReport>(EVENTS.discoveryUpdate, handler);
}

export function onViewerState(handler: (state: ViewerState) => void): Promise<Unlisten> {
  return subscribe<ViewerState>(EVENTS.viewerState, handler);
}
