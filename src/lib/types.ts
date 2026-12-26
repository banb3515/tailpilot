// 첫 화면과 셸 사이 형식. docs/ARCHITECTURE.md 6절, 10~12절과 글자 그대로 같아야 한다.
// 여기를 고치려면 먼저 문서와 Rust 쪽(crates/tailpilot-core 의 model)을 같이 바꿔야 한다.

export type HostKind = 'tailnet' | 'direct';
export type DeviceStatus = 'probing' | 'online' | 'needsPairing' | 'offline';
export type DeviceSource = 'tailscale' | 'peers' | 'mdns' | 'saved';

export interface Device {
  id: string;                    // origin 과 같다
  origin: string;                // "https://x.ts.net:7443" | "http://192.168.0.10:7444"
  kind: HostKind;
  name: string;                  // 표시 이름: 별칭 > 호스트가 알려준 이름 > Tailscale HostName > hostLabel
  alias: string | null;
  hostLabel: string;             // "x.ts.net" | "192.168.0.10:7444"
  os: 'macos' | 'windows' | 'linux' | null;
  deviceType: 'laptop' | 'desktop' | null;
  status: DeviceStatus;
  latencyMs: number | null;
  networkPath: string | null;    // 'direct' | 'relay:<지역>'
  viewing: boolean;              // 호스트가 「이 기기가 보고 있다」고 답함
  lastSeen: string | null;       // RFC 3339, 오프라인일 때만
  sources: DeviceSource[];
  saved: boolean;
}

export type ProviderState =
  | { state: 'ok' }
  | { state: 'unsupported' }
  | { state: 'notInstalled' }
  | { state: 'notRunning'; detail: string }
  | { state: 'error'; detail: string };

export interface TailnetInfo {
  provider: ProviderState;
  suffix: string | null;         // "tail1234.ts.net"
  selfName: string | null;
  httpsEnabled: boolean | null;
}

export interface DiscoveryReport {
  devices: Device[];
  tailnet: TailnetInfo;
  mdns: ProviderState;
  complete: boolean;
  startedAt: number;             // unix ms
}

export interface DisplayInfo {
  id: string; name: string; width: number; height: number;
  refreshRate: number | null; primary: boolean; isVirtual: boolean;
}

export interface HostDetails {
  name: string; platform: string | null; version: string | null;
  displays: DisplayInfo[]; connections: number; sameDevice: boolean;
}

export type ViewerPhase = 'opening' | 'connecting' | 'connected' | 'auth' | 'failed' | 'closed';
export type FailureReason = 'tailscaleOff' | 'nameNotFound' | 'noAnswer' | 'notTailRemote' | 'pageFailed';
export interface ViewerState {
  id: string;                    // Device.id
  phase: ViewerPhase;
  title: string | null;
  codec: string | null;          // 'H265' | 'H264'
  width: number | null; height: number | null; fps: number | null;
  reason?: FailureReason | null; // 연결하지 못한 까닭. 창 없는 실패 기록에만 실리고 그 밖에는 null
}

export interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  mobile: boolean;
  testedUpstream: string;        // "v2.5.0"
}

export interface CommandError {
  code: 'invalidAddress' | 'invalidToken' | 'unreachable' | 'notTailRemote' | 'notFound' | 'internal' | 'withheld';
  message: string;
}

export type CommandErrorCode = CommandError['code'];

// ── 10절: Tailscale 상태와 연결 ──

export type TailscalePhase =
  | 'running'          // 연결됨
  | 'starting'         // 연결 중이거나 상태를 읽는 중 (BackendState: Starting, NoState, 모르는 값)
  | 'stopped'          // 로그인돼 있지만 꺼져 있음 → 「연결」
  | 'needsLogin'       // 로그인 필요 → Tailscale 앱에서
  | 'needsApproval'    // 관리자 승인 대기 (NeedsMachineAuth)
  | 'unreachable'      // 설치돼 있지만 Tailscale 앱·서비스가 떠 있지 않음 → 「Tailscale 열기」
  | 'notInstalled'
  | 'accessDenied'     // 이 사용자는 상태만 읽을 수 있음
  | 'inUseOtherUser'   // Windows: 다른 사용자가 쓰는 중
  | 'unknown'          // Android: 다른 앱의 상태를 읽을 수 없어 VPN 여부로만 짐작
  | 'error';

