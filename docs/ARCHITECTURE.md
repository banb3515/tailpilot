# TailPilot 구조

TailPilot 은 [TailRemote](https://github.com/LewisOrton/tailremote) 호스트에 접속하는 클라이언트 앱이다. 첫 화면에서 연결 가능한 장치를 보여 주고, 장치를 고르면 그 호스트의 Viewer 를 브라우저가 아니라 앱 자체 창에 띄운다. 대상은 macOS(주 사용), Windows 11, Android 다.

## 1. 핵심 결정: fork 하지 않고 감싼다

TailRemote 의 Viewer 는 각 호스트가 자기 버전에 맞는 것을 직접 내려주는 웹 페이지다. TailPilot 은 그 페이지를 앱 창의 최상위 문서로 그대로 연다. 원본 소스는 저장소에 넣지 않는다.

이렇게 정한 이유는 원본 분석에서 나온 사실들이다.

- Viewer 와 호스트 사이 프로토콜에는 버전 협상이 없다. v2.4.0 에서 제어 프레임이 JSON 에서 바이너리로 한 번에 바뀌었다. Viewer 사본을 앱에 넣으면 호스트 버전과 어긋나는 순간 깨진다.
- 호스트는 `GET` 이 아닌 `/api/*` 요청의 `Origin` 이 자기 주소와 같아야 받는다. 다른 출처에서 띄운 Viewer 는 호스트 API 를 부를 수 없다.
- 모든 응답에 `X-Frame-Options: DENY` 가 붙어 iframe 으로 끼워 넣을 수 없다.
- 원본은 약 2.4일마다 릴리스가 나오고 릴리스마다 `web/` 파일 15~25개가 바뀐다. 외부 PR 은 받지 않으므로 fork 의 변경분은 영원히 직접 들고 가야 한다.

감싸는 방식에서는 호스트가 업데이트되면 Viewer 도 같이 바뀌므로 따라갈 코드가 없다. TailPilot 이 원본에 기대는 부분은 4절의 작은 「계약」뿐이고, 원본 새 릴리스가 그 계약을 깼는지는 CI 가 자동으로 검사한다.

## 2. 저장소 구성

| 경로 | 역할 | 언어 |
| --- | --- | --- |
| `crates/tailpilot-core/` | 주소 해석, 장치 탐색, 저장소. Tauri 에 의존하지 않는다 | Rust |
| `src-tauri/` | 앱 셸. 명령, Viewer 창, 권한 설정 | Rust (Tauri v2) |
| `src/` | 첫 화면(장치 목록) UI | React + TypeScript |
| `shim/viewer-shim.js` | 호스트가 내려준 Viewer 에 주입하는 스크립트 | JavaScript (빌드 없음) |
| `upstream/` | 원본 계약 목록과 검증 대상 버전 | Markdown, JSON |
| `scripts/` | 원본 계약 검사 스크립트 | Node (의존성 없음) |
| `.github/workflows/` | 테스트, 빌드, 원본 릴리스 감시 | YAML |

모듈 사이 경계는 아래 5~8절의 형식으로 고정한다. 한 모듈을 고칠 때 다른 모듈의 파일은 건드리지 않는다.

## 3. 실행 구조

```
┌──────────────── TailPilot 앱 ────────────────┐
│  main 창 (앱 자체 출처)                       │
│    src/ 의 장치 목록 UI  ── 명령 ──▶ src-tauri │
│                                      │        │
│                              tailpilot-core   │
│                         (Tailscale CLI, 프로브, mDNS, 저장소)
│                                      │        │
│  viewer 창 (호스트 출처, 장치마다 하나)        │
│    호스트가 내려준 Viewer + shim  ◀─ 주입 ────┘
└───────────────────────────────────────────────┘
        │ HTTPS 7443 / HTTP 7444, WebRTC(UDP)
        ▼
   TailRemote 호스트 (macOS / Windows / Linux)
```

- 데스크톱: 장치마다 별도 창을 연다. 같은 장치를 다시 열면 기존 창을 앞으로 가져온다.
- Android: 창이 하나라서 같은 WebView 를 목록 화면과 Viewer 사이에서 오가게 한다. 뒤로 가기가 목록으로 돌아온다.
- 모든 Viewer 창은 하나의 영구 저장소(쿠키, localStorage)를 같이 쓴다. Viewer 가 `localStorage` 의 `tailremote.clientId` 로 「같은 기기」를 판단하므로, 저장소가 창마다 다르면 우리 창끼리 서로를 끊는다.

## 4. 원본 계약

TailPilot 이 원본에 기대는 전부다. 값은 `crates/tailpilot-core/src/contract.rs` 와 `upstream/contract.json` 에만 둔다.

| 항목 | 값 |
| --- | --- |
| Tailscale 모드 주소 | `https://<MagicDNS 전체 이름>:7443` (IP 나 짧은 이름은 호스트가 403 으로 거절) |
| LAN / VPN 모드 주소 | `http://<IP>:<포트>` (기본 7444, 평문 HTTP) |
| 장치 확인 | `GET /api/device` → `{"service":"tailremote","name","deviceType","viewing","lan"?}` |
| 장치 상세 | `GET /api/status` → `name, platform, displays[], update.current, connections, sameDevice, …` |
| 다른 장치 목록 | `GET /api/peers` → `[{id,name,dns,os,url,deviceType,available,viewing,…}]` (Tailscale 모드만, v2.4.0 이상) |
| LAN 모드 인증 | `GET /t/<토큰>` 이 쿠키를 심고 `/` 로 보낸다. 미인증 `/api/*` 는 `401 {"authRequired":true}` |
| LAN 모드 토큰 | Crockford base32 6자. QR 은 대문자 `HTTP://IP:PORT/T/TOKEN` |
| mDNS | `_tailremote._tcp.local.` TXT: `name`, `os`, 그리고 `url` 또는 `scheme`+`host`+`port` |
| Viewer 경로 | `/`, `/display/<displayId>` |
| Viewer 창 제목 | `<호스트 이름> · [<모니터> · ]TailRemote` |
| shim 이 보는 DOM id | `stage`, `connection`, `authForm`, `softKeyboard`, `screen` |

원본의 다른 모든 것(시그널링, 데이터 채널, 입력 프레임, 패널 UI)은 Viewer 가 알아서 하므로 TailPilot 은 관여하지 않는다.

## 5. core 크레이트 (`crates/tailpilot-core`)

UI 로 넘어가는 타입은 모두 `#[serde(rename_all = "camelCase")]` 이고 6절의 TypeScript 형식과 일치해야 한다.

### `contract`

4절의 상수. 포트, 경로, 서비스 이름, 검증한 원본 버전(`TESTED_UPSTREAM = "v2.4.0"`).

### `address`

```rust
pub enum Scheme { Http, Https }
pub enum HostKind { Tailnet, Direct }            // serde: "tailnet" | "direct"
pub struct HostAddress { pub scheme: Scheme, pub host: String, pub port: u16 }
impl HostAddress {
    pub fn origin(&self) -> String;              // "https://a.ts.net:7443" (호스트 소문자, 포트 항상 표기)
    pub fn kind(&self) -> HostKind;              // https → Tailnet, http → Direct
    pub fn host_label(&self) -> String;          // Tailnet: 호스트 이름만, Direct: "호스트:포트"
    pub fn url(&self, path: &str) -> String;     // origin + path
    pub fn parse_origin(origin: &str) -> Result<Self, AddressError>;
}
pub struct ParsedInput { pub address: HostAddress, pub token: Option<String> }
pub fn parse_host_input(input: &str, magic_dns_suffix: Option<&str>) -> Result<ParsedInput, AddressError>;
pub fn normalize_token(raw: &str) -> Option<String>;
pub fn pairing_path(token: &str) -> String;      // "/t/<TOKEN>"
```

`parse_host_input` 규칙:

- 앞뒤 공백을 지운다. 스킴은 대소문자를 가리지 않는다.
- 스킴이 없을 때: 호스트가 `.ts.net` 으로 끝나면 `https`, 기본 포트 7443. 점이 없는 한 단어 이름이고 `magic_dns_suffix` 가 있으면 `https://<이름>.<suffix>:7443`. 그 밖(IPv4, `.local`, `localhost`, 점 없는 이름)은 `http`, 기본 포트 7444.
- 스킴이 있을 때: 포트가 없으면 `https` 는 7443, `http` 는 7444.
- 경로가 `/t/<토큰>` 또는 `/T/<토큰>` 이거나 쿼리에 `token=` 이 있으면 토큰을 뽑는다. 그 밖의 경로·쿼리·해시는 버린다.
- 토큰 정규화: 공백과 `-` 를 지우고 6자면 대문자로 바꾼 뒤 `O→0`, `I→1`, `L→1` 로 치환하고 Crockford 문자표(`0123456789ABCDEFGHJKMNPQRSTVWXYZ`)에 맞는지 본다. 6자가 아니면 `[A-Za-z0-9_-]{8,64}` 일 때만 그대로 통과시킨다(옛 32자 토큰). 나머지는 `InvalidToken`.
- 거절: 빈 입력, `http`/`https` 가 아닌 스킴, 사용자 정보(`user@`)가 든 주소, 호스트에 허용되지 않는 문자.
- IPv6 는 `[::1]:7444` 형태를 받는다.

### `model`

`Device`, `DeviceStatus`, `DeviceSource`, `ProviderState`, `TailnetInfo`, `DiscoveryReport`, `DisplayInfo`, `HostDetails`. 필드는 6절과 같다.

### `tailscale`

```rust
pub struct TailnetSnapshot {
    pub backend_state: String,
    pub self_dns_name: Option<String>,           // 끝의 점 제거
    pub self_ips: Vec<String>,
    pub magic_dns_suffix: Option<String>,        // CurrentTailnet.MagicDNSSuffix, 없으면 최상위 MagicDNSSuffix
    pub https_enabled: bool,                     // CertDomains 가 비어 있지 않음
    pub peers: Vec<TailnetPeer>,
}
pub struct TailnetPeer {
    pub id: String, pub host_name: Option<String>, pub dns_name: String, pub os: String,
    pub online: bool, pub last_seen: Option<String>, pub ips: Vec<String>,
    pub cur_addr: Option<String>, pub relay: Option<String>, pub active: bool,
    pub expired: bool, pub sharee_node: bool,
}
pub enum TailscaleError { Unsupported, NotInstalled, NotRunning(String), Timeout, Failed(String), Parse(String) }
pub fn parse_status(json: &[u8]) -> Result<TailnetSnapshot, TailscaleError>;
pub fn candidate_paths() -> Vec<PathBuf>;
pub async fn snapshot() -> Result<TailnetSnapshot, TailscaleError>;
```

- 원본과 같은 방식으로 Tailscale CLI 의 `status --json` 을 실행한다. LocalAPI 는 쓰지 않는다.
- CLI 위치: macOS 는 `/Applications/Tailscale.app/Contents/MacOS/Tailscale`, `/Applications/Tailscale.localized/Tailscale.app/Contents/MacOS/Tailscale`, `/opt/homebrew/bin/tailscale`, `/usr/local/bin/tailscale`. Windows 는 `%ProgramFiles%\Tailscale\tailscale.exe`. Linux 는 `/usr/bin/tailscale`, `/usr/local/bin/tailscale`. 목록에 없으면 `PATH` 의 `tailscale`.
- 실행 환경: `TAILSCALE_BE_CLI=1`, `TERM=dumb`, 표준 입력은 닫는다. Windows 에서는 콘솔 창이 뜨지 않게 한다. 제한 시간 8초, 출력 4 MiB 까지.
- 해석은 너그럽게 한다. 모든 필드는 없을 수 있고, 필수 필드(`DNSName`)가 없는 노드만 버린다. `BackendState` 가 `Running` 이 아니면 `NotRunning(state)`.
- Android 와 iOS 에서는 `snapshot()` 이 바로 `Unsupported` 를 돌려준다.

### `probe`

```rust
pub enum ProbeOutcome {
    Host { name: String, device_type: Option<String>, viewing: bool, latency_ms: u32 },
    NeedsPairing { latency_ms: u32 },            // 401 + authRequired:true
    NotTailRemote,                               // 응답은 왔지만 TailRemote 가 아님
    Unreachable,                                 // 연결 실패·시간 초과
}
pub struct Prober { /* reqwest::Client */ }
impl Prober {
    pub fn new(user_agent: &str) -> Result<Self, ProbeError>;
    pub async fn probe(&self, addr: &HostAddress) -> ProbeOutcome;
    pub async fn details(&self, addr: &HostAddress) -> Result<HostDetails, ProbeError>;
    pub async fn peers(&self, addr: &HostAddress) -> Result<Vec<PeerRow>, ProbeError>;
}
```

- 시스템 프록시를 쓰지 않는다(`no_proxy`). 리다이렉트를 따라가지 않는다. 쿠키를 보내지 않는다.
- `probe`: 연결 1.5초, 전체 2.5초. `details`: 전체 4초. `peers`: 전체 20초(호스트가 자기 피어를 직접 프로브하므로 오래 걸린다).
- 호스트 JSON 은 너그럽게 해석한다. `service`, `name` 말고는 전부 없을 수 있다. 빈 문자열과 `null` 을 같게 본다.

### `mdns` (Android 제외)

```rust
pub struct MdnsHost { pub name: Option<String>, pub os: Option<String>, pub address: HostAddress }
pub async fn browse(duration: Duration) -> Result<Vec<MdnsHost>, MdnsError>;
```

`_tailremote._tcp.local.` 을 지정한 시간 동안 찾는다. TXT 의 `url` 이 있으면 그것을, 없으면 `scheme`+`host`+`port` 를 주소로 쓴다.

### `store`

```rust
pub struct SavedHost {
    pub origin: String, pub alias: Option<String>, pub last_name: Option<String>,
    pub os: Option<String>, pub device_type: Option<String>,
    pub added_manually: bool, pub last_connected_at: Option<u64>,   // unix 초
}
pub struct Store { /* 경로 + 목록 */ }
impl Store {
    pub fn load(path: PathBuf) -> Result<Self, StoreError>;        // 파일이 없으면 빈 목록
    pub fn hosts(&self) -> &[SavedHost];
    pub fn get(&self, origin: &str) -> Option<&SavedHost>;
    pub fn upsert(&mut self, host: SavedHost) -> Result<(), StoreError>;
    pub fn remove(&mut self, origin: &str) -> Result<bool, StoreError>;
    pub fn set_alias(&mut self, origin: &str, alias: Option<String>) -> Result<bool, StoreError>;
    pub fn touch_connected(&mut self, origin: &str, now_unix: u64) -> Result<bool, StoreError>;
}
```

- `hosts.json` 한 파일. 쓰기는 임시 파일에 쓴 뒤 이름을 바꾸는 방식으로 한다. 형식에 `version` 필드를 둔다. 깨진 파일은 `.bak` 으로 옮기고 빈 목록으로 시작한다.
- 토큰은 저장하지 않는다. LAN 모드 인증은 호스트가 WebView 에 심는 1년짜리 쿠키가 기억한다.

### `discovery`

```rust
pub struct DiscoveryOptions { pub use_tailscale: bool, pub use_mdns: bool, pub mdns_duration: Duration, pub concurrency: usize }
pub async fn discover(
    saved: &[SavedHost], options: &DiscoveryOptions, prober: &Prober,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport;
```

순서:

1. 저장된 호스트를 `probing` 상태로 먼저 내보낸다.
2. Tailscale 스냅숏에서 후보를 만든다. OS 가 `macos`/`windows`/`linux`(대소문자 무시)인 피어만, 자기 자신·만료 노드·`mullvad.ts.net` 은 뺀다. 주소는 `https://<DNSName>:7443`. 온라인 피어는 프로브하고, 오프라인 피어는 저장된 호스트일 때만 `offline` 으로 남긴다.
3. mDNS 후보를 더한다.
4. 후보를 동시 16개로 프로브하면서 결과가 나올 때마다 `on_update` 를 부른다.
5. Tailscale 을 쓸 수 없는 플랫폼에서는, 저장된 Tailscale 모드 호스트 중 온라인인 하나에 `GET /api/peers` 를 보내 나머지 장치를 얻고 같은 방식으로 프로브한다.
6. TailRemote 가 아닌 피어는 저장된 호스트가 아니면 목록에서 뺀다.
7. 정렬: `online`, `needsPairing`, `probing`, `offline` 순, 그 안에서는 이름순.

후보 만들기, 병합, 정렬은 네트워크 없이 테스트할 수 있는 순수 함수로 둔다.

## 6. 첫 화면과 셸 사이 (`src/` ↔ `src-tauri/`)

```ts
type HostKind = 'tailnet' | 'direct';
type DeviceStatus = 'probing' | 'online' | 'needsPairing' | 'offline';
type DeviceSource = 'tailscale' | 'peers' | 'mdns' | 'saved';

interface Device {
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

type ProviderState =
  | { state: 'ok' }
  | { state: 'unsupported' }
  | { state: 'notInstalled' }
  | { state: 'notRunning'; detail: string }
  | { state: 'error'; detail: string };

interface TailnetInfo {
  provider: ProviderState;
  suffix: string | null;         // "tail1234.ts.net"
  selfName: string | null;
  httpsEnabled: boolean | null;
}

interface DiscoveryReport {
  devices: Device[];
  tailnet: TailnetInfo;
  mdns: ProviderState;
  complete: boolean;
  startedAt: number;             // unix ms
}

interface DisplayInfo {
  id: string; name: string; width: number; height: number;
  refreshRate: number | null; primary: boolean; isVirtual: boolean;
}

interface HostDetails {
  name: string; platform: string | null; version: string | null;
  displays: DisplayInfo[]; connections: number; sameDevice: boolean;
}

type ViewerPhase = 'opening' | 'connecting' | 'connected' | 'auth' | 'failed' | 'closed';
interface ViewerState {
  id: string;                    // Device.id
  phase: ViewerPhase;
  title: string | null;
  codec: string | null;          // 'H265' | 'H264'
  width: number | null; height: number | null; fps: number | null;
}

interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  mobile: boolean;
  testedUpstream: string;        // "v2.4.0"
}

interface CommandError {
  code: 'invalidAddress' | 'invalidToken' | 'unreachable' | 'notTailRemote' | 'notFound' | 'internal';
  message: string;
}
```

명령(`invoke`). 인자는 camelCase 객체다. 실패하면 `CommandError` 로 거절한다.

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `app_info` | — | `AppInfo` | |
| `get_devices` | — | `DiscoveryReport \| null` | 마지막 결과. 첫 화면을 바로 그리는 데 쓴다 |
| `refresh_devices` | — | `DiscoveryReport` | 탐색을 돌린다. 진행 중이면 같은 결과를 기다린다 |
| `add_host` | `{ input: string, alias?: string }` | `Device` | 주소를 해석하고 프로브한 뒤 저장한다. 입력에 토큰이 있으면 다음 `open_viewer` 한 번에만 쓴다 |
| `remove_host` | `{ id }` | `void` | |
| `rename_host` | `{ id, alias: string \| null }` | `void` | |
| `host_details` | `{ id }` | `HostDetails` | 모니터 목록, 버전 |
| `open_viewer` | `{ id, displayId?: string }` | `void` | 창을 열거나 기존 창을 앞으로 가져온다 |
| `close_viewer` | `{ id }` | `void` | |
| `list_viewers` | — | `ViewerState[]` | |
| `open_external` | `{ url }` | `void` | 도움말 링크를 기본 브라우저로 연다 |

이벤트(`listen`):

| 이벤트 | 내용 | 시점 |
| --- | --- | --- |
| `discovery://update` | `DiscoveryReport` | 탐색 중 결과가 바뀔 때마다 |
| `viewer://state` | `ViewerState` | Viewer 창 상태가 바뀔 때마다 |

`src/lib/api.ts` 가 이 명령과 이벤트를 감싼다. Tauri 밖(브라우저에서 `pnpm dev`)에서는 같은 형식의 가짜 구현으로 바뀌어 UI 를 따로 개발하고 확인할 수 있어야 한다.

## 7. Viewer 창과 shim (`shim/viewer-shim.js` ↔ `src-tauri/`)

셸은 Viewer 창을 만들 때 아래 설정을 앞에 붙여 shim 을 문서 시작 시점에 주입한다. shim 은 페이지를 옮길 때마다 다시 실행된다.

```js
window.__TAILPILOT_CONFIG__ = {
  origin: "https://x.ts.net:7443",   // 이 창이 담당하는 호스트. 다르면 shim 은 아무것도 하지 않는다
  deviceId: "https://x.ts.net:7443",
  platform: "macos",                 // 'macos' | 'windows' | 'linux' | 'android' | 'ios'
  engine: "webkit",                  // 'webkit' | 'chromium'
  features: { clipboard: true, fullscreen: true, webkitPatches: true, hevcSmoothPatch: false, stats: true }
};
```

shim 의 원칙:

- 의존성 없는 스크립트 한 개. 빌드 단계가 없다.
- `location.origin !== config.origin` 이면 즉시 끝낸다.
- 기능마다 따로 `try`/`catch` 로 감싼다. 하나가 실패해도 Viewer 는 평소대로 동작해야 한다.
- 찾는 요소가 없으면 그 기능만 조용히 끈다. 원본이 DOM 을 바꿔도 Viewer 자체는 계속 쓸 수 있어야 한다.
- Viewer 안에 우리 UI 를 넣지 않는다. 원본 패널을 숨기거나 옮기지 않는다.
- 네이티브 호출은 `bridge(command, args)` 한 함수로만 한다.

shim 이 하는 일:

| 기능 | 내용 |
| --- | --- |
| 상태 보고 | `#connection`(숨김, `.failed`), `#authForm`, `document.title`, `RTCPeerConnection.connectionState` 를 보고 `viewer_report` 로 알린다 |
| 스트림 정보 | 연결된 동안 2초마다 `getStats()` 로 코덱·해상도·fps 를 읽고, 바뀌었을 때만 보고한다 |
| 클립보드 | `navigator.clipboard.readText`/`writeText` 를 네이티브로 잇는다. 평문 HTTP(LAN 모드)에서는 `navigator.clipboard` 가 없으므로 새로 정의한다 |
| 전체 화면 | `requestFullscreen`/`exitFullscreen`/`fullscreenElement` 를 네이티브 창 전체 화면으로 잇고 `fullscreenchange` 를 발생시킨다 |
| WebKit 보정 | `engine === 'webkit'` 일 때만. `createOffer` SDP 의 playout-delay 확장 줄 제거, 포커스 없는 `#softKeyboard` 의 `setSelectionRange` 무시 |
| HEVC 보정 | `hevcSmoothPatch` 가 켜졌을 때만. WebRTC H.265 의 `decodingInfo` 가 `supported && powerEfficient && !smooth` 면 `smooth` 를 참으로 돌려준다 |
| 키 주입 | `window.__tailpilot.key(code, down, mods)` 가 `#stage` 에 `KeyboardEvent` 를 보낸다. 네이티브 단축키 가로채기가 쓸 입구다 |

shim 이 부르는 명령(이 창의 호스트 출처에서만 허용한다):

| 명령 | 인자 | 결과 |
| --- | --- | --- |
| `viewer_report` | `{ phase, title, codec, width, height, fps }` | `void` |
| `viewer_clipboard_read` | — | `string` |
| `viewer_clipboard_write` | `{ text }` | `void` |
| `viewer_set_fullscreen` | `{ on: boolean }` | `void` |
| `viewer_exit` | — | `void` (Android 에서 목록으로 돌아간다) |

셸이 shim 을 부르는 함수: `window.__tailpilot.onNativeFullscreen(on)`, `window.__tailpilot.key(code, down, mods)`.

권한: Viewer 창마다 실행 중에 권한을 하나 만든다. 그 창 이름과 그 호스트 출처의 조합에만 위 다섯 명령을 허용한다. 각 명령은 호출한 WebView 의 현재 주소가 등록된 출처인지 다시 확인한다. 첫 화면용 명령은 `main` 창의 앱 자체 출처에만 허용한다.

창 정책:

- 탐색은 그 호스트 출처 안에서만 허용한다. 다른 주소는 기본 브라우저로 넘긴다.
- 새 창 요청(`target=_blank` 의 `/display/<id>`)은 같은 호스트의 Viewer 창을 하나 더 연다.
- 창 제목은 `document.title` 을 따른다.
- LAN 모드에서 토큰이 있으면 첫 주소를 `/t/<토큰>` 으로 열어 호스트가 쿠키를 심게 한다.

## 8. 플랫폼별 차이

| | macOS | Windows 11 | Android |
| --- | --- | --- | --- |
| 웹 엔진 | WKWebView | WebView2 | 시스템 WebView |
| Viewer 창 | 장치마다 창 | 장치마다 창 | 화면 하나를 오감 |
| Tailscale 장치 목록 | CLI | CLI | 저장된 호스트의 `/api/peers` |
| mDNS | 지원 | 지원 | 나중에 |
| LAN 모드 평문 HTTP | `Info.plist` 예외 필요 | 설정 불필요 | 평문 허용 설정 필요 |
| 빌드 | 로컬 | GitHub Actions | 로컬 또는 GitHub Actions |

## 9. 원본 따라가기

- `upstream/contract.json` 에 검증한 원본 태그와 4절의 항목을 기계가 읽을 수 있게 둔다.
- `scripts/check-upstream-contract.mjs <원본 체크아웃 경로>` 가 그 항목이 원본 소스에 아직 있는지 검사한다.
- `.github/workflows/upstream-watch.yml` 이 매일 원본의 새 태그를 확인한다. 새 태그가 있으면 그 태그로 계약 검사를 돌리고 결과를 이 저장소의 이슈로 남긴다.
- 검사가 통과하면 `contract.json` 의 태그만 올리면 된다. 실패하면 깨진 항목이 이슈에 나오고, 고칠 곳은 `contract.rs` 와 `shim/viewer-shim.js` 로 한정된다.

## 10. Tailscale 상태와 연결

첫 화면 위쪽에 이 기기의 Tailscale 상태를 한 줄로 보여 주고, 상태마다 할 수 있는 일 하나를 버튼으로 준다. 아무것도 자동으로 하지 않는다. 연결, 계정 전환, 앱 열기는 모두 사용자가 눌렀을 때만 한다.

```ts
type TailscalePhase =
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

interface TailscaleAccount {
  id: string;             // `switch` 에 넘기는 값
  label: string;          // 별명이 계정과 다르면 별명, 아니면 계정
  detail: string | null;  // tailnet 이름
  current: boolean;
}

interface TailscaleStatus {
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
```

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `tailscale_status` | — | `TailscaleStatus` | 상태와 계정 목록 |
| `tailscale_connect` | — | `TailscaleStatus` | `stopped` 일 때만 연결을 시도하고, 끝난 뒤의 상태를 돌려준다 |
| `tailscale_switch_account` | `{ id }` | `TailscaleStatus` | 계정을 바꾸고, 꺼져 있으면 이어서 연결한다 |
| `tailscale_open_app` | — | `void` | Tailscale 앱을 연다 |

이 명령들은 실패해도 가능한 한 오류 대신 바뀐 `TailscaleStatus` 를 돌려준다. 상태가 곧 안내다.

플랫폼별 방법 (근거와 세부는 조사 기록을 따른다):

- macOS, Windows: 지금 쓰는 Tailscale CLI 를 쓴다.
  - 상태: `status --json` 의 `BackendState`, `AuthURL`, `CurrentTailnet.Name`. CLI 가 0 으로 끝나도 연결됐다는 뜻이 아니다. CLI 가 실패하면 표준 오류 문구로 `unreachable`, `accessDenied`, `inUseOtherUser` 를 가린다.
  - 연결: `stopped` 일 때만, 인자 없는 `tailscale up`. 어떤 플래그도 붙이지 않는다(붙이면 기존 설정과 달라 실패할 수 있다). 30초를 넘기면 프로세스를 끝내고, 결과는 `status --json` 을 다시 읽어 판단한다. 표준 오류에 로그인 주소 안내가 보이면 바로 끝내고 `needsLogin` 으로 본다.
  - `needsLogin`, `needsApproval`, `starting` 에서는 `up`, `login`, `logout` 을 실행하지 않는다. Tailscale 앱을 열게 한다.
  - 계정 목록: `switch --list --json`. 그 플래그를 모르는 버전이면 `switch --list` 의 표를 열 위치로 잘라 읽는다.
  - 계정 전환: `switch <id>` (id 는 `^[0-9a-f]{1,16}$` 만 허용). 20초 제한. 끝나면 목록과 상태를 다시 읽고, `stopped` 면 연결을 이어서 한다.
  - 앱 열기: macOS 는 번들 id(`io.tailscale.ipn.macsys` 또는 `io.tailscale.ipn.macos`)로 `open -g -b`, Windows 는 `tailscale.exe` 옆의 `tailscale-ipn.exe`.
  - Windows 에서는 트레이 앱(`tailscale-ipn.exe`)이 떠 있지 않으면 연결·전환 전에 먼저 띄운다. 트레이 앱이 없으면 CLI 가 끝날 때 연결도 끝난다.
- Android: 다른 앱이 Tailscale 의 상태나 계정을 읽을 수 없다. 작은 Kotlin 플러그인으로 다음만 한다.
  - 상태: Tailscale 앱 설치 여부, VPN 이 켜져 있는지, 그 VPN 의 주소·DNS 가 Tailscale 것으로 보이는지. 결과는 `unknown` 단계에 `vpnActive`, `vpnLooksLikeTailscale` 로 싣는다.
  - 연결: `com.tailscale.ipn.CONNECT_VPN` 을 Tailscale 앱의 `AutomationActivity` 로 보내고, 없는 버전이면 `IPNReceiver` 로 보낸다.
  - 앱 열기: Tailscale 앱의 실행 인텐트. 계정 전환은 제공하지 않고 Tailscale 앱 안에서 하도록 안내한다.

계정을 바꾸면 tailnet 이 달라지므로 열려 있는 Viewer 가 끊긴다. 열린 Viewer 가 있으면 첫 화면이 먼저 확인을 받는다. 전환이 끝나면 장치 탐색을 다시 돌린다.

## 11. 이 기기의 TailRemote 호스트

이 기기에 설치된 TailRemote 호스트(이 기기를 제어당하게 하는 쪽)가 꺼져 있으면 첫 화면에서 켤 수 있다. Android 에는 TailRemote 호스트가 없으므로 이 항목 자체를 보이지 않는다. 다른 장치의 호스트를 멀리서 켜는 방법은 없다.

```ts
type LocalHostPhase = 'unsupported' | 'notInstalled' | 'stopped' | 'starting' | 'running' | 'needsAttention';
type LocalHostIssueKind = 'screenRecording' | 'accessibility' | 'tailscale' | 'noDisplay' | 'other';

interface LocalHostStatus {
  phase: LocalHostPhase;
  version: string | null;
  issues: { kind: LocalHostIssueKind; detail: string | null }[];
  needsAdminApproval: boolean;  // Windows: 시작할 때 관리자 승인 창이 뜰 수 있다
  downloadUrl: string;          // 설치 안내 주소(https)
}
```

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `local_host_status` | — | `LocalHostStatus` | |
| `local_host_start` | — | `LocalHostStatus` | 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다 |
| `local_host_open` | — | `void` | 호스트의 자체 창을 연다(권한 부여는 그 창에서 한다) |

- 떠 있는지: `http://127.0.0.1:17581/` 에 요청을 보내 어떤 HTTP 응답이든 오면 떠 있는 것으로 본다(연결 0.4초, 전체 1초). 호스트의 비밀 파일(`local.key`)은 읽지 않는다.
- 준비됐는지: Tailscale 로 이 기기의 이름을 알면 `https://<이 기기>:7443/api/status` 를 읽어 `screenRecording`, `accessibility`, `displays`, `networkError` 로 `needsAttention` 과 `issues` 를 정한다.
- 설치됐는지: macOS 는 `/Applications/TailRemote.app`(다음으로 `~/Applications`), 번들 id `com.reddawn.tailremote`. Windows 는 `%ProgramFiles%\TailRemote\TailRemote.exe`, 다음으로 레지스트리 `Software\TailRemote` 의 `InstallLocation`. `PATH` 는 찾지 않는다.
- 켜기: 찾은 실행 파일에 `start` 만 넘긴다. macOS 25초, Windows 45초(관리자 승인이 필요할 수 있으면 120초) 제한. 기다리는 동안 위의 응답 확인으로 `running` 을 먼저 알아챈다.
- 끄기는 제공하지 않는다. 내려받기·설치도 하지 않고 안내 주소만 연다.
- 이 기기의 공유 주소와 접속 코드는 읽지도 보여 주지도 않는다.

## 12. 권한과 설정 안내

앱이 OS 권한 창을 설명 없이 띄우지 않게 한다. 처음 실행하면 「시작하기 전에」 창을 한 번 보여 주고, 같은 내용을 언제든 「권한 및 설정」에서 다시 볼 수 있다. 창은 닫아도 앱을 쓸 수 있다.

```ts
type LanDiscovery = 'ask' | 'on' | 'off';
type SetupItemId = 'tailscale' | 'lanDiscovery' | 'downloads' | 'paste';
type SetupState = 'ok' | 'needed' | 'optional' | 'denied' | 'unknown';
type SettingsTarget = 'localNetwork' | 'filesAndFolders' | 'paste' | 'firewallApps' | 'appDetails' | 'vpn';

interface SetupItem { id: SetupItemId; state: SetupState; }

interface SetupStatus {
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  onboardingSeen: boolean;
  lanDiscovery: LanDiscovery;
  items: SetupItem[];   // 이 플랫폼에 해당하는 항목만, 보여 줄 순서대로
}
```

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `get_setup_status` | — | `SetupStatus` | |
| `set_lan_discovery` | `{ mode: LanDiscovery }` | `SetupStatus` | `on` 으로 바꾸면 다음 탐색부터 같은 네트워크 검색을 한다 |
| `mark_onboarding_seen` | — | `void` | |
| `open_settings_target` | `{ target: SettingsTarget }` | `void` | OS 설정의 해당 화면을 연다. 주소는 셸 안의 고정 목록에서만 고른다 |

플랫폼별 항목:

| 플랫폼 | 항목 | 무엇을 위한 것인가 | OS 가 묻는 시점 |
| --- | --- | --- | --- |
| 전부 | `tailscale` | Tailscale 모드 장치 목록과 연결 | — (10절의 상태를 그대로 쓴다) |
| macOS | `lanDiscovery` | 같은 네트워크의 장치 검색(mDNS)과 LAN / VPN 모드 장치 확인. 「로컬 네트워크」 권한 | 앱이 처음 LAN 주소로 나갈 때 |
| macOS | `downloads` | 원격 장치에서 받은 파일을 다운로드 폴더에 저장 | 처음 저장할 때 |
| macOS | `paste` | 원격으로 붙여넣기. 「다른 앱에서 붙여넣기」 | 앱이 클립보드를 읽을 때 |
| Windows | `lanDiscovery` | 같은 네트워크의 장치 검색. 방화벽 허용 | 앱이 처음 네트워크에서 듣기 시작할 때 |
| Android | `tailscale` | Tailscale VPN 이 켜져 있어야 한다 | — |

- 같은 네트워크 검색은 `lanDiscovery` 가 `on` 일 때만 돈다. 기본값 `ask` 에서는 돌지 않으므로 OS 권한 창도 뜨지 않는다. 안내 창의 버튼이 `on` 으로 바꾸고 탐색을 돌리며, 그때 OS 가 묻는다. LAN / VPN 모드 주소를 직접 추가해도 `on` 이 된다.
- 권한을 받았는지 OS 가 알려 주지 않는 항목은 `unknown` 으로 두고, 설정 화면을 여는 버튼과 손으로 찾아가는 경로를 같이 보여 준다. 추측해서 「허용됨」이라고 하지 않는다.
- 설치 단계에서 막히는 것(macOS 의 확인되지 않은 개발자 경고, Windows SmartScreen, Galaxy 의 보안 위험 자동 차단)은 앱이 뜨기 전의 일이라 README 에 적는다.
- 설정값은 앱 데이터 폴더의 `settings.json` 에 둔다(`onboardingSeenVersion`, `lanDiscovery`).

## 13. 처음 보는 LAN 장치 확인

같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치는, 그 네트워크의 누군가가 스스로 알린 것일 뿐이다. 이런 장치에 처음 연결할 때는 첫 화면이 주소를 보여 주며 한 번 확인을 받는다. 연결에 성공해 저장된 뒤에는 묻지 않는다.

## 14. 하지 않는 것

- 원본 소스를 넣거나 고치지 않는다. 프로토콜을 직접 구현하지 않는다.
- LAN 모드 토큰을 저장하지 않는다.
- 자체 서명 인증서를 다루지 않는다. 원본에는 공인 인증서 HTTPS 와 평문 HTTP 만 있다.
- 앱 이름과 아이콘에 TailRemote 를 쓰지 않는다. 원본이 같은 이름의 공식 앱을 판다.
