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
  HostDetails,
  ViewerState,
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

export function onDiscoveryUpdate(handler: (report: DiscoveryReport) => void): Promise<Unlisten> {
  return subscribe<DiscoveryReport>(EVENTS.discoveryUpdate, handler);
}

export function onViewerState(handler: (state: ViewerState) => void): Promise<Unlisten> {
  return subscribe<ViewerState>(EVENTS.viewerState, handler);
}