export interface TailscaleAccount {
  id: string;             // `switch` 에 넘기는 값
  label: string;          // 별명이 계정과 다르면 별명, 아니면 계정
  detail: string | null;  // tailnet 이름
  current: boolean;
}

export interface TailscaleStatus {
  phase: TailscalePhase;
  detail: string | null;        // Tailscale 이 준 설명(있을 때만). 화면에는 「자세히」로만 보인다
  tailnet: string | null;       // 현재 tailnet 이름
  authUrl: string | null;       // needsLogin 일 때의 https 로그인 주소
  accounts: TailscaleAccount[]; // 읽지 못하면 빈 배열
  installed: boolean;
  canConnect: boolean;          // 「연결」 버튼을 낼 수 있는가
  canSwitch: boolean;           // 계정이 2개 이상이고 전환 권한이 있는가
  canOpenApp: boolean;          // Tailscale 앱을 열 수 있는가
  vpnActive: boolean | null;              // Android 전용: VPN 이 켜져 있는가
  vpnLooksLikeTailscale: boolean | null;  // Android 전용: 그 VPN 이 Tailscale 로 보이는가
  downloadUrl: string;          // 설치 안내 주소(https)
}

// ── 11절: 이 기기의 TailRemote 호스트 ──

export type LocalHostPhase = 'unsupported' | 'notInstalled' | 'stopped' | 'starting' | 'running' | 'needsAttention';
export type LocalHostIssueKind = 'screenRecording' | 'accessibility' | 'tailscale' | 'noDisplay' | 'other';

export interface LocalHostIssue {
  kind: LocalHostIssueKind;
  detail: string | null;
}

export interface LocalHostStatus {
  phase: LocalHostPhase;
  version: string | null;
  issues: LocalHostIssue[];
  readinessChecked: boolean;    // 거짓이면 `running` 은 「떠 있다」는 뜻일 뿐이다. 준비됐는지는 읽지 못했다
  needsAdminApproval: boolean;  // Windows: 시작할 때 관리자 승인 창이 뜰 수 있다
  downloadUrl: string;          // 설치 안내 주소(https)
}

// ── 12절: 권한과 설정 안내 ──

export type LanDiscovery = 'ask' | 'on' | 'off';
export type ViewerWindowMode = 'fullscreen' | 'maximized' | 'window';
export type SetupItemId = 'tailscale' | 'lanDiscovery' | 'downloads' | 'paste';
export type SetupState = 'ok' | 'needed' | 'optional' | 'denied' | 'unknown';
export type SettingsTarget = 'localNetwork' | 'filesAndFolders' | 'paste' | 'firewallApps' | 'appDetails' | 'vpn';

export interface SetupItem { id: SetupItemId; state: SetupState; }

export interface SetupStatus {
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  onboardingSeen: boolean;
  lanDiscovery: LanDiscovery;
  viewerWindow: ViewerWindowMode;   // 데스크톱에서 새 원격 화면 창을 여는 방식. 고른 값이 없으면 이 플랫폼의 기본값이 실린다. 모바일에서는 쓰이지 않는다
  pictureInPicture: boolean;        // Android 에서 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지. 다른 플랫폼에서는 쓰이지 않는다
  swapCtrlCmd: boolean;             // 데스크톱에서 Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지. 모바일에서는 쓰이지 않는다
  inputSourceKey: boolean;          // Mac 의 입력 소스 전환 키. Windows 는 Caps Lock 과 한/영 키를 Control+Space 로 바꿔 보낼지, macOS 는 조종받는 동안 그 키로 입력 소스를 바꿀지. 다른 플랫폼에서는 쓰이지 않는다
  items: SetupItem[];   // 이 플랫폼에 해당하는 항목만, 보여 줄 순서대로
}

/** Android 의 홈 화면 위젯을 앱 안에서 놓을 수 있는가 (12절). 다른 플랫폼에서는 늘 놓을 수 없다. */
export interface HomeWidgetStatus {
  canPin: boolean;   // 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. 거짓이면 홈 화면의 위젯 목록에서 직접 놓아야 한다
}
