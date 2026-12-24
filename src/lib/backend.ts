// 셸(Tauri)과 가짜 구현이 같이 따르는 가장 얇은 경계.
// 명령·이벤트 이름은 docs/ARCHITECTURE.md 6절의 표와 같아야 한다.

export const COMMANDS = {
  appInfo: 'app_info',
  getDevices: 'get_devices',
  refreshDevices: 'refresh_devices',
  addHost: 'add_host',
  removeHost: 'remove_host',
  renameHost: 'rename_host',
  hostDetails: 'host_details',
  openViewer: 'open_viewer',
  closeViewer: 'close_viewer',
  listViewers: 'list_viewers',
  openExternal: 'open_external',
} as const;

export type CommandName = (typeof COMMANDS)[keyof typeof COMMANDS];

export const EVENTS = {
  discoveryUpdate: 'discovery://update',
  viewerState: 'viewer://state',
} as const;

export type EventName = (typeof EVENTS)[keyof typeof EVENTS];

export type CommandArgs = Record<string, unknown>;
export type Unlisten = () => void;

export interface Backend {
  /** 실패하면 CommandError 모양(또는 알 수 없는 값)으로 거절한다. 정규화는 api.ts 가 한다. */
  invoke<T>(command: CommandName, args?: CommandArgs): Promise<T>;
  listen<T>(event: EventName, handler: (payload: T) => void): Promise<Unlisten>;
}
