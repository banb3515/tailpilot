// 셸(Tauri)과 가짜 구현이 같이 따르는 가장 얇은 경계.
// 명령·이벤트 이름은 docs/ARCHITECTURE.md 6절, 10~12절의 표와 같아야 한다.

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
  // 10절
  tailscaleStatus: 'tailscale_status',
  tailscaleConnect: 'tailscale_connect',
  tailscaleSwitchAccount: 'tailscale_switch_account',
  tailscaleOpenApp: 'tailscale_open_app',
  // 11절
  localHostStatus: 'local_host_status',
  localHostStart: 'local_host_start',
  localHostOpen: 'local_host_open',
  // 12절
  getSetupStatus: 'get_setup_status',
  setLanDiscovery: 'set_lan_discovery',
  setViewerWindow: 'set_viewer_window',
  setPictureInPicture: 'set_picture_in_picture',
  setSwapCtrlCmd: 'set_swap_ctrl_cmd',
  setInputSourceKey: 'set_input_source_key',
  markOnboardingSeen: 'mark_onboarding_seen',
  openSettingsTarget: 'open_settings_target',
  homeWidgetStatus: 'home_widget_status',
  addHomeWidget: 'add_home_widget',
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
