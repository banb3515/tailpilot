// 첫 화면과 셸 사이 형식. docs/ARCHITECTURE.md 6절과 글자 그대로 같아야 한다.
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
export interface ViewerState {
  id: string;                    // Device.id
  phase: ViewerPhase;
  title: string | null;
  codec: string | null;          // 'H265' | 'H264'
  width: number | null; height: number | null; fps: number | null;
}

export interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  mobile: boolean;
  testedUpstream: string;        // "v2.4.0"
}

export interface CommandError {
  code: 'invalidAddress' | 'invalidToken' | 'unreachable' | 'notTailRemote' | 'notFound' | 'internal';
  message: string;
}

export type CommandErrorCode = CommandError['code'];
