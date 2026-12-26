# TailPilot 구조

TailPilot 은 [TailRemote](https://github.com/LewisOrton/tailremote) 호스트에 접속하는 클라이언트 앱이다. 첫 화면에서 연결 가능한 장치를 보여 주고, 장치를 고르면 그 호스트의 Viewer 를 브라우저가 아니라 앱 자체 창에 띄운다. 대상은 macOS(주 사용), Windows 11, Android 다.

이 문서는 모듈 사이의 형식과 동작을 정한다. 코드가 이 문서와 다르면 둘 중 하나를 고친다.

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
| `crates/tailpilot-core/` | 주소 해석, 장치 탐색, 저장소, Tailscale 읽기와 조작, 이 기기의 호스트 살피기, 설정 안내 규칙. Tauri 에 의존하지 않는다 | Rust |
| `src-tauri/` | 앱 셸. 명령, Viewer 창, 권한 설정 | Rust (Tauri v2) |
| `src-tauri/gen/android/` | Android 프로젝트. 액티비티, 뒤로 가기, 다운로드, Tailscale 앱과 설정 화면을 다루는 플러그인, 홈 화면 위젯 | Kotlin, Gradle |
| `src/` | 첫 화면(장치 목록) UI | React + TypeScript |
| `shim/viewer-shim.js` | 호스트가 내려준 Viewer 에 주입하는 스크립트 | JavaScript (빌드 없음) |
| `shim/file-transfer.js` | 데스크톱에서 그 뒤에 붙여 넣는, 보내는 파일의 이름과 안내(7절) | JavaScript (빌드 없음) |
| `shim/folder-paste.js` | 데스크톱에서 그 뒤에 붙여 넣는 폴더 붙여넣기(7절) | JavaScript (빌드 없음) |
| `shim/fullscreen-shortcut.js` | Windows 와 Linux 에서 그 뒤에 붙여 넣는 전체 화면 단축키와 안내(7절) | JavaScript (빌드 없음) |
| `upstream/` | 원본 계약 목록과 검증 대상 버전 | Markdown, JSON |
| `scripts/` | 원본 계약 검사 스크립트 | Node (의존성 없음) |
| `.github/workflows/` | 테스트, 빌드, 원본 릴리스 감시 | YAML |
| `docs/` | 이 문서와 README 에 쓰는 화면 그림 | Markdown, PNG |

모듈 사이 경계는 아래 5~8절의 형식으로 고정한다. 한 모듈을 고칠 때 다른 모듈의 파일은 건드리지 않는다.

## 3. 실행 구조

```
┌──────────────── TailPilot 앱 ────────────────┐
│  main 창 (앱 자체 출처)                       │
│    src/ 의 장치 목록 UI  ── 명령 ──▶ src-tauri │
│                                      │        │
│                              tailpilot-core   │
│        (Tailscale CLI, 프로브, mDNS, 저장소, 이 기기의 호스트)
│                                      │        │
│  viewer 창 (호스트 출처, 장치마다 하나)        │
│    호스트가 내려준 Viewer + shim  ◀─ 주입 ────┘
└───────────────────────────────────────────────┘
        │ HTTPS 7443 / HTTP 7444, WebRTC(UDP)
        ▼
   TailRemote 호스트 (macOS / Windows / Linux)
```

- 데스크톱: 장치마다 별도 창을 연다. 같은 장치를 다시 열면 기존 창을 앞으로 가져온다. 앱은 하나만 뜬다. 두 번째로 실행하면 이미 떠 있는 쪽의 목록 창이 앞으로 온다(닫혀 있었으면 다시 만든다. macOS 에서는 쓰던 창으로 돌아간다, 15절). `hosts.json` 을 두 프로세스가 따로 쓰는 일도 이것으로 막는다.
- Android: 창이 하나라서 같은 WebView 를 목록 화면과 Viewer 사이에서 오가게 한다. 뒤로 가기는 Viewer 가 쌓은 기록이 있으면 그것부터 되짚고, 그다음에 목록으로 돌아온다. 목록 화면은 늘 기록의 처음이다(8절).
- 모든 Viewer 창은 하나의 영구 저장소(쿠키, localStorage)를 같이 쓴다. Viewer 가 `localStorage` 의 `tailremote.clientId` 로 「같은 기기」를 판단하므로, 저장소가 창마다 다르면 우리 창끼리 서로를 끊는다.
- 앱이 스스로 내보내는 네트워크 요청은 호스트 프로브(`/api/device`, `/api/status`, `/api/peers`), 같은 네트워크 검색(mDNS, 켰을 때만), 이 기기 안의 포트 확인(11절)뿐이다. TailPilot 의 서버는 없다. Android 에서 홈 화면 위젯을 놓아 두면 앱이 떠 있지 않을 때도 같은 호스트 프로브가 나간다(30분마다, 위젯의 새로 고침을 눌렀을 때, 그리고 VPN 이 켜졌다는 알림을 받았을 때. 8절). Windows 에서 「Caps Lock 으로 Mac 의 한/영 전환」(12절)이 켜져 있으면 Viewer 창에 넣은 `key-remap.js` 가 그 창의 호스트에 `GET /api/status` 를 한 번 보낸다. 답을 받지 못하면 원격 화면을 쓰는 동안 2초에 한 번까지 다시 묻는다(7절).
- 디스크에 남기는 것은 앱 데이터 폴더의 `hosts.json`(5절 `store`)과 `settings.json`(12절), WebView 저장소, 그리고 진단 로그 파일 하나다. Android 에서는 홈 화면 위젯에 보일 장치의 이름과 주소도 앱 데이터에 적어 둔다(8절). 로그는 Tauri 의 log 플러그인 기본값대로 OS 의 로그 폴더(macOS `~/Library/Logs/app.tailpilot`, Windows `%LOCALAPPDATA%\app.tailpilot\logs`)에 쓰고, 약 40 KB 를 넘으면 지우고 새로 쓴다. 어디로도 보내지 않는다. TailPilot 의 코드는 로그에 경고와 오류, 단계 이름만 적고 장치 이름, 계정, 토큰은 적지 않는다. 다만 `hosts.json` 에서 겹치거나 읽지 못한 항목을 건너뛸 때는 그 항목의 주소가 들어가고, 오류 문구에 파일 경로가 들어갈 수 있다. 라이브러리(mDNS, HTTP 등)가 내는 기록은 `info` 이상만 남긴다.

## 4. 원본 계약

TailPilot 이 원본에 기대는 것을 묶어 둔 표다. 값은 `crates/tailpilot-core/src/contract.rs` 와 `upstream/contract.json` 에 두고, Viewer 페이지의 DOM id 와 브라우저 API 는 `shim/viewer-shim.js` 가 쓴다. Windows 에서 본체 뒤에 붙는 `shim/key-remap.js` 는 아래 「키」 줄들의 값을 따로 가진다. 항목 전체와 항목마다 원본의 어디를 보면 되는지는 `upstream/contract.json` 과 [upstream/CONTRACT.md](../upstream/CONTRACT.md) 에 있다.

| 항목 | 값 |
| --- | --- |
| Tailscale 모드 주소 | `https://<MagicDNS 전체 이름>:7443` (IP 나 짧은 이름은 호스트가 403 으로 거절) |
| LAN / VPN 모드 주소 | `http://<IP>:<포트>` (기본 7444, 평문 HTTP) |
| 장치 확인 | `GET /api/device` → `{"service":"tailremote","name","deviceType","viewing","lan"?}` |
| 장치 상세 | `GET /api/status` → `name, platform, displays[], update.current, connections, sameDevice, …` |
| 준비 상태 | 같은 `/api/status` 의 `screenRecording`, `accessibility`, `networkError`, `displays` (이 기기의 호스트를 살필 때, 11절) |
| 다른 장치 목록 | `GET /api/peers` → `[{id,name,dns,os,url,deviceType,available,viewing,…}]` (Tailscale 모드만, v2.4.0 이상) |
| LAN 모드 인증 | `GET /t/<토큰>` 이 쿠키를 심고 `/` 로 보낸다. 미인증 `/api/*` 는 `401 {"authRequired":true}` |
| LAN 모드 쿠키 | macOS·Windows 호스트는 `tr_direct`, Linux 호스트는 `tr_auth`. 수명 1년 |
| LAN 모드 토큰 | Crockford base32 6자. QR 은 대문자 `HTTP://IP:PORT/T/TOKEN` |
| mDNS | `_tailremote._tcp.local.` TXT: `name`, `os`, 그리고 `url` 또는 `scheme`+`host`+`port` |
| Viewer 경로 | `/`, `/display/<displayId>` |
| Viewer 창 제목 | `<호스트 이름> · [<모니터> · ]TailRemote` |
| shim 이 보는 DOM id | `stage`, `connection`, `authForm`, `softKeyboard`, `screen` |
| 키: Viewer 의 「Ctrl / Cmd 바꾸기」 | localStorage 의 `tailremote.swapCtrlCmd` 가 `'1'` 이면 켜짐(v2.3.0 이상). Viewer 는 시작할 때 한 번 읽고, 패널에서 바꿀 때 적는다 |
| 키: 그것이 듣는 조건 | 보는 쪽이 Mac 이면 Windows·Linux 호스트에, 그 밖이면 Mac 호스트에만 바꾼다. 터치 Viewer(`<body>` 의 `touch-mode`)와 iPhone·iPad·Android 에서는 바꾸지 않는다. 바꾸는 것은 Control·Meta 키 코드와 수식 비트 2·8 이다 |
| 키: Caps Lock 상태 | Viewer 가 `getModifierState('CapsLock')` 로 읽어 키·포인터·휠 프레임의 수식 바이트 16 에 싣는다 |
| 키: Mac 호스트 | 키 이름 `ControlLeft`, `Space` 를 알고, 수식 비트 2 를 Control 로 넣는다. 입력 소스를 스스로 바꾸지는 않는다 |
| 파일: 붙여넣기 | Viewer 가 이 컴퓨터의 붙여넣기 단축키(Mac 은 ⌘V, 그 밖은 Ctrl+V)만 막지 않고, 엔진의 `paste` 이벤트에 든 파일(`clipboardData.files`)을 올린 뒤 V 를 보낸다 |
| 파일: 끌어 놓기 | Viewer 가 `window` 의 `dragenter`·`dragover`·`drop` 으로 받는다. 연결됐고 파일일 때만 기본 동작을 막는다 |
| 이 기기의 호스트: 떠 있는지 | `127.0.0.1:17581` (macOS·Windows. Linux 호스트는 포트가 달라 다루지 않는다) |
| 이 기기의 호스트: macOS | `TailRemote.app`(`/Applications`, 다음으로 `~/Applications`), 번들 id `com.reddawn.tailremote`, 실행 파일 `Contents/MacOS/TailRemote`, XML 형식의 `Contents/Info.plist` |
| 이 기기의 호스트: Windows | `%ProgramFiles%\TailRemote\TailRemote.exe`, 레지스트리 `Software\TailRemote` 의 `InstallLocation`·`Version`, 서비스 이름 `TailRemote` |
| 이 기기의 호스트: CLI | 켜는 동사 `start`, 실패 이유 앞의 `Error:`, 관리자 승인 취소 문구 `Administrator approval was cancelled` |

원본의 다른 모든 것(시그널링, 데이터 채널, 입력 프레임, 패널 UI)은 Viewer 가 알아서 하므로 TailPilot 은 관여하지 않는다. 키와 파일도 원격으로 보내는 것은 Viewer 다. TailPilot 이 하는 일은 셋이고 모두 7절에 있다. Viewer 의 「Ctrl / Cmd 바꾸기」를 설정대로 켜 두는 것, Windows 에서 Mac 을 조종할 때 Caps Lock 과 한/영 키 대신 Control+Space 를 Viewer 에 넣는 것, 창에 끌어 놓은 파일이 Viewer 에 닿게 하는 것이다. 사용자가 누른 키 이벤트를 고쳐 쓰지 않고, 입력 프레임과 데이터 채널에 손대지 않고, 파일을 스스로 올리지 않는다.

## 5. core 크레이트 (`crates/tailpilot-core`)

UI 로 넘어가는 타입은 모두 `#[serde(rename_all = "camelCase")]` 이고 6절, 10~12절의 TypeScript 형식과 일치해야 한다.

다른 프로그램(Tailscale CLI, TailRemote 호스트, `open`, `reg.exe`, `sc.exe`, `tasklist.exe`)은 모두 크레이트 안의 실행기 하나를 거쳐 실행한다. 표준 입력은 닫고, Windows 에서는 콘솔 창이 뜨지 않게 하고, 제한 시간을 넘기면 프로세스를 끝낸다. 시스템 상태를 바꾸는 명령(`tailscale up`, `tailscale switch <id>`, 호스트 `start`)은 테스트에서 가짜 실행기로 바꿔 끼운다.

### `contract`

4절의 상수. 포트, 경로, 서비스 이름, 검증한 원본 버전(`TESTED_UPSTREAM = "v2.5.0"`), 그리고 이 기기의 호스트를 찾고 켜고, 조종받는 중인지 아는 데 쓰는 값(`contract::local_host`).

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

`DiscoveryReport::heard_from_tailscale()` 은 그 보고서가 Tailscale 의 답을 담고 있는지 알려 준다. 탐색은 Tailscale 결과를 받기 전에도 보고서를 내보내고 그때는 tailnet 칸이 비어 있다. 끝난 탐색이거나, Tailscale 이 「안 된다」고 답했거나, 이름·접미사·HTTPS 여부 가운데 하나라도 채워져 있으면 답을 들은 것이다.

### `platform`

```rust
pub enum Platform { Macos, Windows, Linux, Android, Ios }   // serde: "macos" | "windows" | "linux" | "android" | "ios"
impl Platform {
    pub const fn current() -> Self;      // 목록에 없는 운영체제는 Linux 로 본다
    pub const fn is_mobile(self) -> bool;
}
```

다른 프로그램을 실행하는 기능은 데스크톱 운영체제일 때만 쓴다. 그 분기는 컴파일 조건이 아니라 실행 중에 고르므로 모든 대상에서 같은 코드가 컴파일된다.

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

// 10절: 상태, 연결, 계정 전환, 앱 열기
pub async fn status() -> TailscaleStatus;
pub async fn connect() -> TailscaleStatus;
pub async fn switch_account(id: &str) -> Result<TailscaleStatus, TailscaleControlError>;
pub async fn open_app() -> Result<(), TailscaleControlError>;
pub enum TailscaleControlError { Unsupported, NotInstalled, InvalidAccountId, OpenFailed(String) }
pub struct AndroidVpnFacts { pub installed: bool, pub vpn_active: bool, pub vpn_looks_like_tailscale: bool }
pub fn android_status(facts: AndroidVpnFacts) -> TailscaleStatus;
pub fn download_url(platform: Platform) -> &'static str;

// 주기적인 읽기의 문지기 (10절의 「Windows 에서 트레이 앱이 꺼져 있을 때」)
pub struct PollGate { /* 앱에 하나만 둔다 */ }
impl PollGate {
    pub fn new(platform: Platform) -> Self;      // Windows 가 아니면 아무것도 줄이지 않는다
    pub fn reset(&self);                         // 연결, 계정 전환, 앱 열기가 끝난 뒤에 부른다
    pub async fn status(&self) -> TailscaleStatus;
    pub async fn snapshot(&self) -> Result<TailnetSnapshot, TailscaleError>;
}
pub trait PollSource { /* 문지기가 쓰는 입출력. 테스트는 가짜를 쓴다 */ }
pub enum PollDecision { ReadCli, ServeLast }
pub fn poll_decision(tray_running: Option<bool>, backend_running: bool, since_cli_read: Option<Duration>) -> PollDecision;
pub fn tray_closed_status(last: Option<TailscaleStatus>) -> TailscaleStatus;
pub const TRAY_CLOSED_READ_INTERVAL: Duration;   // 60초
```

- 원본과 같은 방식으로 Tailscale CLI 의 `status --json` 을 실행한다. LocalAPI 는 쓰지 않는다.
- CLI 위치: macOS 는 `/Applications/Tailscale.app/Contents/MacOS/Tailscale`, `/Applications/Tailscale.localized/Tailscale.app/Contents/MacOS/Tailscale`, `/opt/homebrew/bin/tailscale`, `/usr/local/bin/tailscale`. Windows 는 `%ProgramFiles%\Tailscale\tailscale.exe`. Linux 는 `/usr/bin/tailscale`, `/usr/local/bin/tailscale`. 목록에 없으면 `PATH` 의 `tailscale`(절대 경로인 폴더만 본다).
- 실행 환경: `TAILSCALE_BE_CLI=1`, `TERM=dumb`, 표준 입력은 닫는다. Windows 에서는 콘솔 창이 뜨지 않게 한다. 제한 시간 8초, 출력 4 MiB 까지.
- 해석은 너그럽게 한다. 모든 필드는 없을 수 있고, 필수 필드(`DNSName`)가 없는 노드만 버린다. `BackendState` 가 `Running` 이 아니면 `NotRunning(state)`. 피어의 `HostName` 은 그 기기가 스스로 정한 이름이므로 호스트가 알려 준 이름과 같은 규칙으로 다듬는다(아래 `text`).
- Android 와 iOS 에서는 `snapshot()` 이 바로 `Unsupported` 를, `status()`·`connect()` 는 아무 능력도 없는 `unknown` 상태를 돌려준다. Android 의 실제 상태는 셸이 Kotlin 플러그인에서 얻은 값으로 `android_status` 를 불러 만든다.

### `probe`

```rust
pub enum ProbeOutcome {
    Host { name: String, device_type: Option<String>, viewing: bool, latency_ms: u32 },
    NeedsPairing { latency_ms: u32 },            // 401 + authRequired:true
    NotTailRemote,                               // 응답은 왔지만 TailRemote 가 아님
    Unreachable,                                 // 연결 실패·시간 초과
}
pub enum Preflight {                             // 연결 전 확인의 결과
    Ready,                                       // TailRemote 호스트가 답했다. 인증이 필요한 호스트도 여기에 든다
    NotTailRemote,                               // 응답은 왔지만 TailRemote 가 아님
    Unreachable(UnreachableCause),               // 닿지 못함
}
pub enum UnreachableCause { NameNotFound, NoAnswer, Other }
pub struct Prober { /* reqwest::Client */ }
impl Prober {
    pub fn new(user_agent: &str) -> Result<Self, ProbeError>;
    pub async fn probe(&self, addr: &HostAddress) -> ProbeOutcome;
    pub async fn preflight(&self, addr: &HostAddress) -> Preflight;
    pub async fn details(&self, addr: &HostAddress) -> Result<HostDetails, ProbeError>;
    pub async fn peers(&self, addr: &HostAddress) -> Result<Vec<PeerRow>, ProbeError>;
}
```

- 시스템 프록시를 쓰지 않는다(`no_proxy`). 리다이렉트를 따라가지 않는다. 쿠키를 보내지 않는다.
- `probe`: 연결 1.5초, 전체 2.5초. `details`: 전체 4초. `peers`: 전체 20초(호스트가 자기 피어를 직접 프로브하므로 오래 걸린다).
- `preflight`(연결 전 확인): 셸이 장치를 열기 전에 부른다(7절의 「연결하는 차례」). `probe` 와 같은 요청(`GET /api/device`)을 같은 연결 풀로 보내고, 시도 한 번의 제한 시간도 같다(연결 1.5초, 전체 2.5초). `Host` 와 `NeedsPairing` 은 `Ready` 다. 접속 코드는 호스트의 페이지가 받는다. 어느 `await` 에서 버려도 되고, 셸은 버리는 것으로 확인을 그만둔다.
  - **다시 묻는 경우.** 셋이다. 연결 단계에서 시간이 지났으면 호스트 종류마다 정해 둔 횟수까지 연결을 시도한다. tailnet 호스트는 2번(답이 없으면 3.0초 뒤에 그만둔다), 직접(LAN) 호스트는 5번(7.5초)이다. 직접 호스트를 더 기다리는 것은 잠들어 있다가 연결 요청에 깨어나 7초쯤 뒤에야 답하는 호스트 때문이다. 연결은 됐는데 응답이 제때 끝나지 않았으면 한 번 더 묻는다. 요청을 보낸 연결이 답 없이 끊겼거나 답이 HTTP 가 아니면 새 연결로 한 번 더 묻는다. 조회기는 연결을 붙잡아 두고 다시 쓰는데, 호스트가 그 연결을 닫는 바로 그때 요청이 나가면 멀쩡한 호스트도 답 없이 끊기기 때문이다.
  - **그 자리에서 끝나는 것.** HTTP 응답(어떤 것이든), 거절된 연결, 풀리지 않는 이름, 맺지 못한 TLS. 다시 해도 같다. 정해 둔 크기(256 KiB)를 넘는 본문은 `NotTailRemote` 다.
  - **전체 상한.** 확인 한 번에 쓰는 시간은 tailnet 5.5초, 직접 10초까지다. 넘으면 `Unreachable(NoAnswer)` 다.
  - **닿지 못한 까닭.** 시간 초과는 `NoAnswer` 다. 연결하지 못했으면(거절됐다, 이름을 풀지 못했다) 그 이름을 운영체제에 한 번 물어본다(`ToSocketAddrs`. 막히는 호출이라 따로 돌리고 1초까지만 기다린다). 주소가 없으면 `NameNotFound`, 주소가 있거나 1초 안에 알아내지 못했으면 `NoAnswer` 다. IP 주소로 적힌 호스트는 물어볼 이름이 없으므로 `NoAnswer` 다. TLS 를 맺지 못했거나, 한 번 더 물어도 연결이 답 없이 끊기거나 답이 HTTP 가 아니면 `Other` 다.
  - TLS 실패는 reqwest 의 오류 안에 싸인 `io::Error` 를 들여다보고 가린다. 라이브러리가 싸는 방식을 바꾸면 테스트(`https://` 주소를 평문 HTTP 가짜 호스트에 붙인다)가 실패해서 알려 준다. 실제 인증서 문제(만료, 없음)로는 해 보지 않았다.
  - 기록에는 결과의 종류와 걸린 시간(ms)만 남긴다. 주소와 이름은 남기지 않는다.
- 호스트 JSON 은 너그럽게 해석한다. `service`, `name` 말고는 전부 없을 수 있다. 빈 문자열과 `null` 을 같게 본다.
- 호스트가 알려 준 표시용 글(장치와 모니터의 이름, `platform`, `update.current`, `/api/peers` 줄의 `name`·`os`·`networkPath`·`lastSeen`)은 `text::clean_display_text` 로 다듬고 100자까지만 남긴다(아래 `text`). 다듬고 나서 남는 글자가 없으면 그 값이 없는 것과 똑같이 다룬다. 같은 네트워크 검색을 켜면 사용자가 고르지 않은 장치도 프로브하게 되고, 이 글이 탐색 이벤트와 `hosts.json`, 확인 창의 문장에 그대로 들어가기 때문이다. 모니터의 `id` 는 Viewer 경로를 만드는 값이라 받은 그대로 두고, 이름이 없어 대신 보일 때만 다듬는다.
- 크레이트 안에서만 쓰는 읽기가 하나 더 있다. `/api/status` 에서 준비 상태 값(`platform`, `update.current`, `screenRecording`, `accessibility`, `displays` 의 개수, `networkError`)만 꺼내며, 이 기기의 호스트를 살필 때 쓴다(11절). 응답에 없는 값으로는 아무것도 단정하지 않는다. 글로 된 값은 위와 같이 다듬고, `networkError` 는 300자까지 남긴다.

### `mdns`

```rust
pub struct MdnsHost { pub name: Option<String>, pub os: Option<String>, pub address: HostAddress }
pub async fn browse(duration: Duration) -> Result<Vec<MdnsHost>, MdnsError>;
```

`_tailremote._tcp.local.` 을 지정한 시간 동안 찾는다. TXT 의 `url` 이 있으면 그것을, 없으면 `scheme`+`host`+`port` 를 주소로 쓴다. TXT 의 `name` 은 호스트가 알려 준 이름과 같은 규칙으로 다듬는다(아래 `text`). 이 기기가 광고한 서비스는 결과에서 뺀다. Android 에서는 `browse` 가 `Unsupported` 를 돌려준다.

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
pub fn read_hosts(path: &Path) -> Result<Vec<SavedHost>, StoreError>;   // 읽기만 한다
```

- `hosts.json` 한 파일. 쓰기는 임시 파일에 쓴 뒤 이름을 바꾸는 방식으로 한다. 형식에 `version` 필드를 둔다. 깨진 파일은 `.bak` 으로 옮기고 빈 목록으로 시작한다. 일부 항목만 읽지 못하면 나머지는 살리고 원본을 `.bak` 으로 복사해 둔다.
- `read_hosts` 는 `Store::load` 가 돌려줄 것과 같은 목록을 돌려주되 파일을 만들지도, 옮기지도, 복사하지도 않는다. 파일이 없거나 깨졌으면 빈 목록이다. 목록을 고쳐 쓰지 않는 쪽이 쓴다. 지금은 Android 의 홈 화면 위젯이 앱 없이 장치를 다시 확인할 때뿐이다(8절). 뒷정리(`.bak`)는 앱이 다음에 켜질 때 `load` 가 한다.
- 토큰은 저장하지 않는다. LAN 모드 인증은 호스트가 WebView 에 심는 1년짜리 쿠키가 기억한다.

### `discovery`

```rust
pub struct DiscoveryOptions { pub use_tailscale: bool, pub use_mdns: bool, pub mdns_duration: Duration, pub concurrency: usize }
pub async fn discover(
    saved: &[SavedHost], options: &DiscoveryOptions, prober: &Prober,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport;
// 같은 탐색이되 Tailscale 상태를 문지기를 거쳐 읽는다. 앱은 이쪽을 쓴다.
pub async fn discover_with_gate(
    saved: &[SavedHost], options: &DiscoveryOptions, prober: &Prober, gate: &PollGate,
    on_update: &(dyn Fn(&DiscoveryReport) + Send + Sync),
) -> DiscoveryReport;
// 진행 중인 보고서와 마지막으로 끝난 보고서에서 「지금 아는 것」을 찾는다(6절).
pub fn known_device<'a>(latest: Option<&'a DiscoveryReport>, finished: Option<&'a DiscoveryReport>, origin: &str) -> Option<&'a Device>;
pub fn known_suffix<'a>(latest: Option<&'a DiscoveryReport>, finished: Option<&'a DiscoveryReport>) -> Option<&'a str>;
```

순서:

1. 저장된 호스트를 `probing` 상태로 먼저 내보낸다.
2. Tailscale 스냅숏에서 후보를 만든다. OS 가 `macos`/`windows`/`linux`(대소문자 무시)인 피어만, 자기 자신·만료 노드·`mullvad.ts.net` 은 뺀다. 주소는 `https://<DNSName>:7443`. 온라인 피어는 프로브하고, 오프라인 피어는 저장된 호스트일 때만 `offline` 으로 남긴다.
3. mDNS 후보를 더한다(`use_mdns` 가 켜져 있을 때만). 같은 네트워크의 누구나 광고를 낼 수 있으므로 앞에서부터 128개까지만 받는다.
4. 후보를 동시 16개로 프로브하면서 결과가 나올 때마다 `on_update` 를 부른다.
5. Tailscale 스냅숏을 얻지 못했을 때(지원하지 않는 플랫폼, 설치 안 됨, 꺼져 있음, 오류)는 저장된 Tailscale 모드 호스트 중 온라인인 하나에 `GET /api/peers` 를 보내 나머지 장치를 얻고 같은 방식으로 프로브한다. 옛 버전 호스트는 이 경로가 없으므로 실패하면 다음 호스트에 묻되 3대까지만 묻는다. 한 호스트에서 256줄까지만 받는다.
6. TailRemote 가 아닌 피어는 저장된 호스트가 아니면 목록에서 뺀다.
7. Tailscale 스냅숏을 얻었고 Tailscale 모드 장치가 하나라도 온라인이면, 프로브가 모두 끝난 뒤 스냅숏을 한 번 더 읽어 경로(직접·중계)를 갱신한다. 프로브가 오간 뒤에야 직접 연결이 잡히기 때문이다.
8. 정렬: `online`, `needsPairing`, `probing`, `offline` 순, 그 안에서는 이름순.

후보 만들기, 병합, 정렬, 진행 상태는 네트워크 없이 테스트할 수 있는 순수 함수로 둔다.

### `local_host`

```rust
pub struct LocalHost { /* 하나를 만들어 계속 쓴다. 진행 중인 「시작」을 기억한다 */ }
impl LocalHost {
    pub fn new(user_agent: &str) -> Result<Self, ProbeError>;
    pub async fn status(&self, prober: &Prober, self_dns_name: Option<&str>) -> LocalHostStatus;
    pub async fn start(&self, prober: &Prober, self_dns_name: Option<&str>) -> LocalHostStatus;
    pub async fn open_window(&self) -> Result<(), LocalHostError>;
}
pub enum LocalHostError { Unsupported, NotInstalled, OpenFailed(String) }
pub const ADMIN_APPROVAL_CANCELLED: &str = "Administrator approval was cancelled.";
```

규칙은 11절에 있다. `self_dns_name` 은 Tailscale 이 알려 준 이 기기의 MagicDNS 전체 이름이다. 이 이름이 없으면 떠 있는지만 알 수 있고, 그때 돌려주는 `LocalHostStatus` 는 `readiness_checked`(JSON 의 `readinessChecked`)가 거짓이다.

### `setup`

```rust
pub enum ViewerWindowMode { Fullscreen, Maximized, Window }   // JSON 으로는 "fullscreen" | "maximized" | "window"
impl ViewerWindowMode {
    pub const fn default_for(platform: Platform) -> Self;   // 고른 적이 없을 때의 값. 데스크톱은 Maximized, 모바일은 Window(쓰이지 않는다)
}
pub struct AppSettings {                                     // 고르지 않은 칸은 기본값으로 채워져 있다
    pub onboarding_seen_version: u32,
    pub lan_discovery: LanDiscovery,
    pub viewer_window: ViewerWindowMode,
    pub picture_in_picture: bool,                            // 끄기 전까지 true
    pub swap_ctrl_cmd: bool,                                 // 끄기 전까지 true
    pub input_source_key: bool,                              // 끄기 전까지 true
}
impl AppSettings {
    pub fn defaults_for(platform: Platform) -> Self;         // Default 는 이 빌드가 도는 플랫폼의 값이다
}
pub struct SettingsStore { /* 경로 + 플랫폼 + 파일에 적는 값 */ }
impl SettingsStore {
    pub fn load(path: PathBuf) -> Result<Self, StoreError>;   // 파일이 없으면 기본값, 깨진 파일은 .bak 으로 옮긴다
    pub fn load_or_default(path: PathBuf) -> Self;            // 읽지 못해도 기본값으로 시작한다. 앱을 켤 때 쓴다
    pub fn settings(&self) -> AppSettings;
    pub fn set_lan_discovery(&mut self, mode: LanDiscovery) -> Result<(), StoreError>;
    pub fn set_viewer_window(&mut self, mode: ViewerWindowMode) -> Result<(), StoreError>;
    pub fn set_picture_in_picture(&mut self, enabled: bool) -> Result<(), StoreError>;
    pub fn set_swap_ctrl_cmd(&mut self, enabled: bool) -> Result<(), StoreError>;
    pub fn set_input_source_key(&mut self, enabled: bool) -> Result<(), StoreError>;
    pub fn mark_onboarding_seen(&mut self) -> Result<(), StoreError>;
}
pub struct SetupInputs<'a> { /* 플랫폼, 설정값, Tailscale 상태, 마지막으로 끝난 탐색의 mDNS 결과 */ }
pub fn build_setup_status(inputs: &SetupInputs<'_>) -> SetupStatus;
pub const ONBOARDING_VERSION: u32;   // 안내할 내용이 달라져 다시 보여 줘야 하면 올린다
```

규칙은 12절에 있다. OS 설정 화면을 여는 주소는 core 가 아니라 셸이 가진다.

### `text`

```rust
pub const MAX_HOST_TEXT_CHARS: usize = 100;
pub fn clean_display_text(raw: &str, max_chars: usize) -> Option<String>;
```

다른 기기가 정한 표시용 글을 받아들이는 자리마다 거치는 함수 하나다. `probe`(호스트 응답), `mdns`(TXT 의 `name`), `tailscale`(피어의 `HostName`)이 100자 한도로 쓰고, 셸이 Viewer 페이지의 제목과 shim 이 보고한 글에 쓴다(7절).

- 제어 문자(C0, C1: U+0000~001F, U+007F~009F)를 뺀다. 줄바꿈과 탭처럼 공백 구실을 하는 것은 공백으로 본다.
- 글의 방향을 바꾸는 문자(U+061C, U+200E, U+200F, U+202A~202E, U+2066~2069)와 폭 없는 공백(U+200B, U+FEFF)을 뺀다.
- 연결자(U+200D)와 비연결자(U+200C)는 두 글자 사이에 바로 끼어 있을 때만 하나 남긴다. 가족·직업 이모지를 잇고 페르시아어 같은 글의 맞춤법에 쓰이기 때문이다. 맨 앞, 맨 끝, 공백 옆, 겹친 것은 뺀다.
- 이어진 공백을 빈칸 하나로 줄이고 앞뒤 공백을 지운다.
- `max_chars` 글자까지만 남기고, 잘린 끝에 빈칸이나 연결자를 남기지 않는다. 글자는 코드 포인트로 세므로 이어 붙인 이모지나 결합 문자의 가운데에서 잘릴 수 있다.
- 보이는 글자가 남지 않으면 `None` 이다. 부르는 쪽은 그 값이 없을 때와 똑같이 다룬다. 혼자서는 보이지 않는 문자(유니코드의 Default_Ignorable_Code_Point 와 점자 빈칸 U+2800. 예: 한글 채움 문자 U+3164, 낱말 잇기 U+2060)만 남은 글도 여기에 든다.
- 위 목록에 없는 보이지 않는 문자는 보이는 글자와 섞여 있으면 그대로 남는다(이모지의 그림 모양 선택 U+FE0F 처럼 쓸모가 있는 것이 많다).

사용자가 직접 붙이는 별칭에는 쓰지 않는다. 별칭은 사용자가 이 앱에 직접 입력한 글이라 앞뒤 공백을 지우고 길이만 줄인다.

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
type FailureReason = 'tailscaleOff' | 'nameNotFound' | 'noAnswer' | 'notTailRemote' | 'pageFailed';
interface ViewerState {
  id: string;                    // Device.id
  phase: ViewerPhase;
  title: string | null;
  codec: string | null;          // 'H265' | 'H264'
  width: number | null; height: number | null; fps: number | null;
  reason?: FailureReason | null; // 연결하지 못한 까닭. 창 없는 실패 기록에만 실리고 그 밖에는 null
}

interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  mobile: boolean;
  testedUpstream: string;        // "v2.5.0"
}

interface CommandError {
  code: 'invalidAddress' | 'invalidToken' | 'unreachable' | 'notTailRemote' | 'notFound' | 'internal' | 'withheld';
  message: string;
}
```

명령(`invoke`). 인자는 camelCase 객체다. 실패하면 `CommandError` 로 거절한다. 10~12절의 명령 17개도 같은 방식이고, 모두 `main` 창의 앱 자체 출처에만 허용한다.

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `app_info` | — | `AppInfo` | |
| `get_devices` | — | `DiscoveryReport \| null` | 마지막 결과. 첫 화면을 바로 그리는 데 쓴다 |
| `refresh_devices` | — | `DiscoveryReport` | 탐색을 돌린다. 진행 중이면 같은 결과를 기다린다 |
| `add_host` | `{ input: string, alias?: string }` | `Device` | 주소를 해석하고 프로브한 뒤 저장한다. 입력에 토큰이 있으면 그 장치를 다음에 열 때 쓴다(아래 「토큰」) |
| `remove_host` | `{ id }` | `void` | 저장된 장치가 아니면 `notFound` |
| `rename_host` | `{ id, alias: string \| null }` | `void` | 아직 저장되지 않은 장치는 이때 저장된다 |
| `host_details` | `{ id }` | `HostDetails` | 모니터 목록, 버전. 쿠키가 필요한 LAN 모드 호스트는 `notFound` |
| `open_viewer` | `{ id, displayId?: string }` | `void` | 첫 화면이 아는 장치만 연다. 그 장치(모니터를 골랐으면 그 모니터)의 창이 이미 있고 쓸 토큰이 없으면 그 창을 앞으로 가져올 뿐이다(아직 숨어 있는 창은 그대로 둔다. Android 는 `main` 이 이미 그 장치로 가 있으면 아무것도 하지 않는다). 그 밖에는 호스트가 답하는지 먼저 확인하고, 답할 때만 창을 만들거나 `main` 을 보낸다(7절의 「연결하는 차례」). 열기가 시작됐거나 실패 기록을 남기고 끝났으면 답한다. 호스트에 닿지 못한 것은 거절하지 않고 `ViewerState` 의 `failed` 와 `reason` 으로 알린다(아래 「Viewer 상태」, 「열기의 답」). 데스크톱에서 새로 만든 창은 숨긴 채로 시작하고, 그 페이지가 처음 보고하면 설정(12절 `viewerWindow`)에 따라 전체 화면이나 창으로 화면에 나온다(7절). Android 에서 셸이 목록 화면을 다시 부르는 짧은 동안에는 `withheld` 로 거절한다(7절의 열기 감시) |
| `close_viewer` | `{ id }` | `void` | 어느 플랫폼에서든 먼저 그 장치의 확인 중인 열기를 그만두고 실패 기록을 지운다. 그다음 데스크톱은 그 장치의 창을 모두 닫고(아직 숨어 있는 창 포함. 7절), Android 는 `main` 이 그 장치로 가 있을 때(가는 중 포함)만 목록 화면을 다시 부른다. 그러고 나서 그 장치에 남은 것이 없으면 `closed` 를 알린다(아래 「Viewer 상태」). 창이 남아 있으면 여기서는 알리지 않는다. 데스크톱의 창은 닫히면서 스스로 알리고, Android 는 다시 뜬 목록 화면이 읽는다. 그 장치의 페이지가 아직 보고하지 않은 열기가 꺼내 쓴 토큰은 되돌려 둔다(아래 「토큰」) |
| `list_viewers` | — | `ViewerState[]` | 장치마다 대표 상태 하나. 창이 없는 확인 중인 열기(`opening`)와 실패 기록(`reason` 이 있는 `failed`)도 실린다(아래 「Viewer 상태」). 실패 기록은 남긴 차례대로 맨 뒤에 오고, 가장 나중에 남긴 것이 마지막이다. 첫 화면이 마지막 것을 알림에 띄우기 때문이다(7절의 「연결하지 못했을 때의 알림」). 그 앞에는 나머지 장치가 id 순서로 온다. 데스크톱에서는 페이지가 답하지 않는 창도 `failed` 로 친다(7절의 페이지 감시) |
| `open_external` | `{ url }` | `void` | 도움말 링크를 기본 브라우저로 연다. `https` 주소만 받는다 |

이벤트(`listen`). `main` 창에만 보낸다.

| 이벤트 | 내용 | 시점 |
| --- | --- | --- |
| `discovery://update` | `DiscoveryReport` | 탐색 중 결과가 바뀔 때마다 |
| `viewer://state` | `ViewerState` | 장치의 Viewer 상태가 바뀔 때마다. 창이 없는 확인 중인 열기와 실패 기록도 알린다 |

동작 규칙:

- **탐색.** 한 번에 하나만 돈다. 첫 화면은 창이 보이는 동안 10초마다, 그리고 창이 다시 앞에 왔을 때 `refresh_devices` 를 부른다. 같은 네트워크 검색(mDNS)은 데스크톱에서 `lanDiscovery` 가 `on` 일 때만 켠다(12절). Tailscale 은 10절의 문지기를 거쳐 읽는다.
- **아는 장치.** `open_viewer`, `rename_host`, 연결됐을 때의 저장은 장치를 가장 최근 보고서에서 찾고, 그 탐색이 아직 도는 중일 때만 마지막으로 끝난 탐색의 보고서에서도 찾는다. 탐색은 시작하자마자 저장된 호스트만 담은 보고서를 내보내므로, 그 사이에 방금까지 보이던 장치를 모른다고 답하지 않기 위해서다. 끝난 탐색에 없는 장치는 사라진 것이고 `notFound` 다. `add_host` 가 쓰는 MagicDNS 접미사도 같은 방식으로 얻되, 도는 탐색이 Tailscale 의 답을 이미 들었으면(꺼져 있다는 답 포함) 예전 값을 쓰지 않는다. 탐색이 도는 동안의 고침(삭제, 이름 바꾸기, 추가)은 끝난 보고서에도 같이 반영한다.
- **저장되는 때.** `add_host` 는 프로브가 TailRemote 호스트(또는 인증이 필요한 LAN 모드 호스트)임을 확인하면 바로 저장한다. 응답이 없으면 `unreachable`, TailRemote 가 아니면 `notTailRemote` 로 거절하고 저장하지 않는다. 탐색으로 찾은 장치는 Viewer 가 처음 `connected` 를 보고했을 때 저장된다. 연결하지 못한 장치는 저장하지 않는다. 이미 저장된 장치를 `add_host` 로 다시 넣을 때 호스트가 이름을 비워 알려 오면(보이는 글자가 없는 이름 포함) 전에 알던 이름을 그대로 둔다.
- **토큰.** 주소와 함께 입력된 LAN 모드 토큰은 메모리에만 두고 디스크에 쓰지 않는다. 그 장치를 다음에 열 때 쓴다. 첫 화면의 「연결」이든 첫 화면 밖의 바로 연결(15절)이든 같다.
  - 셸은 호스트가 연결 전 확인에 답한 뒤에야 토큰을 꺼낸다. 닿지 못한 호스트에는 쓰지 않는다.
  - 그 장치의 페이지가 보낸 보고(`viewer_report`)를 처음 받아들이면 다 쓴 것으로 치고 버린다. 문서가 시작될 때의 이른 보고(7절의 「첫 보고」)도 같다. 문서가 시작됐으면 호스트는 토큰이 든 주소에 이미 답했다.
  - 그 전에 열기가 끝나면 되돌려 두어 다음 연결에 다시 쓴다. 호스트의 페이지가 뜨지 못했을 때, 사용자가 닫거나 그만뒀을 때(「연결 끊기」, Android 가림 화면의 「취소」와 뒤로 가기), Android 에서 다른 장치의 열기에 밀려났을 때, 데스크톱에서 아직 숨어 있는 창이 있어 토큰 주소로 보내지 않았을 때다. 되돌려 두지 않으면 「다시 시도」에서 호스트가 접속 코드를 또 묻는다.
  - 데스크톱에서 창 하나가 실패하거나 닫혔는데 그 장치에 다른 창이 남아 있으면(숨어 있는 창 포함) 그때는 되돌리지 않는다. 그 토큰으로 페이지를 부르는 중인 것이 남은 창일 수 있다. 마지막 창이 호스트의 문서를 보지 못하고 끝날 때 되돌린다. 「연결 끊기」는 그 장치의 창을 모두 닫으므로 기다리지 않고 되돌린다.
  - 되돌릴 때 그사이 사용자가 새 토큰을 넣어 두었으면 새 것을 남긴다. `remove_host` 와, 토큰 없이 다시 한 `add_host` 는 그 장치의 토큰을 모두 지운다.
  - 같은 토큰을 다시 보내도 되는 까닭: 원본 v2.5.0 의 macOS 호스트는 `/t/<토큰>` 의 값을 자기의 고정된 토큰과 견줄 뿐 한 번 쓰고 버리지 않는다(`ServerDirectAuth.swift` 에서 읽었다. v2.4.0 과 같은 파일이다. Windows·Linux 호스트의 것은 읽지 않았다).
- **LAN 모드 장치의 상태.** LAN 모드 호스트는 쿠키 없는 프로브에 늘 「인증 필요」로 답한다. 이 앱으로 연결에 성공한 적이 있는(`last_connected_at`) 장치는 WebView 에 쿠키가 남아 있으므로 `online` 으로 보여 준다. 쿠키가 만료됐거나 호스트가 코드를 바꿨으면 Viewer 가 스스로 코드를 다시 묻는다.
- **Viewer 상태.** `ViewerState` 는 장치마다 하나이고, 창이 없어도 생긴다. 셸이 호스트를 확인하는 동안의 기록(확인 중인 열기)과 연결하지 못한 뒤에 남는 실패 기록이 그렇다. 두 기록은 장치마다 하나씩이다.
  - 장치에 창과 기록이 같이 있으면 가장 앞선 단계 하나가 그 장치의 상태로 나간다(`connected`, `connecting`, `auth`, `opening`, `failed` 순). 단계가 같으면 기록이 아니라 창의 상태를 보인다. 실패한 창이 아직 떠 있으면 첫 화면이 그 창을 앞으로 가져오게 해야 하기 때문이다.
  - `opening` 은 셸이 호스트가 답하는지 확인하고 있거나, 호스트의 페이지가 보이지 않는 곳에서 뜨고 있다는 뜻이다. 호스트의 페이지는 아직 사용자에게 보이지 않는다. 데스크톱에서 숨긴 채로 만든 창이 그 페이지의 첫 보고를 기다리는 동안이 뒤의 경우다(7절).
  - `reason` 이 있는 `failed` 는 창 없는 실패 기록이다. 연결하지 못했고 그 장치에 남은 창이 없다. 첫 화면은 `reason` 에 맞춰 까닭과 할 일을 자기 문구로 알린다.
  - `reason` 이 없는 `failed` 는 아직 떠 있는 데스크톱 창이 실패 상태라는 뜻이다. 전과 같다(7절의 페이지 감시).
  - `opening` 뒤에는 다음 셋 가운데 꼭 하나가 온다. 열린 창의 상태(Android 는 `main` 에 뜬 호스트 페이지의 상태), `reason` 이 있는 `failed`, `closed`. `opening` 인 채로 남는 열기는 없다.
  - Android 에서 호스트가 확인에 답해 `main` 을 보낸 뒤의 상태는 목록 화면에 알리지 않는다(아래 「Android 의 이벤트」). `opening` 을 본 그 목록 화면은 호스트의 문서에 자리를 내주거나 다시 불려서 사라지고, 새로 뜬 목록 화면이 `list_viewers` 로 읽는다.
  - 셸은 상태를 알린 뒤에 기록을 다시 보고, 그사이 달라졌으면 지금 상태를 이어서 알린다. 기록을 바꾸는 일과 알리는 일이 한 잠금 안에 있지 않아서, 닫기나 새 열기가 그 틈에 끼어들면 낡은 상태가 마지막 알림이 될 수 있기 때문이다. 연결의 길목(`connect.rs`)은 한 번 다시 보고, 데스크톱의 창 쪽(창이 생겼다, 제목이 바뀌었다, 닫혔다, 실패했다, 답하지 않는다)은 방금 알린 것이 지금 상태일 때까지 되풀이한다. 그래서 같은 상태가 두 번 올 수 있다. 첫 화면은 몇 번을 받아도 같게 다룬다.
  - `reason` 의 값은 다섯이다. `tailscaleOff` 는 tailnet 장치인데 Tailscale 이 연결돼 있지 않은 것, `nameNotFound` 는 tailnet 장치의 이름으로 주소를 찾지 못한 것, `noAnswer` 는 장치가 응답하지 않는 것, `notTailRemote` 는 응답은 왔지만 TailRemote 가 아닌 것, `pageFailed` 는 그 밖의 까닭으로 호스트의 페이지를 불러오지 못한 것이다. 셸이 어느 것을 고르는지는 7절의 「연결하는 차례」에 있다.
  - `reason` 은 실패 기록에만 실린다. 그 밖의 상태에서는 셸이 빠뜨리지 않고 `null` 로 보낸다.
- **열기의 답.** `open_viewer` 는 열기가 시작됐을 때, 또는 실패 기록을 남기고 끝났을 때 답한다. 호스트에 닿지 못한 것은 오류가 아니라 상태로 알리므로 거절하지 않는다. 거절하는 코드는 `notFound`, `internal`, `withheld` 셋뿐이다. `unreachable` 과 `notTailRemote` 는 `open_viewer` 에서 쓰지 않는다.
  - 더 할 일이 없을 때도 거절하지 않고 답한다. 그 창이 이미 있을 때, 그 장치를 이미 확인하는 중일 때(같은 장치를 두 번 확인하지 않는다), 확인하는 사이에 사용자가 그만뒀을 때다.
  - 호스트가 답하지 않으면 답이 그만큼 늦다. 길게는 tailnet 장치 6.5초(확인의 상한 5.5초와 까닭을 고르려는 Tailscale 읽기 1초), 직접 장치 10초다(5절 `probe`, 7절의 「연결하는 차례」). 그동안의 진행은 `viewer://state` 의 `opening` 이 알린다.
- **Android 의 이벤트.** `main` WebView 를 호스트로 보내려고 등록한 때부터 목록 화면이 다시 뜨기 시작할 때까지는 두 이벤트를 보내지 않는다. 등록은 호스트가 연결 전 확인에 답한 뒤, 가림 화면을 올리기 바로 앞에 한다(7절의 「열기」). 호스트의 페이지가 아직 뜨지 않은 동안도 포함한다. Tauri 는 이벤트를 그 WebView 의 지금 문서에 스크립트로 넣으므로, 보내면 장치 목록이 호스트가 내려준 페이지에 들어간다. 셸이 호스트를 확인하는 동안에는 `main` 이 아직 목록 화면이므로 두 이벤트가 그대로 간다. 확인 중이라는 `opening` 과 닿지 못했다는 `failed` 가 그때 목록 화면에 닿는다. 목록 화면은 돌아와서 다시 뜰 때 `get_devices`, `list_viewers` 로 읽는다.
- **Android 의 명령 답.** Tauri 는 Android 에서 명령의 답도 같은 길로 지금 문서에 넣는다. 그래서 `get_devices`, `refresh_devices`, `add_host`, `host_details` 는 같은 동안에 끝나면 결과도 오류 내용도 싣지 않고 `withheld`(「화면이 바뀌어 결과를 전달하지 않습니다」)로 거절한다. 오래 걸리는 탐색이 도는 사이에 장치를 열었을 때 장치 목록이 호스트의 페이지로 들어가지 않게 하려는 것이다. `open_viewer` 는 거절할 때만 그렇게 바꾼다. 거절의 글에는 주소가 실릴 수 있고, 호스트를 확인하는 몇 초 사이에 `main` 이 다른 장치의 페이지로 넘어갔을 수 있다. 성공한 답은 그대로 보낸다. 실린 것이 없고, 열기가 시작되면 늘 호스트의 페이지가 뜨므로 그것까지 거절로 바꾸면 잘 열린 연결이 실패로 보인다. `list_viewers` 와 `close_viewer` 의 답은 막지 않는다. `list_viewers` 의 답에는 다른 장치의 주소와 이름이 실릴 수 있는데(확인 중인 열기, 실패 기록), 첫 화면은 이 명령을 뜰 때 한 번만 부른다. `withheld` 는 무엇이 잘못됐다는 뜻이 아니라서 첫 화면은 이 코드를 오류로 보이지 않고 셸의 문구도 쓰지 않는다. 탐색처럼 뒤에서 도는 호출은 조용히 버리고, 사용자가 시킨 일(장치 추가와 모니터 고르기의 대화상자, 「연결」의 알림)만 화면 언어의 일반 안내를 보인다. 탐색 결과는 셸에 그대로 남아 목록 화면이 돌아왔을 때 읽힌다. 막힌 상태는 목록 화면이 다시 뜰 때 풀린다. 호스트의 문서가 끝내 뜨지 않으면 셸이 늦어도 20초 뒤에 목록 화면을 다시 불러서 푼다(7절의 열기 감시). 데스크톱에서는 `main` 창이 목록 화면만 띄우므로 해당하지 않는다.
- **Android 의 가림 화면.** Android 는 `main` WebView 를 호스트로 보내기 바로 앞부터, 다 읽은 호스트의 문서가 처음 보고하거나 목록 화면이 다시 다 뜰 때까지 `main` 을 네이티브 화면으로 가린다(7절의 「가림 화면」). 호스트를 확인하는 동안에는 가리지 않는다. 그때는 목록 화면이 그대로 보인다. 첫 화면이 아니라 셸(Rust)과 Kotlin 플러그인 사이의 일이지만, 두 쪽이 같은 이름을 써야 하므로 여기에 적는다.
  - 플러그인 명령은 `setOpenCover` 다. `{ shown: boolean, name: string | null }` 을 받고 돌려주는 값은 없다. `name` 은 가림 화면에 보일 장치 이름이고, 내릴 때는 `null` 이다. 올리는 요청은 가림 화면이 화면에 붙은 뒤에, 내리는 요청은 가림 화면이 실제로 사라진 뒤에(길어야 1초) 답한다. 화면(액티비티)이 없거나 `shown` 을 읽을 수 없으면 거절한다.
  - 가림 화면에서 사용자가 연결을 그만두면(「취소」, 뒤로 가기) 화면 쪽이 셸에 `{ "type": "openCancelled" }` 를 알린다. 작은 창 닫힘(`pipClosed`)과 같은 통로다(8절의 플러그인). 가림 화면이 25초 넘게 올라와 있으면 화면 쪽이 스스로도 한 번 보낸다. 그래서 한 열기에 두 번 올 수 있고, 닫을 열기가 없을 때 올 수도 있다.
  - 플러그인 명령이 하나 더 있다. `notifyOpenFailed` 는 `{ name: string }` 을 받고 돌려주는 값은 없다. 보고 있던 화면을 그대로 둔 채 그 이름의 장치에 연결하지 못했다는 토스트 하나를 띄운다(15절의 「열지 못했을 때」). 이름이 비어 있으면 거절한다.
  - 셋 다 웹 페이지가 부르거나 듣는 것이 아니고, 어느 창의 권한에도 넣지 않는다. Android 가 아닌 모바일 빌드(iOS, 대상 플랫폼이 아니다)에서는 가림 화면을 맞추는 호출이 아무 일도 하지 않고, 토스트를 띄우는 코드는 Android 로 빌드할 때만 들어간다.
- **별칭.** 앞뒤 공백을 지우고 60자까지만 받는다. 비면 별칭이 없는 것이다.

`src/lib/api.ts` 가 이 명령과 이벤트를 감싼다. Tauri 밖(브라우저에서 `pnpm dev`)에서는 같은 형식의 가짜 구현으로 바뀌어 UI 를 따로 개발하고 확인할 수 있다. 가짜 구현은 개발 서버에서만 들어가고, 주소의 `?mock=<시나리오>` 로 상태를 고른다(`src/lib/mock/`). 가짜 구현도 셸처럼 열기 전에 호스트를 확인하는 척하고, 닿지 못한 까닭은 셸의 표(`connect.rs` 의 `failure_reason`)를 옮겨 적은 규칙으로 고른다. 연결하지 못했을 때의 알림 다섯은 이렇게 본다. 오프라인으로 보이는 장치에 연결하면 `noAnswer`, Tailscale 이 꺼진 시나리오에서 tailnet 장치에 연결하면 `tailscaleOff`(예: `?mock=android&ts=vpnOff`), 나머지는 `&fail=nameNotFound`, `&fail=notTailRemote`, `&fail=pageFailed` 를 덧붙인다.

## 7. Viewer 창과 shim (`shim/viewer-shim.js` ↔ `src-tauri/`)

셸은 Viewer 창을 만들 때 아래 설정을 앞에 붙여 shim 을 문서 시작 시점에 주입한다. shim 은 페이지를 옮길 때마다 다시 실행된다.

```js
window.__TAILPILOT_CONFIG__ = {
  origin: "https://x.ts.net:7443",   // 이 창이 담당하는 호스트. 다르면 shim 은 아무것도 하지 않는다
  deviceId: "https://x.ts.net:7443",
  platform: "macos",                 // 'macos' | 'windows' | 'linux' | 'android' | 'ios'
  engine: "webkit",                  // 'webkit' | 'chromium' (WebView2 와 Android WebView 는 chromium)
  debug: false,                      // 개발 빌드에서만 true. shim 이 console.debug 로 기록을 남긴다
  features: { clipboard: true, fullscreen: true, webkitPatches: true, hevcSmoothPatch: false, stats: true },
  keys: { swapCtrlCmd: true }        // 데스크톱만. 창을 만드는 때의 설정값(12절). 아래 「키 설정」
};
```

`webkitPatches` 는 엔진이 WebKit 일 때만 참이고, `hevcSmoothPatch` 는 지금 어느 플랫폼에서도 켜지 않는다. Android 에서는 WebView 가 하나라서 같은 스크립트가 목록 화면에도 들어간다. 그때는 설정을 만들지 않으므로 shim 이 아무것도 하지 않는다. `keys` 는 데스크톱의 설정에만 있고 Android 의 설정에는 없다. 없으면 shim 은 Viewer 의 저장 값을 건드리지 않는다.

셸이 한 창에 넣는 스크립트는 이 순서로 이은 하나다. 설정, 본체(`viewer-shim.js`), 데스크톱 어디서나 `file-transfer.js` 와 `folder-paste.js`, Windows 에서 설정 `inputSourceKey` 가 켜져 있을 때만 `key-remap.js`, Windows 와 Linux 에서만 `fullscreen-shortcut.js`. 뒤의 것들은 본체가 만든 `window.__tailpilot` 을 보고 돌므로 본체 뒤에 온다. `folder-paste.js` 는 `file-transfer.js` 가 만든 `window.__tailpilotFileTransfer` 를 쓰므로 그 바로 뒤에 온다. 나머지 사이의 순서는 동작에 영향이 없다(듣는 키와 보는 요청이 겹치지 않는다). 설정값은 창을 만들 때 스크립트에 구워 넣으므로, 창을 만든 뒤에 설정을 바꿔도 그 창은 새로 고쳐도 예전 값을 쓴다.

shim 의 원칙:

- 의존성 없는 스크립트 한 개. 빌드 단계가 없다. 어떤 플랫폼에만 넣는 것(`file-transfer.js`, `folder-paste.js`, `key-remap.js`, `fullscreen-shortcut.js`)은 파일을 따로 두고 셸이 뒤에 붙인다. 넣지 않는 플랫폼에는 그 코드가 가지 않고, 본체가 800줄을 넘지 않는다.
- 설정이 없거나, `location.origin !== config.origin` 이거나, 최상위 문서가 아니거나, HTML 문서가 아니거나, 같은 문서에서 이미 실행됐으면 즉시 끝낸다. HTML 이 아니라는 것은 `document.contentType` 이 비어 있지 않은데 `text/html` 도 `application/xhtml+xml` 도 아닐 때다. 호스트가 페이지 주소에 Viewer 대신 준 다른 답(예: 접속 코드를 여러 번 틀린 뒤의 429 와 JSON 본문)이 그렇다. 그런 문서에는 `window.__tailpilot` 이 없고 보고도 나가지 않아서, 셸이 Viewer 가 아닌 것으로 가려낸다(아래 「연결하는 차례」).
- 기능마다 따로 `try`/`catch` 로 감싼다. 하나가 실패해도 Viewer 는 평소대로 동작해야 한다.
- 찾는 요소가 없으면 그 기능만 조용히 끈다. 원본이 DOM 을 바꿔도 Viewer 자체는 계속 쓸 수 있어야 한다.
- Viewer 안에 우리 UI 를 넣지 않는다. 원본 패널을 옮기지 않고, 숨기는 것은 Android 에서 앱이 작은 창(PIP)인 동안뿐이다(아래 표의 「작은 창」). 넣는 것은 글 둘뿐이다. Windows 와 Linux 에서 창이 전체 화면이 될 때 나가는 단축키를 몇 초 동안 알리는 글(아래 표의 「전체 화면 단축키와 안내」)과, 데스크톱에서 붙여 넣은 파일과 폴더가 가는 동안과 끝났을 때 알리는 글(「보내는 파일의 이름과 안내」)이다. 둘 다 포인터 입력을 받지 않으며 스스로 사라진다.
- 네이티브 호출은 `bridge(command, args)` 한 함수로만 한다.

shim 이 하는 일(기능마다의 자세한 동작은 [shim/README.md](../shim/README.md)):

| 기능 | 내용 |
| --- | --- |
| 상태 보고 | `#connection`(숨김, `.failed`), `#authForm`, `document.title`, `RTCPeerConnection.connectionState` 를 보고 `viewer_report` 로 알린다. 모든 보고에 그 문서 자신의 출처(`origin`)를 싣는다. 문서가 시작될 때 들어온 shim 은 그 자리에서 이른 보고(`early: true`)를 문서마다 한 번 보낸다. 문서가 시작됐다는 것만 알리고 페이지의 상태는 싣지 않는다(단계는 늘 `connecting`). 그 밖에는 문서를 다 읽기 전(`DOMContentLoaded` 전)에 보내지 않고, 읽다 말고 떠나는 문서도 보내지 않는다. `DOMContentLoaded` 때 기다리지 않고 한 번 보내고, 그 뒤로는 달라질 때와 문서를 떠날 때(`pagehide`) 보낸다. 셸은 열기마다 처음 받아들인 보고를 「호스트의 문서가 떴다」는 신호로 쓰고 그때 페이지를 사용자에게 보인다. 이른 보고가 그 신호가 되는 것은 데스크톱뿐이다(아래 「연결하는 차례」의 「첫 보고」). 단계가 `failed` 인 보고도 신호다. 호스트가 띄운 자기 안내(같은 장치, 화면 없음, 화면 기록 권한 없음)가 그렇게 온다 |
| 스트림 정보 | 연결된 동안 2초마다 `getStats()` 로 코덱·해상도·fps 를 읽고, 바뀌었을 때만 보고한다 |
| 클립보드 | `navigator.clipboard` 의 읽기·쓰기를 네이티브로 잇는다. 평문 HTTP(LAN 모드)에서는 `navigator.clipboard` 가 없으므로 새로 정의한다. WebKit 에서는 읽기를 네이티브에만 맡겨 「붙여넣기」 확인 단추가 뜨지 않게 한다 |
| 전체 화면 | `requestFullscreen`/`exitFullscreen`/`fullscreenElement` 를 네이티브 전체 화면으로 잇고 `fullscreenchange` 를 발생시킨다 |
| WebKit 보정 | `engine === 'webkit'` 일 때만. `createOffer` SDP 의 playout-delay 확장 줄 제거, 포커스 없는 `#softKeyboard` 의 `setSelectionRange` 무시 |
| HEVC 보정 | `hevcSmoothPatch` 가 켜졌을 때만. WebRTC H.265 의 `decodingInfo` 가 `supported && powerEfficient && !smooth` 면 `smooth` 를 참으로 돌려준다 |
| 키 주입 | `window.__tailpilot.key(code, down, mods)` 가 `#stage` 에 `KeyboardEvent` 를 보낸다. 네이티브 단축키 가로채기가 쓸 입구다 |
| 나가기 | `window.__tailpilot.exit()` 가 `viewer_exit` 을 부른다 |
| Ctrl 과 Cmd 맞바꾸기 | 설정의 `keys.swapCtrlCmd` 가 참·거짓이면 가장 먼저 Viewer 의 저장 값(localStorage 의 `tailremote.swapCtrlCmd`)을 `'1'`·`'0'` 으로 적는다. 키를 바꿔 보내는 일은 Viewer 가 한다. 값이 없으면(Android) 적지 않는다. 자세한 동작은 아래 「키 설정」 |
| Mac 의 입력 소스 전환 키 | 본체가 아니라 `shim/key-remap.js` 에 있다. 셸이 Windows 에서만, 설정 `inputSourceKey` 가 켜져 있을 때만 본체와 `folder-paste.js` 뒤에 붙여 넣는다. 호스트가 Mac 인 동안 Caps Lock 과 한/영 키를 원본보다 먼저 듣고(캡처 단계의 `window`) 원격으로 보내지 않은 채, 대신 `window.__tailpilot.key` 로 Control+Space 를 한 번 넣는다. 이 PC 의 Caps Lock 상태도 Mac 으로 가지 않게 한다. Viewer 에 요소를 넣지 않는다. 자세한 동작은 아래 「키 설정」 |
| 전체 화면 단축키와 안내 | 본체가 아니라 `shim/fullscreen-shortcut.js` 에 있다. 셸이 Windows 와 Linux 에서만 맨 뒤에 붙여 넣고, macOS 와 Android 에는 넣지 않는다. Ctrl+Alt+Enter 를 원본보다 먼저 듣고(캡처 단계의 `window`) 원격으로 보내지 않은 채 창의 전체 화면을 켜고 끈다. 창이 전체 화면이 되면 그 단축키를 알리는 글을 `<html>` 바로 아래에 4초 동안 둔다. 본체와는 본체가 네이티브 창에 이어 둔 Fullscreen API 와 `window.__tailpilot.injecting`(셸이 넣는 키를 보내는 중인가)으로만 이어지고, 원본의 DOM id 는 쓰지 않는다. 자세한 동작은 아래 「전체 화면에서 나오기」 |
| 보내는 파일의 이름과 안내 | 본체가 아니라 `shim/file-transfer.js` 에 있다. 셸이 데스크톱 어디서나 본체 바로 뒤에 붙여 넣고 Android 에는 넣지 않는다. 원본이 파일을 올리는 요청이 지나갈 때 이름을 완성형(NFC)으로 바꾸고, 붙여 넣은 파일이 가는 동안과 끝났을 때 화면 위쪽에 글로 알린다. 다른 요청은 그대로 지나간다. 원본의 DOM id 는 쓰지 않는다. 자세한 동작은 아래 「파일 보내기」 |
| 폴더 붙여넣기 | 본체가 아니라 `shim/folder-paste.js` 에 있다. 셸이 데스크톱 어디서나 `file-transfer.js` 바로 뒤에 붙여 넣고 Android 에는 넣지 않는다. 붙여 넣은 폴더를 원본이 끌어 놓은 폴더를 올리는 것과 똑같은 요청으로 올린다. 폴더가 없는 붙여넣기는 건드리지 않는다. 자세한 동작은 아래 「파일 보내기」 |
| 작은 창 | `window.__tailpilot.onPictureInPicture(on)`. Android 에서 앱이 작은 창(PIP)인 동안 `<html>` 에 `tailpilot-pip` 표시를 붙이고, 규칙 하나(`html.tailpilot-pip #stage ~ *:not(#connection) { visibility: hidden !important }`)로 무대 뒤에 이어지는 것(도구 막대, 터치용 단추 등 원격 화면 위에 겹쳐 뜨는 것)을 가린다. 연결 상태를 알리는 `#connection` 은 남긴다. 규칙은 스크립트로 만든 스타일시트(`adoptedStyleSheets`)로 붙여 페이지에 요소를 넣지 않고, 원본 요소의 속성도 건드리지 않는다. `#screen` 이 `#stage` 안에 없거나 엔진이 받지 않으면 페이지를 그대로 둔다. 셸에 아무것도 보내지 않는다 |

shim 이 부르는 명령(이 창의 호스트 출처에서만 허용한다). 부르는 쪽은 우리가 만든 페이지가 아니므로 셸은 모든 인자를 믿지 않는 입력으로 다룬다.

| 명령 | 인자 | 결과 | 셸이 하는 일 |
| --- | --- | --- | --- |
| `viewer_report` | `{ phase, title, codec, width, height, fps, origin, early? }` | `void` | `origin` 은 보고한 문서의 `location.origin` 이고, `early` 는 이른 보고에만 `true` 로 실린다. 셸은 WebView 의 지금 주소에 더해 `origin` 도 그 창의 열기에 등록한 출처와 견준다. 글이 아니라 출처로 견준다(셸은 `:443` 을 늘 적고 `location.origin` 은 기본 포트를 뺀다). `origin` 이 없거나 다른 보고(앞 장치의 문서가 떠나면서 보낸 것, 출처가 `null` 인 문서의 것)는 버린다. 거절하지는 않고, 기록에는 밝히지 않았는지 달랐는지만 남긴다. 받아들인 보고의 글자는 호스트가 알려 준 이름과 같은 규칙으로 다듬고(5절 `text`. 제어 문자와 방향을 바꾸는 문자를 뺀다) 길이를 자르고, 숫자는 범위를 확인한다. 그 창이 등록된 뒤로 처음 받아들인 보고면 데스크톱은 숨겨 둔 창을 화면에 보인다. Android 는 이른 보고가 아닌 첫 보고에 가림 화면을 내린다(아래 「연결하는 차례」의 「첫 보고」). 그 열기가 꺼내 쓴 토큰은 두 플랫폼 모두 처음 받아들인 보고에 다 쓴 것이 된다(6절의 「토큰」). 그 창이 처음 `connected` 가 되면 장치를 저장한다(6절) |
| `viewer_clipboard_read` | — | `string` | 창이 앞에 있을 때만 읽는다(아니면 `notFound`). 클립보드에 글이 없거나 파일을 복사해 둔 상태면 빈 문자열(macOS 의 Finder 는 파일 이름을 글로도 넣는데, 그것을 내주면 원본이 원격 클립보드에 올려 둔 파일을 밀어낸다) |
| `viewer_clipboard_write` | `{ text }` | `void` | 창이 앞에 있을 때만 쓴다(아니면 `notFound`). 1 MiB 를 넘는 글은 거절한다 |
| `viewer_set_fullscreen` | `{ on: boolean }` | `void` | 데스크톱: 그 창을 전체 화면으로 바꾼다. Android: 시스템 막대를 숨기거나 되돌리고, 실제로 적용되지 않았으면 거절한다 |
| `viewer_exit` | — | `void` | 데스크톱: 그 창을 닫는다. Android: 목록으로 돌아간다 |

셸이 shim 을 부르는 함수: `window.__tailpilot.onNativeFullscreen(on)`, `window.__tailpilot.key(code, down, mods)`. 새로 뜬 문서는 전체 화면이 아니라고 알고 시작하므로, 전체 화면인 채로 페이지가 뜨면(새로 고침, 인증 뒤 이동) 셸이 `onNativeFullscreen(true)` 로 알려 준다. 데스크톱은 페이지 로드가 끝났을 때와 사용자가 OS 버튼으로 전체 화면을 바꿨을 때 부른다. 숨겨 둔 새 창을 화면에 보이면서 전체 화면으로 바꿀 때도 부른다. 그 창의 첫 문서는 창이 숨어 있는 동안에 떴으므로, 로드가 끝났을 때는 전체 화면이 아니었다. Android 는 새 문서의 shim 이 처음 상태를 보고했을 때 부른다. 데스크톱의 셸은 페이지가 실패한 창을 전체 화면에서 꺼냈을 때도 `onNativeFullscreen(false)` 로 알린다(아래 「전체 화면에서 나오기」). 함수를 부르는 것은 아니지만 데스크톱의 셸은 5초마다 `window.__tailpilot` 이 있는지도 읽는다(아래 「페이지 감시」). 데스크톱과 Android 모두, 등록된 호스트의 주소로 페이지 로드가 끝났을 때도 같은 것을 읽는다(아래 「연결하는 차례」). Android 는 `window.__tailpilot.onPictureInPicture(on)` 도 부른다. 앱이 작은 창(PIP)이 됐을 때, 거기서 나왔을 때, 작은 창인 채로 호스트의 새 문서가 떴을 때다(8절). 이 함수는 화면 쪽(Kotlin)이 WebView 에 바로 부른다. `window.__tailpilot.key` 는 지금 셸이 부르지 않고, 같은 창에 든 `key-remap.js` 가 Control+Space 를 넣는 데 쓴다(아래 「키 설정」).

클립보드는 읽기와 쓰기 모두 그 창이 앞에 있을 때만 허용한다. 뒤에 열어 둔 호스트의 페이지가 이 기기의 클립보드를 계속 읽어 가거나 아무 때나 바꿔 놓지 못하게 하려는 것이고, 브라우저가 앞에 있지 않은 문서에 거는 조건과 같다. 셸이 쓰기를 거절하면 shim 은 페이지의 원래 `writeText` 로 넘어가고, 그것도 없거나 거절하면 프라미스를 거절한다(원본은 그때 자체 복사 안내를 띄운다). Android 는 창이 하나뿐이라 늘 앞에 있는 것으로 본다.

권한: Viewer 창마다 실행 중에 권한을 하나 만든다. 그 창 이름과 그 호스트 출처의 조합에만 위 다섯 명령을 허용한다(Android 는 `main` 창과 지금 연 호스트 출처의 조합). 실행 중에 만든 권한은 지울 방법이 없으므로 같은 조합은 한 번만 만들고, 데스크톱은 닫힌 창의 이름을 다시 쓴다. 그래서 권한은 장치마다 창 수의 상한(16개)을 넘지 않는다. 각 명령은 호출한 WebView 의 현재 주소가 등록된 출처인지 다시 확인한다. `viewer_report` 는 보고한 문서가 밝힌 출처도 견준다(위의 표). 첫 화면용 명령은 `main` 창의 앱 자체 출처에만 허용한다.

연결하는 차례(모든 플랫폼, `src-tauri/src/connect.rs`):

장치에 닿지 못할 때 웹 엔진(Android WebView, WebView2, WKWebView)이 스스로 그리는 오류 화면을 사용자에게 보이지 않으려는 차례다. 호스트의 페이지는 그 문서의 shim 이 보고한 뒤에 사용자에게 보이게 한다(그렇게 되지 않는 경우는 아래 「알려진 한계(연결)」에, 휴대폰과 Mac 에서 본 것은 「확인한 것(연결)」에 있다). 그 전까지 사용자 앞에 있는 것은 TailPilot 의 목록 화면(호스트를 확인하는 동안), Android 의 가림 화면, 또는 아직 화면에 나오지 않은 데스크톱 창이다. 연결하지 못한 것은 모두 까닭이 실린 실패 기록(6절의 「Viewer 상태」)이 되고, 목록 화면이 그것을 자기 알림으로 바꾼다(아래 「연결하지 못했을 때의 알림」). wry 의 WebViewClient 나 WKWebView 대리자는 감싸지 않는다.

- **들어오는 곳.** 목록의 「연결」(`open_viewer`), Dock·트레이·점프 목록과 `--connect`(15절), Android 의 앱 바로 가기와 위젯의 타일(8절)이 모두 `commands::open_device` 를 거쳐 한 함수(`connect::open`)로 온다. 이 길을 지나지 않는 것은 호스트의 페이지가 스스로 여는 새 창(`target=_blank`)뿐이다. 그 창도 숨긴 채로 시작한다(아래 「창 정책(데스크톱)」).
- **차례.**
  1. 첫 화면이 아는 장치인지 본다(6절의 「아는 장치」). 아니면 `notFound` 다.
  2. 이동할 것이 없으면 확인하지 않고 끝낸다. 데스크톱은 그 장치(모니터를 골랐으면 그 모니터)의 창이 이미 있고 쓸 토큰이 없을 때다. 화면에 보인 창이면 앞으로 가져오고, 아직 숨어 있는 창이면 그대로 둔다. Android 는 `main` 이 이미 그 장치로 가 있을 때(가는 중 포함)다. Android 가 목록 화면으로 돌아가는 중이면 `withheld` 로 거절한다.
  3. 확인 중인 열기를 기록하고 `opening` 을 알린다. 그 장치에 남아 있던 실패 기록은 이때 지운다. 그 장치를 이미 확인하는 중이면 새로 확인하지 않고 끝낸다. 확인 중인 열기는 데스크톱에서 장치마다 하나, Android 에서 통틀어 하나다. Android 에서 다른 장치를 고르면 앞선 확인은 밀려나고 그 장치의 지금 상태(남은 것이 없으면 `closed`)를 알린다.
  4. 호스트가 답하는지 확인한다(5절 `probe` 의 `preflight`). 그 사이에 `close_viewer` 가 오거나 다른 열기에 밀려나면 확인을 버리고 끝낸다.
  5. 통과하지 못했으면 까닭을 고르고(아래 표), 확인 중인 열기를 실패 기록으로 바꿔 `failed` 를 알린다. 어디로도 이동하지 않는다. 창도 실행 중 권한도 만들지 않는다.
  6. 통과했으면 토큰을 꺼내고(6절의 「토큰」) 플랫폼의 열기로 넘긴다. 데스크톱은 숨긴 창을 만들고, Android 는 가림 화면을 올린 뒤 `main` 을 호스트로 보낸다(아래 두 「창 정책」).
- **끝나는 방식.** 확인 중인 열기는 길목이 어느 자리에서 끝나든(답을 돌려주든, 거절하든, 기다리던 작업이 통째로 버려지든) 지워지고, 그래서 장치의 상태가 달라졌으면 알린다. 이동하지 못한 채로 끝나면 이 열기가 꺼낸 토큰도 되돌아간다. 기록의 잠금을 쥔 채로 기다리는 곳은 없다.
- **Tailscale 은 확인이 실패한 뒤에만 읽는다.** 닿지 못한 tailnet 장치일 때뿐이고 1초까지만 기다린다. 데스크톱의 읽기(CLI)는 길게는 8초 걸리는데, 그만큼 기다리면 안내가 그만큼 늦는다. 기다리다 그만둬도 그 읽기는 끊지 않는다. 상태 줄과 권한 안내가 같은 읽기를 기다리고 있을 수 있다. 제때 읽지 못했거나 알 수 없는 상태(시작하는 중, 접근 거부, 다른 사용자가 쓰는 중, 오류)면 Tailscale 탓으로 돌리지 않고 확인이 본 대로 알린다. Android 는 켜져 있는 VPN 으로 짐작한다(10절). VPN 이 꺼져 있으면 연결돼 있지 않은 것이고, 켜져 있는데 Tailscale 것인지 모르면 모르는 것이다. 읽은 상태로 연결을 막지는 않는다. 호스트가 답했으면 그 답을 믿는다.
- **호스트가 답한 뒤에도 페이지는 뜨지 못할 수 있다.** 확인과 엔진은 따로 연결한다. 그래서 두 플랫폼 모두 다음 셋으로 그 열기의 끝을 정한다.
  - **첫 보고.** 그 창(Android 는 `main`)이 등록된 뒤로 처음 받아들인 `viewer_report` 다. 호스트의 문서가 왔다는 뜻이고, 그때 페이지를 보인다. 보고의 단계는 묻지 않는다. 문서가 시작될 때의 이른 보고(`early`)를 첫 보고로 치는지는 플랫폼마다 다르다.
    - **데스크톱은 친다.** 이른 보고든 아니든 처음 받아들인 보고에 숨겨 둔 창을 한 번 보인다. 원본 Viewer 는 시작하고 400ms 동안 애니메이션 프레임으로 화면의 주사율을 재고, 재지 못하면 60Hz 로 친다(원본의 `web/app.js`. v2.4.0 과 v2.5.0 이 같다). 숨어 있는 창의 페이지는 그 프레임을 받지 못할 수 있어서, 문서를 다 읽을 때까지 창을 숨겨 두지 않는다. Mac(120Hz 화면)의 실제 창에서는 이렇게 해도 값이 달라지지 않았다. WebKit 이 어느 창에나 초당 60번쯤만 프레임을 줘서 늘 60 이 나왔고, 전체 화면으로 바뀌는 0.6초쯤은 페이지가 숨은 것으로 쳐져 400ms 기한에 걸렸다. Windows 에서는 재지 않았다.
    - **Android 는 치지 않는다.** 이른 보고에는 가림 화면을 내리지 않고, 20초 감시를 끝내지 않고, 작은 창(PIP)으로 남길 화면이 있다고도 보지 않는다. 아직 그려진 것이 없고, 그 문서가 끝내 다 읽히지 않을 수도 있다. 이른 보고가 아닌 첫 보고가 그 셋을 한꺼번에 한다.
  - **로드가 끝났을 때의 물음.** 등록된 호스트의 출처로 페이지 로드가 끝났다는 알림이 오면 그 문서에 `window.__tailpilot ? 1 : 0` 을 묻는다. 답이 정확히 `0` 이면 shim 이 없는 문서(엔진의 오류 화면, HTML 이 아닌 답)가 뜬 것이므로 그 열기를 `pageFailed` 로 끝낸다. 그 밖의 답과 답이 없는 것은 무시한다. 호스트의 문서가 그대로 떠 있는데 오는 끝 알림(받지 않은 드롭, 내려받기로 바뀐 이동)에는 `1` 이 온다. 로드가 시작됐을 때나 문서가 막 바뀐 때에는 묻지 않는다. 새 문서에 shim 이 아직 들어가지 않았을 수 있다. 호스트의 문서가 뜬 뒤에 페이지가 다시 불려 온 경우에도 같은 물음이 듣는다. 데스크톱은 끝 알림이 오지 않을 때를 위해 5초마다의 물음으로도 같은 것을 본다(아래 「페이지 감시」의 「`0` 이 두 번 잇달아 오면」).
  - **20초.** 첫 보고가 20초 안에 없으면 `pageFailed` 로 끝낸다. 이른 보고만 오고 만 열기는 Android 에서만 이 기한에 걸린다. 위의 물음이 듣지 않는 엔진과 답에서도 이 기한은 듣는다. 물음은 그 열기를 빨리 끝내려는 것이다. 첫 보고 전의 엔진 화면을 가리는 것은 물음이 아니라 「첫 보고 전에는 페이지를 보이지 않는다」는 규칙이다.

까닭을 고르는 표(`connect::failure_reason`):

| 확인의 결과 | 더 보는 것 | `reason` |
| --- | --- | --- |
| `NotTailRemote` | | `notTailRemote` |
| `Unreachable`(까닭이 무엇이든) | tailnet 장치이고, Tailscale 이 연결돼 있지 않다고 확실히 안다 | `tailscaleOff` |
| `Unreachable(NameNotFound)` | tailnet 장치 | `nameNotFound` |
| `Unreachable(NameNotFound)` | 직접(LAN) 장치 | `noAnswer` |
| `Unreachable(NoAnswer)` | | `noAnswer` |
| `Unreachable(Other)` | | `pageFailed` |
| 확인은 통과했는데 호스트의 페이지가 뜨지 못했다 | | `pageFailed` |

창 정책(데스크톱):

- 탐색은 그 호스트 출처 안에서만 허용한다(`about:` 은 둔다). 다른 `http`/`https` 주소는 기본 브라우저로 넘기고, 그 밖의 형식은 열지 않는다. 창에 끌어 놓은 파일을 Viewer 가 받지 않았을 때 엔진이 그 파일의 주소(`file:`)로 창을 옮기려는 것도 이 규칙이 거절한다(아래 「파일 보내기」).
- 새 창 요청(`target=_blank` 의 `/display/<id>`)은 같은 호스트의 Viewer 창을 하나 더 연다. 그 경로의 창이 이미 있으면 앞으로 가져온다(아직 숨어 있는 창이면 그대로 둔다). 새로 만드는 창은 다른 창처럼 숨긴 채로 시작해 그 페이지가 보고하면 화면에 나온다. 이 창은 연결 전 확인을 거치지 않는다. 이 요청이 셸에 닿도록 opener 플러그인의 링크 가로채기 스크립트는 끈다(켜 두면 모든 WebView 에서 `target=_blank` 링크의 기본 동작이 막힌다).
- 한 장치에 열 수 있는 창은 16개까지다. 넘는 요청은 열지 않는다(`notFound`). 호스트의 페이지가 `window.open` 으로 창을 끝없이 만들지 못하게 하려는 것이다.
- **숨긴 채로 만들고, 첫 보고에 보인다.** 새 Viewer 창은 화면에 내지 않고 포커스도 주지 않은 채로 만든다(`visible(false)`, `focused(false)`). 호스트의 문서가 떴다는 것은 그 페이지의 shim 이 보고해야 알 수 있고, 그 전에 창에 떠 있는 것은 빈 화면이거나 엔진이 스스로 그린 오류 화면일 수 있다. 숨어 있는 동안 그 장치의 상태는 `opening` 이고 첫 화면의 줄은 「연결 중」이다.
  - **보이기.** 그 창의 보고를 처음 받아들이면(이른 보고 포함. 위 「연결하는 차례」의 「첫 보고」) 창을 보이고, 창에 포커스를 주고, WebView 에 포커스를 준 다음, 설정에 따라 전체 화면으로 바꾼다(아래 「여는 방식」). 그 장치에 남아 있던 실패 기록은 이때 지운다. 창마다 한 번뿐이다. 같은 문서를 다 읽은 뒤의 보고도, 뒤에 뜬 문서의 보고도 창을 다시 앞으로 가져오지 않는다.
  - 만들 때 포커스를 주지 않는 까닭: 주게 두면 wry 가 창을 만들면서 Windows 에서는 보이지 않는 창의 WebView 로 포커스를 옮기고, macOS 에서는 창이 보이기도 전에 앱을 앞으로 가져온다. 보일 때 WebView 에 포커스를 따로 주는 것은 그래야 누른 키가 호스트의 페이지로 가기 때문이다(둘 다 wry 0.58.2 와 tao 0.38 의 코드를 읽은 것이다).
  - **끝내 뜨지 않으면.** 다음 셋 가운데 먼저 온 것으로 그 창의 열기를 끝낸다. 호스트의 주소로 로드가 끝났는데 물음의 답이 `0` 이다. 5초마다의 물음에 `0` 이 두 번 잇달아 왔다(아래 「페이지 감시」). 만든 지 20초(네 번째 물음 때)가 되도록 그 페이지의 보고를 하나도 받아들이지 못했다. 기한은 물음에 답했는지와 상관없이 센다. 끝낼 때는 창을 화면에 내지 않은 채로 없애고(닫아도 되는지 페이지에 묻지 않는다), 그 장치에 `pageFailed` 실패 기록을 장치의 이름과 함께 남기고, 그 장치에 다른 창이 없으면 그 열기가 꺼내 쓴 토큰을 되돌린다(6절의 「토큰」). 기한으로 판정한 뒤 없애기 전에 보고가 와서 창이 화면에 나왔으면 끝내지 않는다.
  - **화면에 보인 창에 호스트의 문서가 아닌 것이 뜨면.** 같은 두 물음(로드가 끝났을 때의 `0`, 5초마다의 `0` 두 번)으로 그 창도 끝낸다. 새로 고친 주소가 HTML 이 아닌 답을 줬을 때, 그리고 실패한 이동에 자기 오류 화면을 그리는 엔진(WebView2)에서 새로 고침이나 토큰 주소로의 이동이 실패했을 때다. WKWebView 는 실패한 이동에 아무것도 그리지 않고 앞의 문서를 그대로 두므로, macOS 에서는 호스트가 꺼진 채로 새로 고쳐도 창과 그 문서가 남는다(실제 창에서 5번 가운데 5번). 사용자 앞에 호스트의 것이 아닌 화면을 남겨 두지 않으려고 창을 없애고 실패 기록을 남긴다. 꺼내 쓴 토큰은 그 뒤로 그 장치의 페이지가 보고하지 않았고(토큰 주소로 보낸 이동이 실패한 경우) 그 장치에 다른 창이 없을 때만 되돌린다. Windows 에서는 페이지가 답하지 않게 된 창도 이렇게 끝낸다(아래 「페이지 감시」).
  - **목록 창.** 실패 기록을 남길 때는 창을 없애기 전에 목록 창부터 챙긴다. 없애는 창이 마지막 창일 수 있고, 창이 하나도 없으면 앱이 끝나려 한다(15절). 없애는 창이 화면에 보인 적이 있으면 목록 창을 보이고 앞으로 가져온다. 사용자가 보던 창이 사라진 자리를 목록 창이 잇는다. 보인 적이 없으면 다른 앱에서 포커스를 가져오지 않는다. 숨은 창은 길게는 20초 뒤에 실패하고, 그때 사용자는 다른 일을 하고 있을 수 있다. 목록 창이 화면에 나와 있으면 그대로 두고, 숨었거나 최소화돼 있으면 보이기만 하고, 닫혀 있으면 포커스를 주지 않고 새로 만든다(`show_main_window_unfocused`). 포커스 없이 여는 것은 이 경우뿐이다. 다른 길로 여는 목록 창은 앞으로 나온다.
  - **추가 창.** 그 장치에 화면에 보인 다른 창이 있으면 실패한 창만 닫는다. 실패 기록을 남기지 않고 목록 창도 건드리지 않는다. 사용자는 보이는 창으로 그 장치를 쓰고 있고, 실패한 것은 호스트의 페이지가 스스로 연 추가 창이다.
  - **이미 있는 창을 다시 열라고 하면.** 화면에 보인 창은 앞으로 가져온다(「창 보기」). 숨어 있는 창은 그대로 둔다. 앞으로 가져오면 호스트의 문서가 뜨기 전의 화면이 보인다. 그 장치의 창 하나를 고를 때는 보인 창을 먼저 본다.
  - **「연결 끊기」.** `close_viewer` 는 그 장치의 창마다 닫기로 했다고 표시한 다음 닫는다. 표시한 창은 닫히기 전에 그 페이지가 보고해도 화면에 나오지 않는다. 아직 만들고 있어서 닫을 창이 없으면 표시만 남고, 만드는 쪽이 다 만든 뒤에 표시를 보고 닫는다. 화면에 나온 적 없이 닫힌 창의 열기는 호스트의 문서를 보지 못하고 끝난 것이라, 그 장치에 다른 창이 없으면 꺼내 쓴 토큰을 되돌린다. 나온 적 있는 창이 닫힌 것으로는 되돌리지 않는다.
  - 창은 없는데 기록이 남아 있으면(닫혔다는 알림을 놓쳤다) 아래의 페이지 감시가 다음 물음 때 그 기록을 지운다. 그대로 두면 그 장치의 줄이 「연결 중」에 멈춘다.
- **여는 방식.** 설정 `viewerWindow`(12절)를 따른다. `fullscreen` 이면 전체 화면으로, `maximized`(고른 적이 없을 때의 값)면 최대화한 창으로, `window` 면 1280×800 창으로 보인다. 최대화할지는 창을 만들 때, 전체 화면으로 바꿀지는 창을 보일 때 읽는다. 장치의 첫 창, 모니터를 골라 여는 창, 호스트의 페이지가 새 창으로 여는 창이 모두 같다. 이미 열린 창을 앞으로 가져올 때(「창 보기」)는 그 창의 상태를 바꾸지 않는다. 설정이 전체 화면이어도 창을 보이게 한 첫 보고의 단계가 `failed` 면(호스트가 띄운 자기 안내) 창으로 둔다. 전체 화면인 창의 페이지가 실패하면 창으로 꺼내는 규칙(아래 「전체 화면에서 나오기」)과 같은 까닭이다. 다만 이른 보고의 단계는 늘 `connecting` 이라, 이른 보고로 보인 창은 먼저 전체 화면이 되고 그 안내가 보고될 때 창으로 나온다(아래 「알려진 한계(연결)」). 최대화는 첫 보고의 단계를 보지 않는다. 최대화한 창에는 제목 막대와 닫기 단추가 남아 있어서 꺼내 줄 것이 없다.
  - 창은 1280×800 으로 만들고, 화면에 보인 다음에 `viewer_set_fullscreen` 이 쓰는 것과 같은 함수로 전체 화면으로 바꾼다. 만들 때부터 전체 화면으로 주면 macOS 에서 창의 틀이 화면 크기로 잡혀, 전체 화면에서 나왔을 때 화면을 가득 채운 창이 남는다. 만든 뒤에 바꾸면 나왔을 때 1280×800 창이 된다. Windows 는 두 방법이 같은 코드로 간다.
  - 최대화는 만들 때 건다(크기 1280×800, 숨김, 최대화). 숨어 있는 동안 끝나므로 작은 창이 먼저 보이고 커지는 일이 없고, 최대화를 풀면 1280×800 창이 된다.
    - macOS: tao 는 창을 만든 다음 주 스레드의 다음 차례에 `zoom:` 을 부른다. macOS 27 에서 tao 0.38 만으로 만든 창을 재 보니, 숨은 창은 애니메이션 없이 메뉴 막대와 Dock 을 뺀 크기로 커지고(60ms 안) 보이라고 할 때까지 숨어 있었다. 최대화를 풀면 1280×800 으로 돌아왔다. 보이기 직전에 걸면 1280×800 창이 먼저 보이고 그 뒤 0.3초쯤에 걸쳐 커졌다. 확인용 빌드의 Viewer 창도 첫 보고 전에는 화면에 없었고, 처음부터 최대화한 크기로 떴다.
    - Windows: 숨은 창을 최대화하라고 하면 tao 0.38 은 적어만 두고, 창을 보일 때 최대화한 채로 보인다. 그 전의 tao 는 숨은 창을 그 자리에서 보였다. 코드를 읽은 것이고 실행해 보지는 않았다.
    - 최대화한 창에서 전체 화면으로 갔다가(Viewer 의 단추, Windows 의 Ctrl+Alt+Enter) 나오면 최대화한 창으로 돌아온다. 셸이 하는 일은 없다. macOS 에서는 tao 가 들어갈 때 최대화돼 있었는지 적어 두었다가 나온 뒤에 맞추고, Windows 에서는 들어가기 전의 자리와 상태(`WINDOWPLACEMENT`)를 되돌린다. macOS(27)에서는 확인용 빌드로 보았고, Windows 는 코드를 읽은 것이다.
  - 페이지에는 전체 화면으로 바꾸면서 바로 `onNativeFullscreen(true)` 로 알린다. 첫 문서가 다 떴다는 알림은 창을 보이기 전에 지나갔을 수 있고, 그때 창은 전체 화면이 아니었다. 그래서 Viewer 의 전체 화면 단추가 처음부터 전체 화면인 상태로 보이고, 그 단추로 나올 수 있다. Windows 의 단축키 안내(4초)도 창이 보인 뒤에 시작한다.
  - OS 가 전환을 받아 주지 않으면(macOS 에서 다른 화면 전환이 도는 중일 때 등) 창은 1280×800 으로 남는다. 다시 시도하지 않는다. 전체 화면으로 바꾸라고 한 지 0.7초 뒤에 창이 알려 주는 상태를 한 번 읽어, 전체 화면이 아니면 셸의 기록을 고치고 페이지에 알린다. macOS 에서 창(tao)은 전환을 요청받은 때부터 전체 화면이라고 답하고 OS 가 실패를 알렸을 때만 되돌리므로, 이 확인이 고치는 것은 그때까지 OS 가 알린 거절뿐이다. 알림이 더 늦거나 오지 않으면 창은 1280×800 인데 기록과 Viewer 의 단추는 전체 화면으로 남는다.
- **페이지 감시.** shim 은 상태가 바뀔 때만 보고한다. 그래서 페이지를 그리던 프로세스가 죽거나(Windows 의 WebView2 는 그 자리에 「이 페이지에 문제가 있습니다」 화면을 띄운다) 호스트의 문서가 끝내 뜨지 않으면 첫 화면의 줄이 마지막 보고에 멈춘다. 셸은 Viewer 창마다 5초 간격으로 그 창에 스크립트 하나(`window.__tailpilot ? 1 : 0`)를 실행해 「shim 이 든 문서가 떠 있는가」를 묻는다. 답이 `1` 일 때만 살아 있는 것으로 친다. 엔진의 오류 화면처럼 shim 이 없는 문서는 `0` 을 답하고, 죽은 프로세스는 답하지 않는다. shim 의 보고도 답으로 친다.
  - 아직 숨어 있는 창은 네 번째 물음 때(만든 지 20초)까지 그 페이지의 보고를 하나도 받아들이지 못했으면 그 열기를 포기하고 창을 없앤다(위 「숨긴 채로 만들고, 첫 보고에 보인다」). 이 기한은 물음에 답했는지를 보지 않는다.
  - **`0` 이 두 번 잇달아 오면.** 숨어 있는 창이든 화면에 보인 창이든 `pageFailed` 로 끝낸다. 로드가 끝났다는 알림이 오지 않거나 그때의 물음이 듣지 않았을 때를 위한 두 번째 길이고, 그 문서가 뜬 지 5~10초 뒤에 듣는다. 한 번으로는 끝내지 않는다. 물음이 두 문서 사이에 떨어졌을 수 있다. 사이에 보고나 `1` 이 오거나 답이 없는 물음이 끼면 처음부터 다시 센다. 다음 물음이 나간 뒤에 늦게 온 답은 세지 않는다. 밀렸던 답 둘이 한꺼번에 오면 같은 순간의 문서를 본 것이기 때문이다.
    - 숨어 있는 창에는 빈 문서(`about:blank`)면 `0` 이 아니라 `null` 을 답하는 스크립트를 쓴다. 새 창은 호스트의 문서가 올 때까지 빈 문서를 띄우고 있다고 보고, 그것을 `0` 으로 세면 페이지를 늦게 주는 호스트의 창이 20초가 되기 전에 끝난다.
  - **답이 없으면.** 화면에 보인 창은 물음 셋에 잇달아 답도 보고도 없으면 답하지 않는 창으로 판정한다. 다음 물음 때 판정하므로 마지막 답에서 15~20초 뒤다. 그다음은 플랫폼마다 다르다.
    - **Windows.** 그 창을 없애고 `pageFailed` 실패 기록을 남긴다(위 「화면에 보인 창에 호스트의 문서가 아닌 것이 뜨면」과 같은 길이다). WebView2 는 죽은 페이지 자리에 자기 화면을 그리므로, 창을 두면 사용자 앞에 엔진의 화면이 남는다. 스크립트가 그만큼 오래 멈춘 살아 있는 페이지도 밖에서는 같아 보여서 같이 끝난다. 판정한 뒤 없애기 전에 다시 답했으면 끝내지 않는다.
    - **macOS, Linux.** 창을 그대로 두고 `failed` 로 보인다. WKWebView 는 죽은 페이지 자리에 아무것도 그리지 않는다. 계속 묻다가 페이지가 다시 답하면 마지막으로 보고된 상태로 되돌리고, 새 문서가 떠서 보고하면 그 보고를 쓴다. 그동안 첫 화면의 줄은 「연결 실패」와 「창 보기」를 보이고, 스트림 정보는 싣지 않는다. 장치에 살아 있는 다른 창이 있으면 줄에는 그 창의 상태가 보인다.
  - **놓친 시간은 세지 않는다.** 기계가 잠들었거나 앱이 멈춰 있던 동안에는 페이지도 멈춰 있었으므로, 그 시간을 답이 없던 것으로 치지 않는다. 앞선 차례에서 10초 이상 지나서 온 차례(한 차례를 통째로 놓쳤다)는 세지 않고, 답이 없던 횟수를 처음부터 다시 센다. 지난 시간은 벽시계로 잰다. 잠든 시간이 어느 OS 에서나 드는 것은 벽시계다. 앞선 물음이 아직 화면(UI) 스레드에 닿지 않았으면 그 차례도 세지 않고, 또 묻지도 않는다. 답과 보고도 그 스레드로 오기 때문이다. 두 경우 모두 숨어 있는 창의 20초도 그만큼 밀린다. 한 차례가 끝난 뒤에 다음 차례를 기다리므로, 놓친 차례가 한꺼번에 몰려오지도 않는다.
  - 창 이름은 닫힌 것을 다시 쓰므로 감시마다 번호를 매긴다. 닫힌 창의 감시는 같은 이름의 새 창을 건드리지 않고 끝난다.
  - 20초는 모바일의 열기 감시와 같은 값이다. 페이지를 15초 늦게 주는 호스트도 실패로 보이지 않는다. 살아 있는 페이지가 실패로 보이는 것은 스크립트가 15초 넘게 멈췄을 때뿐이다. macOS 와 Linux 에서는 다음 답에 되돌아오고, Windows 에서는 그 창이 닫힌다.
  - WebView2 가 프로세스의 죽음을 알리는 이벤트(`ProcessFailed`)는 쓰지 않는다. 처리기를 만들려면 지금은 tauri 를 거쳐서만 들어오는 `webview2-com` 을 직접 의존해야 하고, Windows 에서만 컴파일되는 코드가 늘어난다. 위 방법은 데스크톱 어디서나 같은 코드로 돈다.
  - 판단은 `viewer_registry/liveness.rs` 와 `viewer_registry/liveness/hidden_window.rs` 에 있고 단위 테스트로 덮었다. 그 판단대로 창을 보이고 없애는 쪽(`viewer/desktop.rs`, `viewer/desktop/failure.rs`, `viewer/desktop/page_watch.rs`)은 창이 있어야 도는 줄이 많아 단위 테스트가 덮지 못한다(아래 「확인한 것(연결)」).
  - 아래의 macOS 측정 둘은 창을 숨긴 채로 만들기 전의 빌드에서 한 것이다. 그 뒤로 다시 재지 않았다.
  - macOS(27)에서 확인용 빌드의 전체 화면 Viewer 창을 대역 페이지(127.0.0.1)로 띄워 쟀다. 그대로 둔 멀쩡한 창은 1초마다 본 50번 모두 `connected` 이고 전체 화면이었다. 8초부터 40초까지 답을 멈춘 페이지는 멈춘 지 약 17초 뒤에 `failed` 가 되면서 전체 화면에서 나왔고, 다시 답하자 `connected` 로 돌아왔으며 창은 평소 창으로 남았다. 전체 화면인 채 뒤쪽 Space 에 둔 창도 50초 동안 `failed` 가 되지 않았다. 저마다 한 번씩 돌렸고, 그림은 캔버스로 만든 것이라 실제 호스트의 화면으로는 보지 못했다.
  - macOS(27)에서는 앱이 아닌 임시 프로그램으로 물음만 확인했다. 같은 wry 0.58.2 의 WKWebView 를 보이지 않는 창에 띄웠더니 `window.__tailpilot` 이 있는 문서는 `1`, 없는 문서는 `0` 을 답했다. 첫 탐색이 자리 잡기 전의 물음과 페이지 프로세스를 죽인 뒤의 물음에는 답이 오지 않았다. 한 번도 보인 적 없는 창이 90초 동안 5초마다의 물음 18번에 모두 답했다.
  - Windows 에서는 아무것도 재 보지 않았다. 죽은 WebView2 프로세스와 그 오류 화면이 위에 적은 대로 답하는지(답하지 않거나 `0`)는 WebView2 의 문서와 wry 0.58.2 의 코드에서 읽은 것이다. 새 창이 `about:blank` 에서 시작한다는 것은 기억에서 적은 것이다. 답이 없는 창에 묻는 호출이 오류를 돌려주면 tauri 가 물을 때마다 오류 한 줄을 로그에 남길 수 있다.
- **전체 화면에서 나오기.** Viewer 에서 누른 키는 원격 컴퓨터로 가야 하므로 Esc 나 F11 은 쓰지 않는다. 나오는 길은 아래와 같고, 길마다 실제 창에서 확인했는지를 적는다.
  - **저절로(macOS, Windows, Linux).** 전체 화면인 창의 페이지가 실패하면 셸이 그 창을 평소 창으로 되돌리고 페이지에 알린다. 실패는 페이지가 `failed` 를 보고했을 때와 위의 페이지 감시가 답이 없다고 판정했을 때다. Windows 에서는 답이 없다고 판정한 창을 되돌리지 않고 닫으므로, 아래에서 답하지 않는 페이지를 두고 적은 것은 macOS 와 Linux 의 일이다. 화면에 나온 뒤 원격 화면을 한 번도 보이지 못하고 실패한 창도 같다. 호스트의 문서가 아예 뜨지 못한 창은 화면에 나오지 않은 채로 없어지고, 처음 받아들인 보고가 `failed` 인 창은 처음부터 창으로 보이므로(위 「여는 방식」) 되돌릴 것이 없다. 페이지가 보고한 실패는 연결 한 번에 한 번만 되돌린다. 되돌린 뒤에 사용자가 스스로 다시 전체 화면으로 들어가면, 그 창이 다시 `connected` 가 될 때까지는 페이지가 또 실패를 보고해도 되돌리지 않는다(살아 있는 페이지에는 전체 화면 단추와 단축키가 있다). 페이지가 답하지 않게 됐을 때는 다르다. 죽은 페이지에는 단추도 단축키도 없으므로, 앞서 되돌린 적이 있어도, 이미 실패로 보이던 창이어도 전체 화면이면 되돌린다. 그 판정은 답이 끊길 때마다 한 번뿐이라 되풀이해 되돌리지 않는다. 전체 화면이 아닌 창은 건드리지 않는다. 확인하지 못했다(판단은 단위 테스트로 덮었다).
  - **단축키 Ctrl+Alt+Enter(Windows, Linux).** 창의 전체 화면을 켜고 끈다. `shim/fullscreen-shortcut.js` 가 원본보다 먼저 듣고 원격으로 보내지 않는다. 호스트의 문서가 떠 있는 동안에만 듣는다. 페이지가 죽었으면 듣지 않는다. 그때 Windows 에서는 페이지 감시가 그 창을 닫고, 그 전에 나오는 길은 트레이 메뉴다(Linux 는 「저절로」). 실제 Windows 11 PC 에서 확인용 빌드로 들어가고 나오는 것을 확인했다. 페이지가 죽었을 때는 보지 못했다.
    - 고른 까닭: 원본은 `#stage` 와 `window` 의 `keydown`·`keyup` 을 모두 원격으로 보내고, 스스로 쓰는 키는 Windows 호스트의 Ctrl+Alt+End·Delete(보안 키 보내기)뿐이다. Ctrl+Alt+Enter 는 Windows 와 Linux 가 따로 쓰지 않고, 어느 키보드에나 있고, 가상 머신과 원격 화면 프로그램들이 전체 화면 전환에 써 온 키다. 원격에서 이 키를 쓰는 프로그램(일부 편집기)에는 이 창으로 그 키를 보낼 수 없다.
    - Shift 나 Meta 가 같이 눌렸거나 AltGr 로 눌린 것(Windows 는 AltGr 을 Ctrl+Alt 로 알린다)은 단축키가 아니다. AltGr 이 있는 자판에서는 왼쪽 Alt 로 누른다. 듣는 키는 Enter 둘뿐이라 글자를 치는 조합은 어느 자판에서도 건드리지 않는다. 누르고 있어 되풀이되는 키는 한 번만 듣는다. 먼저 누른 Ctrl 과 Alt 는 단축키가 될지 알 수 없을 때 이미 원격으로 갔고, Enter 의 누름과 되풀이와 뗌만 보내지 않는다. 수식 키를 먼저 떼도 그 Enter 는 뗄 때까지 보내지 않는다(보내면 원격에서 Alt+Enter 나 Ctrl+Enter 가 된다). 단축키가 되기 전부터 눌려 있던 Enter 는 원본이 이미 받았으므로 그 되풀이와 뗌을 그대로 넘긴다. 셸이 넣는 키(`window.__tailpilot.key`)는 단축키로 듣지 않는다.
    - macOS 에는 넣지 않는다. 포인터를 위로 올리면 제목 막대가 나오는 길이 페이지와 상관없이 있다. Control+Option+Return 은 널리 쓰는 창 정리 앱들이 「최대화」에 쓰는 키라 원격 Mac 으로 가야 한다.
  - **안내(Windows, Linux).** 창이 전체 화면이 될 때마다 같은 스크립트가 화면 위쪽에 「Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다」 / `Press Ctrl+Alt+Enter to exit full screen` 을 4초 동안 보인다. 언어는 첫 화면과 같은 규칙(`navigator.language`)이다. shim 이 Viewer 에 넣는 하나뿐인 UI 다. 포인터 입력을 받지 않고, 원본 요소 안이 아니라 `<html>` 바로 아래에 두고, 전체 화면에서 나오면 바로 치운다. Android 에는 이 스크립트를 넣지 않으므로 작은 창(PIP)에도 나오지 않는다. 확인하지 못했다(jsdom 테스트뿐이다).
  - **Viewer 의 전체 화면 단추(macOS, Windows, Linux).** shim 이 `viewer_set_fullscreen { on: false }` 를 불러 창을 되돌린다. 페이지가 살아 있을 때만 있다. Windows 에서는 확인하지 못했다. macOS 는 확인용 빌드에서 창이 전체 화면으로 열리고, 나오면 보통 창이 되고, 다시 들어가는 것까지 확인했다. 그때 어느 길(이 단추, 제목 막대)로 나왔는지는 적어 두지 않았다.
  - **첫 화면의 줄 메뉴 「연결 끊기」(macOS, Windows, Linux).** `close_viewer` 가 그 장치의 창을 닫는다. 호스트를 확인하는 중이거나 창이 아직 숨어 있는 열기도 이 메뉴로 그만둔다. 전체 화면에서는 첫 화면으로 먼저 가야 한다(macOS 는 Mission Control 이나 ⌘Tab, Windows 는 Alt+Tab 이나 Windows 키). 전체 화면인 창을 이 길로 닫는 것은 확인하지 못했다.
  - **macOS 의 제목 막대.** 포인터를 화면 맨 위로 옮기면 메뉴 막대와 창의 제목 막대가 나온다. 초록 단추로 전체 화면에서 나오고 빨간 단추로 창을 닫는다. 메뉴의 「View > Toggle Full Screen」과 「Window > Close Window」도 같은 일을 한다. 페이지가 죽어도 남는 길이다. 창을 띄워 확인한 기록은 없다(macOS 가 전체 화면 창에 하는 일이다).
  - **Windows 의 트레이 메뉴 「전체 화면 끝내기」.** 전체 화면인 Viewer 창을 모두 평소 창으로 되돌린다(15절). 테두리 없는 전체 화면에는 제목 막대도 닫기 단추도 없지만, Windows 키를 누르면 작업 표시줄과 알림 영역이 나온다. 페이지가 죽었고 페이지 감시가 아직 그 창을 닫기 전(최대 20초)이거나 닫지 못했을 때 쓴다. 확인하지 못했다.
  - **Windows 의 Alt+Tab.** 다른 창으로 간 다음 작업 표시줄의 창 미리 보기에서 닫는다. v0.1.0 을 Windows 11 에서 쓴 사용자가 페이지가 죽은 전체 화면 창을 이 길로 닫았다. 그때는 이 길뿐이었다.
  - 호스트의 페이지가 죽었으면 Viewer 의 단추도 단축키도 없다(호스트의 페이지가 처음부터 뜨지 못한 창은 화면에 나오지 않는다). macOS 는 제목 막대로 나온다. Windows 는 페이지 감시가 최대 20초 안에 그 창을 닫고, 그 전에는 트레이 메뉴나 Alt+Tab 으로 나온다. 페이지 감시와 트레이 메뉴는 Windows 에서 돌려 본 적이 없다. 사용자가 전체 화면을 고르기 전까지는 어느 데스크톱에서나 제목 막대가 남는 최대화한 창으로 연다(12절).
  - 확인했다고 적지 않은 것은 tauri 2.13.1, tauri-runtime-wry 2.14, tao 0.38, wry 0.58.2 의 코드를 읽고 적은 것이다. macOS(27)의 확인용 빌드에서 재 보니, 원본처럼 키를 막는(`preventDefault`) 대역 페이지가 키를 받는 동안 ⌘W, ⌘Q, ⌘H, ⌘M 은 페이지로만 가고 창과 앱에는 듣지 않았다(보통 창에서 넷 모두, 전체 화면에서 ⌘W 와 ⌘Q). 페이지가 막지 않으면 같은 키가 닫기, 종료, 가리기, 최소화를 했다. ⌃⌘F 와 Windows 의 Alt+F4 는 Viewer 가 키를 받는 동안에도 듣는지 모른다.
- 창 제목은 `document.title` 을 따르되 호스트가 알려 준 이름과 같은 규칙으로 다듬어(5절 `text`) 200자까지만 쓴다. `viewer://state` 로 나가는 제목도 같다. 다듬고 남는 글자가 없으면(빈 제목, 보이지 않는 글자뿐인 제목) 창 제목과 기록을 바꾸지 않고 앞선 제목을 둔다.
- LAN 모드에서 토큰이 있으면 첫 주소를 `/t/<토큰>` 으로 열어 호스트가 쿠키를 심게 한다. 그 장치의 창이 이미 화면에 나와 있으면 호스트가 답하는지 확인한 뒤에 그 창을 그 주소로 보내고 앞으로 가져온다. 그 창이 아직 숨어 있으면 건드리지 않고 토큰을 되돌려 둔다(6절의 「토큰」).
- 다운로드는 그 호스트 출처가 주는 파일만 받는다. 다운로드 폴더에 두고, 호스트가 준 이름에 든 폴더는 버리고, 같은 이름이 있으면 `이름 (1).확장자` 처럼 번호를 붙인다.
- **WebView2 의 인자(Windows).** 모든 창에 같은 인자를 넘긴다(값이 다르면 같은 데이터 폴더를 쓸 수 없어 창이 뜨지 않는다). 값은 wry 가 스스로 넘기는 기본값과 같다. WebView2 의 작은 메뉴와 SmartScreen 을 끄는 `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` 과, 소리가 사용자 동작 없이도 나게 하는 `--autoplay-policy=no-user-gesture-required` 다. 테스트가 이 글을 고정한다(`src-tauri/src/browser_args.rs`).
  - 브라우저 기능을 켜는 `--enable-features` 는 넣지 않는다. 코덱은 WebView2 가 Edge 의 기본값대로 협상한다. v0.1.0 은 WebRTC 의 H.265 수신(`WebRtcAllowH265Receive`, `PlatformHEVCDecoderSupport`)을 인자로 켰다. Chromium 은 그 수신을 136 판부터 기본으로 켜지만 Edge 는 아직 켜지 않았다고 한다(Edge 147 을 두고 한 Microsoft Q&A 의 답, 2026년 5월. 직접 재 본 것은 아니다). 그 말대로면 v0.1.0 은 Edge 가 내놓지 않은 길을 켠 것이다.
  - 그 인자를 뺀 까닭: v0.1.0 을 Windows 11 PC 에서 처음 돌렸더니 장치 목록은 뜨는데, Mac 호스트에 연결하면 Viewer 의 페이지가 `STATUS_ACCESS_VIOLATION` 으로 죽었다. 원본의 자동 코덱 선택은 브라우저가 H.265 를 받을 수 있다고 알리고(`RTCRtpReceiver.getCapabilities`), 하드웨어로 매끄럽게 풀 수 있다고 답하고(`mediaCapabilities.decodingInfo`), 호스트가 H.265 를 주면 H.265 를 고른다(`web/codec.js`, `web/session.js`). Mac 호스트는 H.265 를 준다. 원본에는 H.264 로 물러나는 길이 있지만 페이지가 살아서 「프레임이 풀리지 않는다」를 두 번 봐야 듣는다. 프로세스가 죽으면 그 기억도 같이 사라져서, 새로 고쳐도 다시 H.265 를 고른다. 이 인자만 뺀 빌드를 같은 PC 에 설치하자 원격 화면이 정상으로 나왔다.
  - 확인한 것은 PC 한 대에서 인자를 뺀 빌드가 죽지 않았다는 것까지다. 죽는 자리(Edge 의 H.265 수신 경로인지, 그 PC 의 하드웨어 디코더인지)는 재 보지 못했다. 다른 PC 에서 인자를 빼도 죽으면 같은 주소를 그 PC 의 Edge 로 열어 본다. Edge 에서도 죽으면 TailPilot 이 넣은 것(인자, shim)과 무관하다.
- Windows 에서는 Viewer 창의 클립보드 접근을 켜 둔다. 켜 두지 않으면 WebView2 가 Viewer 가 클립보드를 읽을 때마다 권한 창을 띄운다.
- **키 설정.** Mac 과 Windows 는 단축키의 수식 키가 다르고(⌘ 과 Ctrl), 한/영을 바꾸는 키도 다르다. 설정 둘(12절)이 그 차이를 메운다. 둘 다 창을 만들 때의 값이 그 창에 쓰이고, 열려 있는 창에는 닿지 않는다. 조종받는 Mac 에서 듣는 `inputSourceKey` 만 바로 쓰인다.
  - **Ctrl 과 Cmd 맞바꾸기(`swapCtrlCmd`, macOS·Windows·Linux).** 원본 Viewer 에 이 기능이 있다(v2.3.0 이상, 패널의 「Swap Ctrl / Cmd」, 기본은 꺼짐). TailPilot 은 그것을 켜 둘 뿐이다. 본체가 문서가 시작될 때 가장 먼저 localStorage 의 `tailremote.swapCtrlCmd` 를 설정대로 `'1'` 이나 `'0'` 으로 적고, Viewer 가 시작하면서 그 값을 읽는다.
    - 바꾸는 것은 Viewer 다. Control 과 Meta 의 키 코드, 그리고 키·포인터·휠 프레임의 수식 비트를 맞바꾼다. 단축키 표가 아니라 통째로 바꾸는 것이다. Mac 에서 Windows 를 조종하면 ⌘ 이 Ctrl 로, Control 이 Windows 키로 간다. Windows 에서 Mac 을 조종하면 Ctrl 이 ⌘ 으로, Windows 키가 Control 로 간다.
    - Viewer 는 서로 다른 계열일 때만 바꾼다. 보는 쪽이 Mac 이면 Windows·Linux 호스트에, 그 밖이면 Mac 호스트에만이다. Mac 에서 Mac, Windows 에서 Windows 는 값이 켜져 있어도 그대로다. 터치 Viewer 와 Android 에서는 바꾸지 않으므로 Android 의 설정에는 값을 싣지 않는다. v2.3.0 보다 오래된 호스트는 이 값을 읽지 않아 아무것도 달라지지 않는다.
    - 문서가 뜰 때마다 설정값으로 덮어쓴다. Viewer 의 패널에서 바꾼 것은 그 문서가 떠 있는 동안에만 남는다. 그 창에서만 잠깐 끄는 길이기도 하다(예: Windows 에서 Mac 의 터미널에 진짜 Control+C 를 보내야 할 때).
    - 사용자가 누른 키 이벤트는 고치지 않는다. 그래서 Viewer 가 이 컴퓨터의 붙여넣기 단축키를 알아보고 엔진의 붙여넣기를 기다리는 길(아래 「파일 보내기」)이 그대로 남는다. 키 이벤트를 만들어 넣거나 데이터 채널의 프레임을 고치는 방법은 그 길을 끊고 원본의 프레임 형식에 묶이므로 쓰지 않는다.
    - 확인한 것: 값을 적는 때와 조건은 jsdom 테스트(`shim/__tests__/swap.test.js`)로 본다. 원본 v2.4.0 의 `web/input.js` 를 jsdom 에 그대로 올려, 이 값이 켜져 있으면 Mac 에서 누른 ⌘V 가 Windows·Linux 호스트로 Ctrl+V 로, Windows 에서 누른 Ctrl+V 가 Mac 호스트로 ⌘V 로 나가고 같은 계열끼리는 그대로인 것을 프레임으로 보았다. macOS(27)의 확인용 빌드에서는 실제 Viewer 창을 대역 페이지로 띄워, 이 값이 페이지의 첫 스크립트보다 먼저 들어가 있는 것을 보았다(16번 읽음: 기본값 `1`, 끈 설정 `0`, 저장소에 남은 반대 값도 덮어썼다). 맞바뀐 키가 원격 컴퓨터에 실제로 도착하는 것은 보지 못했다.
  - **Mac 의 입력 소스 전환 키(`inputSourceKey`, Windows).** Windows 키보드의 Caps Lock 과 한/영 키로는 원격 Mac 의 한/영이 바뀌지 않는다. Mac 호스트는 Caps Lock 을 키 이벤트로 넣는데 macOS 는 그 이벤트로 입력 소스를 바꾸지 않고, 한/영 키는 오른쪽 Option 이나 가나 키로 도착한다. 그래서 `shim/key-remap.js` 가 그 두 키를 삼키고 Control+Space(macOS 의 「이전 입력 소스 선택」)를 대신 넣는다.
    - **호스트가 Mac 인지.** 스크립트가 문서가 시작될 때 Viewer 가 하는 것과 같은 요청(`GET /api/status`, `cache: 'no-store'`)을 한 번 보내 `platform` 이 `macos` 인지 본다. 답을 받지 못하면(LAN 모드에서 토큰을 넣기 전의 401) 원격 화면에 키나 마우스 단추가 눌릴 때 다시 묻되 2초에 한 번을 넘지 않는다. 답을 알면 더 묻지 않는다. 셸이 아는 OS 는 쓰지 않는다. 주소로 추가한 장치는 그 값이 비어 있고, 호스트의 페이지가 새 창을 열 때는 장치 정보가 없다. Mac 인 것을 알기 전과 Mac 이 아닐 때는 키도 Caps Lock 상태도 건드리지 않는다. 쿠키 없는 요청은 호스트의 인증 실패 횟수에 들지 않는다(세 호스트의 소스에서 읽었다). 예전 토큰의 쿠키가 남아 있을 때는 다르다. 세 호스트 모두 틀린 쿠키가 실린 요청을 실패로 세므로, 그 창을 열 때 Viewer 의 요청에 더해 이 요청도 한 번 세어진다(1분에 5번이 한도다). 호스트가 첫 답에서 그 쿠키를 지우므로 그 뒤의 요청은 세어지지 않는다.
    - **듣는 키.** `code` 가 `CapsLock` 이거나 `key` 가 `HangulMode` 인 키다(한/영 키는 자판에 따라 `code` 가 `Lang1` 이거나 `AltRight` 다). 원격 화면(`#stage`) 안이거나 아무것도 포커스를 갖지 않았을 때, 곧 Viewer 가 원격으로 보낼 수 있는 키일 때만 듣는다. 토큰 입력란과 패널 안의 요소에서 누른 것은 건드리지 않는다. Viewer 보다 조금 넓게 듣는다. Viewer 는 포커스 없는 키를 패널이 열려 있거나 연결 안내가 떠 있는 동안에는 보내지 않는데, 스크립트는 그 둘을 보지 않는다(그 요소들의 id 까지 계약에 넣지 않으려는 것이다). 그래서 그때 누른 Caps Lock 도 Control+Space 가 된다. 누름, 누르고 있어 되풀이되는 것, 뗌을 모두 삼켜서 Viewer 가 보지 못한다. Mac 인 것을 알기 전에 Viewer 가 이미 받은 누름의 뗌은 삼키지 않는다(삼키면 원격에 눌린 채로 남는다). 되풀이는 처음 누름이 어디로 갔든 삼킨다. 다른 입력란에서 누른 채 원격 화면으로 옮겨 온 Caps Lock 의 되풀이를 넘기면 Viewer 가 그것을 Caps Lock 누름으로 보내기 때문이다.
    - **보내는 것.** 처음 누를 때 한 번, `window.__tailpilot.key` 로 수식 키 누름, Space 누름, Space 뗌, 수식 키 뗌을 한꺼번에 넣는다. 넷을 한 번에 넣으므로 창이 포커스를 잃어도 원격에 눌린 채 남는 키가 없다. 누르고 있어도 한 번뿐이다. Shift, Ctrl, Alt, Windows 키와 같이 눌렸으면 삼키기만 하고 보내지 않는다(보내면 Mac 에서 다른 단축키가 된다). 한/영 키가 오른쪽 Alt 로 알려지는 자판에서 그 키 자신은 같이 눌린 Alt 로 세지 않는다.
    - **Control 로 넣을지 Meta 로 넣을지.** Viewer 가 Ctrl 과 Cmd 를 맞바꾸는 중이면 Control 로 넣은 것이 Command 가 되어 Mac 에 Command+Space(Spotlight)가 간다. 그때는 Meta 로 넣어 Viewer 가 Control 로 바꾸게 한다. Viewer 가 맞바꾸는지는 Viewer 와 같은 판단으로 안다. 스크립트가 `Storage.prototype` 의 `getItem`·`setItem` 을 감싸 `tailremote.swapCtrlCmd` 의 읽기와 쓰기를 지켜보므로(값은 그대로 넘긴다), 그 문서의 Viewer 가 메모리에 가진 값을 그대로 안다. 저장소를 지금 읽는 것으로는 알 수 없다(같은 호스트의 다른 창이 그 뒤에 바꿨을 수 있다). 여기에 터치 Viewer 가 아닌지(`<body>` 의 `touch-mode`)와 Viewer 의 `canSwapCtrlCmd` 규칙을 더한다. 읽은 적이 없으면 그 기능이 없는 오래된 Viewer 이므로 Control 로 넣는다. 저장소를 감쌀 수 없는 문서에서는 스크립트가 아무것도 걸지 않아 모든 키가 예전처럼 간다.
    - **Caps Lock 상태.** Windows 는 Caps Lock 을 누를 때마다 그 상태를 켜고 끈다. 페이지는 막을 수 없다. Viewer 는 그 상태를 키·포인터·휠 프레임에 실어 보내고 Mac 은 그대로 대문자를 친다. 그래서 호스트가 Mac 인 동안 `KeyboardEvent`·`MouseEvent` 의 `getModifierState('CapsLock')` 이 거짓을 답하게 한다. 다른 이름(전체 화면 단축키가 AltGr 을 가려내는 `AltGraph` 등)은 엔진의 답을 그대로 넘긴다. 셸이 일부러 넣는 Caps Lock 상태(`window.__tailpilot.key` 의 비트 16)는 그대로 간다.
    - **Mac 쪽에서 해 둘 것.** 둘 가운데 하나다. 그 Mac 에 TailPilot 이 떠 있거나(아래 「조종받는 Mac 에서 입력 소스 바꾸기」), macOS 의 「이전 입력 소스 선택」(⌃Space) 단축키가 켜져 있어야 한다(시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스). 둘 다 아니면 Control+Space 가 그냥 앱으로 간다. 설정의 안내문이 이것을 적는다. 안내문에 적은 메뉴 이름(「키보드」, 「키보드 단축키」, 「입력 소스」, 「이전 입력 소스 선택」 / `Select the previous input source`)은 macOS 27 의 키보드 설정에 든 한국어·영어 문구와 맞춰 보았다. 설정 화면을 열어 본 것은 아니다.
    - **잃는 것.** 이 설정이 켜져 있는 동안 Windows 에서 Mac 으로 Caps Lock 을 보낼 수 없다(대문자는 Shift 로 친다). 이 PC 의 Caps Lock 표시등은 누를 때마다 바뀐다(한/영 키는 그렇지 않다). 한국어를 쓰지 않는 사용자에게도 기본으로 켜져 있어, 그 사용자의 Caps Lock 도 Control+Space 가 된다.
    - **확인한 것.** jsdom 테스트(`shim/__tests__/key-remap.test.js`)가 원본의 키 처리를 줄여 옮긴 가짜 페이지로 원격에 나가는 프레임을 본다. 같은 것을 원본 v2.4.0 과 v2.5.0 의 `web/input.js` 를 그대로 올린 jsdom 에서도 돌려, Viewer 가 맞바꾸든 아니든, 패널에서 바꾼 뒤든, 터치 Viewer 든 Mac 에 나가는 것이 Control+Space 인 것을 보았다. 실제 Windows PC 에서 누른 Caps Lock 으로는 Mac 의 한/영이 바뀐다(사용자 확인). 한/영 키는 WebView2 에서 눌러 보지 않았고, 두 키가 위에 적은 `code`·`key` 로 오는지, 뗌이 오는지는 원본의 처리(`hangulDegradedKeys`)에서 미루어 적은 것이다. 호스트가 넣는 것과 같은 순서로 넣은 키로는, 두 단축키(이전·다음 입력 소스)가 꺼진 Mac 에서 아무것도 입력 소스를 바꾸지 못했다(Control+Space, Caps Lock 세 가지 꼴, fn, 지구본, Lang1, Lang2).
  - **조종받는 Mac 에서 입력 소스 바꾸기(`inputSourceKey`, macOS).** 단축키 설정은 Mac 마다 다르고 원격에서는 알 수 없다. 그래서 조종받는 Mac 에 떠 있는 TailPilot 이 Control+Space 를 받아 직접 바꾼다(`src-tauri/src/input_source.rs` 가 규칙, `input_source/macos.rs` 와 `macos/ffi.rs` 가 macOS 를 부르는 곳). 보내는 쪽과 주고받는 것은 그대로다.
    - **쥐는 때.** 넷이 모두 맞는 동안에만 Control+Space 를 단축키로 등록한다(Carbon 의 `RegisterEventHotKey`, 권한이 필요 없고 그 키는 앞의 앱으로 가지 않는다). 이 Mac 이 조종받는 중이고, 설정이 켜져 있고, 고를 수 있는 키보드 입력 소스가 둘 이상이고, 켜져 있는 macOS 단축키 가운데 Control+Space 가 없을 때다. 하나라도 어긋나면 놓는다. 그래서 조종받지 않을 때 편집기 등이 쓰는 Control+Space 는 그대로다. macOS 의 단축키가 켜져 있으면 macOS 가 바꾸므로 쥐지 않는다(같이 바꾸면 두 번 바뀐다). 단축키를 읽지 못했을 때도 쥐지 않는다.
    - **조종받는 중인지.** TailRemote 는 보는 사람이 하나라도 있는 동안 전원 확인(power assertion) `Active TailRemote remote desktop session` 을 쥔다. 첫 세션을 만들 때 쥐고 마지막 세션이 끝날 때 놓는다. 여러 사람이 보아도 하나이고, 끊긴 연결은 호스트가 그 세션을 접을 때 놓인다(원본 v2.4.0 과 v2.5.0 의 `PlatformPower.swift`, `MediaEngine.swift` 에서 읽었다). `IOPMCopyAssertionsByProcess` 로 권한 없이 읽는다. 이름이 비슷한 `TailRemote remote desktop session` 은 화면만 깨울 때도 30초 동안 쥐므로 세지 않는다. 이름은 원본 계약(`localHost.macos.sessionAssertion`)에 있다.
    - **살피는 값.** 확인이 바뀌었다는 알림(`com.apple.system.powermanagement.assertions` 와 `….anychange`)은 앱에 오지 않았다(만들고 놓기를 두 번 해 보았다). 그래서 1초마다 읽는다. 함수만 재면 한 번에 약 0.3ms 다(TailRemote 가 떠 있는지 0.17ms, 확인 읽기 0.14ms. 개발 빌드의 셸에서는 모두 1.5ms). 창이 보이지 않는 채로 3분을 두어도 간격이 늘어나지 않았다(가장 긴 것이 1.004초). TailRemote 가 떠 있지 않으면 5초마다 그것만 본다(1.5μs). macOS 의 단축키 목록은 읽는 데 약 3ms 걸려, 조종이 시작될 때와 조종받는 동안 5초마다만 읽는다. 조종받는 동안 그 단축키를 켜거나 끄면 그만큼 늦게 안다.
    - **무엇으로 바꾸는가.** 바로 앞에 쓰던 입력 소스로 간다. macOS 의 「이전 입력 소스 선택」과 같다. 바뀔 때마다 오는 알림(`kTISNotifySelectedKeyboardInputSourceChanged`)으로 마지막 둘을 기억한다. 앞에 쓰던 것을 모르거나 지워졌으면 영문에서는 영문이 아닌 첫째로, 그 밖에서는 첫 영문으로 간다.
    - **두 번 고르기.** 뒤에 있는 앱이 입력 소스를 고르면 앞에 있는 앱이 반만 따라올 때가 있다. WKWebView 의 입력란에서는 한 번만 고르면 한글이 자모로 풀려 나왔다(20번 가운데 20번). 같은 것을 20ms 뒤에 한 번 더 고르면 조합된다. 간격이 10ms 이하면 듣지 않을 때가 있었고, 세 번 고르거나 더 늦게 골라도 나아지지 않았다.
    - **남은 문제.** 두 번 골라도 가끔 앞의 앱이 입력기를 부르지 않는다. 메뉴 막대와 앱이 아는 입력 소스는 한국어인데 영문이 그대로 나온다. 한 번 더 바꿨다 돌아오거나 포커스를 옮기면 풀린다. 앱이 스스로 바꿀 때는 60번 가운데 한 번도 없었다. 보이지 않는 창으로 포커스를 잠깐 옮기는 방법(다른 도구들이 쓴다)도 재 보았는데 36번 가운데 한 번 남았고, 열려 있는 팝업이 닫힐 수 있어 쓰지 않는다.
    - **확인한 것.** 식별자만 다른 개발 빌드를 창이 보이지 않게 뒤에 두고, 앞의 창에 호스트와 같은 순서의 키(`CGEvent`, HID 단계)를 넣어 글자를 쳤다. 한국어로 바꾼 뒤 「가가」가 나온 것이 WKWebView 에서 140번 가운데 126번, NSTextView 에서 100번 가운데 94번이고, 나머지는 위의 남은 문제다. 영문으로 돌아온 240번은 모두 맞았다. 조종받지 않을 때는 같은 키가 앞의 창으로 가고 입력 소스가 그대로였다. 0.4초마다 바꾼 것이고, 1.3초마다 바꾼 WKWebView 의 20번은 모두 맞았다. 확인을 만든 뒤 키를 쥐기까지 0.3~0.5초, 놓은 뒤 놓기까지 0.03~1.0초, 설정을 바꾼 뒤 0.1초쯤이다. 실제 TailRemote 세션이 있을 때 스스로 쥐고 끝나자 놓는 것도 보았다. Windows PC 에서 누른 Caps Lock 으로 이 길 전체를 지나 한/영이 바뀌는 것은 사용자가 v0.1.1 로 확인했다. 몇 번에 한 번 빠지는지는 재지 않았다.
- **파일 보내기.** 파일을 원격으로 보내는 것은 원본 Viewer 다. TailPilot 은 Viewer 의 두 길이 막히지 않게 하고, 그 요청이 지나갈 때 이름을 고치고, 붙여 넣은 파일의 진행을 알린다. 예외는 붙여 넣은 폴더 하나다. 그 안의 파일은 넣은 스크립트가 원본과 같은 주소로 올린다. 파일은 엔진이 읽어 보내고, 스크립트는 내용을 보지 않는다.
  - **붙여넣기.** Viewer 는 이 컴퓨터의 붙여넣기 단축키(Mac 은 ⌘V, 그 밖은 Ctrl+V)를 막지 않고 엔진의 `paste` 이벤트를 80ms 기다린다. 그 이벤트에 파일이 있으면 호스트에 올려 원격의 클립보드에 둔 다음 V 를 보낸다. 다른 단축키로 한 붙여넣기는 글자만 간다(그 길은 `navigator.clipboard` 를 읽고, shim 의 다리는 글자만 준다).
    - 서로 다른 계열일 때는 그 단축키가 원격에서 붙여넣기가 아니다. Mac 의 ⌘V 는 Windows 에 Windows 키+V 로 도착한다. 「Ctrl 과 Cmd 맞바꾸기」가 켜져 있으면 ⌘V 가 Ctrl+V 로 도착하므로 파일을 올린 뒤의 붙여넣기가 원격에서 듣는다. v0.1.0 에서 Mac 의 파일이 Windows 에 붙지 않은 까닭이 이것이라고 본다(소스를 읽고, 원본의 `web/input.js` 를 jsdom 에 올려 프레임으로 확인했다).
    - macOS 에서 ⌘V 가 WKWebView 의 붙여넣기가 되려면 앱 메뉴에 「Edit > Paste」가 있어야 한다. tauri 가 넣는 기본 메뉴에 있고, 앱은 그 메뉴를 끄거나 바꾸지 않는다. `src-tauri/src/tests.rs` 가 소스에서 그것을 지킨다.
    - 원본의 한계가 그대로 있다. 올리는 동안 원격으로 가는 입력이 모두 기다린다. 키만이 아니라 마우스의 움직임, 누름, 휠도 같은 줄에 서고(`web/input.js` 의 `enqueue`), 다 올리면 V 뒤에 차례로 나간다. 창이 포커스를 잃으면 취소되고 기다리던 입력은 버려진다. 10초 동안 전송이 멈추면 포기한다.
  - **폴더 붙여넣기.** 원본은 끌어 놓은 폴더는 안의 파일까지 올리지만, 붙여 넣은 폴더는 크기가 0인 파일로 보고 올린다. `shim/folder-paste.js` 가 그 자리에 끼어든다.
    - `paste` 이벤트를 원본보다 먼저 듣고(캡처 단계의 `window`, 막지 않는다) 어느 것이 폴더인지 `webkitGetAsEntry()` 로 본다. 엔진은 이벤트 동안에만 알려 준다. 폴더가 있으면 그 이벤트의 `clipboardData.files` 를, 폴더의 자리만 빈 대역 파일로 바꾼 목록으로 덮는다. 폴더가 없으면 아무것도 바꾸지 않는다.
    - 원본이 대역을 올리려 하면 그 요청을 보내지 않고 붙들어 둔다. 폴더 안의 것을 끌어 놓은 폴더와 똑같은 요청으로 올린다. 같은 `X-Transfer-Id`, 파일마다 `X-Relative-Path: 폴더/하위/파일`, 빈 폴더는 `X-Entry-Type: directory`, 작은 것부터 한꺼번에 둘까지다. 이름은 `file-transfer.js` 를 거쳐 완성형으로 나간다. `.DS_Store` 는 보내지 않는다.
    - 다 올리면 붙든 요청에 성공과 폴더의 자리(`<전송 id>/<폴더 이름>`)를 답한다. 클립보드에 두는 요청과 V 는 원본이 평소대로 보낸다. 세 호스트 모두 폴더의 자리를 클립보드에 둔다(Windows 는 CF_HDROP).
    - 붙든 요청을 맨 위 폴더의 `X-Entry-Type: directory` 로 호스트에 보내고 그 답을 쓰지 않는 까닭: 이미 있는 폴더라도 세 호스트가 같은 자리를 답하지만, 상대 경로가 없는 이름은 따로 다듬는다. 앞뒤에 빈칸이 있는 이름은 안의 파일이 간 곳과 다른 빈 폴더가 되고, Linux 호스트는 `%` 가 든 이름을 두 번 푼다. 그래서 원본이 끌어 놓은 폴더에 쓰는 자리를 그대로 답한다.
    - 원본의 시계 둘(10초)은 진행 이벤트의 `loaded` 가 달라질 때마다 다시 간다. 바이트가 가거나, 하나를 다 보내거나, 폴더의 목록을 읽을 때마다 붙든 요청에 진행 이벤트를 낸다. 정말로 10초 멈추면 원본이 끊는다.
    - 원본이 붙든 요청을 끊으면(창이 포커스를 잃음, 페이지를 떠남, 멈춤) 우리 요청도 모두 끊고 원본에 `abort` 를 알린다. 하나라도 실패하면 나머지를 끊고 호스트가 준 까닭을 붙든 요청의 답으로 돌려주어 원본이 알리게 한다. 클립보드에는 아무것도 놓이지 않는다. 그때까지 올라간 파일은 호스트의 임시 폴더에 남고 호스트가 스스로 지운다.
    - 원본은 이름, 크기, 날짜가 지난번과 같은 것은 다시 보내지 않는데, 폴더의 날짜는 안의 파일이 바뀌어도 그대로일 수 있다. 그래서 대역의 날짜를 붙여 넣은 때로 적어 언제나 다시 보낸다. 바뀐 것이 없어도 다시 보낸다.
    - 알려진 한계: 폴더를 보내는 동안 원격 화면을 조작할 수 없다. 위에 적은 대로 원본이 입력을 모두 줄 세우기 때문이고, 큰 폴더면 그만큼 길다. 큰 폴더는 끌어 놓는 편이 낫다. macOS 의 엔진(WebKit)은 폴더 안의 숨긴 파일(점으로 시작하는 이름)과 심볼릭 링크를 목록에 넣지 않으므로 그것들은 말없이 빠진다. 끌어 놓기도 같다.
  - **이름.** macOS 는 파일 이름의 한글을 자모로 풀어서(NFD) 주고, Windows 호스트는 받은 이름 그대로 저장해 탐색기에 자모가 따로 보인다. `shim/file-transfer.js` 가 올리기 요청의 `X-Filename`·`X-Relative-Path` 헤더를 완성형(NFC)으로 바꿔 보낸다. 붙여넣기와 끌어 놓기 모두 같다.
    - 원본은 끌어 놓은 폴더의 자리를 자기가 가진 풀린 이름으로 만들어 `/api/clipboard` 의 `files` 에 넣는다. 그것도 똑같이 바꾸지 않으면 호스트가 그 폴더를 찾지 못한다. `X-Destination-Path` 는 원격 컴퓨터에 이미 있는 폴더의 경로라 그대로 둔다.
    - 이미 완성형인 이름은 한 글자도 다르지 않게 나간다. 원격에서 이 기기로 받는 파일의 이름은 고치지 않는다.
  - **붙여 넣은 파일의 안내.** 원본은 붙여 넣은 파일의 진행도 성공도 취소도 알리지 않는다(실패만 알린다). 그래서 같은 스크립트가 화면 위쪽 가운데에 글로 알린다. 끌어 놓은 파일은 원본에 진행 표시가 있어 알리지 않는다. 둘은 상대 경로 헤더가 있는지로 가른다.
    - 250ms 가 지나도 가는 중이면 「파일을 보내는 중: report.pdf 42%」(폴더는 「폴더를 보내는 중: 사진 12/120」), 원격의 클립보드에 놓이면 「파일을 보냈습니다: report.pdf」(폴더는 「폴더를 보냈습니다: 사진」, 여럿이면 「파일 3개를 보냈습니다」)를 3초, 창이 포커스를 잃어 취소되면 「파일 보내기가 취소됐습니다」를 4초 동안 보인다. 실패하면 우리 글은 치우고 원본의 오류 안내에 맡긴다.
    - 원본의 도구 막대와 전체 화면 안내보다 아래(위에서 72px)에 두어 셋이 겹치지 않는다. 포인터 입력도 포커스도 받지 않는다. 원격 화면이 포커스를 잃으면 원본이 붙여넣기를 취소한다.
    - 알려진 것: 같은 파일을 다시 붙여 넣으면 아무 글도 뜨지 않는다. 원본이 앞서 보낸 것과 같은 파일은 다시 올리지 않고 붙여넣기 키만 보내기 때문이다.
  - **끌어 놓기.** Viewer 는 창에 끌어 놓은 파일과 폴더를 DOM 의 `dragenter`·`dragover`·`drop` 으로 받아, 다운로드 폴더·바탕 화면·클립보드 가운데 놓은 곳이나 원격 화면에서 놓은 자리의 폴더로 올린다. 진행 표시와 취소가 있어 큰 파일에 맞다. tauri 는 기본으로 창에 끌어 놓은 것을 스스로 받아 창 이벤트로 바꾸고 페이지에는 주지 않는다(wry 0.58.2: macOS 에서는 WKWebView 의 끌어 놓기 메서드를 엔진에 넘기지 않고, Windows 에서는 WebView2 에 `SetAllowExternalDrop(false)` 를 걸고 드롭 대상을 바꿔 끼운다). 그래서 Viewer 창을 만들 때만 그 처리기를 끈다(`disable_drag_drop_handler`). 목록 창은 그대로 둔다. Viewer 창에 tauri 의 끌어 놓기 이벤트가 오지 않게 되지만 쓰는 곳이 없다. 네이티브 쪽에 남는 것은 하나다. macOS 에서 wry 는 처리기가 없어도 끌어 온 항목의 경로 목록을 읽고(창에 들어올 때와 놓을 때) 버린 다음 엔진에 넘긴다(wry 0.58.2 의 `drag_drop.rs`). 파일의 내용은 읽지 않고, 그 목록은 어디에도 전해지지 않는다.
  - **받지 않은 드롭.** Viewer 는 연결됐고 파일일 때만 기본 동작을 막는다. 그 밖의 드롭은 엔진의 기본 동작으로 가서, 엔진이 그 파일의 주소(`file:`)로 창을 옮기거나 새 창으로 열려고 할 수 있다. 둘 다 위의 탐색 규칙과 새 창 규칙을 거친다. 그 주소는 호스트의 출처가 아니라 창에 뜨지 않고, 웹 주소가 아니라 기본 브라우저로도 넘어가지 않는다(`viewer/desktop.rs` 와 `viewer.rs` 의 테스트). 다른 앱에서 끌어 온 웹 링크를 놓았을 때 엔진이 그 주소로 가려 하면, 같은 규칙에 따라 창은 그대로 두고 기본 브라우저가 그 링크를 연다. 엔진이 받지 않은 드롭에 실제로 무엇을 하는지는 두 엔진 어디서도 해 보지 않았다.
  - **넘어가는 것.** 호스트의 페이지가 받는 것은 사용자가 그 창에 붙여 넣거나 끌어 놓은 파일뿐이고, 브라우저로 그 호스트를 열었을 때와 같다. 폴더를 붙여 넣거나 끌어 놓으면 그 안의 파일이 모두 호스트로 간다. LAN 모드(평문 HTTP)에서는 파일도 암호화 없이 간다.
  - **만들지 않은 것.** 클립보드의 파일 목록을 네이티브로 읽어 페이지에 넘기거나 셸이 직접 올리는 길. 호스트의 페이지가 이 기기의 파일을 읽게 하는 새 입구가 되고, 원본의 올리기 절차를 따로 따라가야 한다. Android 에는 파일을 보내는 길이 없다(터치 Viewer 의 붙여넣기는 `paste` 이벤트를 거치지 않는다).
  - **확인한 것.** 셸이 넣는 스크립트가 붙여넣기 단축키와 `paste`·`drop` 이벤트를 삼키지 않는다는 것은 jsdom 테스트(`shim/__tests__/files.test.js`)로 본다. 이름과 안내는 jsdom 테스트(`shim/__tests__/file-transfer.test.js`)와, 데스크톱 Chrome 에서 원본 v2.4.0 의 올리기 코드를 그대로 불러 가짜 호스트에 올려 본 것으로 확인했다. v2.5.0 은 올리기 코드가 v2.4.0 과 같다. 그 페이지에서는 풀린 한글 이름의 파일 하나를 붙여 넣어 이름, 안내의 자리, 첫 보고를 보았다. 폴더 붙여넣기는 jsdom 테스트(`shim/__tests__/folder-paste.test.js`)와, macOS(27)의 WKWebView 에서 원본 v2.4.0 의 `input.js`·`transfer.js`·`transfer-queue.js` 를 그대로 불러 가짜 호스트에 올려 본 것으로 확인했다(시험용 클립보드를 썼다). 하위 폴더, 빈 폴더, 빈 파일, 6MB 파일, 파일 130개가 든 폴더, 풀린 한글 이름이 빠짐없이 완성형으로 도착했고, 같은 폴더를 원본의 끌어 놓기로 보낸 요청과 헤더, 크기, 차례가 같았다. 안의 파일만 고친 뒤의 다시 보내기, 취소, 호스트의 거절, 보내는 동안 마우스 입력이 기다리는 것도 보았다. 같은 원본 코드와 가짜 호스트를 macOS(27)에서 띄운 확인용 빌드의 Viewer 창에서도 돌렸다. 앱의 이벤트 줄에 ⌘V 를 넣어 파일 하나와 폴더의 붙여넣기, 안내, 앱을 옮겨 갔을 때의 취소를 보았다(시험용 클립보드). 보내는 사이에 지워진 파일은 WebKit 이 오류를 알리지 않아, 10초 뒤 원본이 끊고 네트워크 오류를 알린다. WebView2 와 실제 호스트에서는 해 보지 않았다. WebView2 가 붙여 넣은 폴더를 알려 주지 않으면 예전처럼 원본이 하는 대로 간다. 끌어 놓기 처리기를 껐을 때 두 엔진이 드롭을 페이지에 준다는 것은 tauri 2.13.1, tauri-runtime-wry 2.14.0, wry 0.58.2 의 코드를 읽은 것이다. macOS(27)의 확인용 빌드에서는 실제 Viewer 창을, 원본 v2.4.0 의 키·붙여넣기 규칙을 옮긴 대역 페이지로 띄워 쟀다. 일반 클립보드에 파일 URL 을 올리고 앱의 이벤트 줄에 ⌘V 를 넣자 75번 모두 `paste` 이벤트가 80ms 안에 왔다(1 ~ 67ms, 가운데값 7ms). `clipboardData.files` 는 파일 하나면 1개, 둘이면 2개, 글자만 있으면 0개였고 페이지가 파일의 바이트를 읽었다. 새로 연 창의 첫 누름은 18번 가운데 3번이 57 ~ 67ms 로 80ms 에 가까웠다(얼마 동안 붙여넣기가 없던 뒤였다. 까닭은 가려내지 못했다). 끌어 놓기는 웹뷰의 드롭 메서드를 프로그램에서 직접 불러, 처리기를 끈 지금은 페이지가 `drop` 과 파일을 받고 처리기를 켠 빌드에서는 아무것도 받지 못하는 것을 보았다. 남은 물음은 파일이 실제 호스트로 올라가 원격 컴퓨터에 도착하는지, Finder 에서 복사하거나 끌어 온 파일, 보호된 폴더(데스크탑·문서·다운로드)의 파일, 실제 키보드, 배포 빌드, 그리고 WebView2 전부다.

창 정책(Android, WebView 하나):

- `main` WebView 는 목록 화면과 지금 연 호스트로만 갈 수 있다. 다른 `http`/`https` 주소는 기본 브라우저로 넘긴다. 웹 주소가 아닌 형식(`intent:`, `tel:`, `content:`, `file:`, `data:` 등)은 `about:` 과 `tauri:` 를 빼고 모두 막는다.
- 목록 화면의 출처는 `http://tauri.localhost`(와 `https://tauri.localhost`)이고, 개발 서버 주소는 개발 빌드에서만 목록 화면으로 친다.
- **열기.** 장치를 열면 먼저 호스트가 답하는지 확인한다(위 「연결하는 차례」). 그동안 `main` 은 목록 화면 그대로다. 답했으면 `main` WebView 를 그 호스트로 등록하고, 가림 화면을 올리고, 가림 화면이 화면에 붙은 다음에 호스트의 주소로 보낸다. 등록은 목록 화면이 실제로 다시 뜰 때(목록 화면 출처의 페이지 로드가 시작될 때) 지우고, 그 사이에는 목록 화면에 줄 답과 이벤트를 막는다(6절). 등록할 때 다른 장치들에 남아 있던 실패 기록도 모두 지운다. 호스트의 페이지를 보고 돌아왔을 때 지난 실패의 알림이 다시 보이지 않게 하려는 것이다.
  - 가림 화면을 올리지 못했으면(화면이 없다) 호스트로 보내지 않는다. 등록을 되돌리고 그 장치에 `pageFailed` 실패 기록을 남긴다. 가리지 못한 채로 보내면 엔진의 오류 화면이 그대로 보일 수 있다. `open_viewer` 는 이때 거절하지 않는다.
  - 이동을 시작하지 못했으면 등록을 되돌리고 가림 화면을 내린 뒤 `internal` 로 거절한다.
  - 가림 화면이 붙기를 기다리는 사이에 사용자가 그만뒀거나 다른 열기가 `main` 을 차지했으면 보내지 않는다. 그 확인과 이동은 한 잠금 안에서 한다.
- **가림 화면**(`OpenCover.kt`, 규칙은 `OpenCoverRule.kt`). 호스트로 보낸 `main` 은 호스트의 문서가 스스로 알려 올 때까지 네이티브 화면으로 가려 둔다. 호스트는 연결 전 확인에 답했지만, 페이지를 받다가 실패하면 그 자리에 엔진이 스스로 그린 오류 화면이 뜨기 때문이다. WebView 를 숨기지 않고 덮는다. 숨기면 페이지가 자기가 보이지 않는 줄 알아 Viewer 가 평소와 다르게 시작한다.
  - **모양.** Viewer 의 바탕색 위에 도는 표시, 「<장치 이름>에 연결하는 중…」 한 문장(18sp, 세 줄까지), 「취소」 단추다. 이름을 모르면 문장 없이 도는 표시와 단추만 보인다.
  - **올라와 있는 동안.** 닿는 것(터치)과 마우스의 휠, 단추를 누르지 않은 포인터의 움직임을 모두 받아 밑의 WebView 로 내려보내지 않는다. 키는 막지 않는다(아래 「알려진 한계(연결)」). 떠 있던 키보드를 내린다. 밑의 WebView 를 접근성(TalkBack)에서 숨기고 문장을 창 제목으로 읽게 한다. 시스템 막대 자리를 Viewer 의 색으로 칠한다. 뒤로 가기는 가림 화면이 받는다.
  - **만드는 때.** 처음 올릴 때 만들어 WebView 위에 붙인다(`addContentView`). 화면이 만들어질 때 붙여 두면, 그 뒤에 wry 가 WebView 를 만들면서 화면의 내용을 통째로 갈아(`setContentView`) 떨어져 나간다.
  - **내려가는 때.** 셋이다. 호스트의 문서를 다 읽은 뒤의 첫 보고가 왔을 때(이른 보고에는 내려가지 않는다). 실패했거나 사용자가 그만둬서 목록 화면을 다시 불렀으면 그 화면이 다 떴을 때(목록 화면 출처의 페이지 로드가 끝났다는 알림. 셸은 여기서 가림 화면을 내려 두라고 먼저 적고, 그다음에 그 화면을 기다리던 앱 바로 가기의 요청을 연다). 호스트로 보내지 못했거나 목록 화면을 다시 부르지 못했으면 그 자리에서. 목록 화면이 다 뜨기 전에 내리면 떠나는 중인 문서가 드러난다.
  - **내리는 방법.** 바로 숨기지 않는다. 방금 뜬 문서를 WebView 가 실제로 그리기 전에는 앞의 문서가 그대로 보일 수 있다. 지금 문서가 그려질 준비가 됐다는 알림(`WebView.postVisualStateCallback`)을 기다렸다가 숨기고, 알림이 오지 않을 때를 위해 1초 뒤에는 그냥 숨긴다. 내려가는 중에 새 열기가 올리라고 하면 내리지 않고 그대로 가려 둔다.
  - **그만두기.** 「취소」와 뒤로 가기는 셸에 `openCancelled` 를 한 번 알리고 단추를 끈다. 가림 화면은 스스로 내려가지 않는다. 셸이 그 열기를 닫고 목록 화면을 다시 부르고, 그 화면이 다 뜬 뒤에 내린다. 사용자가 그만둔 것이라 실패 기록은 남기지 않고, 꺼내 쓴 토큰은 되돌린다(6절의 「토큰」). 다 읽은 호스트의 문서가 이미 보고한 뒤에 닿은 알림은 그 연결을 닫지 않는다. 가림 화면이 사라지기 전에 눌린 것이므로 내리라고 한 번 더 전할 뿐이다. 목록 화면이 뜨는 중에 닿은 알림은 아무것도 바꾸지 않는다. 그 화면이 다 뜨면 내려간다.
  - **안전장치.** 올린 지 25초가 지나도 그대로면 화면 쪽이 `openCancelled` 를 스스로 한 번 보내고, 그 3초 뒤에도 그대로면 스스로 내려간다. 셸이 끝내 내려 주지 않을 때 사용자가 가림 화면 밑에 갇히지 않게 하려는 것이다. 이때는 밑에 있는 것이 무엇이든 그대로 드러난다.
  - **맞추는 순서.** 셸은 가림 화면에 바라는 상태(올려 둔다, 내려 둔다)를 기록에 번호와 함께 적고, 화면에 전할 때마다 지금의 값을 다시 읽어 맞춘다. 그래서 여러 곳에서 잇달아 바꿔도 화면에 마지막으로 닿는 것은 가장 나중의 값이다. 올리는 요청은 답을 받을 때까지 차례를 쥐고, 내리는 요청은 보내 놓기만 하고 차례를 넘긴다. 화면(UI) 스레드에서 도는 곳(페이지 로드 알림, 페이지에 물은 답, 화면이 보낸 알림)에서는 플러그인의 답을 기다리지 않고 따로 돌린다. 기다리면 서로를 기다리다 멈춘다.
- **열기 감시.** 호스트의 문서가 떴다는 것은 그 문서의 shim 이 보낸, 이른 보고가 아닌 `viewer_report` 를 처음 받아들였을 때 안다(위 「연결하는 차례」의 「첫 보고」). 그때 가림 화면을 내리고 감시를 끝낸다. 이른 보고로는 어느 것도 하지 않는다. 그 보고가 오기 전에 다음 가운데 하나가 오면 그 열기를 끝내고 목록 화면의 주소를 다시 부른다.
  - **호스트의 문서가 아닌 것이 떴다.** 호스트의 주소로 페이지 로드가 끝나면 그 문서에 묻고(위 「연결하는 차례」), 답이 `0` 이면 실패로 끝낸다. 엔진의 오류 화면, HTML 이 아닌 답, 문서가 바뀌지 않는 답(204. 그때 물음을 받는 문서는 아직 떠 있는 목록 화면이고, 목록 화면에는 `window.__tailpilot` 이 없다)이 여기에 든다.
  - **20초.** `main` 을 보낸 지 20초 안에 그 보고가 없으면 포기한다. 호스트가 문서를 주지 않는 답(파일을 내려받게 하는 답, 다른 출처로 넘기는 답)을 하거나 답하다 멈추면(이른 보고만 온 경우 포함), 누가 풀어 주지 않는 한 가림 화면이 올라온 채로 답과 이벤트가 계속 막혀 있기 때문이다.
  - **사용자가 그만뒀다.** 가림 화면의 「취소」와 뒤로 가기, 또는 그 장치에 온 `close_viewer` 다. 실패가 아니라서 실패 기록을 남기지 않는다.
  - 실패로 끝낼 때는 그 장치에 `pageFailed` 실패 기록을 장치의 이름과 함께 남기고, 그 페이지의 보고를 하나도 받아들이지 않았으면(이른 보고 포함) 꺼내 쓴 토큰을 되돌리고, 가림 화면을 올려 둔 채로 목록 화면의 주소를 다시 부른다. 목록 화면을 다시 부르면 진행 중이던 이동도 취소된다. 등록은 이때도 목록 화면이 다시 뜰 때 지우므로, 취소가 한발 늦어 호스트의 페이지가 잠깐 뜨더라도 그 사이의 답과 이벤트는 계속 막혀 있다. 돌아가는 중에 온 보고는 받아들이지 않으므로 가림 화면도 내려가지 않는다. 목록 화면을 다시 부르지 못했으면 가림 화면을 그 자리에서 내리고 새 열기를 막던 것도 거둔다.
  - **호스트의 문서가 뜬 뒤.** 같은 물음이 그대로 듣는다. 원격 화면을 보는 중에 페이지가 다시 불려 와 호스트의 문서가 아닌 것이 뜨면(답 `0`) 가림 화면을 다시 올리고 `pageFailed` 로 목록 화면에 돌아간다. 물음은 엔진이 그 문서를 다 불러온 뒤에야 가므로, 가림 화면이 올라오기 전에 그 문서가 몇 프레임 보일 수 있다(아래 「알려진 한계(연결)」).
  - 다시 뜬 목록 화면이 `list_viewers` 로 실패 기록을 읽어 알림을 띄우고(아래 「연결하지 못했을 때의 알림」) 그 줄에 「연결 실패」를 보인다. 뒤에 남은 창이 없으므로 그 줄의 버튼은 「창 보기」가 아니라 「연결」이고, 누르면 새로 연결한다. 기록은 그 장치에 다시 연결할 때, 어느 장치든 호스트가 답해 `main` 을 보낼 때, 그 장치에 `close_viewer`(알림의 「닫기」, 줄 메뉴의 「연결 실패 표시 지우기」)를 부를 때 지워진다. 표시만 지울 때는 목록 화면을 다시 부르지 않고 그 장치의 `closed` 를 `viewer://state` 로 알린다. 다른 장치를 여는 중에 부른 것이면 그 열기는 그대로 두고, 알림은 막혀 있으므로(6절) 목록 화면은 다음에 다시 뜰 때 표시가 없어진 것을 안다.
  - **줄의 「연결 중」.** 「연결」을 누르면 목록 화면이 그 줄에 스스로 「연결 중」을 보이고, 그 줄의 버튼을 다시 눌리지 않게 하고, 그 장치에 남아 있던 「연결 실패」를 가린다. 셸이 그 장치를 확인하는 중이라고 알려 오면(`opening`) 그 뒤로는 셸이 알려 준 상태를 그대로 보이고, 줄 메뉴의 「연결 끊기」로 그 확인을 그만둘 수 있다. 호스트가 답해 `main` 을 보낸 뒤로는 셸이 목록 화면에 아무것도 알려 주지 않는다(6절). 그때 목록 화면은 가림 화면 밑에 있다. 그래서 목록 화면은 기다리는 장치를 스스로 기억하고 셸에 묻지 않는다. 기다림은 `open_viewer` 가 거절되거나, 다른 장치를 열거나, 셸이 그 장치에 `opening` 이 아닌 상태(닿지 못했으면 `failed`, 그만뒀으면 `closed`)를 알려 오면 거둔다. 그 밖에는 호스트의 페이지가 뜨거나 셸이 목록 화면을 다시 부를 때 목록 화면과 함께 사라진다.
  - 감시는 열기마다 번호를 매겨 따로 돈다. 먼저 연 것의 시간이 다 돼도 그 뒤에 연 것은 건드리지 않고, 호스트의 문서가 보고했거나 목록 화면이 먼저 다시 떴으면 아무것도 하지 않는다.
  - 셸이 포기해서(또는 사용자가 가림 화면에서 그만두거나 그 장치를 `close_viewer` 로 닫아서) 목록 화면의 주소를 다시 부른 때부터 그 화면이 뜰 때까지는 새 열기를 받지 않고 `withheld` 로 거절한다. 호스트를 확인하기 전에 거절한다. 이때 목록 화면은 가림 화면 밑에 있지만 위젯의 타일과 앱 바로 가기의 요청은 올 수 있고(8절. 그 요청은 목록 화면이 뜬 뒤에 다시 연다), 그 사이에 한 등록은 곧 뜨는 목록 화면이 지워 버린다. 그러면 뒤따라 뜬 호스트의 페이지가 등록 없이 떠서 목록 화면에 줄 답과 이벤트가 그 페이지로 들어간다. 목록 화면이 다시 뜬 뒤에 누르면 평소대로 열린다. 목록 화면을 다시 부르지 못했으면 이 막음을 거둔다.
  - 20초는 처음에 답이 없던 호스트가 깨어나는 경우까지 기다려 주는 값이다. 페이지를 15초 늦게 주는 호스트도 열린다. 에뮬레이터(API 36, WebView 133)에서 가짜 호스트로 쟀을 때 페이지는 1초 안에 뜨고 shim 의 첫 보고는 그 뒤 0.3초쯤에 왔다. 이 값은 shim 이 첫 보고를 250ms 묶어 보내던 때에 잰 것이다. 지금은 `DOMContentLoaded` 때 바로 보내고, 그 뒤로 다시 재지 않았다.
  - 페이지 로드 알림만으로는 호스트의 문서가 떴다고 보지 않는다. 같은 WebView 에서 시작 알림은 오류 화면에도 오고, 끝 알림은 문서가 바뀌지 않은 204 에도 호스트 주소로 온다(같은 에뮬레이터에서 잰 것이다). 끝 알림은 위의 물음을 보내는 때로만 쓴다.
- 다운로드, 전체 화면, 뒤로 가기, 작은 창(PIP), 앱 바로 가기, 홈 화면 위젯은 8절에 있다.

연결하지 못했을 때의 알림(첫 화면, `src/components/ConnectFailureNotice.tsx`, `src/lib/connectFailure.ts`):

실패 기록(6절의 「Viewer 상태」)이 있으면 목록 맨 위, 다른 알림들 위에 알림 하나가 남는다. 잠깐 뜨는 토스트와 달리 닫거나, 그 장치에 다시 연결하거나, 그 장치의 페이지가 뜰 때까지 남는다. 기록이 `viewer://state` 로 왔든 목록 화면이 뜰 때 `list_viewers` 로 읽었든 같다. 그래서 목록 창 없이 고른 연결(15절)이 실패해 목록 창이 뜬 때에도, Android 에서 목록 화면이 다시 뜬 뒤에도 같은 알림이 보인다. 글은 첫 화면의 문구이고 첫 문단이 제목(무슨 일이 있었는지), 둘째 문단이 본문(할 일)이다. 아래는 한국어 문구이고 영어는 `src/i18n/en.ts` 에 있다.

| `reason` | 제목 | 본문 |
| --- | --- | --- |
| `tailscaleOff` | Tailscale 이 연결돼 있지 않아 「이름」 장치에 연결하지 못했습니다. | Tailscale 을 연결한 뒤 다시 시도하세요. |
| `nameNotFound` | 「이름」 장치의 주소를 찾지 못했습니다. | Tailscale 이 연결돼 있는지, 그 장치가 같은 tailnet 에 있는지 확인하세요. |
| `noAnswer` | 「이름」 장치가 응답하지 않습니다. | 장치가 켜져 있고 TailRemote 가 실행 중인지 확인하세요. |
| `notTailRemote` | 「이름」 장치의 주소에서 응답은 왔지만 TailRemote 가 아닙니다. | 그 장치에서 TailRemote 가 실행 중인지 확인하세요. |
| `pageFailed` | 「이름」 장치의 화면을 불러오지 못했습니다. | 잠시 뒤 다시 연결하세요. 계속되면 그 장치의 TailRemote 를 다시 시작해 보세요. |

- **이름.** 실패 기록에 실린 장치 이름, 없으면 목록의 이름, 그것도 없으면 주소다. 그 장치가 스스로 정한 이름일 수 있어서 줄바꿈 같은 글자를 빼고 길이를 줄여 넣는다. 이 빌드가 모르는 `reason` 은 `pageFailed` 의 글로 말한다.
- **버튼.** `tailscaleOff` 는 상태 줄과 같은 Tailscale 버튼(10절)을 낸다. Tailscale 쪽에 낼 것이 없으면(그사이 연결됐다, 아직 상태를 모른다) 「다시 시도」를 낸다. 그 밖의 까닭은 「다시 시도」다. 「닫기」는 늘 있다. `noAnswer` 의 알림은 어느 플랫폼에서나 이 둘뿐이다.
  - 「다시 시도」는 줄의 「연결」과 같은 길을 지난다. 처음 보는 LAN 장치면 확인을 다시 받는다(13절). 목록에 없는 장치(탐색에서 빠졌다, 목록을 아직 받지 못했다)에는 내지 않는다.
  - 「닫기」는 `close_viewer` 를 부르고, 알림은 셸이 `closed` 를 알려 오면 사라진다.
- **여럿일 때.** 실패 기록은 장치마다 하나이고 알림은 하나만 보인다. 가장 나중에 실패한 것이다. 셸이 `viewer://state` 로 가장 나중에 알려 온 것이고, 목록 화면이 뜨면서 `list_viewers` 로 한꺼번에 읽었으면 그 목록의 마지막 것이다(6절). 그것을 닫거나 그 장치에 다시 연결하면 앞선 것이 다시 드러난다. 모바일에서 목록 화면이 연결을 보내고 기다리는 장치의 기록은 건너뛴다.
- **줄.** 실패 기록이 있는 장치의 줄은 「연결 실패」를 보이고 버튼은 「연결」이다. 줄 메뉴의 「연결 실패 표시 지우기」는 「닫기」와 같은 일을 한다. 셸이 확인하는 중인 장치의 줄은 「연결 중」이고 버튼이 눌리지 않는다. 줄 메뉴의 「연결 끊기」가 그 확인을 그만둔다.
- **보이게 하기.** 새 실패가 알림에 뜨면 목록을 맨 위로 올린다. 알림은 굴러가는 목록의 맨 위에 생기므로, 목록을 내려 둔 채로 「연결」을 눌렀으면 보이는 곳 위쪽에 생겨 그 줄의 「연결 실패」만 보이기 때문이다. 포커스는 옮기지 않는다. 나중 실패의 기록이 사라져 앞선 알림이 다시 드러났을 때는 목록을 움직이지 않는다.
- **읽어 주기.** 화면 읽기 프로그램에 알리는 것(`role="alert"`)은 제목과 본문뿐이다. 버튼까지 넣으면 버튼의 글자가 바뀔 때마다(「연결」이 「연결 중…」으로) 알림 전체를 다시 읽을 수 있다.
- **좁은 창.** 화면 너비가 720px 이하면 버튼을 글 아래로 내린다(`src/styles/notices.css`. 다른 알림은 560px 이하). 이 알림은 버튼이 셋까지 나와서(Tailscale 로그인이 필요한 상태의 `tailscaleOff`) 같은 줄에 두면 글 칸이 좁아진다.
- **Tailscale 이 연결되면.** 목록 화면이 Tailscale 이 연결돼 있지 않은 것을 본 뒤에 연결된 것을 보면 `tailscaleOff` 실패 기록을 모두 `close_viewer` 로 지운다. 알림에 떠 있는 것만 지우면 그 자리에 앞 장치의 「Tailscale 이 연결돼 있지 않아…」가 이미 연결된 뒤에 다시 뜬다. 한 번만 지우고, 모바일에서 목록 화면이 연결을 보내고 기다리는 장치의 기록은 건드리지 않는다(닫으면 방금 보낸 연결까지 그만둔다). 연결은 스스로 하지 않는다. 사용자가 다시 누른다.
- **읽는 순서.** 첫 화면은 `viewer://state` 를 듣기 시작한 뒤에 `list_viewers` 를 읽는다. 먼저 읽으면 읽은 뒤부터 듣기 전까지 셸이 남긴 실패 기록을 놓친다. 그사이 이벤트로 먼저 알게 된 장치는 늦게 온 목록이 덮지 않는다.

알려진 한계(연결):

- **확인과 까닭.**
  - 확인이 멀쩡한 호스트를 놓칠 수 있다. 길이 트이는 데 3초 넘게 걸리는 tailnet 장치와 7.5초보다 늦게 깨어나는 LAN 장치는 「응답하지 않습니다」가 되고, 사용자가 다시 눌러야 한다. 전에는 WebView 가 20초까지 기다렸다.
  - 확인과 엔진은 네트워크를 따로 쓴다. 확인은 시스템 프록시를 쓰지 않고, 라이브러리에 든 인증 기관 목록으로 TLS 를 맺고, 운영체제의 이름 풀이를 쓴다. 엔진은 시스템의 프록시와 인증서 저장소, 자기 이름 풀이를 쓴다. 둘이 어긋나는 환경에서는 확인이 통과한 뒤에 페이지가 뜨지 못해 매번 `pageFailed` 가 된다(로드가 끝났을 때의 물음이 들으면 바로, 아니면 늦어도 20초 뒤).
  - 확인이 통과한 뒤의 실패는 까닭을 가리지 않고 모두 `pageFailed`(「화면을 불러오지 못했습니다」)다.
  - 붙잡아 둔 연결이 소리 없이 죽어 있었으면(휴대폰이 깨어났다, 네트워크가 바뀌었다) 멀쩡한 호스트에서도 응답 제한 시간 2.5초를 한 번 보낸 뒤에야 다시 물어 통과한다.
  - 이름 풀이가 빨리 실패하면 까닭이 무엇이든 「주소를 찾지 못했습니다」가 된다. 표준 라이브러리가 실패의 종류를 알려 주지 않아서, 이름 풀이 서버에 닿지 못한 것과 그 이름에 주소가 없는 것을 가리지 못한다. 1초 안에 끝나지 않은 풀이는 「응답하지 않습니다」가 된다.
  - Tailscale 탓이라는 알림은 틀릴 수 있다. Android 의 상태는 VPN 으로 한 짐작이라, 연결된 Tailscale 을 놓치면 닿지 못한 tailnet 장치에 Tailscale 알림이 나온다. Windows 에서 Tailscale 트레이 앱이 꺼져 있으면 문지기가 60초까지 앞서 읽은 상태를 준다(10절). 이 상태는 이미 실패한 확인을 설명하는 데만 쓰고 연결을 막는 데는 쓰지 않는다.
  - 접속 코드를 여러 번 틀려 잠긴 LAN 호스트는 확인을 통과한다(쿠키 없는 확인에는 「인증 필요」로 답한다). 페이지 주소에는 429 와 JSON 을 주므로 `pageFailed` 로 끝나고, 알림은 잠겼다는 것을 말하지 못한다.
  - macOS 에서 로컬 네트워크 권한이 꺼져 있으면 LAN 장치의 확인이 연결 오류로 끝나 「응답하지 않습니다」가 될 것으로 본다(어떤 오류가 오는지 재 보지 않았다). 알림은 그 권한을 가리키지 않는다. 권한 설정으로 가는 버튼을 알림에 넣었다가 뺐다. 「설정 열기」라고만 적힌 버튼은 어느 설정인지 말하지 못하고, macOS 에서 답하지 않는 모든 LAN 장치에 나왔다.
  - 호스트가 페이지 주소에 Viewer 가 아닌 HTML 을 주면(`/api/device` 에는 TailRemote 로 답하면서) 그 페이지가 그대로 보인다. 가려내는 것은 HTML 이 아닌 답뿐이다. 빈 HTML 을 주면 빈 화면이 보인다.
  - 호스트가 `http://` 주소에 다른 출처(같은 이름의 `https://` 포함)로 넘기는 답을 하면, 셸은 그 주소를 기본 브라우저로 넘기고 열기는 `pageFailed` 로 끝난다. 브라우저 탭이 하나 열린 채로 알림은 「불러오지 못했습니다」라고만 한다.
  - 한 장치를 확인하는 동안 같은 장치의 다른 모니터를 골라 보낸 요청은 버려진다. 확인 중인 열기가 장치마다 하나이기 때문이다. 확인이 끝난 뒤에 다시 고른다.
  - Windows 는 닫힌 포트의 거절을 연결 제한 시간(1.5초)보다 늦게 알릴 수 있다고 본다. 그러면 TailRemote 만 끈 호스트도 3.0초(tailnet)나 7.5초(LAN)를 기다린 뒤에야 「응답하지 않습니다」가 된다. 기억에서 적은 것이고 재지 않았다.
  - 같은 장치의 앞 문서가 떠나면서 보낸 보고는 가려내지 못한다. 셸은 보고에 실린 출처를 견주는데 두 문서의 출처가 같다. shim 은 문서를 떠날 때(`pagehide`) 마지막 상태를 한 번 더 보낸다. 데스크톱에서 화면에 보인 창을 토큰 주소로 보낼 때 앞 문서의 보고가 그 뒤에 닿으면 토큰이 다 쓴 것이 되어, 그 이동이 실패해도 되돌아가지 않는다. 다음 연결에서 접속 코드를 다시 묻는다. 코드를 읽어 찾은 것이고, 떠나는 문서의 호출이 그렇게 늦게 닿는지는 재 보지 않았다.
- **데스크톱.**
  - 원격 화면이 떠 있던 창에서는 엔진의 화면이 잠깐 보일 수 있다. Windows 에서 화면에 보인 창이 다시 불려 왔는데(F5, 오른쪽 단추 메뉴의 새로 고침, 호스트가 업데이트된 뒤 원본이 스스로 하는 새로 고침, 토큰 주소로의 이동) 호스트가 답하지 않으면 Edge 의 오류 화면이 뜨고, 로드가 끝난 뒤의 물음이 그 창을 닫는다. 그 사이에 그 화면이 1초 안쪽으로 보일 수 있다. 끝 알림이 오지 않거나 그 물음이 듣지 않으면 5초마다의 물음이 닫으므로 5~10초, 그 화면이 물음에 아예 답하지 않으면 15~20초 동안 보인다. 이것까지 없애려면 엔진의 탐색 실패를 wry 보다 먼저 받는 감싸개가 있어야 하는데 넣지 않기로 했다. WebView2 의 새로 고침 키를 끄는 설정(`browser_accelerator_keys(false)`)도 넣지 않았다. 페이지가 받는 키가 달라진다.
  - macOS 의 WKWebView 는 실패한 로드에 시작 알림도 끝 알림도 보내지 않는다(wry 0.58.2 의 코드에서 읽었다). 그래서 확인을 통과한 뒤에 첫 로드가 실패하면 20초 기한만 그 열기를 끝낸다. 창은 보이지 않지만 기다림은 줄지 않는다. Dock 이나 `--connect` 로 고른 연결이면 그 20초 동안 화면에 아무것도 없다가 목록 창이 뜬다. 실제 창에서 연결이 끊기거나 비어 온 첫 로드 12번이 모두 20.0~20.1초에 끝났다(429 와 JSON 은 끝 알림이 와서 0.1초 안에 끝난다). WebKit 은 1초 뒤에 보았을 때 이미 로드를 그만둔 상태였으므로, 감시의 물음 때 창의 주소가 비었는지 보면 줄일 수 있다. 드문 경우라 그대로 두었다. 화면에 보인 창에서 뒤의 이동이 실패하면 앞의 문서가 그대로 남는다(위 「화면에 보인 창에」).
  - Windows 에서 페이지를 그리던 프로세스가 죽으면 WebView2 가 그 창에 자기 화면(「이 페이지에 문제가 있습니다」)을 그린다. 창은 15~20초 뒤에 닫히고 목록 화면이 알리지만, 그때까지는 엔진이 그린 화면이 보인다. 스크립트가 15초 넘게 멈춘 살아 있는 페이지도 셸에는 똑같이 보여서 같이 닫힌다. 다시 연결해야 한다.
  - macOS 에서 페이지의 프로세스가 죽은 뒤 tauri 가 하는 새로 고침까지 실패하면 빈 창이 남는다. 그 창이 물음에 답하지 않으면 페이지 감시가 15~20초 뒤에 「연결 실패」로 보이고 창은 남는다. `0` 을 답하면 5~10초 뒤에 창이 닫힌다. 어느 쪽인지는 재 보지 않았다.
  - 문서를 시작만 하고 멈춘 호스트의 창은 화면에 나온 채로 남는다. 창은 이른 보고에 보이고, 그 뒤로는 20초 기한이 없다. shim 이 든 문서라 물음에도 `1` 을 답한다. 줄은 「연결 중」이고 창에는 그때까지 온 만큼(빈 화면일 수 있다. Mac 의 실제 창에서는 제목만 있는 어두운 빈 창이 28초 내내 남아 있었다)이 보인다. 호스트의 문서이지 엔진의 화면은 아니다. 창을 닫거나 「연결 끊기」로 끝낸다.
  - 설정이 전체 화면이면 호스트의 자기 안내(`failed`)로 시작하는 페이지의 창이 잠깐 전체 화면이 됐다가 창으로 나올 수 있다. 창을 보이게 하는 이른 보고는 페이지의 단계를 싣지 않아서, 보일 때는 실패인지 모른다.
  - 실패한 창을 없앤 바로 뒤에 같은 장치를 다시 열면 한 번 `internal` 로 거절될 수 있다. 기록에서는 그 창의 이름이 풀렸는데 엔진이 창을 아직 없애지 못한 순간에 새 창이 그 이름을 받는 경우다. 다시 누르면 열린다.
  - Windows 에서 창을 앞으로 가져올 때 OS 가 거절하면 tao 가 Alt 키를 눌렀다 떼는 입력을 만들어 넣고 다시 시도한다(tao 0.38 의 코드에서 읽었다). 전에는 창을 만들 때, 곧 사용자가 막 누른 뒤에 하던 일이 이제는 1~20초 뒤에 일어난다. 그때 앞에 있던 다른 앱이 그 Alt 를 받고 앞자리를 잃을 수 있다.
  - 원본 Viewer 는 시작할 때 화면의 주사율을 잰다. 애니메이션 프레임 14번의 간격으로 재고, 400ms 가 지나면 60Hz 로 친다(원본의 `web/app.js`). v2.5.0 은 재기를 기다리지 않고 연결을 시작한 뒤 잰 값으로 fps 를 맞추지만, 한 번만 재는 것은 같다. 창을 이른 보고에 보이는 것이 이 때문이다(위 「첫 보고」). 그래도 이른 보고가 받아들여지지 않거나(문서가 시작될 때 네이티브 다리가 아직 없다, WebView 가 아직 새 주소를 알려 주지 않는다) 창이 그보다 늦게 보이면, 120Hz 화면에서도 그 세션이 60fps 로 굳을 수 있다. 이른 보고가 실제로 그때 받아들여지는지, 숨은 WKWebView 와 WebView2 가 애니메이션 프레임과 타이머를 돌리는지는 확인하지 못했다.
  - 「연결」을 눌렀을 때 있던 창이 확인과 열기 사이에 닫히면 연결 전 확인 없이 새 창이 만들어진다. 그 창도 숨긴 채로 시작하므로 엔진의 화면은 보이지 않지만, 호스트가 답하지 않으면 20초를 기다린 뒤 까닭이 `pageFailed` 로만 나온다.
  - 화면에 보이던 창이 실패하면 사용자가 그때 다른 앱에 있어도 목록 창이 포커스를 가져온다.
  - 닫기로 표시한 창이 실제로 없어지기 전 몇 ms 사이에 그 장치를 다시 누르면 그 창이 이미 있는 창으로 골라져 아무 일도 일어나지 않고, 줄은 「연결」로 돌아간다.
  - 토큰으로 연 창이 실패했는데 그 장치에 다른 창이 남아 있으면 토큰은 바로 되돌아가지 않는다. 남은 창의 페이지가 보고하거나 그 창을 사용자가 그냥 닫으면 그 토큰은 다음 연결에 쓰이지 않아, 접속 코드를 다시 묻는다.
  - 화면에 보인 창이 있는 장치에 토큰을 넣어 다시 연결했는데 호스트가 답하지 않으면, 실패 기록은 남지만 그 장치의 상태로는 창의 것이 나간다(6절의 「Viewer 상태」). 그래서 알림은 그 창이 닫힌 뒤에야 보인다.
- **Android.**
  - 원격 화면이 떠 있던 뒤의 실패에서는 엔진의 오류 화면이 가림 화면보다 먼저 몇 프레임 보일 수 있다(위 「열기 감시」의 「호스트의 문서가 뜬 뒤」). 작은 창(PIP)인 동안 그렇게 되면 가림 화면이 작은 창 안에 뜨고 목록 화면도 그 안에서 뜬다.
  - 실패한 로드에 Android WebView 가 끝 알림을 보내고 그 문서가 물음에 `0` 을 답하는 것은 휴대폰 한 대(Android 17)에서만 보았다. 연결이 끊긴 로드와 204 가 모두 0.1초쯤 만에 목록 화면으로 돌아왔다. 다른 WebView 판에서 끝 알림이 오지 않으면 그 열기는 가림 화면 밑에서 20초에 끝난다.
  - wry 는 연결 오류(`ERROR_CONNECT`)가 나면 그 주소를 스스로 다시 부른다(생성된 `RustWebViewClient.kt` 에서 읽었다). 실패한 주소가 마지막으로 가로챈 주소와 다르면(`/t/<토큰>` 이 넘겨 준 주소) 그다음에 가로챈 요청이 답을 받지 못할 수 있고, 그 요청이 다시 부른 목록 화면이면 목록 화면이 뜨지 못한다. 일어나는지 확인하지 못했고 이번 변경 전에도 있던 일이다. 고치려면 wry 의 WebViewClient 를 감싸야 해서 그대로 두었다.
  - 가림 화면은 키를 막지 않는다. 하드웨어 키보드의 키는 밑의 페이지로 간다. 방금 누른 줄에서 Enter 나 Space 를 다시 눌러도 아무 일도 없다(같은 열기로 치고 버린다). Tab 으로 다른 줄에 가서 Enter 를 누르면 그 장치의 열기가 시작되고 앞선 열기는 밀려난다. 보이지 않는 채로 닿은 다른 단추(줄 메뉴, 삭제, 설정)는 그 명령이 그대로 돈다. 뒤로 가기와 Esc 는 가림 화면이 받는다. 호스트의 페이지가 첫 보고를 하기 전에는 Viewer 가 연결돼 있지 않아 키가 원격으로 가지 않는다.
  - 다른 장치의 화면을 보는 중에 위젯의 타일이나 앱 바로 가기로 장치를 고르고, 그 확인이 끝나기 전에 목록 화면으로 돌아와 또 다른 장치를 누르면 먼저 고른 장치가 열릴 수 있다. 마지막에 고른 것만 연다는 규칙(8절의 「언제 여는가」)은 타일과 바로 가기의 요청끼리만 견준다.
  - 가림 화면이 내려가면서 밑의 것이 그대로 드러나는 길이 둘 남아 있다. 목록 화면을 다시 부르지 못했을 때와, 화면 쪽의 안전장치(올린 지 28초)다.
  - 액티비티가 다시 만들어지면 새 액티비티에는 가림 화면이 없다. 선언할 수 있는 구성 변경은 모두 직접 처리한다고 적어 두었고(8절), 그 밖의 까닭으로 액티비티가 없어지면 프로세스가 끝나 다음 시작은 처음부터다(tao 0.38 과 tauri-runtime-wry 2.14 의 코드에서 읽었다). 선언할 수 없는 변경이 가림 화면을 올린 때와 이동 사이의 몇 ms 에 오면 호스트가 가려지지 않은 채로 뜬다.
  - 페이지를 그리던 프로세스가 죽으면 시스템이 앱을 끝낸다(wry 가 `onRenderProcessGone` 을 받지 않는다). 전과 같다.
  - Viewer 가 스스로 나갈 때(`viewer_exit`)는 「목록 화면으로 돌아가는 중」으로 적지 않는다. 그 순간에 세션 중의 새로 고침이 낸 물음의 답이 닿으면 실패로 읽힐 수 있다는 걱정이 있고, 목록 화면의 시작 알림이 먼저 처리돼 그 답이 무시된다는 읽기도 있다. 어느 쪽도 확인하지 못했다.
- **첫 화면.**
  - 알림은 하나만 보인다. 여러 장치가 잇달아 실패하면 가장 나중 것만 보이고, 나머지는 그것을 닫아야 차례로 드러난다.
  - 목록 화면이 뜰 때 읽은 실패 기록의 알림은 장치 목록이 오기 전에는 「닫기」만 보이다가, 목록이 오면 「다시 시도」가 그 앞에 끼어들어 「닫기」가 옆으로 밀린다. 가짜 구현에서 본 것이다. 셸은 보관해 둔 장치 목록으로 바로 답하므로 앱에서는 보이지 않을 수 있다.
  - 데스크톱에서 「연결」을 누른 직후, 셸의 `opening` 이 닿기 전 몇 ms 사이에 그 장치의 실패 기록을 닫으면(알림의 「닫기」, Tailscale 이 막 연결돼 저절로 닫히는 경우) 방금 보낸 연결까지 그만둔다. 줄은 「연결」로 돌아가고 실패도 남지 않는다. 모바일은 기다리는 장치를 건너뛴다.
  - Tailscale 을 켠 다음 저절로 이어서 연결하지 않는다. 사용자가 다시 누른다.
  - Dock, 트레이, 점프 목록으로 고른 연결은 목록 창이 숨어 있는 동안 진행을 보여 줄 곳이 없다.

확인한 것(연결):

- **휴대폰에서 본 것.** Galaxy 폴더블(Android 17, 덮개 화면, 한국어)에 확인용 APK 를 깔고, `adb reverse` 로 이은 가짜 호스트와 실제 Mac 호스트를 상대로 화면을 녹화해 화면이 바뀐 프레임마다 보았다. 엔진의 오류 화면이나 빈 화면이 보인 프레임은 없었다. 이른 보고를 끈 빌드다. 이른 보고를 켠 빌드는 깔리고 켜지는 것까지만 보았다.
  - 정상 연결: 목록 → 가림 화면(0.6초쯤) → 원본 Viewer 의 연결 화면 → 원격 화면.
  - 꺼진 호스트(포트가 닫힘): 화면을 넘기지 않고 목록에 「응답하지 않습니다」 알림.
  - 확인은 통과하고 페이지가 끊긴 경우와 204: 0.1초쯤 만에 목록으로 돌아와 「불러오지 못했습니다」 알림. 답을 붙잡고 있는 경우: 20.1초 뒤에 같은 알림. 기다리는 중의 뒤로 가기: 표시 없이 목록으로.
  - Tailscale 을 끈 채로 연결했을 때 안내가 나오는 것은 휴대폰의 주인이 보았다.
- **Mac 의 실제 창에서 본 것.** 다른 식별자와 빈 홈 폴더로 띄운 확인용 빌드(macOS 27, 탐색과 Tailscale 상태는 대역)를 가짜 호스트에 붙이고, 창이 화면에 있는지를 앱 밖에서 10ms, 안에서 5ms 마다 보았다.
  - 실패한 연결 32번(확인에서 8번, 페이지에서 24번)에 Viewer 창이 화면에 나온 적이 없고, 목록의 실제 WKWebView 에 까닭에 맞는 알림이 나왔다. 확인에서 끝난 것은 1~5ms, 429 는 0.1초 안, 끊김·204·답 없음은 20.0~20.1초가 걸렸다.
  - 멀쩡한 호스트의 창은 연결하고 77~92ms 뒤에 한 번 나왔고, 페이지의 첫 스크립트보다 먼저 나온 적이 없다(6번). 처음 25~50ms 는 빈 어두운 창이다. 누르지 않아도 키가 페이지에 들어갔다. 전체 화면은 한 번만 바뀌고, 나오면 1280×800 창이 된다(2번). 이때 빈 화면은 0.25초쯤 보인다.
  - 평범한 새로 고침 12번과 60초 동안 두기에 창이 닫히지 않았다. 숨은 채로 그만두기, 바로 다시 연결하기, 목록 창을 닫은 채 실패했을 때 목록 창이 포커스를 가져오지 않고 뜨기도 보았다.
- **Windows 에서는 돌려 보지 않았다.** GitHub Actions 에서 컴파일되고 단위 테스트를 통과한 것이 전부다.
- **단위 테스트.**
  - core 의 연결 전 확인은 로컬 소켓의 가짜 호스트로 본다. 호스트 종류별 한도, 다시 묻는 세 경우, 붙잡아 둔 연결을 호스트가 닫는 경우, 평문 HTTP 서버에 TLS 로 붙는 경우, 이름 풀이의 1초 한도, 확인을 버려도 조회기가 계속 도는지, 기록에 주소가 남지 않는지다. 실제 이름 풀이에 기대는 테스트 하나는 기본으로 돌지 않게 해 두었다(없는 이름에도 주소를 돌려주는 DNS 에서는 실패한다).
  - 길목(`connect.rs`)은 가짜 셸로 본다. 끝나는 길마다 확인 중인 열기가 남지 않는지, 까닭을 고르는 표, 토큰을 꺼내고 되돌리는 때, 알림의 순서다. 알림의 순서는 가짜 셸 안에서 끼어들기를 흉내 낸 것이고, 실제 스레드 둘로 일으켜 본 것은 아니다.
  - 기록의 규칙(`viewer_registry` 의 `records`, `open_watch`, `liveness`, `liveness/hidden_window`), Kotlin 의 가림 화면 규칙(`OpenCoverRule`), 두 언어의 Android 문구도 단위 테스트가 본다.
  - 첫 화면은 vitest 로 알림의 글과 버튼, 줄의 상태, 목록을 올리는 때, 읽어 주는 범위, Tailscale 이 연결됐을 때의 닫기를 본다. shim 은 jsdom 으로 HTML 이 아닌 문서와 읽는 중인 문서를 본다(값을 덮어써서 만든 문서다. shim/README.md).
- **단위 테스트가 닿지 않는 곳.** 창과 WebView 를 실제로 움직이는 줄이다. 컴파일하고 읽기만 했다.
  - 데스크톱(위의 Mac 확인이 덮은 것 말고는 읽기만 했다): 창을 보이는 차례, 보이면서 전체 화면으로 바꾸기, 판정(20초, `0` 두 번, Windows 의 답 없는 창)대로 창 없애기, 목록 창 챙기기(포커스 없이 만들기 포함), 닫기로 표시한 창 닫기, 창 없이 남은 기록 지우기, 물음을 화면(UI) 스레드에 맡기기.
  - Android: 가림 화면의 뷰, `main` 을 보내고 되돌리는 차례, 플러그인 호출. Android 로만 컴파일되는 Rust 코드는 Android 대상으로 clippy 를 돌려 형식만 확인했다.
  - 셸의 이음매: `commands.rs` 의 `AppShell`, `viewer.rs` 의 `settle_in_place` 와 `host_page_finished`, `lib.rs` 의 페이지 로드 처리, Tailscale 상태를 읽는 호출.
  - Windows 로만 컴파일되는 줄은 내용을 고치지 않았다(창을 만드는 함수 안에서 자리만 옮겼다). Windows 대상의 컴파일은 GitHub Actions 가 한다. 답하지 않는 창을 Windows 에서만 닫는 판단은 운영체제를 값으로 받는 함수라 단위 테스트로 보았다. iOS 빌드도 컴파일하지 않았다.
- **검토하며 읽은 소스.** tauri 2.13.1, tauri-runtime-wry 2.14.0, wry 0.58.2, tao 0.38.0, 원본 v2.4.0 이다. 읽어서 적은 것은 이렇다. 두 데스크톱 엔진은 창이 보이지 않아도 만들 때부터 페이지를 불러온다. `visible(false)` 는 창에만, `focused(false)` 는 창과 WebView 에 닿는다. macOS 는 끝난 로드만 알리고, Windows 는 실패한 탐색도 끝 알림으로 알린다. 원본 Viewer 는 시작하는 중에 창이 보여도(`visibilitychange`) 연결을 한 번 더 시작하지 않는다. Android 의 생성된 `RustWebViewClient.kt` 는 페이지 로드 알림의 주소를 그대로 넘기고, 로드 오류는 Rust 로 넘기지 않는다.
- **브라우저에서 본 것.** 알림 다섯의 모양은 데스크톱 Chrome 에서 가짜 구현으로 보았다(한국어와 영어, 밝은·어두운 모드, 너비 360~1920px). 버튼을 글 아래로 내리는 좁은 창(561~720px)에서는 버튼이 셋이어도 제목이 한 줄에 든다. shim 의 두 규칙은 같은 Chrome 에서 원본 v2.4.0 의 페이지를 로컬 서버로 내려주고 보았다(shim/README.md). 앱이 쓰는 엔진(WKWebView, WebView2, Android WebView)에서는 해 보지 않았다. 화면 읽기 프로그램(TalkBack, VoiceOver, 내레이터)으로 들어 보지도 않았다.
- **기기에서 보아야 아는 것.**
  - Android: 가림 화면이 마우스의 휠과 움직임까지 막는지, 이른 보고 뒤에도 문서를 다 읽을 때까지 올라와 있는지, 다른 장치를 보던 중에 고른 장치가 답하지 않을 때 화면이 그대로 있고 토스트만 뜨는지, 두 장치를 잇달아 골랐을 때 나중 것만 열리는지. TalkBack, 펼친 화면, 다른 WebView 판.
  - macOS: 원본 Viewer 의 실제 페이지로 창이 보인 뒤에 연결을 한 번 더 시작하지 않는지(확인은 가짜 페이지로 했다), 페이지의 프로세스가 죽었을 때, 두 번째 모니터, 접속 코드로 다시 여는 창, 서명된 배포 앱에서의 같은 동작.
  - Windows: 전부다. 숨긴 창이 뜨고 보고하는지, Edge 의 오류 화면에 끝 알림이 어느 주소로 오고 물음에 `0` 이 오는지, 트레이와 점프 목록으로 연 창이 늦게 보일 때 앞으로 오는지, 페이지의 프로세스를 끝냈을 때 창이 15~20초 뒤에 닫히는지, 최소화하거나 다른 창에 가려진 멀쩡한 창과 페이지를 늦게 받는 숨은 창이 닫히지 않는지.
  - 모든 플랫폼: 멀쩡한 tailnet 호스트와 LAN 호스트, 꺼진 호스트, TailRemote 만 끈 호스트, 잠들었다가 깨어나는 LAN Mac 에서 확인에 걸리는 시간(기록에 남는다). 두 한도(3.0초, 7.5초)가 맞는 값인지는 그 시간으로 가린다. 443 포트의 호스트에서 보고가 받아들여지는지(셸은 `:443` 을 적고 페이지는 뺀다). 데스크톱은 창 하나를 열어 두고 하나를 연결하는 중에 잠들었다 깨어났을 때 둘 다 바로 실패로 보이지 않는지.

## 8. 플랫폼별 차이

| | macOS | Windows 11 | Android |
| --- | --- | --- | --- |
| 웹 엔진 | WKWebView | WebView2 | 시스템 WebView |
| Viewer 창 | 장치마다 창 | 장치마다 창 | 화면 하나를 오감 |
| Tailscale 장치 목록 | CLI | CLI | 저장된 호스트의 `/api/peers` |
| Tailscale 상태와 연결 | CLI | CLI + 트레이 앱 | VPN 여부로 짐작, Tailscale 앱에 연결 요청 |
| Tailscale 계정 전환 | 지원 | 지원 | 없음(Tailscale 앱에서 한다) |
| 이 기기의 TailRemote 호스트 | 살피고 켠다 | 살피고 켠다 | 없음 |
| mDNS(같은 네트워크 검색) | 지원 | 지원 | 없음 |
| LAN 모드 평문 HTTP | `Info.plist` 예외 | 설정 불필요 | 평문 허용 설정 |
| Viewer 의 전체 화면 | 창 전체 화면 | 창 전체 화면 | 시스템 막대 숨김 |
| 새 Viewer 창의 기본 모양(12절) | 최대화한 창 | 최대화한 창 | — |
| 페이지와 상관없이 전체 화면에서 나오는 길(7절) | 화면 위쪽의 제목 막대 | 페이지가 실패하면 저절로, 트레이 메뉴 「전체 화면 끝내기」 | 화면 가장자리를 쓸면 나오는 시스템 막대 |
| 전체 화면 단축키와 안내(7절) | 없음(키는 모두 원격으로 간다) | Ctrl+Alt+Enter | 없음 |
| Ctrl 과 Cmd 맞바꾸기(7절, 12절) | 설정으로 켠다(끄기 전까지 켜짐) | 설정으로 켠다(끄기 전까지 켜짐) | 없음 |
| 원격 Mac 의 한/영 전환 키(7절, 12절) | 조종받는 동안 Control+Space 로 바꾼다(설정, 끄기 전까지 켜짐) | Caps Lock·한/영 키 → Control+Space(설정, 끄기 전까지 켜짐) | 없음 |
| Viewer 로 파일 보내기(7절) | 붙여넣기, 끌어 놓기 | 붙여넣기, 끌어 놓기 | 없음 |
| Viewer 의 영상 코덱 | 엔진의 기본값 | Edge 의 기본값(인자로 켜지 않는다) | 엔진의 기본값 |
| Viewer 페이지 감시(7절) | 5초마다 묻고 20초 안에 답이 없으면 「연결 실패」 | 같다 | 열기 감시(문서가 20초 안에 뜨지 않으면 목록으로) |
| 앱을 벗어났을 때의 원격 화면 | 창이 그대로 남는다 | 창이 그대로 남는다 | 작은 창(PIP)으로 남는다(설정으로 끌 수 있다) |
| 「바로 연결」 목록이 보이는 자리(15절) | Dock 메뉴 | 트레이 메뉴, 작업 표시줄 점프 목록 | 앱 바로 가기(4대), 홈 화면 위젯(10대) |
| Viewer 의 파일 받기 | 다운로드 폴더 | 다운로드 폴더 | 시스템 다운로드 관리자 |
| 권한 안내 항목(12절) | 4개 | 2개 | 1개 |
| 빌드 | 로컬 또는 GitHub Actions | GitHub Actions | 로컬 또는 GitHub Actions |

Linux 는 대상 플랫폼이 아니다. core 는 Linux 에서 컴파일되고 테스트되지만(CI), 이 기기의 호스트는 `unsupported` 이고 앱 꾸러미는 만들지 않는다. iOS 도 대상이 아니다.

### macOS

- `Info.plist` 에 넣는 것: 평문 HTTP 예외(`NSAllowsLocalNetworking`, `NSAllowsArbitraryLoadsInWebContent`), 로컬 네트워크 권한 문구(`NSLocalNetworkUsageDescription`)와 `NSBonjourServices` 의 `_tailremote._tcp`, 다운로드 폴더 권한 문구(`NSDownloadsFolderUsageDescription`).
- 개발자 인증서 없이 임시 서명(`signingIdentity: "-"`)만 한다. 공증은 하지 않는다. 최소 macOS 13.0.
- Dock 아이콘을 누르면 쓰던 창으로 돌아가고, 창이 하나도 없으면 목록 창을 다시 연다(15절).

### Android

- **매니페스트.** 권한은 `INTERNET` 과 `ACCESS_NETWORK_STATE`(VPN 이 켜져 있는지 보고, 홈 화면 위젯이 VPN 이 켜질 때의 알림을 거는 데 쓴다) 둘이다. 둘 다 설치할 때 주어지고 사용자에게 묻지 않는다. `<queries>` 에 `com.tailscale.ipn` 하나를 적어 Tailscale 앱의 설치 여부를 알고 실행 인텐트를 얻는다. 평문 HTTP 를 허용한다(`usesCleartextTraffic`). `minSdk` 24, `targetSdk` 36(37 부터는 LAN 주소 접속에 실행 중 권한이 필요하다). 작은 창(PIP), 앱 바로 가기, 홈 화면 위젯은 권한이 필요 없고, 다른 앱에 여는 것(내보낸 구성 요소)도 늘리지 않는다. 다른 앱에 내보내는 것은 런처가 띄우는 화면(`MainActivity`) 하나뿐이다. 위젯이 더하는 구성 요소 셋(리시버, 서비스, 화면 없는 액티비티)은 모두 내보내지 않는다.
- **백업에서 뺀다.** 앱 데이터를 클라우드 백업, 기기 간 옮기기, adb 백업 어디에도 넣지 않는다(`allowBackup`·`fullBackupContent` 끔, `dataExtractionRules` 로 모든 영역 제외). WebView 저장소에 호스트가 심은 쿠키가 있고, LAN 모드에서는 그 값이 접속 코드 구실을 하기 때문이다. 그래서 저장한 장치 목록도 새 기기로 옮겨지지 않는다.
- **WebView 가 읽는 주소.** `content://` 와 `file://` 주소를 읽지 않게 한다(`allowContentAccess`, `allowFileAccess` 끔). 앱이 여는 것은 목록 화면과 호스트의 웹 주소뿐이다. `FileProvider` 는 웹 페이지의 파일 선택기가 카메라로 찍을 때 쓰는 폴더 하나만 내준다.
- **액티비티.** 선언할 수 있는 구성 변경(회전, 분할 화면, 키보드·마우스 연결, DeX, 글자 크기, 밝은·어두운 모드 등)을 모두 직접 처리한다고 적어 액티비티가 다시 만들어지지 않게 한다. 다시 만들어지면 WebView 가 목록 화면부터 새로 떠서 보고 있던 원격 화면이 끊긴다. 작은 창(PIP)으로 바뀔 때의 변경(`screenSize`, `smallestScreenSize`, `screenLayout`, `orientation`)도 여기에 든다. 액티비티는 `singleTask` 하나이고, 작은 창을 지원한다고 적는다(`supportsPictureInPicture`).
- **시스템 화면 요소.** 액티비티가 상태 막대, 내비게이션 막대, 카메라 구멍, 키보드가 차지한 만큼 화면을 안으로 들이고, 웹 페이지에는 그 값을 0 으로 내려보낸다. 그래서 목록 화면과 호스트의 페이지 어디서나 CSS 의 `safe-area-inset-*` 은 0 이고, WebView 버전에 따라 막대나 키보드가 내용을 덮는 일이 없다. 들여 생긴 자리는 지금 페이지의 바탕색으로 칠한다(목록 화면의 색은 `src/styles/tokens.css` 의 값과 `res/values*/colors.xml` 의 값이 같아야 한다).
- **뒤로 가기.** 호스트의 페이지에서는 WebView 기록을 한 칸씩 되짚고, 끝에서 목록으로 돌아온다(Tauri 가 처리한다). 목록 화면이 뜨면 액티비티가 WebView 기록을 비우므로, 닫은 Viewer 가 뒤로 가기로 다시 열리지 않는다. 목록 화면에서는 액티비티가 뒤로 가기를 받아 페이지의 `window.__TAILPILOT_BACK__()` 에 묻는다. 떠 있는 대화상자나 메뉴가 있으면 그것이 닫히고, 없으면(또는 0.7초 안에 답이 없으면) 평소대로 앱에서 나간다. 대화상자가 명령을 기다리는 동안에는 뒤로 가기를 받되 닫지 않는다. 호스트의 페이지가 같은 이름의 함수를 만들어도 불리지 않는다.
- **전체 화면.** `viewer_set_fullscreen` 은 Kotlin 플러그인을 거쳐 상태 막대와 내비게이션 막대를 숨긴다. 숨긴 막대는 화면 가장자리를 쓸면 잠깐 나왔다 들어간다. 카메라 구멍 자리는 그대로 비워 둔다. 호스트의 페이지가 떠 있을 때만 켜지고, 목록 화면으로 돌아오면 막대를 되돌린다. Android 10 까지는 숨긴 막대의 크기를 시스템이 계속 알려 주므로, 전체 화면인 동안에는(분할 화면 제외) 막대 몫을 빼고 카메라 구멍과 키보드만큼만 들인다.
- **파일 받기.** WebView 는 파일을 스스로 저장하지 않으므로, 같은 주소를 시스템의 다운로드 관리자에게 넘긴다. 지금 보고 있는 호스트가 자기 출처에서 주는 파일만 받고(`blob:`, `data:` 도 거절), LAN 모드 호스트가 요구하는 쿠키를 요청 머리글로 같이 넘긴다. 파일 이름은 호스트가 보낸 값에서 폴더, 제어 문자, 쓸 수 없는 글자, 앞의 점을 떼어 내고, 이어진 점은 하나로 줄이고(Android 10 의 다운로드 관리자는 경로에 `..` 이 있으면 거절한다), 200바이트로 자른다. 저장소 권한 없이 쓸 수 있는 곳에 둔다. Android 10 이상은 기기의 「다운로드」 폴더, Android 7~9 는 이 앱의 외부 저장소 안 `Download` 폴더다. 시작과 거절은 토스트로, 진행과 완료는 시스템 알림으로 알린다. 주소와 쿠키는 기록에 남기지 않는다.
- **화면 켜 두기.** 호스트의 페이지를 보는 동안에는 화면이 꺼지지 않게 한다. 권한은 필요 없고, 목록 화면으로 돌아오면 풀린다. 작은 창(PIP)인 동안에는 앱이 창에 건 표시를 푼다. 다만 영상이 나오는 동안에는 WebView 쪽에서 화면을 켜 두므로, 원격 화면이 나오는 작은 창을 띄워 둔 동안에는 화면이 꺼지지 않는다(Android 17, WebView 159 에서 확인). 영상이 없는 페이지의 작은 창에는 화면 켜 두기가 걸리지 않는다.
- **작은 창(PIP).** 원격 화면을 보다가 앱을 벗어나면(홈, 최근 앱, 쓸어 넘기기) 화면을 뒤로 보내지 않고 작은 창으로 남긴다. 설정 `pictureInPicture`(12절)가 켜져 있을 때만이고, 끄면 예전처럼 뒤로 간다.
  - **언제.** 셸이 호스트의 문서가 떴다고 알려 주었고(그 문서의 shim 이 처음 보고했다. 7절의 열기 감시와 같은 신호다), 지금 주소가 호스트의 것이고, 설정이 켜져 있고, 기기가 작은 창을 지원하고, Android 8.0(API 26) 이상일 때다. 목록 화면, 호스트로 가는 중, 호스트에 닿지 못해 뜬 오류 화면은 작은 창이 되지 않는다. 이 판단은 Kotlin 의 순수 함수 `PipPolicy.shouldOffer` 에 있다.
  - **어떻게.** Android 12(API 31) 이상은 그 조건일 때만 「스스로 작은 창으로 바꾸기」(`setAutoEnterEnabled`)를 켜 두고, 바꾸는 것은 시스템이 한다. Android 8.0~11 은 사용자가 벗어나려는 순간(`onUserLeaveHint`)에 직접 바꾼다. Android 7.x 에서는 하지 않는다.
  - **모양.** 작은 창의 가로세로 비는 원격 화면의 크기(shim 이 보고한 스트림의 가로·세로)에 맞춘다. 그래야 Viewer 가 화면을 창 안에 맞춰 넣을 때(`object-fit: contain`) 빈 띠가 생기지 않는다. Android 가 받는 범위(1:2.39 ~ 2.39:1)를 벗어나면 가장 가까운 끝으로 바꾸고, 크기를 아직 모르면 16:9 다. 크기가 바뀌면 작은 창인 동안에도 다시 맞춘다.
  - **셸이 알려 주는 것.** Rust 는 호스트의 문서가 떴을 때, 목록 화면이 다시 떴을 때, 원격 화면의 크기가 달라졌을 때 플러그인의 `setPictureInPicture { hostShown, enabled, width, height }` 로 지금 상태를 통째로 알린다(`enabled` 는 설정값, 크기를 모르면 0). 같은 상태는 다시 보내지 않고, 잇달아 생긴 변화는 순서대로 하나씩 보낸다. 화면 쪽은 주소가 호스트의 것이 아니게 되면 이 소식을 기다리지 않고 바로 거둔다.
  - **작은 창인 동안.** 액티비티는 「멈춤」 상태가 되고 Tauri 의 화면 틀은 그때 WebView 도 멈추는데, 멈춘 WebView 는 그리기를 그만둔다. 그래서 작은 창인 동안에는 WebView 를 다시 깨워 둔다. 페이지에는 `onPictureInPicture(true)` 로 알려, shim 이 원격 화면 위에 겹쳐 뜨는 것들을 가리게 한다(7절). 작은 창에서는 입력할 수 없다.
  - **돌아오기.** 작은 창을 눌러 키우면 앞서의 상태로 돌아간다. 시스템 막대를 숨겨 둔 상태였으면 다시 숨기고, 화면 켜 두기를 다시 건다. 페이지에는 `onPictureInPicture(false)` 로 알린다. 뒤로 가기도 전과 같다.
  - **닫기.** 작은 창을 치우면(끌어서 버리기, 닫기 단추) 원격 화면을 끝낸다. 화면 쪽이 셸에 알리고(`pipClosed`), 셸은 `close_viewer` 와 같은 길로 목록 화면의 주소를 다시 부른다. 호스트의 페이지가 사라지므로 연결도 끊긴다. 앱을 앞으로 가져오지 않는다. 키운 것인지 치운 것인지는 화면의 상태로 가린다. 치웠으면 화면이 먼저 가려지고(`onStop`) 그 뒤에 작은 창이 끝났다는 알림이 온다. 순서가 반대인 기기에서도 알아보게, 알림 뒤에 앞으로 오지 않은 채 가려지면 치운 것으로 본다(`PipLifecycle`). 알림이 왔을 때 화면이 이미 앞에 와 있으면 키운 것으로 끝난 일이라 더 기다리지 않는다(기다리면 나중에 화면을 끄거나 다른 앱으로 넘어갈 때 치운 것으로 잘못 보아 원격 화면을 끊는다). 작은 창인 채로 화면이 꺼진 것은 닫은 것이 아니다.
  - **확인한 것.** Galaxy(Android 17, One UI 9, WebView 159)에서 실제 호스트로 보았다. 홈 키와 최근 앱 키 모두 작은 창이 되고, 작은 창의 그림은 계속 바뀌며, 가로세로 비가 원격 화면과 같다(1.54). 앱을 다시 띄우면 화면 전체로 돌아오고 뒤로 가기가 목록 화면으로 간다. 목록 화면에서 나가거나 설정을 끄면 작은 창이 되지 않는다. 작은 창이 되는 순간에 WebView 가 그래픽 버퍼 오류를 한 번 기록하지만 그림은 이어진다. 작은 창을 치우는 길과 화면이 꺼지는 경우는 기기에서 확인하지 못했고 단위 테스트로만 덮여 있다. Android 8.0~11 의 길(`onUserLeaveHint`)도 기기에서 돌려 보지 않았다.
- **앱 바로 가기.** 앱 아이콘을 길게 누르면 뜨는 목록에 바로 연결할 수 있는 장치를 넷까지 올린다(Android 7.1, API 25 이상의 `ShortcutManager`. 라이브러리를 더하지 않는다). 무엇을 올리는지는 15절의 바로 연결 목록과 같고, 끝난 탐색이 보관될 때마다 맞춘다. 앞서 올린 것과 같으면 다시 올리지 않고, 목록이 비면 올려 둔 것을 모두 지운다.
  - **이름과 아이콘.** 짧은 이름은 장치의 표시 이름을 25자까지, 긴 이름은 40자까지 쓰고 넘으면 끝을 「…」로 줄인다. 아이콘은 장치의 OS 마다 다르다(`ic_shortcut_os_macos`, `_windows`, `_linux`, 모르면 `_unknown`). 옅은 원 위에 홈 화면 위젯의 타일과 같은 그림을 놓은 것이고, 상표의 로고는 쓰지 않는다(아래 「홈 화면 위젯」의 「OS 그림」).
  - **런처에 남는 것.** 올린 장치의 이름과 주소(장치 id)는 시스템 런처의 저장소에 남는다. 사용자가 바로 가기를 홈 화면에 꺼내 두면 목록에서 빠진 뒤에도 남는다.
  - **인텐트.** 바로 가기는 이 앱의 화면을 직접 가리키는 인텐트(동작 `app.tailpilot.action.CONNECT`, 장치 id 는 `app.tailpilot.extra.DEVICE_ID`)다. 받는 조건(intent-filter)을 더 적지 않으므로 새로 열리는 입구는 없다. 다만 화면은 런처가 띄워야 해서 다른 앱에도 열려 있고, 어느 앱이든 같은 인텐트를 보낼 수 있다. 그래서 장치 id 는 믿지 않는 입력으로 다룬다. 화면 쪽은 모양만 보고(웹 주소 모양, 300자 이하) 셸에 넘기고, 셸은 15절의 규칙대로 아는 장치인지 확인한 뒤에만 연다. 접속 코드는 받지 않는다. 받지 않는 요청은 지금 화면을 그대로 둔다.
  - **언제 여는가.** 화면이 떠 있으면 그 화면이 인텐트를 받고(`onNewIntent`), 앱이 꺼져 있었으면 켜지면서 받는다(`onCreate`). 최근 앱 목록에서 되살아날 때 시스템이 다시 주는 처음의 인텐트로는 열지 않는다. 앱을 막 켠 참이면 목록 화면이 한 번 다 뜬 뒤에 연다. 셸은 목록 화면의 첫 페이지 로드에서 돌아올 주소를 알게 되므로, 그 전에 열면 돌아올 길이 없다. 저장된 적 없는 장치는 첫 탐색이 끝날 때까지 기다렸다가 그때도 모르는 장치면 열지 않는다. 다른 장치의 페이지가 떠 있으면 고른 장치가 답하는지부터 확인하고, 답할 때만 목록 화면으로 돌아간 다음에 연다(곧바로 가면 뒤로 가기가 앞선 호스트를 다시 열려고 한다). 같은 장치가 이미 떠 있으면 아무것도 하지 않는다. 목록 화면으로 돌아가는 중에 온 요청은 그 화면이 뜬 뒤에 연다(떠나는 중인 장치를 다시 고른 것이어도). 받아들인 요청마다 차례를 매기고 마지막 것만 연다. 확인이 어느 것부터 끝나든 밀려난 요청은 열지도 알리지도 않는다. 미뤄 둔 요청은 하나뿐이고 뒤의 것이 앞의 것을 덮는다. 받지 않는 요청에는 차례를 매기지 않으므로, 다른 앱이 보낸 엉뚱한 요청이 사용자가 고른 장치를 밀어내지 못한다.
  - **열지 못하면.** 호스트가 연결 전 확인(7절의 「연결하는 차례」)에 답하지 않으면 `main` 을 호스트로 보내지 않는다. 목록 화면이 떠 있으면 그 화면이 까닭을 적은 알림을 띄우고 그 장치에 「연결 실패」를 보인다. 다른 장치의 원격 화면을 보는 중이었으면 그 화면을 그대로 두고 토스트 하나만 띄운다(15절의 「열지 못했을 때」). 호스트가 답했는데 그 페이지가 뜨지 않으면 7절의 열기 감시가 늦어도 20초 뒤에 목록 화면으로 되돌리고, 그 화면이 같은 알림을 띄운다. 모르는 장치처럼 받지 않는 요청은 기록(logcat)에만 남는다.
- **홈 화면 위젯.** 이 기기의 Tailscale 상태와 15절의 바로 연결 목록을 홈 화면에 보인다. 장치를 누르면 바로 연결하고, Tailscale 이 꺼져 있으면 위젯에서 연결을 요청할 수 있다. 플랫폼의 `AppWidgetProvider` 와 `RemoteViews` 로 만들고 라이브러리를 더하지 않는다. 구성 요소는 셋이고 모두 다른 앱에 내보내지 않는다: 위젯(`DevicesWidget`, 리시버), 목록에 타일을 대는 서비스(`WidgetRowsService`, `BIND_REMOTEVIEWS` 권한을 요구해 시스템만 붙는다), Tailscale 버튼이 거치는 화면 없는 액티비티(`TailscaleRequestActivity`).
  - **모양.** Galaxy 의 기본 위젯들과 한 식구로 보이되 어느 것의 복사본도 아니게 한다. 식구로 맞춘 것은 넷이다: 모서리(Android 12, API 31 부터 시스템이 정한 `system_app_widget_background_radius`, 그 전에는 26dp), 시스템 글꼴, 넉넉한 여백, 그림자도 그러데이션도 없는 한 가지 색의 면. 나머지는 이 앱의 것이다. 색은 목록 화면의 것(`src/styles/tokens.css`)을 그대로 쓴다: 바탕은 `bg`, 타일과 칩은 `surface`, 강조색은 `accent`, 상태 점은 `success`·`warning`. 바탕은 비치지 않는다. 배경 화면이 무엇이든 글자의 대비가 같고(본문과 작은 글 모두 4.5:1 이상. 테스트가 자원의 값으로 잰다), 비치는 숯빛 바탕의 캘린더 위젯과도 갈린다. 머리글은 왼쪽에 앱의 표시(목록 화면 머리의 것과 같은 강조색 네모와 화살표)와 이름, 오른쪽에 Tailscale 상태 칩(점과 글)과 테두리만 있는 새로 고침 그림이다. 그 아래의 장치는 글 줄이 아니라 타일이다: 바탕보다 한 단 밝은 둥근 네모에 OS 그림이 든 자리, 이름, 작은 OS 이름. 색은 밝은·어두운 모드를 자원(`values`, `values-night`)으로만 가른다. 위젯은 홈 화면이 그리므로 그래야 시스템의 모드를 따른다. 글자 크기는 sp 라 시스템의 글자 크기를 따르고, 자리의 높이는 dp 로 정한다(아래 「크기에 따른 짜임」). 타일은 56dp 가 기본이고, 남는 높이가 있으면 그만큼 높아진다. 머리글과 타일로 된 짜임(좁은 것, 기본, 긴 것)에서 표시, 좁은 머리글의 상태, 새로 고침, 타일을 누르는 자리의 높이는 40dp 이상이다. 상태 칩과 그 옆의 「연결」 단추는 제 모양(높이 26dp)이 곧 누르는 자리이고, 한 줄짜리 넓은 짜임은 윗줄이 30dp 라 그보다 낮다.
  - **OS 그림.** 타일과 칩, 앱 바로 가기에는 장치의 OS 마다 다른 그림이 들어간다. 선으로만 그린 한 가지 색의 그림 넷이고 이 앱이 그린 것이다: macOS 는 Mac 자판의 커맨드 키 매듭(`ic_widget_os_macos`), Windows 는 가운데 살이 십자로 난 창틀, Linux 는 명령줄 창(꺾쇠와 밑줄), 모르는 장치는 받침이 달린 모니터다. Apple 과 Windows 의 로고, 펭귄 그림은 일부러 쓰지 않았다. 남의 상표를 앱의 그림으로 싣지 않으려는 것이다. OS 는 셸이 바로 연결 목록의 항목에 실어 보내고(15절의 `QuickEntry.os`), 모르는 값은 모르는 장치로 본다(`DeviceOs`). 색은 쓰는 자리에서 입힌다(`android:tint`). 앱 바로 가기의 그림은 같은 선을 옅은 원 위에 놓은 것이고, 선의 자리가 어긋나지 않는지 테스트가 견준다.
  - **홈 화면이 줄여 그릴 때.** Galaxy 의 홈 화면(One UI 9 에서 확인)은 칸이 촘촘한 격자에서 다른 앱의 위젯을 통째로 줄여 그린다. 위젯 옵션의 `hsResizeRatio` 가 그 비율이다. 5칸 격자에서 이 위젯은 0.8, Galaxy 의 기본 위젯은 1.0 이었고, 손대지 않으면 글자·단추·모서리가 모두 0.8배로 보였다. 그래서 그 비율의 역수만큼 키워 그린다(`WidgetModels.contentScale`, 2배까지). 바깥의 틀이 카드를 위젯 자리의 1/배율만큼만 차지하게 놓고(`setWeightSum`), 가로는 안쪽 틀을, 세로는 카드를 그 배율로 키운다(`setScaleX`, `setScaleY`). 한 겹에서 가로세로를 같이 키우면 키운 뷰가 더 좁은 부모를 벗어나 잘리고 그 자리는 눌리지도 않는다. 이 호출들을 위젯에 쓸 수 있는 것은 Android 12(API 31)부터라 그 전에는 키우지 않는다(AOSP 의 `View.java` 로 확인했다. 7.0 에는 `setScaleX` 에 `@RemotableViewMethod` 가 없다). 비율은 위젯마다 읽고, 크기나 격자가 바뀌면(`onAppWidgetOptionsChanged`) 다시 그린다. 그 옵션이 없는 런처에서는 아무것도 하지 않는다. 짜임을 고를 때의 크기는 홈 화면이 알려 준 크기를 이 배율로 나눈 것이다(`WidgetSizes.content`. 4×2 칸은 396×234dp 로 알려 오고 내용은 317×187dp 를 쓴다). 위젯 목록의 미리 보기에는 적용하지 않는다.
  - **크기.** 기본 4×2 칸이고 가로세로로 늘리고 줄일 수 있다. 가장 작게는 2×1 칸쯤(`minResizeWidth` 110dp, `minResizeHeight` 40dp)이다. 늘리는 쪽에는 상한을 두지 않는다. 타일이 더 들어갈 뿐이다. 위젯 목록의 미리 보기(Android 12 이상의 `previewLayout`)는 기본 짜임에 예시 장치 둘을 넣은 것이다. 위젯 목록에 보이는 이름은 「바로 연결」 / `Quick connect` 다.
  - **크기에 따른 짜임.** 작아지면 잘라 내지 않고 덜 보인다. 내용이 쓰는 크기(dp)에서 짜임 다섯 가운데 하나를 고른다(`WidgetSizes.classOf`. 너비 250dp, 높이 120dp·250dp 가 경계다). 크기는 Android 12 부터 홈 화면이 주는 크기의 목록(`OPTION_APPWIDGET_SIZES`)으로 받아 크기마다의 `RemoteViews` 를 묶어 주고(`RemoteViews(Map<SizeF, RemoteViews>)`), 그 전에는 옵션의 최소·최대 너비와 높이에서 세로·가로 화면의 크기 하나씩을 얻는다(`RemoteViews(landscape, portrait)`). 크기가 바뀌면(`onAppWidgetOptionsChanged`) 다시 그린다. 크기를 알 수 없으면 기본 짜임이다.
    - **가장 작은 것**(`TINY`, 2×1 칸쯤): OS 그림 하나와 글 두 줄. 윗줄은 장치가 하나면 그 이름(누르면 바로 연결), 여럿이면 「장치 2대」(누르면 TailPilot), 없으면 「장치 없음」이고 아랫줄은 Tailscale 상태다. 글 두 줄이 들어가지 않는 높이(56dp 미만)에서는 아랫줄을 뺀다. 새로 고침, Tailscale 단추, 확인한 시각은 둘 자리가 없어 뺐다. 카드를 통째로 누른다.
    - **한 줄짜리 넓은 것**(`STRIP`, 4×1 칸쯤): 윗줄에 표시, 상태 칩, 「연결」「설치」 단추, 새로 고침(과 확인한 시각), 아랫줄에 장치 칩을 가로로 놓는다. 가로로는 굴릴 수 없으므로 들어가는 만큼(칩 하나 116dp 이상, 많아야 셋)만 놓고 나머지는 「+3」으로 알린다(누르면 TailPilot).
    - **좁은 것**(`SMALL`, 2×2 칸쯤): 머리글은 점과 두 줄짜리 상태(「Tailscale」, 그 아래 「연결됨」)이고 표시와 앱 이름은 없다. 점은 아래 타일의 왼쪽 끝(카드에서 12dp)에 맞춘다. 넓은 머리글의 표시와 같은 자리다(전에는 14dp 라 타일과 2dp 어긋났다). 오른쪽 자리는 하나뿐이라 새로 고침을 두되, Tailscale 이 꺼져 있거나 없는데 장치가 보이면 그 자리에 연결(설치) 그림 단추를 둔다. 확인한 시각은 상태의 둘째 줄에 붙여 적는다(「연결됨 · 18:40」). 타일은 한 열이고 56dp 타일에는 이름만 두 줄까지 적는다(OS 는 그림이 알린다). 높아진 타일은 아래 「남는 높이는 타일이 쓴다」를 따른다. 장치가 없을 때의 안내는 「장치 없음」과 단추로 줄인다(까닭은 머리글의 상태가 알린다).
    - **기본**(`MEDIUM`, 4×2 칸)과 **긴 것**(`LARGE`, 세 줄 이상): 위의 「모양」 그대로다. 짜임은 같고 높이에 들어가는 만큼 타일이 는다. 장치가 한 열에 다 들어가지 않으면 두 열의 격자로 바꾸고(56dp 의 반 너비 타일에는 이름만 두 줄까지), 다 들어가면 한 열의 넓은 타일(이름과 OS 이름)로 둔다. 한 열에 들어가는지는 56dp 타일로 센다. 높아진 타일의 모양은 아래 「남는 높이는 타일이 쓴다」에 있다. 앱 이름은 머리글에 자리가 있을 때만 글자로 보인다(너비 300dp 이상이고 칩 옆의 「연결」 단추도 확인한 시각도 없을 때). 표시는 늘 보인다.
    - **온전한 타일만.** 줄 수와 열 수는 56dp 타일로 센다. 타일의 사이(6dp), 머리글과 여백(62dp)은 dp 로 못박혀 있다. 높이에 온전히 들어가는 줄 수를 세고(`WidgetPlans.panel`), 장치가 그 줄에 다 들어가지 않으면(굴려 본다) 그 줄 수만큼만 보인다. 보이는 줄들은 머리글 아래의 높이를 나눠 갖고(아래 「남는 높이는 타일이 쓴다」), 나누고 남은 몇 dp 만 목록의 위아래 여백으로 돌린다(`setViewPadding`. 반씩 나누고 위로는 8dp 까지). 목록의 높이는 그 줄들에 꼭 맞춘다(아래 「px 로 옮길 때」). 그래서 처음 보이는 자리에서는 잘린 타일이 없고, 굴려 보는 목록도 온전한 줄에서 끝난다. 목록은 그대로 굴러가고(`ListView`, 두 열은 `GridView`), 장치가 더 있으면 밀어 올려 본다. 두 열을 `setNumColumns` 로 바꾸지 않고 목록과 격자를 따로 둔 것은 그 호출이 Android 12 부터만 되기 때문이다(AOSP 의 `GridView.java` 로 확인했다).
    - **남는 높이는 타일이 쓴다.** 보이는 줄들이 머리글 아래의 높이를 똑같이 나눠 갖는다: 타일의 높이 = (머리글 아래의 높이 − 줄 사이의 6dp 들) ÷ 줄 수(소수는 버린다). 줄 수는 장치가 굴리지 않고 다 들어가면(장치 수가 줄 수 × 열 수 이하) 장치가 차지하는 줄 수이고, 아니면(굴려 본다) 56dp 타일로 온전히 들어가는 줄 수다. 굴려 보는 목록의 보이는 줄도, 쌓아 그릴 수 없는 가로 타일도 같은 셈이고 타일의 높이에는 상한이 없다. 그래서 타일 아래에 띠로 남는 높이가 없다. 여백이 되는 것은 줄 수로 나누고 남은 나머지뿐이다(줄 수보다 작다. 잰 크기에서는 0~3dp). 줄 수와 열 수, 굴릴지는 전과 같이 56dp 타일로 세므로, 타일을 키운다고 보이는 장치가 줄지 않는다. 전에는 56dp 타일을 놓고 남은 높이를 모두 여백으로 돌렸다. 그래서 접는 휴대폰의 펼친 화면에 장치 둘을 놓으면 4×2 칸(382×145dp)에서는 타일 아래로 31dp 가, 4×4 칸(382×315dp)에서는 141dp(카드의 45%)가 비었다. 지금은 그 크기에서 타일이 83dp, 123dp 가 되고 타일 아래에는 카드의 아래 여백 12dp(4×4 칸은 나누고 남은 1dp 를 더해 13dp)만 남는다. 굴려 보는 목록에서 남던 띠도 없어졌다. 그 4×2 칸에 장치가 셋 이상이면 전에는 56dp 타일 한 줄 아래로 31dp 가 남았는데 지금은 그 한 줄이 장치가 둘일 때와 같은 83dp 다. 387×158dp 에 장치 셋 이상(전에는 타일 아래로 44dp)은 96dp 한 줄, 382×230dp 와 277×230dp 에 장치 다섯 이상(54dp)은 81dp 두 줄, 171×145dp 에 장치 둘 이상(31dp)은 83dp 한 줄이다. 잰 크기 아홉에 장치 1, 2, 3, 5, 8대를 밀도 2.625 로 그려 잰 타일 아래의 높이는 11.8~15.2dp 다(가장 큰 것은 4×4 칸에 장치 여덟을 네 줄로 놓고 3dp 가 남을 때다). 굴려 보는 목록은 보이는 줄에서 끝나고 나머지 장치는 밀어 올려야 보인다. 장치가 더 있다는 표시는 전에도 지금도 없다.
      - **높이를 넣는 방법.** 타일의 높이는 레이아웃에 못박지 않고(`wrap_content`, `minHeight` 56dp) 목록 서비스가 타일마다 가장 낮은 높이를 올려서 맞춘다(`RemoteViews.setInt(…, "setMinimumHeight", …)`). 타일의 높이를 직접 넣는 호출(`setViewLayoutHeight`)은 Android 12(API 31)부터이고, `setMinimumHeight` 는 Android 7.0 에서도 위젯에 쓸 수 있다(AOSP 7.0 의 `View.java` 에 `@RemotableViewMethod` 가 있다). 내용이 그 높이보다 높으면 타일이 자랄 뿐 글자가 잘리지는 않는다. 치수는 dp 로 넣으므로, 홈 화면이 줄여 그릴 때 카드를 통째로 키우는 맞춤(위의 「홈 화면이 줄여 그릴 때」)에 타일도 같이 맞는다. 모양과 높이는 목록 서비스에 주소로 알린다(`tailpilot-widget://tiles/<모양>/<이름 줄 수>/<높이>/<os|name>`, `WidgetTiles.encode`). 높이가 없는 예전 주소는 56dp 로 읽고, 읽을 수 없는 주소는 56dp 의 넓은 타일로 그린다.
      - **높아진 타일의 모양**(`WidgetTiles.look`. 모양마다 레이아웃이 하나다). 높기만 하고 내용이 그대로면 작은 타일에 빈 자리를 두른 것처럼 보인다. 그래서 타일이 높아지면 OS 그림과 이름을 키우고 줄을 더 보인다. 넉넉한 타일(`ROOMY`, 높이 80dp 부터, 너비 170dp 이상)은 OS 그림 40dp, 이름 16sp 두 줄까지, OS 이름 13sp 다. 두 열짜리 격자의 반 너비 타일(펼친 화면에서 176dp)도 이 모양을 쓰므로, 전에 이름만 보이던 그 타일에 OS 이름이 보인다. 큰 타일(`GRAND`, 104dp 부터, 너비 250dp 이상)은 OS 그림 52dp, 이름 20sp, OS 이름 14sp 다. 쌓는 타일(`STACKED`, 160dp 부터)은 56dp 의 OS 그림 아래에 이름(20sp, 두 줄까지)과 OS 이름을 가운데로 쌓는다. 장치가 하나뿐인 긴 위젯이 그렇다. 너비 250dp 이상의 타일은 이름을 한 줄로 두고 131dp 부터 쌓는다. 너비 170dp 미만의 타일(3칸 너비 위젯의 반 너비, 2칸 너비 위젯)은 큰 그림을 넣으면 이름의 자리가 남지 않아 작은 OS 그림(30dp)을 그대로 두고, 71dp 부터 이름 두 줄 아래에 OS 이름을 적는다. 그 밖의 56~79dp 타일은 56dp 타일과 같은 모양이다. 굴려 보는 목록의 타일도 높이에 따라 같은 모양을 쓴다. 그래서 펼친 화면 4×2 칸에 장치가 셋 이상이어도 보이는 두 타일은 장치가 둘일 때와 같다(83dp 의 넉넉한 타일에 이름 두 줄까지와 OS 이름).
      - **상한은 없다.** 전에는 가로로 놓는 타일(OS 그림 옆에 이름)이 128dp 까지만 자라고, 그보다 남는 높이는 목록의 위아래 여백이 됐다. 좁고 긴 위젯에서 그 여백이 타일 아래의 띠로 다시 보였다: 231×380dp 에 장치 둘이면 타일 아래로 60dp, 231×505dp 에 장치 셋이면 51dp, 277×230dp 에 장치 하나를 글자 1.3배로 보면 44dp. 그래서 상한을 없앴다. 지금 그 타일들은 156dp, 143dp, 168dp 이고 타일 아래에는 차례로 12.2dp, 13.3dp, 11.8dp 가 남는다(밀도 2.625 로 그려 잰 것). 쌓아 그릴 수 있는 높이가 되면 쌓는 타일이 되고(`WidgetTiles.stackedLines`. 이름 두 줄로 160dp 부터, 너비 250dp 이상이면 이름 한 줄로 131dp 부터이고 글자를 키우면 그만큼 올라간다), 못 미치면 가로 타일인 채로 높아진다. 그림과 글은 타일의 가운데 높이에 온다. 모양을 고르는 규칙은 높이를 어디서도 자르지 않고, 타일의 높이는 모양이나 글자 크기와 상관없이 크기와 장치 수로만 정해진다. 장치 하나는 머리글 아래를 다 쓰고(382×315dp 에서 253dp), 장치 둘도 타일이 131dp(좁은 타일은 160dp) 이상이 되는 긴 위젯에서는 쌓는다.
      - **px 로 옮길 때.** 위의 셈은 dp 다. 시스템은 치수를 하나씩 따로 px 로 옮긴다. 머리글의 높이와 여백, `ListView` 의 타일 사이는 반올림하고 `GridView` 의 줄 사이는 버린다(Android 14 의 프레임워크 코드에서 두 뷰의 생성자가 부르는 것을 확인했다. 다른 버전의 것은 읽지 않았다). 그래서 밀도가 정수가 아닌 화면에서는 dp 로 맞던 합이 px 로는 어긋난다. 밀도 2.625 에서 머리글과 위아래 여백(62dp)은 162.75px 이 아니라 164px 이고, 목록의 타일 사이는 15.75px 이 아니라 16px 이다. 전에는 아래 여백을 dp 로 세어 넣어서 마지막 타일이 목록을 1~3px 넘었고, 굴릴 것이 없는 목록이 그만큼 굴러갔다. 밀도 2.625 로 훑은 5,064가지(너비 231dp·382dp, 높이 120~330dp, 장치 1, 2, 3, 4, 5, 8대, 그대로 그릴 때와 0.8배로 줄여 그릴 때) 가운데 굴리지 않는 2,636가지의 1,280가지, 굴려 보는 2,428가지의 1,782가지가 그랬고, 0.8배로 줄여 그리는 펼친 화면 4×2 칸의 장치 둘도 1px 넘었다. 지금은 목록 아래의 여백을 px 의 나머지로 둔다(`WidgetPlans.bodyPadding`): 카드의 높이에서 머리글, 위 여백, 보이는 타일(`WidgetPlans.tilePx`. 목록 서비스가 타일에 넣는 값과 같다)과 그 사이를 px 로 빼고 남는 것이다. 카드의 높이는 센 높이에서 0.5dp 를 뺀 것으로 낮춰 잡는다. 홈 화면이 알려 준 크기를 dp 의 정수로 반올림해 쓰므로 실제 카드는 그만큼까지 낮을 수 있다. 그러면 목록은 타일이 쓰는 높이보다 낮아지지 않고, 남아도 1dp 와 1px 을 더한 것보다 적게 남는다. 타일 사이(6dp)보다 작아서 굴려 보는 목록에서도 다음 줄이 비치지 않는다. 타일의 크기와 타일 아래에 보이는 높이는 이 셈으로 달라지지 않는다. 그 높이 가운데 목록이 갖는 몫이 달라질 뿐이다. 같은 5,064가지를 밀도 1.5, 2.0, 2.25, 2.625, 2.75, 2.8125, 3.0, 3.5 로 그려 잰 결과는 어느 밀도에서나 넘침이 0 이고 목록에 남는 높이는 0~3px 이다. 장치가 없을 때의 안내는 레이아웃의 여백 그대로다.
      - **경계의 높이.** 그 모양의 글 석 줄(이름 두 줄과 OS 이름)이 위아래로 8dp 씩을 남기고 들어가는 높이다(`TileMetrics.minHeightDp`). 이름의 줄은 한글의 줄 높이인 글자 크기의 1.45배, OS 이름의 줄은 1.2배로 센다. 큰 타일의 104dp 만 그보다 넉넉하게 잡았다(94dp 에도 들어가지만 52dp 의 그림이 타일을 꽉 채운다). 글자를 키우면 글 줄의 높이만 그 배율로 늘고 그림과 여백은 그대로이므로 경계가 그만큼 올라간다. 넘치게 고르면 타일이 혼자 자라 옆 타일과 높이가 어긋나고 맨 아래 줄이 잘린다. 고른 모양이 그 높이에 들어가는지, 레이아웃에 적힌 글자 크기와 틈이 이 셈과 같은지는 테스트가 본다.
    - **큰 글자.** 시스템의 글자 크기가 1.15배를 넘으면 56dp 타일의 OS 이름 줄과 머리글의 앱 이름을 빼고 이름을 한 줄로 둔다. 그 높이에서 글자가 잘리는 것을 막으려는 것이다. 타일이 높아지면 그 글자 크기로 들어가는 만큼 다시 보인다(위의 「경계의 높이」). 글자 1.3배에서 81~96dp 의 넓은 타일은 이름과 OS 이름을, 반 너비 타일은 이름 두 줄을(86dp 부터는 OS 이름도), 123dp 의 넓은 타일은 큰 타일을 쓴다. 장치가 없을 때의 안내에 단추가 있으면 제목 아래의 작은 글도 뺀다(`PanelPlan.showsNoticeHint`. 좁은 위젯에서도 같다). 제목이 두 줄이 되면 작은 글까지 넣을 높이가 없어 단추의 아래쪽이 잘린다. 글자 크기는 타일의 높이를 바꾸지 않는다. 그 높이에 보일 것만 바꾼다. 시스템이 준 글자 배율이 유한한 양수가 아니면(숫자가 아닌 값, 무한대, 0 이하) 1 로 본다(`WidgetPlans.usableFontScale`). 전에는 숫자가 아닌 값에서 타일의 높이를 세다가 예외가 났다.
    - **줄 바꿈.** 두 줄까지 쓰는 정해진 글(가장 작은 위젯의 상태 줄, 장치가 없을 때의 제목과 작은 글)은 띄어 쓴 곳에서만 줄이 바뀌게 한다. 한글은 글자마다 줄을 바꿀 수 있어서, 그대로 두면 2칸 너비에서 「Tailscale 연결」「됨」처럼 마지막 글자만 다음 줄로 넘어간다. 한글이 낀 글자 사이마다 보이지 않는 낱말 잇기 문자(U+2060)를 끼워 막는다(`WidgetWords.whole`). 화면에 보이는 글에만 끼우고 화면 낭독기가 읽는 말에는 넣지 않는다. 로마자뿐인 낱말은 손대지 않는다. 장치 이름은 두 줄이 될 수 있는 타일에서만 같은 방식으로 다룬다(`WidgetWords.name`). 한글 낱말을 통째로 두고, 거기에 더해 글자와 글자를 잇는 이음표(`-`, `_`, `.`) 뒤에 보이지 않는 줄 바꿈 자리(U+200B)를 끼운다. 띄어 쓰지 않은 이름은 줄을 바꿀 곳이 없어, 그대로 두면 두 줄이 될 때 들어가는 데까지 채우고 아무 글자에서나 끊긴다(「DESKTOP-OF」「FICE1」. Android 14 의 글 엔진으로 그려서 보았다). 끼우면 「DESKTOP-」「OFFICE1」이 된다. 이음표 앞의 낱말 하나가 한 줄보다 길면(123dp 타일의 `Workstation-`) 여전히 글자에서 끊긴다. 한 줄짜리 이름(56dp 의 넓은 타일, 한 줄짜리 위젯의 칩, 가장 작은 위젯)은 손대지 않는다. 굴려 보는 목록의 두 줄짜리 이름도 같은 규칙을 따른다.
  - **상태 칩.** 이 기기의 Tailscale 상태다. 목록 화면의 상태 줄과 같은 사실(Tailscale 앱이 있는가, 켜져 있는 VPN 이 Tailscale 것으로 보이는가. 10절)을 같은 코드(`TailscaleApp`, `TailscaleFacts`)로 읽어 넷 가운데 하나를 보인다: 「Tailscale 연결됨」(Tailscale 로 보이는 VPN 이 켜져 있다), 「Tailscale 꺼짐」(앱은 있는데 그런 VPN 이 없다. 다른 VPN 만 켜져 있는 경우 포함), 「Tailscale 미설치」, 「Tailscale 상태 모름」(읽지 못했다). 짐작이라는 점은 10절과 같다. 글 앞의 점은 색과 모양이 같이 달라진다: 연결됨은 꽉 찬 초록 점, 꺼짐과 모름은 속이 빈 고리, 미설치는 꽉 찬 경고색 점. 칩(과 표시)을 누르면 TailPilot 이 열린다. 그릴 때마다 새로 읽는다.
  - **Tailscale 버튼.** 꺼져 있으면 「연결」이, 앱이 없으면 「설치」가 나온다. 연결돼 있거나 상태를 모르면 버튼이 없다. 자리는 하나다(`WidgetPlans` 의 `ActionPlace`): 장치가 보이면 상태 칩 옆의 옅은 강조색 단추(좁은 위젯에서는 새로 고침 자리의 그림 단추), 장치가 없으면 안내 글 아래의 단추다. 같은 단추를 두 곳에 두지 않는다. 「연결」은 목록 화면의 「연결 요청」과 같은 함수(`TailscaleApp.requestConnect`)를 부른다: Tailscale 앱의 화면 없는 연결 액티비티를 열고, 없으면 브로드캐스트를 보낸다. 「설치」는 Play 스토어의 Tailscale 화면을 연다(목록 화면의 「Tailscale 열기」가 앱이 없을 때 하는 일과 같다). 버튼은 화면 없는 액티비티를 거친다. 뒤에서 도는 리시버가 다른 앱의 화면을 열 수 있는지는 Android 버전과 런처에 따라 다르지만, 액티비티에서 여는 것은 어디서나 된다. 그 액티비티는 받은 인텐트를 읽지 않고 지금의 Tailscale 상태로 할 일을 정하며, 앱의 화면과 다른 태스크에서 떠서 바로 끝난다(`Theme.NoDisplay`, 최근 앱 목록에 남지 않는다). 연결을 요청한 뒤에는 목록 화면처럼 0.5초마다 15초까지 VPN 을 다시 보고, 켜졌으면 위젯을 다시 그리고 장치를 다시 확인한다. 15초가 지난 뒤에 켜진 것은 시스템에 걸어 둔 알림이 받는다(아래의 「VPN 이 켜질 때」). 요청이 받아들여졌는지는 알 수 없다(10절).
  - **목록.** 15절의 바로 연결 목록 그대로다. 고르는 규칙(「연결 가능」만, 접속 코드를 물어야 하는 장치와 처음 보는 LAN 장치는 뺀다), 순서, 이름을 다듬는 규칙이 같고 10대까지 싣는다(`QUICK_ENTRY_LIMIT`. 앱 바로 가기는 그 앞의 4대다). 굴러가는 타일 목록이고(`RemoteViewsService`. 타일의 모양과 높이는 인텐트의 주소로 알린다. 위의 「높이를 넣는 방법」), 타일을 누르면 앱 바로 가기와 같은 인텐트(동작 `app.tailpilot.action.CONNECT`, 장치 id 는 `app.tailpilot.extra.DEVICE_ID`)가 앱의 화면으로 간다. 그 뒤는 앱 바로 가기와 한 길이다(위의 「인텐트」, 「언제 여는가」, 「열지 못하면」). 그래서 위젯으로도 아는 장치만 열 수 있고 접속 코드는 받지 않는다. 장치가 보이면 Tailscale 이 꺼져 있어도 그대로 보인다(같은 네트워크의 장치는 Tailscale 없이 닿는다). 장치가 없으면 그 자리에 안내 하나를 보인다(`WidgetModels.body`): 그림, 제목 한 줄, 작은 글, 할 일이 있으면 단추. Tailscale 이 꺼져 있으면 「Tailscale 이 꺼져 있습니다」와 「연결」, 앱이 없으면 「Tailscale 이 설치되어 있지 않습니다」와 「설치」, 목록을 한 번도 받지 못했으면 「아직 불러온 장치가 없습니다」(「TailPilot 을 열면 장치 목록을 불러옵니다」), 그 밖에는 「연결할 수 있는 장치가 없습니다」 / `No devices to connect to` 다. 안내를 통째로 누르면 단추의 일을 하고, 단추가 없으면 TailPilot 이 열린다. 화면 낭독기는 안내를 한 덩어리로 읽고 단추의 글을 따로 읽지 않으므로, 단추가 있으면 제목 뒤에 작은 글 대신 그 단추의 일을 읽어 준다(「Tailscale 이 꺼져 있습니다. Tailscale 앱에 연결 요청」. `WidgetLooks.noticeSpokenHint`).
  - **확인한 시각.** 새 목록에는 적지 않는다. 그릴 때를 기준으로 목록이 40분보다 오래됐거나(위젯의 주기 30분보다 조금 길다) 마지막 확인이 끝나지 못했으면(시간 초과, 네트워크 없음) 새로 고침 그림 앞에 그 목록을 확인한 시각을 작게 적는다(기기의 12·24시간 설정대로, 「18:40」이나 「오후 6:40」. 오늘의 것이 아니면 날짜 「12월 24일」). 확인이 끝나지 못한 것이면 그 앞에 작은 경고 표시를 붙이고, 목록과 시각은 앞서 확인된 것을 그대로 둔다. 화면 낭독기에는 「장치 다시 확인. 18:40 기준」, 「장치 다시 확인. 다시 확인하지 못했습니다. 18:40 기준」으로 읽힌다. 위젯은 스스로 다시 그려지지 않는다는 한계가 있다: 낡았는지는 그려질 때(30분마다의 갱신, 새로 고침, VPN 이 켜졌을 때, 크기 바꾸기, 앱이 목록을 넘길 때)에만 다시 본다. 30분마다의 갱신이 돌지 못한 채로 남은 목록은 다음에 그려질 때까지 시각 없이 보인다.
  - **목록이 오는 길.** 둘이다. 앱이 떠 있을 때는 끝난 탐색이 보관될 때마다(앱 바로 가기를 맞추는 같은 자리, 15절의 `on_report_stored`) 셸이 플러그인의 `setWidgetEntries { entries: [{ id, label, os }], checkedAt }` 로 넘긴다. 같은 목록은 1분에 한 번만 다시 보낸다(위젯은 적어 둔 시각으로 목록이 낡았는지 가리고, 그 시각은 분 단위로 보인다. 앱이 계속 확인하고 있는 목록의 시각이 낡지 않게 한다). 앱이 떠 있지 않을 때는 아래의 「앱 없이 다시 확인하기」다. 어느 길이든 Kotlin 쪽은 받은 것의 모양을 다시 보고(웹 주소 모양의 id, 300자 이하, 이름 40자, 10대) 앱 데이터의 설정 파일(`home_widget`)에 적은 뒤 놓인 위젯을 모두 다시 그린다. 적는 것은 장치의 이름과 id(주소)와 OS, 확인한 시각, 마지막 확인이 끝나지 못했는지뿐이다. 놓인 위젯이 없어도 적어 둔다.
  - **앱 없이 다시 확인하기.** 위젯의 새로 고침 단추, 주기적인 갱신, VPN 이 켜졌다는 알림은 앱(Tauri)을 띄우지 않고 장치를 다시 확인한다. 탐색과 프로브를 Kotlin 으로 다시 만들지 않고, 앱의 네이티브 라이브러리가 내보내는 함수 하나를 부른다(`WidgetNative.refresh(dataDir, limitMillis)` → Rust 의 `android_widget.rs`).
    - 그 함수는 넘겨받은 앱 데이터 폴더의 `hosts.json` 을 읽기만 하고(5절 `read_hosts`), 앱이 돌리는 것과 같은 탐색(저장된 호스트를 프로브하고, 닿는 Tailscale 모드 호스트의 `/api/peers` 로 다른 장치를 찾는다. 같은 설정값)을 한 번 돌린 뒤, 앱과 같은 두 단계(`hosts::present`, `quick_entries`)로 목록을 골라 JSON 으로 돌려준다: `{ status: "ok", checkedAt, entries }`, `{ status: "timedOut" }`, `{ status: "failed", reason }`. 까닭은 종류만 알린다(`arguments`, `store`, `client`, `runtime`, `panic`).
    - 아무것도 쓰지 않는다. 저장된 호스트의 이름을 고쳐 적는 일(`remember_seen`)도 하지 않는다. 앱 상태(`AppState`), 플러그인, 액티비티, `ndk-context` 를 쓰지 않으므로 앱이 같은 프로세스에서 돌고 있어도 서로 건드리는 것이 없다. 앱이 그 사이에 `hosts.json` 을 고쳐 써도 이름 바꾸기로 한 번에 바뀌므로 반쯤 쓴 파일을 읽는 일은 없다.
    - 라이브러리(`libtailpilot_lib.so`)는 위젯 쪽에서도 `System.loadLibrary` 로 읽어 들인다. 읽어 들이는 것만으로는 아무것도 시작되지 않는다. 라이브러리에 `JNI_OnLoad` 가 없고(빌드한 라이브러리의 내보낸 기호로 확인했다), Tauri 는 화면이 만들어질 때 `Rust.onCreate` 로 따로 시작한다. HTTPS 는 라이브러리에 든 인증 기관 목록(`webpki-roots`)을 쓰므로 Android 의 컨텍스트가 필요 없다. JNI 형식은 tauri 가 이미 쓰는 `jni` 크레이트를 tauri 가 다시 내보낸 것으로 쓰고, 의존성을 더하지 않았다. 앱 데이터 폴더는 Tauri 가 Android 에서 쓰는 곳과 같은 `Context.getDataDir()` 다(tauri 2.13.1 의 `PathPlugin.getDataDir`).
    - 시간 한도는 20초다(Rust 쪽은 더 길게 달라고 해도 25초에서 끊는다). 넘기면 `timedOut` 이고, 위젯은 빈 목록으로 바꾸지 않고 앞서의 목록과 시각을 둔 채 경고 표시만 붙인다. 확인은 위젯의 리시버가 붙잡아 둔 동안(`goAsync`)에 스레드 하나에서 돈다. 시스템은 그런 리시버가 60초 안에 끝나지 않으면 앱을 응답 없음으로 처리하므로 한도를 그보다 짧게 둔다. 한 번에 하나만 돌고, 도는 동안 새로 고침 단추는 도는 표시로 바뀐다. 사용자가 새로 고침을 눌러서 돈 확인은 도는 표시를 그린 뒤로 0.7초(`WidgetModels.MIN_BUSY_MILLIS`)가 되기 전에는 다시 그리지 않는다. 휴대폰에서 확인이 누른 지 0.10~0.19초에 끝나 표시가 깜빡이기만 했고, 목록이 그대로면 달라지는 것이 없어 눌렸는지 알 수 없었다. 확인이 끝난 뒤 일꾼 스레드에서 모자란 만큼만 기다린다(`WidgetModels.busyHoldMillis`, `WidgetRefresher.holdBusy`). 0.7초보다 오래 걸린 확인은 기다리지 않으므로 누른 뒤로 0.7초를 넘겨 늦추는 일은 없고, 리시버가 붙잡혀 있는 시간도 확인의 한도에 0.7초를 더한 것보다 길어지지 않는다. 위젯의 갱신(놓였을 때, 기기를 켰을 때, 30분마다)과 VPN 이 켜졌다는 알림으로 돈 확인, 「연결」 뒤에 VPN 을 지켜보는 일은 늦추지 않는다. 새로 고침의 브로드캐스트만 따로 가린다(`DevicesWidget.onReceive`).
    - 이 앱이 쓸 수 있는 네트워크가 없으면(비행기 모드, 절전으로 막힌 경우) 돌리지 않고 확인하지 못했다고만 적는다. 그때 돌리면 모든 장치가 닿지 않는 것으로 나와 목록이 빈다.
    - 위젯의 일은 앱과 같은 프로세스에서 돈다. 거기서 난 문제로 보고 있던 원격 화면(작은 창 포함)이 끊기지 않게 가둔다. Kotlin 쪽은 확인, 다시 그리기, 붙잡아 둔 브로드캐스트 놓기를 한 단계씩 따로 돌린다(`WidgetWork.runAll`). 한 단계가 실패하면 종류만 기록하고 다음 단계를 돌므로, 확인이 실패해도 다시 그리고, 다시 그리지 못해도 붙잡아 둔 것은 놓는다. 위젯을 그리는 함수(`WidgetRenderer.renderAll`)는 화면(UI) 스레드에서도 불리므로 스스로도 예외를 밖으로 내보내지 않는다. 리시버가 화면 스레드에서 하는 다른 일(Tailscale 상태와 놓인 위젯의 수 읽기, 쓸 수 있는 네트워크가 있는지 보기, 확인하지 못했다고 적기, VPN 알림을 걸고 거두기)도 같은 방식으로 가두고, 확인을 시작하지 못한 길에서도 붙잡아 둔 것은 놓는다. 받는 것은 예외와 네이티브 라이브러리를 쓸 수 없을 때의 오류(`LinkageError`)이고, 메모리 부족 같은 것은 받지 않는다. Rust 쪽은 확인하다 난 패닉을 `failed`(`panic`)로 바꾼다(`contained`). 다만 릴리스 빌드는 패닉이 나면 그 자리에서 프로세스가 끝나므로(`panic = "abort"`) 이것은 개발 빌드에서만 듣는다. 앱이 10초마다 돌리는 탐색과 같은 코드라 그 위험은 앱을 띄워 둔 때와 같다.
  - **언제 다시 그리는가.** 위젯이 놓였을 때, 기기를 켰을 때(잠금을 처음 풀 때), 30분마다(`updatePeriodMillis` 의 하한), 새로 고침을 눌렀을 때, VPN 이 켜졌을 때(아래), 앱이 목록을 넘겼을 때, 위젯의 버튼으로 연결을 요청한 뒤다. 그릴 때마다 Tailscale 상태를 새로 읽고, 앞의 다섯에서는 장치도 다시 확인한다. VPN 이 꺼지는 것은 알 수 없다(아래의 「알 수 없는 것」). 그래서 Tailscale 을 위젯 밖에서 끄면 다음 갱신(길게는 30분)이나 새로 고침 때까지 제목은 「연결됨」으로, 목록은 앞서의 것으로 남는다.
  - **VPN 이 켜질 때.** 기기를 다시 켜면 위젯의 갱신은 잠금을 처음 풀 때 오고 VPN 은 그 몇 초 뒤에 켜진다. 그대로 두면 그 갱신이 본 「Tailscale 꺼짐」과 Tailscale 의 장치가 빠진 목록이 다음 갱신까지 남는다. Tailscale 앱에서 Tailscale 을 켰을 때도 같다. 그래서 이 앱에 쓸 수 있는 VPN 이 켜지면 위젯의 리시버를 불러 달라고 시스템에 걸어 둔다(`ConnectivityManager.registerNetworkCallback(NetworkRequest, PendingIntent)`. `WidgetVpnWatch`). 알림은 앱의 프로세스가 떠 있지 않아도 오고, 받으면 「앱 없이 다시 확인하기」를 그대로 돌린다(같은 일꾼 스레드, 같은 20초 한도, 목록을 바꾸는 같은 규칙). 권한은 이미 있는 `ACCESS_NETWORK_STATE` 로 되고 매니페스트의 구성 요소도 그대로다.
    - **요청.** VPN 전송(`TRANSPORT_VPN`)을 요구하고, 기본 요청에 들어 있는 「VPN 이 아닌 네트워크」 조건(`NET_CAPABILITY_NOT_VPN`) 하나를 뺀다(`WidgetVpnRules.REQUEST`). 그 조건이 있으면 VPN 에는 맞지 않는다. 인터넷이 되는지 같은 것은 묻지 않는다. Android 9 부터 시스템은 이 앱에 적용되는 VPN 만 맞춰 본다. Tailscale 의 VPN 만 고르는 조건은 없어서 다른 VPN 이 켜져도 알림이 온다.
    - **알림.** 받는 쪽을 위젯의 리시버로 못박은 브로드캐스트(동작 `app.tailpilot.action.WIDGET_VPN_UP`)다. 시스템은 보낼 때 켜진 네트워크를 실어 주려 하지만 쓰지 않으므로 바꿀 수 없게 만든다(`FLAG_IMMUTABLE`. 그러면 실어 준 값은 버려지고 적어 둔 인텐트만 온다). 새로 고침 단추의 것과 동작을 달리한 까닭은 둘이다. 시스템이 걸어 둔 것을 인텐트가 같은지로 가리고, 아래의 「거듭 온 알림」 규칙이 사용자가 누른 새로 고침에는 닿지 않아야 한다.
    - **시스템이 하는 일.** AOSP 의 `ConnectivityService.java`(Android 7.0, 8.0, 8.1, 9~17 의 첫 릴리스 태그)에서 읽은 것이다. 알림은 맞는 네트워크가 쓸 수 있게 될 때 한 번만 온다. 걸 때 맞는 네트워크가 이미 있으면 바로 온다. 시스템은 건 것을 스스로 거둔다. 알림은 끝났다는 답을 받는 브로드캐스트로 가고(`PendingIntentRecord`), 받은 리시버가 일을 마친 뒤(붙잡아 둔 브로드캐스트를 놓은 뒤) 5초쯤에 거둔다. 알림으로 확인을 돌리면 그 확인이 끝나고 5초쯤 뒤다. 건 것은 시스템의 메모리에만 있어서 앱의 프로세스가 죽어도 남고 기기를 다시 켜면 사라진다. 같은 인텐트로 다시 걸면 앞의 것을 바꿔 준다고 문서에 적혀 있지만 그렇게 되는 것은 Android 12(API 31)부터이고, 그 전에는 앞의 것이 남아 쌓인다(요청은 앱마다 100개까지다).
    - **언제 걸고 거두는가.** 놓인 위젯이 있고 켜진 VPN 이 보이지 않을 때만 건다(`WidgetVpnRules.shouldWatch`). 거는 때는 위젯의 갱신(놓였을 때, 기기를 켰을 때, 30분마다), 새로 고침, 앱이 목록을 넘겨 다시 그렸을 때다. 기기를 다시 켜면 건 것이 사라지므로 갱신마다 다시 걸고, 걸 때마다 앞의 것을 먼저 거둔다(Android 11 까지도 쌓이지 않게). VPN 이 이미 켜져 있으면 걸지 않는다. 기다릴 것이 없고, 걸면 알림이 바로 와서 헛돈다. 알림을 받은 길에서는 다시 걸지 않는다. VPN 이 켜져 있는 동안에 걸면 알림이 바로 다시 와서 끝없이 돈다. 마지막 위젯이 지워지면 거둔다(`onDisabled`). 걸거나 거두지 못하면 종류만 기록하고 넘어간다(`WidgetWork.runAll`). 그때는 전처럼 다음 갱신에서 맞춰진다.
    - **기록.** 걸었는지는 기록(logcat 의 `TailPilotWidget`)에 한 줄로 남는다(`VpnWatchOutcome`). `vpn watch armed: no vpn visible`(걸었다), `vpn watch kept off: a vpn is up`(켜진 VPN 이 보여 걸지 않았다), `vpn watch kept off: vpn state unreadable`(VPN 이 켜져 있는지 읽지 못했다), `vpn watch kept off: no widget placed`(놓인 위젯이 없다), `vpn watch removed: last widget gone`(마지막 위젯이 지워져 거뒀다). 정해진 글뿐이고 장치나 네트워크의 이름, 주소, 번호는 넣지 않는다. 위젯의 갱신과 새로 고침에서는 그때마다 적는다. 앱이 목록을 넘기는 길은 탐색이 끝날 때마다(10초쯤마다) 오므로 결과가 달라졌을 때만 적는다(`WidgetVpnRules.shouldNote`). 걸거나 거두지 못했으면 이 줄 대신 실패의 종류(`widget work failed: …`)가 적힌다. 전에는 아무것도 적지 않아서, 기기에서 알림이 걸려 있는지는 `dumpsys connectivity` 로만 알 수 있었다.
    - **거듭 온 알림.** 같은 VPN 에 알림이 둘 올 수 있다. 시스템에 걸어 둔 것과, 위젯의 「연결」 뒤에 0.5초마다 지켜보던 쪽이 보내는 것이다(같은 동작으로 보낸다). 규칙은 이렇다(`WidgetVpnRules.onVpnUp`, `WidgetCheckTurn`). 연결된 Tailscale 을 보고 시작한 확인이 돌고 있거나 끝난 지 10초(`QUIET_MILLIS`)가 안 됐으면 버린다. Tailscale 을 보지 못하고 시작한 확인이 돌고 있으면 그 확인이 끝난 뒤에 한 번 더 확인한다(그사이 알림이 몇 번 와도 한 번이다). 그 밖에는 바로 확인한다. Tailscale 을 보지 못하고 시작한 확인의 결과에는 Tailscale 로만 닿는 장치가 빠져 있으므로, 그런 확인이 방금 끝났어도 다시 확인한다. 그래서 VPN 이 켜진 뒤의 첫 알림은 버려지지 않는다. 확인을 시작하지 않고 상태만 본 때(네트워크 없음, 「연결」 누름)에 Tailscale 이 끊겨 있었으면 앞선 확인이 본 것은 치지 않는다. 알림을 걸 때도 치지 않는다(`WidgetCheckTurn.onLook`). 거는 것은 켜진 VPN 이 없는 것을 본 때뿐이라, 건 뒤에 오는 알림은 새로 켜진 VPN 의 첫 알림이다. 앱이 목록을 넘겨 다시 그리는 길은 확인을 시작하지 않아서, 이것이 없으면 Tailscale 을 보고 한 확인이 끝난 지 10초 안에 VPN 이 꺼졌다 켜질 때 그사이에 건 알림이 버려지고 위젯이 「꺼짐」으로 남는다. 놓인 위젯이 없으면 아무것도 하지 않는다. 프로세스가 새로 떠서 받은 알림은 아는 것이 없으므로 확인한다. 이 기억은 프로세스의 메모리에만 있다. 프로세스가 죽은 사이에 거듭 온 알림은 확인을 한 번 더 돌릴 뿐이다. 매니페스트 리시버로 가는 브로드캐스트는 하나씩 차례로 가므로(Android 7.0 의 `BroadcastQueue` 에서 읽었다. Android 14 부터의 새 큐는 프로세스마다 한 번에 하나를 보낸다는 설명만 Android 17 의 `BroadcastProcessQueue` 에서 읽었다), 확인이 붙잡아 둔 동안에 온 알림은 보통 그 확인이 끝난 뒤에 닿는다. 규칙은 어느 순서로 와도 맞게 돈다.
    - **알 수 없는 것.** VPN 이 꺼지는 것은 프로세스 없이 알 방법이 없다. 걸어 둔 알림은 네트워크가 쓸 수 있게 될 때만 가고(`sendPendingIntentForRequest` 가 그 한 가지만 보낸다), 연결이 바뀌었다는 시스템 브로드캐스트(`CONNECTIVITY_ACTION`)는 Android 7.0 이상을 대상으로 만든 앱의 매니페스트 리시버에는 가지 않는다. 그래서 「연결됨」이 낡는 쪽은 길게는 30분 남는다. 알림은 한 번만 오므로, 알림이 온 뒤에 VPN 이 꺼졌다가 다시 켜진 것은 그사이에 위젯이 꺼진 상태로 다시 그려져(갱신, 새로 고침, 앱) 새로 걸렸을 때만 안다. 다른 VPN 이 켜져 있는 동안에는 걸지 않으므로 다른 VPN 에서 Tailscale 로 바꾼 것도 다음 갱신까지 모른다. 크기를 바꿔 다시 그렸을 때, 확인이 끝나 다시 그렸을 때, 알림을 받아 다시 그렸을 때는 걸지 않는다. 그 그림이 처음으로 「꺼짐」을 보인 것이면(Tailscale 을 위젯 밖에서 끈 뒤 크기를 바꿨다, 확인이 도는 사이에 VPN 이 꺼졌다) 건 것이 없으므로 그 뒤에 Tailscale 이 켜져도 다음 갱신이나 새로 고침까지 「꺼짐」으로 남는다. 알림이 간 뒤부터 시스템이 앞의 것을 거둘 때(알림으로 돌린 확인이 끝나고 5초쯤 뒤)까지 사이에 다시 건 것은 같이 거둬진다(인텐트가 같은 것을 찾아 거둔다). VPN 이 켜졌다가 그사이에 다시 꺼진 때의 일이고, 그때도 다음 갱신에서 다시 건다. 알림을 받자마자 확인하므로, 그때 Tailscale 이 상대 장치와 아직 길을 트지 못했으면 목록이 비어 나올 수 있다.
    - **확인한 것.** 기기에서 돌려 보지 않았다. 규칙(요청의 모양, 거는 조건, 거듭 온 알림, 확인이 끝나는 순간과 엇갈린 알림)은 단위 테스트로, 시스템의 동작은 AOSP 소스를 읽어서 확인한 것이 전부다. 요청에 적는 두 숫자(`TRANSPORT_VPN`, `NET_CAPABILITY_NOT_VPN`)가 컴파일하는 SDK 의 상수와 같은지는 테스트가 견준다. 규칙을 실제 호출에 잇는 코드(`WidgetRefresher`, `WidgetVpnWatch`, `DevicesWidget` 의 거는 자리와 거두는 자리)는 단위 테스트가 없고 컴파일과 읽기로만 보았다. 절전이나 제조사의 앱 잠재우기가 이 알림을 늦추거나 막는지는 모른다. 위젯의 「연결」 뒤에 지켜보던 쪽이 보내는 브로드캐스트도 새로 고침의 것에서 이 알림의 것으로 바꿨다. 아래 「확인한 것(동작)」에서 그 버튼으로 본 것은 바꾸기 전의 것이다.
  - **인텐트.** 위젯에 거는 `PendingIntent` 는 모두 받는 구성 요소를 정확히 적은 것이고, 내용이 정해진 것(TailPilot 열기, 새로 고침, Tailscale 버튼, 시스템에 걸어 두는 VPN 알림, 그리고 목록이 아닌 자리에서 장치 하나에 연결하는 것: 한 줄짜리 위젯의 칩과 가장 작은 위젯)은 바꿀 수 없게 만든다(`FLAG_IMMUTABLE`). 목록의 타일이 같이 쓰는 틀 하나만 런처가 누른 타일의 장치 id 를 채워 넣을 수 있게 열어 둔다. 받는 화면과 동작은 틀에 적혀 있어 바뀌지 않고, 채워진 id 는 셸이 아는 장치인지 다시 확인한다. 리시버는 내보내지 않으므로 다른 앱이 보낸 브로드캐스트는 닿지 않는다. 그래도 리시버는 동작 이름만 보고 실려 온 값은 읽지 않으며, 받을 수 있는 일은 다시 그리기와 장치를 다시 확인하기뿐이다.
  - **홈 화면에 남는 것.** 장치의 이름이 홈 화면에 그대로 보인다. 잠금 화면에는 놓이지 않는다(`widgetCategory` 는 홈 화면뿐이다). 이름과 주소는 앱 데이터에 남고, 앱 데이터는 백업에서 빠진다. 기록(logcat)에는 확인된 장치의 수, 실패의 종류, VPN 알림을 걸었는지(위의 「기록」)만 적고 이름과 주소는 적지 않는다.
  - **앱 안에서 놓기.** 「권한 및 설정」의 「홈 화면에 위젯 추가」가 홈 화면에 위젯을 놓아 달라고 요청한다(`AppWidgetManager.requestPinAppWidget`, Android 8.0 이상). 명령과 화면은 12절에 있다.
  - **앱을 강제로 끝냈을 때.** 설정의 「강제 중지」(`am force-stop`)로 끝낸 앱의 위젯은 시스템이 가린다. 앱 아이콘만 든 회색 카드로 바뀌고 단추도 타일도 눌리지 않는다(Android 17 에서 확인. `dumpsys appwidget` 에 `stoppedPkg=true`). 앱을 한 번 열면 돌아온다. 이것은 플랫폼의 동작이고 위젯이 바꿀 수 없다. 그동안에는 VPN 이 켜질 때의 알림도 기대하지 않는다(Android 16 의 소스에서는 강제로 끝낼 때 앱이 걸어 둔 인텐트가 취소되고, 시스템은 취소된 인텐트를 보내려다 실패하면 건 것을 거둔다). 앱을 열어 위젯이 돌아오면 시스템이 갱신을 다시 보내고 앱도 목록을 넘기므로 그때 다시 건다. 「앱 없이 다시 확인하기」가 도는 것은 앱이 강제로 끝난 것이 아니라 그저 떠 있지 않을 때(시스템이 프로세스를 거둔 경우 포함)다.
  - **확인한 것(동작).** 아래는 모양을 바꾸기 전의 위젯으로 Galaxy(Android 17, One UI 9, 5칸 격자, 어두운 모드, 한국어)에서 실제 호스트로 본 것이다. 그 뒤로 바뀐 것은 그리는 쪽뿐이고, 목록이 오는 길, 새로 고침, 연결 인텐트, Tailscale 버튼의 길은 그대로다. 앱의 버튼으로 홈 화면의 확인 창이 뜨고(미리 보기가 예시 이름으로 나온다) 「추가」로 4×2 위젯이 놓인다. 앱이 떠 있지 않은 채로(액티비티 없음) 새로 고침을 누르면 4초쯤 뒤에 목록과 시각이 바뀌고 액티비티는 시작되지 않는다. 패키지를 새로 깐 직후에는 시스템이 위젯의 리시버만으로 프로세스를 띄워 같은 확인이 돈다. 그렇게 라이브러리가 먼저 읽힌 프로세스에서 장치를 눌러 앱을 켜도 Tauri 가 정상으로 시작해 2초 안에 원격 화면이 뜬다(앱 바로 가기와 같은 기록이 남는다). 원격 화면이 작은 창(PIP)으로 남아 있을 때 같은 장치를 다시 누르면 새로 열지 않고 화면 전체로 돌아온다. Tailscale 이 꺼진 상태의 「Tailscale 꺼짐」과 「연결」, 그 버튼으로 Tailscale 앱의 연결 액티비티가 열리고 7초쯤 뒤에 위젯이 「Tailscale 연결됨」과 장치 둘로 바뀌는 것도 이 기기에서 보았다(VPN 은 기기의 주인이 끄고 위젯의 버튼으로 켰다). 앱이 목록을 넘기면 시각이 따라 바뀐다.
  - **확인한 것(모양).** 지금의 모양은 Galaxy 폴더블(Android 17, 어두운 모드, 한국어, 장치 두 대)의 홈 화면에서 보았다. 덮개 화면의 3×2 칸, 펼친 화면의 4×2 와 4×4 칸은 화면 사진으로 재어 그린 그림과 맞았고, 가장 작은 2×1 과 4×1 칸, Tailscale 이 꺼진 모양, Tailscale 이 켜질 때 저절로 다시 확인하는 것, 남는 높이를 타일이 쓰는 지금의 짜임은 휴대폰의 주인이 보았다. 그 밖의 크기와 상태는 실제로 그리는 코드(`WidgetPanel`, `WidgetCompact`, 목록 서비스의 타일)를 Robolectric 의 그림 엔진(Android 14 의 프레임워크 코드)으로 돌려 그린 그림으로 보았다: 다섯 짜임과 가장 작은 크기(110×40dp), 장치가 있는 것과 없는 것, Tailscale 의 네 상태, 확인한 시각과 경고 표시, 두 열의 격자, 긴 이름, 밝은·어두운 모드, 한국어와 영어, 글자 크기 1.3배. 처음에는 어림한 크기(2칸 155dp, 1줄 90dp)로 그렸고, 그 뒤에 이 휴대폰의 홈 화면이 실제로 알려 주는 칸 크기로 다시 그렸다. 모양을 바꾸기 전에 받아 둔 `dumpsys appwidget` 의 값이다: 보이는 너비는 2칸 145dp, 3칸 231dp, 4칸 317dp, 5칸 403dp 이고 높이는 1줄 82dp, 2줄 187dp, 3줄 293dp 다. 이때는 위젯을 만드는 길 그대로(`WidgetRenderer` 가 크기에서 짜임을 고르고 홈 화면이 줄여 그리는 만큼 키우는 것까지) 거쳤다. 키운 것을 0.8배로 줄여 그린 그림은 키우지 않고 그린 그림과 같았다. 그 크기에서 찾아 고친 것이 둘이다. 2×1 칸에서 상태가 「Tailscale 연결」「됨」으로 끊기던 것(위의 「줄 바꿈」)과, 글자 크기 1.3배의 4×2 칸에서 「Tailscale 미설치」 안내의 「설치」 단추가 반쯤 잘리던 것(위의 「큰 글자」)이다. 고친 뒤 한국어·보통 글자 크기에서는 정해진 글이 낱말 가운데에서 끊기지도 줄임표로 줄지도 않는다. 남은 것: 영어에서는 2칸 너비의 머리글에서 `Not installed` 가 줄임표로 줄고, 글자 크기 1.3배에서는 좁은 자리의 글 몇이 줄임표로 준다(2칸 너비의 머리글의 「상태 모름」과 「꺼짐 · 18:40」, 2칸 너비의 안내의 작은 글, 가장 작은 위젯의 「장치 없음」, 4×1 칸의 안내 「Tailscale 이 설치되어 있지 않습니다」). 그 확인용 코드는 저장소에 두지 않았다. 그 뒤에 넣은 것(남는 높이를 타일이 쓰는 것과 높아진 타일의 모양, 좁은 머리글의 점 맞춤, 장치 이름의 줄 바꿈 자리)도 같은 방식으로 그려 재었다. 그린 것은 이 휴대폰의 홈 화면에서 잰 내용의 크기 아홉(덮개 화면 3×2 칸 231×187dp, 펼친 화면 4×2·4×3·4×4 칸 382×145·382×230·382×315dp, 돌린 펼친 화면 387×158·387×250dp, 그리고 277×145, 171×145, 277×230dp)에 장치 1, 2, 3, 4, 5, 8대, 밝은·어두운 모드, 글자 크기 1.0배와 1.3배, 14~18자의 이름, 홈 화면이 0.8배로 줄여 그리는 경우다. 그리면서 타일들의 높이가 서로 같은지, 글과 그림이 타일과 카드를 벗어나지 않는지, 타일 아래에 남는 높이가 몇 dp 인지도 뷰의 자리로 쟀다. 그때 한 줄짜리 짜임, 가장 작은 짜임, 장치가 없을 때의 안내, 굴려 보는 목록은 고치기 전의 그림과 점 하나까지 같았다. 다른 것은 일부러 바꾼 둘뿐이었다: 좁은 위젯의 머리글에서 점과 상태가 2dp 왼쪽으로 갔고, 굴려 보는 목록의 두 줄짜리 긴 이름이 끊기는 자리가 달라졌다. 그다음에 굴려 보는 목록의 줄도 높이를 나눠 갖게 하고, 가로 타일의 상한을 없애고, px 로 옮길 때의 넘침을 없앴다(위의 「남는 높이는 타일이 쓴다」, 「상한은 없다」, 「px 로 옮길 때」). 이것도 기기에서 보지 못했고 같은 방식으로 그린 그림으로만 보았다. 같은 크기 아홉에 장치 1, 2, 3, 5, 8대, 두 모드, 글자 1.0배와 1.3배를 이 휴대폰의 밀도 2.625 로 고치기 전과 뒤에 그려 견줬다(180가지. 이름은 지어낸 것이다). 타일 아래에 보이는 높이는 전에 12.2~54.1dp(70가지에 31dp, 44dp, 54dp 의 띠)였고 지금은 180가지 모두 11.8~15.2dp 다. 목록을 넘는 타일은 44가지(1px 씩)에서 0 이 됐다. 줄임표로 준 이름은 66곳에서 32곳으로 줄었다(굴려 보는 목록의 타일이 높아져 이름이 두 줄이 된다). 타일들의 높이가 서로 다르거나 글과 그림이 타일을 벗어난 경우는 없었다. 상한에 걸리던 세 경우와 0.8배로 줄여 그리는 경우도 그렸다. 보이는 줄 수와 열 수는 훑은 5,064가지가 여덟 밀도 모두에서 고치기 전과 같았다. 한 줄짜리 짜임, 가장 작은 짜임, 안내 넷(장치 없음, Tailscale 꺼짐, 미설치, 상태 모름), 도는 표시, 확인한 시각이 붙은 머리글은 고치기 전의 그림과 점 하나까지 같았고(밀도 2.0 과 2.625), 달라진 그림에서도 머리글의 자리는 점 하나까지 같았다. 굴리지 않는 목록에서 달라진 것은 넘쳐서 잘리던 타일의 맨 아래 1px(2px 넘치던 곳은 2px)이 보이게 된 것과 그 타일의 모서리에서 달라진 점 몇십 개뿐이다. 그 뒤에 카드의 높이를 px 하나씩 올려 가며 다시 훑었다(높이 120~700dp, 0.8배로 줄여 그릴 때는 400dp 까지. 너비 231dp·382dp 에 장치 1~10대, 너비 171dp·277dp·387dp 는 7px 마다. 같은 여덟 밀도이고 밀도마다 3만 6천~8만 4천 가지). 넘침은 0 이고 목록에 남는 높이는 0~4px(1.4dp 미만)이며, 굴려 보는 목록을 끝까지 굴리면 마지막 장치가 온전한 줄로 보였다. 높이 330dp 까지에서 타일 아래의 높이는 10.7~16.7dp 다. 14dp 를 넘는 것은 줄이 둘에서 넷일 때이고(밀도 2.625 에서 26,302가지 가운데 1,601가지), 나누고 남은 높이의 아래쪽 몫에 px 로 옮기며 버린 소수가 더해진 것이다. 그 그림에서 덜 다듬어진 채 남은 것: 줄 수로 나누고 남은 높이는 여전히 여백이라, 4×4 칸에 장치 여덟을 놓으면 타일 아래가 15.2dp 로 양옆(12.2dp)보다 3dp 넓다. 너비 170dp 미만의 타일이 100dp 넘게 높아지면(2칸 너비 위젯의 장치 하나, 317dp 너비 위젯의 두 열에 장치 넷, 글자 1.3배로 본 231×380dp 의 장치 둘) 작은 그림과 글이 타일 가운데에 떠 보인다. 굴려 보는 목록에는 장치가 더 있다는 표시가 없다. `setMinimumHeight` 가 실제 홈 화면에서(Android 7~11 포함) 듣는지, 실제 홈 화면이 주는 크기에서도 타일이 목록을 넘지 않는지, 새로 고침의 0.7초, VPN 알림의 기록 줄은 기기에서 보지 않았다. 단위 테스트는 규칙(높이의 셈, 모양, 주소, px 로 옮긴 여백, 기다리는 시간, 기록의 글)만 본다.
  - **확인하지 못한 것.** 기기의 홈 화면에서: 밝은 모드, 장치 세 대 이상, 긴 이름, 큰 글자, 타일이 화면보다 많을 때의 스크롤, 누를 때의 물결, 한 줄짜리 위젯의 칩과 가장 작은 위젯에서의 연결, 앱 바로 가기의 OS 그림. 「Tailscale 미설치」와 「설치」, 「Tailscale 상태 모름」, 30분 주기의 갱신이 실제로 도는 것, 기기를 다시 켠 뒤에 VPN 이 켜질 때의 알림(위의 「VPN 이 켜질 때」), Android 12 미만(크기를 최소·최대로만 받는 길)과 다른 런처(줄여 그리지 않는 홈 화면 포함), 연결 요청의 브로드캐스트 길(Tailscale 1.106.3 미만)도 기기에서 보지 않았다.
  - **누른 장치에 닿지 못하면.** 타일로 고른 장치도 목록의 「연결」과 같은 차례를 지난다(7절의 「연결하는 차례」). 호스트가 답하지 않으면 `main` 을 호스트로 보내지 않고, 목록 화면이 까닭을 적은 알림을 띄운다. 다른 장치의 원격 화면을 보는 중이었으면 그 화면을 떠나기 전에 고른 장치부터 확인하고, 답하지 않으면 보던 화면을 그대로 둔 채 토스트 하나(「<이름>에 연결하지 못했습니다」)만 띄운다(15절의 「열지 못했을 때」). 앱 바로 가기도 같다. 그래서 위의 「언제 여는가」와 「열지 못하면」에 적힌 「목록 화면으로 돌아간 다음에 연다」와 「20초 뒤」는 호스트가 그 확인에 답한 뒤의 일이다. 타일로 고른 장치에 닿지 못하는 경우는 기기에서 따로 돌려 보지 않았다(목록에서 누른 것은 7절의 「확인한 것(연결)」에 있다).
- **플러그인.** Tailscale 앱, OS 설정 화면, 시스템 막대, 작은 창, 연결하는 동안의 가림 화면(`setOpenCover`), 연결하지 못했다는 토스트(`notifyOpenFailed`), 앱 바로 가기, 홈 화면 위젯의 목록과 놓기를 다루는 Kotlin 플러그인(`TailscalePlugin`)은 Rust 의 `android_bridge.rs` 만 부른다. 이 플러그인의 명령은 어느 창의 권한에도 넣지 않는다. 웹 페이지(목록 화면, 호스트의 페이지)가 부를 수 있는 것은 6·7절과 10~12절의 명령뿐이다. Tailscale 을 살피고 부르는 일 자체는 `TailscaleApp` 에 있고, 플러그인과 위젯이 같이 쓴다. 화면에서 생긴 일(바로 가기·위젯의 연결 요청 `{ type: "connect", deviceId }`, 작은 창 닫힘 `{ type: "pipClosed" }`, 가림 화면에서 그만두기 `{ type: "openCancelled" }`)은 셸이 플러그인에 넘겨 둔 통로(`setEventHandler`)로 Rust 에 온다. 통로는 앱 상태가 마련된 뒤에 붙이고, 그 전에 온 요청은 화면 쪽이 마지막 하나를 들고 있다가 넘긴다.
- **서명.** 릴리스 APK 도 빌드한 컴퓨터의 디버그 키로 서명한다. 키가 다른 컴퓨터에서 만든 APK 는 기존 설치 위에 덮어 설치되지 않는다.

## 9. 원본 따라가기

- `upstream/contract.json` 에 검증한 원본 태그와 4절의 항목을 기계가 읽을 수 있게 둔다. 항목마다 원본 소스의 어디에 무엇이 있어야 하는지가 적혀 있다.
- `scripts/check-upstream-contract.mjs <원본 체크아웃 경로>` 가 그 항목이 원본 소스에 아직 있는지 검사한다. 원본 파일을 읽기만 하고 원본의 코드는 실행하지 않는다.
- `.github/workflows/ci.yml` 은 `main` 으로의 push 와 PR 마다 검증한 태그의 원본으로 이 검사를 돌린다. `pnpm test` 는 `contract.json` 의 형식과, 그 값이 `contract.rs` 의 상수와 같은지를 본다.
- `.github/workflows/upstream-watch.yml` 이 매일 원본의 새 정식 릴리스 태그를 확인한다. 새 태그가 있으면 그 태그로 계약 검사를 돌리고 결과를 이 저장소의 이슈로 남긴다. 같은 제목의 이슈가 이미 있으면 다시 만들지 않는다.
- 검사가 통과하면 `contract.json` 의 태그와 `contract.rs` 의 `TESTED_UPSTREAM` 을 올리고 실제로 접속해 확인한다. 실패하면 깨진 항목이 이슈에 나오고, 값이 바뀐 경우 고칠 곳은 `contract.rs` 와 `shim/viewer-shim.js` 로 한정된다. 값이 아니라 파일 형식이 바뀐 경우만 예외이고, 지금은 호스트의 `Info.plist` 형식을 읽는 `crates/tailpilot-core/src/local_host/plist.rs` 하나다.
- 검사는 소스에 문자열이 있는지만 본다. 동작까지 보장하지는 않는다. 절차와 한계는 [upstream/CONTRACT.md](../upstream/CONTRACT.md) 에 있다.

## 10. Tailscale 상태와 연결

첫 화면 위쪽에 이 기기의 Tailscale 상태를 한 줄로 보여 주고, 상태마다 할 수 있는 일을 버튼으로 준다. 아무것도 자동으로 하지 않는다. 연결, 계정 전환, 앱 열기는 모두 사용자가 눌렀을 때만 한다.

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
| `tailscale_switch_account` | `{ id }` | `TailscaleStatus` | 계정을 바꾸고, 그 계정이 꺼져 있으면 이어서 연결한다 |
| `tailscale_open_app` | — | `void` | Tailscale 앱을 연다 |

이 명령들은 실패해도 가능한 한 오류 대신 바뀐 `TailscaleStatus` 를 돌려준다. 상태가 곧 안내다. 오류로 거절하는 것은 시작하지도 못한 경우뿐이다. 모양이 틀린 계정 id, 이 플랫폼에 없는 기능, 설치돼 있지 않은 앱은 `notFound`, 앱을 띄우지 못한 것은 `internal` 이다.

`detail` 은 대부분 Tailscale CLI 가 낸 영어 원문이다(`sudo` 를 권하는 줄은 빼고 300자까지). 일부는 TailPilot 이 만든 문장이다(제한 시간 초과, 트레이 앱이 꺼져 있음, Android 에서 연결 요청을 보내지 못한 이유).

### macOS, Windows

지금 쓰는 Tailscale CLI 를 쓴다.

- **상태.** `status --json` 의 `BackendState`, `AuthURL`, `CurrentTailnet.Name`. CLI 가 0 으로 끝나도 연결됐다는 뜻이 아니다. `Running`, `Stopped`, `NeedsLogin`, `NeedsMachineAuth`, `InUseOtherUser` 는 그대로 단계가 되고, 그 밖의 값은 `starting` 이다(모르는 값은 `detail` 에 남긴다). `AuthURL` 은 https 주소일 때만 받는다.
- **CLI 가 실패했을 때.** 표준 오류 문구로 가린다. 다른 사용자가 쓰는 중이라는 문구는 `inUseOtherUser`, 권한이 없다는 문구는 `accessDenied`, 서비스에 닿지 못했다는 문구와 macOS 앱 바이너리가 CLI 로 뜨지 못했다는 문구는 `unreachable`, 나머지는 `error` 다. CLI 를 찾지 못하면 `notInstalled` 다.
- **계정 목록.** 백엔드가 답했을 때만 `switch --list --json` 으로 읽는다. 그 플래그를 모르는 버전이면 `switch --list` 의 표를 열 위치로 잘라 읽는다. 표에 `ID  Tailnet  Account` 머리글이 없는 더 오래된 버전은 계정을 읽지 못한 것으로 본다. id 가 `^[0-9a-f]{1,16}$` 이 아닌 줄은 버린다.
- **계정 목록에서 알게 되는 것.** `stopped` 인데 계정 목록이 권한 없음으로 거절되면 `accessDenied` 로 본다(목록은 쓰기 권한이 있어야 보이고, 못 보면 연결도 못 한다). `starting` 인데 계정은 있고 고른 것이 없으면 빈 프로필에 있는 것이므로 `needsLogin` 으로 본다.
- **할 수 있는 일.** `canConnect` 는 `stopped` 일 때만 참이다. `canSwitch` 는 백엔드가 답했고 계정이 2개 이상일 때 참이다. `canOpenApp` 은 열 수 있는 앱이 있을 때 참이다(macOS 는 `/Applications` 의 Tailscale 앱, Windows 는 `tailscale.exe` 옆의 트레이 앱. 오픈소스 `tailscaled` 만 있으면 거짓).
- **연결.** `stopped` 일 때만, 인자 없는 `tailscale up`. 어떤 플래그도 붙이지 않는다(붙이면 기존 설정과 달라 실패할 수 있다). 30초를 넘기면 프로세스를 끝낸다. 결과는 종료 코드가 아니라 `status --json` 을 다시 읽어 판단하고, `starting` 이면 1초마다 30초까지 다시 읽는다. 표준 오류에 로그인 주소나 기기 승인 안내가 보이면 바로 끝내고 `needsLogin`, `needsApproval` 로 본다. 연결하지 못해 꺼진 채로 남으면 CLI 가 알린 이유를 `detail` 에 싣는다.
- `needsLogin`, `needsApproval`, `starting` 에서는 `up`, `login`, `logout`, `down` 을 실행하지 않는다. Tailscale 앱을 열게 한다.
- **계정 전환.** `switch <id>`. id 는 방금 다시 읽은 계정 목록에 있는 것만 받는다(`switch` 는 이름으로도 계정을 찾기 때문이다). 목록에 없거나 전환할 수 없는 상태(`canSwitch` 가 거짓)면 아무것도 실행하지 않고 지금 상태를 돌려준다. 이미 그 계정이면 `switch` 를 건너뛰고, 꺼져 있을 때만 연결한다. 20초 제한. 끝나면 목록과 상태를 다시 읽는다(`starting` 이면 10초까지). **이어서 하는 연결은 계정이 정말 바뀐 것을 목록에서 확인했을 때만 한다.** 바뀌지 않았거나 확인할 수 없으면 연결하지 않고(사용자가 고르지 않은 계정이 켜지지 않게), CLI 가 알린 이유를 `detail` 에 싣는다.
- **앱 열기.** macOS 는 번들 id(`io.tailscale.ipn.macsys`, 다음으로 `io.tailscale.ipn.macos`)로 `open -g -b`, 안 되면 앱 이름으로 연다. Windows 는 `tailscale.exe` 옆의 `tailscale-ipn.exe` 를 띄운다. 바로 돌아오고, 상태는 다음 읽기에서 바뀐다.
- Windows 에서는 트레이 앱(`tailscale-ipn.exe`)이 떠 있지 않으면 연결·전환 전에 먼저 띄우고, 백엔드가 답할 때까지 30초까지 기다린다. 트레이 앱이 없으면 CLI 가 끝날 때 연결도 끝난다.

### Windows 에서 트레이 앱이 꺼져 있을 때

Windows 의 Tailscale 백엔드는 무인 모드가 아니면, 연결된 클라이언트(트레이 앱이나 CLI)가 하나도 없을 때 사용자의 프로필을 내려놓는다. 트레이 앱이 꺼진 채로 CLI 를 실행하면 그때마다 프로필을 올렸다가 내린다. 첫 화면은 10초마다 상태를 읽으므로 주기적인 읽기에만 다음 제한을 둔다.

- 트레이 앱이 떠 있는지는 프로세스 목록(`tasklist`)으로만 본다. 결과는 5초 동안 다시 쓰고, 마지막 읽기가 `running` 이었으면 아예 확인하지 않는다. 트레이 앱을 찾지 못했거나 목록을 읽지 못하면 「모름」이고, 모를 때는 아무것도 줄이지 않는다.
- 트레이 앱이 꺼져 있는 것이 확실하고 마지막 읽기가 `running` 이 아니었으면, 상태 줄·권한 안내·탐색의 읽기를 모두 합쳐 CLI 를 60초에 한 번만 실행한다. 그 한 번은 누가 먼저 오든 `status --json` 하나이고 계정 목록은 읽지 않는다.
- 그동안 `tailscale_status` 와 `get_setup_status` 는 `unreachable` 에 `canOpenApp: true` 만 켠 상태를 돌려준다(계정, tailnet 없음, `canConnect`·`canSwitch` 거짓). 화면에는 「Tailscale 이 실행 중이 아닙니다」와 「Tailscale 열기」가 보인다. CLI 가 본 `starting`·`needsLogin`·`stopped` 는 프로필이 내려간 모습일 뿐이라 그대로 보여 주지 않는다. `inUseOtherUser`, `accessDenied` 는 더 정확하고 버튼도 같으므로 그대로 둔다.
- 같은 동안 탐색 보고서의 `tailnet.provider` 는 `notRunning` 이다.
- 읽기가 `running` 을 알리거나(무인 모드) 트레이 앱이 뜨면 평소대로 읽는다.
- 사용자가 시킨 일(연결, 계정 전환, 앱 열기)은 이 제한을 거치지 않고, 끝나면 기억을 지워 다음 읽기를 새로 하게 한다.
- 다른 플랫폼에서는 이 문지기가 아무것도 하지 않는다.

### Android

다른 앱이 Tailscale 의 상태나 계정을 읽을 수 없다. 작은 Kotlin 플러그인으로 다음만 한다.

- **상태.** Tailscale 앱 설치 여부, VPN 이 켜져 있는지, 그 VPN 이 Tailscale 것으로 보이는지. 단계는 늘 `unknown` 이고 결과를 `installed`, `vpnActive`, `vpnLooksLikeTailscale` 에 싣는다. 「Tailscale 로 보인다」는 VPN 의 주소가 `100.64.0.0/10` 이나 `fd7a:115c:a1e0::/48` 안이거나, DNS 가 `100.100.100.100` 이거나, 검색 도메인이 `ts.net` 으로 끝난다는 뜻이다. 짐작일 뿐이고, 같은 대역을 쓰는 다른 VPN 도 그렇게 보일 수 있다. `vpnActive` 는 앱이 볼 수 있는 VPN 이 하나라도 있으면 참이다.
- **할 수 있는 일.** `canConnect` 는 Tailscale 이 설치돼 있고 Tailscale 로 보이는 VPN 이 켜져 있지 않을 때, `canOpenApp` 은 설치돼 있을 때 참이다. `canSwitch` 는 늘 거짓이다. 플러그인이 답하지 못하면 아무 능력도 없는 `unknown`(VPN 값 `null`)을 돌려준다.
- **연결.** `canConnect` 일 때만 `com.tailscale.ipn.CONNECT_VPN` 을 Tailscale 앱의 `AutomationActivity` 로 보내고, 그 액티비티가 없거나 열 수 없으면 `IPNReceiver` 로 보낸다. 요청이 받아들여졌는지는 알 수 없어서, VPN 상태를 0.5초마다 15초까지 다시 읽고 Tailscale 로 보이는 VPN 이 켜지면 바로 돌아온다. Tailscale 이 로그인돼 있지 않거나 VPN 허용을 받은 적이 없으면 연결되지 않고 꺼진 상태가 그대로 돌아온다.
- **앱 열기.** Tailscale 앱의 실행 인텐트. 설치돼 있지 않으면 Play 스토어의 Tailscale 화면을 연다(`market:` 주소는 Play 스토어 앱으로만 보내고, 안 되면 https 주소).
- 계정 전환은 제공하지 않고 Tailscale 앱 안에서 하도록 안내한다. `tailscale_switch_account` 는 아무것도 바꾸지 않고 지금 상태를 돌려준다.
- 상태를 읽고 연결을 요청하고 앱을 여는 코드는 Kotlin 의 한 곳(`TailscaleApp`, 사실에서 상태를 고르는 규칙은 `TailscaleFacts`)에 있고, 플러그인과 홈 화면 위젯(8절)이 같이 쓴다. 위젯의 제목과 「연결」 버튼이 목록 화면과 같은 상태를 말하고 같은 길로 요청하게 하려는 것이다.

### 셸과 첫 화면

- 첫 화면은 탐색을 한 번 돌릴 때마다(창이 보이는 동안 10초마다) `tailscale_status` 를 한 번 읽고, 버튼을 누른 뒤에는 돌아온 상태를 바로 쓴다. 더 빠른 타이머는 없다.
- 겹친 상태 읽기는 진행 중인 읽기 하나를 같이 쓴다. 다만 연결·전환이 끝나기 전에 시작한 읽기의 결과는 그 뒤에 온 요청에 주지 않는다. 연결과 전환은 한 번에 하나만 한다.
- 연결이나 전환이 끝나면 셸은 이 기기의 tailnet 이름을 「아직 모름」으로 되돌린다(11절). 탐색은 셸이 아니라 첫 화면이 다시 돌린다.
- 버튼은 단계마다 정해져 있다. `stopped` 는 「연결」, `needsLogin` 은 Tailscale 앱 열기와 로그인 페이지 링크(`authUrl`), `needsApproval` 은 관리 콘솔 링크, `unreachable`·`accessDenied`·`inUseOtherUser` 는 「Tailscale 열기」, `notInstalled` 는 내려받기 링크(`downloadUrl`), `starting` 은 10초 넘게 이어질 때만 「Tailscale 열기」, `error` 와 읽지 못한 상태는 「다시 확인」이다. Android 는 「연결 요청」과 「Tailscale 열기」이고, 앱이 없으면 내려받기 링크다. 링크는 `https://` 로 시작할 때만 낸다.
- 사용자가 누른 연결이나 계정 전환이 달라진 것 없이 돌아오면 첫 화면이 토스트로 따로 알린다. 연결은 돌아온 상태가 여전히 `canConnect` 일 때, 전환은 고른 계정이 현재 계정이 아닐 때다(바뀌었지만 꺼진 채로 남았으면 연결 실패로 알린다). `detail` 이 있으면 덧붙인다. 상태 줄만으로는 누르기 전과 똑같아 보이기 때문이다. `needsLogin`, `needsApproval` 처럼 상태가 스스로 설명하는 경우에는 띄우지 않는다.
- 계정 메뉴는 `canSwitch` 이고 계정이 둘 이상일 때만 낸다. 계정을 바꾸면 tailnet 이 달라지므로 열려 있는 Viewer 가 끊긴다. 열린 Viewer 가 있으면 첫 화면이 먼저 확인을 받는다.
- 상태 줄이 읽히는 동안에는 탐색 보고서의 「Tailscale 이 꺼져 있다」, 「설치돼 있지 않다」 알림을 목록 쪽에서 되풀이하지 않는다.

## 11. 이 기기의 TailRemote 호스트

이 기기에 설치된 TailRemote 호스트(이 기기를 제어당하게 하는 쪽)가 꺼져 있으면 첫 화면에서 켤 수 있다. 호스트를 찾고 켜는 곳은 macOS 와 Windows 다. Android, iOS, Linux 에서는 `unsupported` 이고 첫 화면은 이 항목 자체를 보이지 않는다. 다른 장치의 호스트를 멀리서 켜는 방법은 없다.

```ts
type LocalHostPhase = 'unsupported' | 'notInstalled' | 'stopped' | 'starting' | 'running' | 'needsAttention';
type LocalHostIssueKind = 'screenRecording' | 'accessibility' | 'tailscale' | 'noDisplay' | 'other';

interface LocalHostStatus {
  phase: LocalHostPhase;
  version: string | null;
  issues: { kind: LocalHostIssueKind; detail: string | null }[];
  readinessChecked: boolean;    // 거짓이면 `running` 은 「떠 있다」는 뜻일 뿐이다. 준비됐는지는 읽지 못했다
  needsAdminApproval: boolean;  // Windows: 시작할 때 관리자 승인 창이 뜰 수 있다
  downloadUrl: string;          // 설치 안내 주소(https)
}
```

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `local_host_status` | — | `LocalHostStatus` | |
| `local_host_start` | — | `LocalHostStatus` | 꺼져 있을 때만 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다 |
| `local_host_open` | — | `void` | 호스트의 자체 창을 연다(권한 부여는 그 창에서 한다) |

- **떠 있는지.** `http://127.0.0.1:17581/` 에 요청을 보내 어떤 HTTP 응답이든 오면 떠 있는 것으로 본다(연결 0.4초, 전체 1초). 프로세스 이름으로는 판단하지 않는다. 호스트의 비밀 파일(`local.key`)은 읽지 않는다. 그래서 이 포트로는 떠 있는지만 안다. 호스트는 비밀값 없이 온 요청에 403 으로 답하므로 준비됐는지는 여기서 읽을 수 없다.
- **버전.** 떠 있고 준비 상태를 읽었으면 호스트가 알려 준 버전을, 아니면 설치된 버전(macOS 는 `Info.plist`, Windows 는 레지스트리의 `Version`)을 싣는다.
- **설치됐는지.** macOS 는 `/Applications/TailRemote.app`(다음으로 `~/Applications`)이고, `Info.plist` 의 번들 id 가 `com.reddawn.tailremote` 이며 실행 파일이 있어야 한다. `Info.plist` 는 XML 형식만 읽고, 이진 형식이면 설치되지 않은 것으로 본다. Windows 는 `%ProgramFiles%\TailRemote\TailRemote.exe`, 다음으로 레지스트리 `Software\TailRemote` 의 `InstallLocation`(`HKLM`, 다음으로 `HKCU`, 절대 경로만). `PATH` 는 찾지 않는다. 포트가 답하면 정해진 자리에서 설치를 찾지 못했어도 떠 있는 것이다.
- **준비됐는지.** Tailscale 로 이 기기의 이름을 알면 `https://<이 기기>:7443/api/status` 를 읽는다. 그 답에서 준비 상태를 실제로 읽었는지를 `readinessChecked` 로 알린다.
  - 읽었고 문제가 없으면 `running` 이고 `readinessChecked` 가 참이다. 첫 화면이 「준비됨」이라고 하는 것은 이때뿐이다.
  - 호스트가 스스로 문제를 알렸으면 `needsAttention` 이고 `issues` 에 담는다. `screenRecording`·`accessibility` 가 거짓(macOS 호스트만. Windows 호스트는 이 값을 권한이 아닌 뜻으로 쓴다), `networkError` 가 있음(`tailscale`), `displays` 가 빔(`noDisplay`).
  - 포트는 답하는데 그 주소를 읽지 못했으면 단계는 `running` 그대로 두고 알게 된 것만 `issues` 에 붙인다. 닿지 못했으면 `tailscale`(Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있으면 호스트가 그 주소를 열지 못한다), 그 밖은 `other` 다. `readinessChecked` 는 거짓이다. 첫 화면은 이것을 「준비됨」이 아니라 「실행 중」으로 보여 준다.
  - 이 기기의 이름을 모르면 떠 있는지만 안다(`running`, 문제 없음, `readinessChecked` 는 거짓). 첫 화면은 이것도 「실행 중」으로 보여 주고, 「시작」이 이렇게 끝났을 때 「준비됐다」가 아니라 「실행 중」이라고 알린다. Tailscale 상태 줄(10절)이 연결돼 있지 않다고 말하는 동안에는 「Tailscale 이 연결되면 준비 상태를 확인합니다」를 덧붙인다. 연결돼 있는데도 아직 읽지 못한 것은 다음 탐색에서 풀리므로 까닭을 대지 않는다.
  - `readinessChecked` 가 거짓인 것은 떠 있는데 읽지 못한 이 두 경우(주소를 읽지 못함, 이름을 모름)뿐이다. 떠 있지 않은 단계(`unsupported`, `notInstalled`, `stopped`, `starting`)에서는 확인할 것이 없어 참이다.
- **이 기기의 이름.** 셸은 탐색이 Tailscale 에게서 마지막으로 들은 이름을 기억해 쓴다. 탐색이 막 시작돼 이름 칸이 빈 보고서로는 지우지 않는다. 앱을 막 켰을 때는 첫 답을 3초까지 기다린다. Tailscale 을 연결하거나 계정을 바꾼 뒤에는 이름을 버리고, 그 뒤에 시작한 탐색의 답을 기다린다.
- **켜기.** 찾은 실행 파일에 `start` 만 넘긴다. 표준 출력은 읽지 않고 버린다(접속 코드가 든 주소가 나올 수 있다). macOS 25초, Windows 45초(관리자 승인이 필요할 수 있으면 120초) 제한. 기다리는 동안 1초마다 포트를 확인해 `running` 을 먼저 알아챈다. 포트가 답한 뒤에도 `start` 가 스스로 끝나도록 5초를 더 주고(Windows 는 서비스를 켠 다음에 트레이 앱을 띄운다), 호스트의 tailnet 주소가 열리기를 8초까지 기다린 뒤 상태를 돌려준다.
- **켜지 못했을 때.** `stopped` 와 함께 `issues` 에 `other` 하나를 담는다. `detail` 은 CLI 가 `Error:` 뒤에 적은 이유다. 관리자 승인 창을 취소한 경우는 고정 문구 `Administrator approval was cancelled.` 로 바꿔 담고, 첫 화면이 그 문구를 화면 언어의 안내로 바꾼다.
- **한 번에 하나.** 켜는 중에 또 부르면 아무것도 실행하지 않고 `starting` 상태를 바로 돌려준다. `starting` 은 「시작」이 진행 중일 때만 나온다.
- **관리자 승인.** Windows 에서 `TailRemote` 서비스가 있고, 사용 안 함이 아니고, 돌고 있지 않으면 `needsAdminApproval` 이 참이다.
- **창 열기.** macOS 는 번들 id 로 `open -b` 를 쓴다(실행 파일을 직접 띄우면 호스트의 권한 요청이 우리 앱 이름으로 뜬다). Windows 는 실행 파일을 인자 없이 띄운다.
- 끄기는 제공하지 않는다. 내려받기·설치도 하지 않고 안내 주소만 연다.
- 이 기기의 공유 주소와 접속 코드는 읽지도 보여 주지도 않는다.
- 첫 화면은 탐색을 한 번 돌릴 때마다 `local_host_status` 를 한 번 읽는다. 호스트가 없는 플랫폼이나 설치 오류로 `local_host_open` 이 안 되면 `notFound`, 띄우지 못하면 `internal` 로 거절한다.

## 12. 권한과 설정 안내

앱이 OS 권한 창을 설명 없이 띄우지 않게 한다. 처음 실행하면 「시작하기 전에」 창을 한 번 보여 주고, 같은 내용을 언제든 「권한 및 설정」에서 다시 볼 수 있다. 창은 닫아도 앱을 쓸 수 있고, 어떻게 닫든 본 것으로 기록한다. 「권한 및 설정」에는 앱의 설정도 같이 둔다. 데스크톱은 원격 화면 창을 여는 방식과 Ctrl 과 Cmd 맞바꾸기, Windows 는 거기에 Caps Lock 으로 Mac 의 한/영 전환, Android 는 원격 화면을 작은 창(PIP)으로 남길지와 홈 화면 위젯 놓기다.

```ts
type LanDiscovery = 'ask' | 'on' | 'off';
type ViewerWindowMode = 'fullscreen' | 'maximized' | 'window';
type SetupItemId = 'tailscale' | 'lanDiscovery' | 'downloads' | 'paste';
type SetupState = 'ok' | 'needed' | 'optional' | 'denied' | 'unknown';
type SettingsTarget = 'localNetwork' | 'filesAndFolders' | 'paste' | 'firewallApps' | 'appDetails' | 'vpn';

interface SetupItem { id: SetupItemId; state: SetupState; }

interface SetupStatus {
  platform: 'macos' | 'windows' | 'linux' | 'android' | 'ios';
  onboardingSeen: boolean;
  lanDiscovery: LanDiscovery;
  viewerWindow: ViewerWindowMode;   // 데스크톱에서 새 원격 화면 창을 여는 방식. 고른 값이 없으면 이 플랫폼의 기본값이 실린다. 모바일에서는 쓰이지 않는다
  pictureInPicture: boolean;        // Android 에서 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지. 다른 플랫폼에서는 쓰이지 않는다
  swapCtrlCmd: boolean;             // 데스크톱에서 Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지. 모바일에서는 쓰이지 않는다
  inputSourceKey: boolean;          // Mac 의 입력 소스 전환 키. Windows 는 Caps Lock 과 한/영 키를 Control+Space 로 바꿔 보낼지, macOS 는 조종받는 동안 그 키로 입력 소스를 바꿀지. 다른 플랫폼에서는 쓰이지 않는다
  items: SetupItem[];   // 이 플랫폼에 해당하는 항목만, 보여 줄 순서대로
}

interface HomeWidgetStatus {
  canPin: boolean;                  // Android 의 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. 다른 플랫폼에서는 늘 거짓이다
}
```

| 명령 | 인자 | 결과 | 설명 |
| --- | --- | --- | --- |
| `get_setup_status` | — | `SetupStatus` | |
| `set_lan_discovery` | `{ mode: LanDiscovery }` | `SetupStatus` | `on` 으로 바꾸면 다음 탐색부터 같은 네트워크 검색을 한다 |
| `set_viewer_window` | `{ mode: ViewerWindowMode }` | `SetupStatus` | 다음에 만드는 Viewer 창부터 쓰인다. 세 값이 아닌 인자는 거절한다. 모바일에서는 적어 두기만 한다 |
| `set_picture_in_picture` | `{ enabled: boolean }` | `SetupStatus` | 다음에 호스트의 페이지가 뜰 때부터 쓰인다. 참·거짓이 아닌 인자는 거절한다. Android 가 아닌 곳에서는 적어 두기만 한다 |
| `set_swap_ctrl_cmd` | `{ enabled: boolean }` | `SetupStatus` | 다음에 만드는 Viewer 창부터 쓰인다. 참·거짓이 아닌 인자는 거절한다. 모바일에서는 적어 두기만 한다 |
| `set_input_source_key` | `{ enabled: boolean }` | `SetupStatus` | Windows 는 다음에 만드는 Viewer 창부터, macOS 는 바로 쓰인다. 참·거짓이 아닌 인자는 거절한다. 다른 곳에서는 적어 두기만 한다 |
| `mark_onboarding_seen` | — | `void` | |
| `open_settings_target` | `{ target: SettingsTarget }` | `void` | OS 설정의 해당 화면을 연다. 주소는 셸 안의 고정 목록에서만 고른다 |
| `home_widget_status` | — | `HomeWidgetStatus` | Android 8.0 미만이거나 홈 화면이 지원하지 않으면 `canPin` 이 거짓이다. 플러그인이 답하지 못해도 거짓이다 |
| `add_home_widget` | — | `void` | 홈 화면에 위젯을 놓아 달라고 요청한다. 홈 화면이 받지 않으면(다른 플랫폼 포함) `notFound` 다 |

플랫폼별 항목:

| 플랫폼 | 항목 | 무엇을 위한 것인가 | OS 가 묻는 시점 |
| --- | --- | --- | --- |
| 전부 | `tailscale` | Tailscale 모드 장치 목록과 연결 | — (10절의 상태를 그대로 쓴다) |
| macOS | `lanDiscovery` | 같은 네트워크의 장치 검색(mDNS)과 LAN / VPN 모드 장치 확인. 「로컬 네트워크」 권한 | 앱이 처음 LAN 주소로 나갈 때 |
| macOS | `downloads` | 원격 장치에서 받은 파일을 다운로드 폴더에 저장 | 처음 저장할 때 |
| macOS | `paste` | 원격으로 붙여넣기. 「다른 앱에서 붙여넣기」 | 앱이 클립보드를 읽을 때 |
| Windows | `lanDiscovery` | 같은 네트워크의 장치 검색. 방화벽 허용 | 앱이 처음 네트워크에서 듣기 시작할 때 |
| Android | `tailscale` | Tailscale VPN 이 켜져 있어야 한다 | — |

항목은 macOS 가 넷(`tailscale`, `lanDiscovery`, `downloads`, `paste`), Windows 와 Linux 가 둘(`tailscale`, `lanDiscovery`), Android 와 iOS 가 하나(`tailscale`)다.

상태를 정하는 규칙:

- `tailscale`: `running` 은 `ok`. `stopped`·`needsLogin`·`needsApproval`·`unreachable`·`notInstalled` 는 `needed`. `accessDenied`·`inUseOtherUser` 는 `denied`. `starting`·`error` 는 `unknown`. Android 는 VPN 이 켜져 있고 Tailscale 로 보일 때만 `ok`, VPN 값을 얻지 못했으면 `unknown`, 나머지는 `needed` 다.
- `lanDiscovery`: 검색이 `on` 이 아니면 `optional`. `on` 이면 마지막으로 끝까지 돈 탐색을 본다. macOS 와 Windows 는 막혀 있어도 검색이 오류 없이 빈 결과로 끝나므로, 같은 네트워크 검색으로 장치를 실제로 찾았을 때만 `ok` 이고 아니면 `unknown` 이다. 묻는 권한이 없는 Linux 는 검색이 오류 없이 끝났으면 `ok` 다. core 는 이 항목에 `denied` 를 내지 않는다.
- `downloads`, `paste`: 늘 `unknown` 이다. 처음 쓸 때 OS 가 묻고, 결과를 물어볼 방법이 없다.
- 권한을 받았는지 OS 가 알려 주지 않는 항목은 이렇게 `unknown` 으로 두고, 설정 화면을 여는 버튼과 손으로 찾아가는 경로를 같이 보여 준다. 추측해서 「허용됨」이라고 하지 않는다.

같은 네트워크 검색:

- `lanDiscovery` 가 `on` 일 때만 돈다. 기본값 `ask` 에서는 돌지 않으므로 OS 권한 창도 뜨지 않는다. 안내 창의 버튼이 `on` 으로 바꾸고 탐색을 돌리며, 그때 OS 가 묻는다.
- 아직 고르지 않았을 때(`ask`) LAN / VPN 모드 주소를 직접 추가해 저장되면 `on` 이 된다. 사용자가 끈 것(`off`)은 주소를 추가해도 그대로 둔다.
- 모바일에는 이 검색이 없다. LAN / VPN 모드 호스트는 주소나 공유 URL 로 추가한다.

원격 화면 창을 여는 방식(`viewerWindow`):

- 데스크톱에서 장치에 연결할 때 새로 만드는 Viewer 창을 어떻게 열지 정한다. `fullscreen` 이면 전체 화면으로, `maximized` 면 제목 막대와 메뉴 막대(Windows 는 작업 표시줄)가 남는 최대화한 창으로, `window` 면 1280×800 창으로 연다. 창을 여는 쪽의 동작과 전체 화면에서 나오는 길은 7절에 있다.
- 기본값은 데스크톱(macOS, Windows, Linux)에서 모두 `maximized` 다. 최대화한 창은 화면을 채우면서도 어느 시스템에서나 제목 막대가 남으므로, 호스트의 페이지가 멈추거나 죽어도 창을 닫거나 줄일 단추가 늘 화면에 있다. 전체 화면은 그렇지 않다. macOS 는 포인터를 위로 올려야 제목 막대가 나오고, Windows 에는 제목 막대도 닫기 단추도 없다. 앞선 빌드의 기본값은 macOS 가 `fullscreen`, 그 밖이 `window` 였다. 고른 적이 없는 사용자는 앱을 올리면 다음에 여는 창부터 최대화한 창을 받는다. 모바일의 값은 `window` 이고 쓰이지 않는다.
- 사용자가 고른 값은 기본값보다 먼저다. 고른 값만 `settings.json` 에 적고, 고른 적이 없으면 키를 적지 않는다(다른 설정을 저장할 때도 마찬가지다). 기본값과 같은 값을 골라도 고른 것으로 적는다. 그래서 키가 없는 파일(이 설정이 생기기 전의 파일 포함)은 플랫폼의 기본값을 받고, 키가 있는 파일은 어느 플랫폼에서나 그 값을 받는다. `SetupStatus.viewerWindow` 에는 이렇게 정해진 값이 실리므로 첫 화면은 플랫폼을 따지지 않는다.
- 파일에 적힌 값이 세 값이 아니면 그 필드만 고르지 않은 것으로 읽고 파일은 그대로 둔다. 명령의 인자는 그렇게 읽지 않고 거절한다. `maximized` 를 모르는 앞선 빌드도 그 값을 이렇게 읽어 그 빌드의 기본값으로 연다. 그 빌드에서 다른 설정을 바꾸면 파일에서 `viewerWindow` 키가 빠진다.
- 이 설정이 처음 들어간 빌드는 다른 설정을 저장할 때 `fullscreen` 을 같이 적었다. 그 빌드를 Windows 에서 쓴 적이 있으면 파일에 `fullscreen` 이 남아 있어 고른 값으로 읽힌다. 「권한 및 설정」에서 바꾸면 된다.
- 이미 열린 창은 바꾸지 않는다. 다음에 만드는 창부터 쓰인다.
- 사용자가 직접 연 「권한 및 설정」의 맨 위에 라디오 셋(「전체 화면으로 열기」, 「최대화해서 열기」, 「창으로 열기」)으로 보인다. 고르면 바로 `set_viewer_window` 로 저장한다. 저장하지 못하면 알리고 앞선 값을 다시 보인다. 저장하는 중에 다시 고르면 앞선 저장이 끝난 뒤에 마지막으로 고른 값을 보낸다.
- 처음 실행 안내(「시작하기 전에」)에는 넣지 않는다. 모바일은 WebView 하나가 목록과 원격 화면을 오가서 창을 여는 방식이 없으므로 화면에 보이지 않는다. 셸은 모바일에서도 값을 저장하고 `SetupStatus` 에 싣지만 읽어 쓰는 곳이 없다.

작은 창으로 남기기(`pictureInPicture`):

- Android 에서 원격 화면을 보다가 앱을 벗어났을 때 화면을 작은 창(PIP)으로 남길지 정한다. 남기는 조건과 작은 창의 동작은 8절에 있다.
- 기본값은 켜짐(`true`)이다. 이 설정이 생기기 전에 쓰인 `settings.json` 에는 키가 없으므로 그 사용자도 켜짐을 받는다. 파일에 적힌 값이 참·거짓이 아니면 그 필드만 기본값으로 읽고 파일은 그대로 둔다. 명령의 인자는 그렇게 읽지 않고 거절한다.
- 끄면 예전과 똑같이 동작한다. 앱을 벗어나면 화면이 뒤로 간다.
- 첫 화면에서만 바꿀 수 있으므로 바꾸는 순간에 호스트의 페이지는 떠 있지 않다. 바뀐 값은 다음에 호스트의 페이지가 뜰 때 Android 쪽에 전해진다.
- 셸은 어느 플랫폼에서나 값을 저장하고 `SetupStatus` 에 싣는다. 읽어 쓰는 곳은 Android 뿐이므로 첫 화면은 Android 에서만 보인다.
- 사용자가 직접 연 「권한 및 설정」의 맨 위에 스위치 하나(「작은 창으로 계속 보기(PIP)」)로 보인다. 바꾸면 바로 `set_picture_in_picture` 로 저장한다. 저장하지 못하면 알리고 앞선 값을 다시 보인다. 저장하는 중에 다시 바꾸면 앞선 저장이 끝난 뒤에 마지막 값을 보낸다. 처음 실행 안내(「시작하기 전에」)에는 넣지 않는다.

Ctrl 과 Cmd 맞바꾸기(`swapCtrlCmd`):

- Mac 과 Windows·Linux 사이를 조종할 때 쓰던 단축키를 그대로 쓰게 한다. Mac 의 ⌘V 가 Ctrl+V 로, Windows 의 Ctrl+V 가 ⌘V 로 나간다. 바꾸는 일은 호스트가 내려준 Viewer 가 스스로 하고, 셸은 Viewer 창을 만들 때 그 Viewer 의 설정값만 적어 준다. 무엇이 어떻게 바뀌는지와 한계는 7절의 「키 설정」에 있다.
- 기본값은 켜짐(`true`)이다. 이 설정이 생기기 전에 쓰인 `settings.json` 에는 키가 없으므로 그 사용자도 켜짐을 받는다. 그래서 v0.1.0 을 쓰던 사용자는 판을 올린 뒤 처음 여는 창부터 수식 키가 바뀌어 나간다. 파일에 적힌 값이 참·거짓이 아니면 그 필드만 기본값으로 읽고 파일은 그대로 둔다. 명령의 인자는 그렇게 읽지 않고 거절한다.
- 끄면 v0.1.0 과 똑같다. 누른 수식 키가 그대로 간다(Mac 의 ⌘ 은 Windows 키로, Windows 의 Ctrl 은 Mac 의 Control 로).
- 이미 열린 창은 바꾸지 않는다. 다음에 만드는 창부터 쓰이고, 호스트의 페이지가 새 창으로 여는 창도 그때의 값을 받는다. 한 창에서만 잠깐 바꾸려면 Viewer 의 패널에 있는 같은 이름의 항목을 쓴다(그 창이 새로 뜰 때 설정값으로 돌아온다).
- 셸은 어느 플랫폼에서나 값을 저장하고 `SetupStatus` 에 싣는다. 읽어 쓰는 곳은 데스크톱의 Viewer 창뿐이라 첫 화면은 macOS, Windows, Linux 에서만 보인다. Viewer 는 Android 와 터치 화면에서 두 키를 바꾸지 않는다.
- 사용자가 직접 연 「권한 및 설정」에서, 원격 화면 창 라디오 아래에 스위치 하나(「Ctrl 과 Cmd 맞바꾸기」 / `Swap Ctrl and Cmd`)로 보인다. 바꾸면 바로 `set_swap_ctrl_cmd` 로 저장한다. 저장하지 못하면 알리고(「단축키 설정을 바꾸지 못했습니다.」) 앞선 값을 다시 보인다. 저장하는 중에 다시 바꾸면 앞선 저장이 끝난 뒤에 마지막 값을 보낸다. 처음 실행 안내(「시작하기 전에」)에는 넣지 않는다.

Mac 의 한/영 전환(`inputSourceKey`). 보내는 쪽(Windows)과 받는 쪽(macOS)이 같은 설정을 저마다 가진다:

- Windows: Mac 을 조종할 때 Caps Lock 이나 한/영 키를 누르면 그 키 대신 Control+Space 를 Mac 에 보낸다. 동작과 한계는 7절의 「키 설정」에 있다.
- macOS: 이 Mac 이 TailRemote 로 조종받는 동안 Control+Space 를 받아 한/영을 바꾼다. macOS 의 단축키가 꺼져 있어도 된다. TailPilot 이 떠 있어야 한다(창은 없어도 된다). 바꾸면 조종받는 중에도 바로 쓰인다.
- Windows 의 안내문은 Mac 에 필요한 것을 적는다. 그 Mac 에 TailPilot 이 떠 있거나, 「이전 입력 소스 선택」(⌃Space) 단축키가 켜져 있어야 한다. 둘 다 아니면 한/영은 바뀌지 않고 Control+Space 가 Mac 의 앱으로 간다(편집기에서는 자동 완성 같은 다른 일을 할 수 있다). 단축키의 이름과 찾아가는 길(시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스)도 적는다.
- 기본값은 켜짐(`true`)이고, 키가 없는 파일과 참·거짓이 아닌 값을 다루는 방식은 위와 같다.
- Windows 에서 끄면 v0.1.0 과 똑같다. Caps Lock 과 한/영 키가 그대로 Mac 으로 가고, 이 PC 의 Caps Lock 상태도 같이 간다. macOS 에서 끄면 Control+Space 를 건드리지 않는다.
- Windows 에서 이미 열린 창은 바꾸지 않는다. 다음에 만드는 창부터 쓰인다.
- 셸은 어느 플랫폼에서나 값을 저장하고 `SetupStatus` 에 싣는다. 읽어 쓰는 곳은 Windows 의 Viewer 창(다른 플랫폼에는 그 스크립트를 넣지 않는다)과 조종받는 Mac 이라, 첫 화면은 그 둘에서만 보인다. Mac 에서 Windows 를 조종할 때는 오른쪽 Option 이 이미 한/영으로 듣는다.
- 「Ctrl 과 Cmd 맞바꾸기」 아래에 스위치 하나(Windows 는 「Caps Lock 으로 Mac 의 한/영 전환」 / `Switch the Mac’s input language with Caps Lock`, macOS 는 「원격으로 조종받을 때 한/영 전환」 / `Switch input language while this Mac is controlled`)로 보인다. 바꾸면 바로 `set_input_source_key` 로 저장하고, 저장하지 못하면 알리고(「한/영 키 설정을 바꾸지 못했습니다.」) 앞선 값을 다시 보인다. 처음 실행 안내에는 넣지 않는다.
- 두 설정을 바꾸는 명령은 다른 설정과 마찬가지로 첫 화면에만 허용한다. 호스트가 내려준 페이지는 부를 수 없다.

홈 화면 위젯 놓기(`home_widget_status`, `add_home_widget`):

- Android 의 홈 화면 위젯(8절)을 앱 안에서 놓는 길이다. 사용자가 직접 연 「권한 및 설정」에서, 작은 창 스위치 아래에 칸 하나(「홈 화면 위젯」)로 보인다. 위젯이 무엇을 보이는지와 장치 이름이 홈 화면에 그대로 보인다는 것을 적고, 버튼 「홈 화면에 위젯 추가」 / `Add widget to Home screen` 를 둔다. 처음 실행 안내에는 넣지 않고, Android 가 아닌 곳에서는 보이지 않는다(명령도 부르지 않는다).
- 그 칸이 보일 때 `home_widget_status` 를 한 번 읽는다. 홈 화면 앱은 사용자가 바꿀 수 있어서 앱을 켤 때 읽어 두지 않는다. `canPin` 이 거짓이거나 읽지 못했으면 버튼을 누를 수 없게 두고 손으로 놓는 방법(홈 화면의 빈 곳을 길게 눌러 위젯 목록에서 고르기)을 그 아래에 적는다. 읽는 중에도 누를 수 없다.
- 버튼은 `add_home_widget` 을 부른다. 셸은 플러그인의 `requestPinWidget` 으로 `AppWidgetManager.requestPinAppWidget` 을 부르고, 홈 화면이 요청을 받으면 제 확인 창을 띄운다. 놓을지는 거기서 사용자가 정하고, 앱은 그 결과를 알 수 없다. 그래서 요청이 받아들여졌을 때 앱은 아무것도 알리지 않는다. 답을 기다리는 동안에는 다시 보내지 않는다.
- 요청하지 못했으면 알리고(「위젯을 추가하지 못했습니다.」) `home_widget_status` 를 다시 읽는다. 홈 화면이 받지 않은 것은 `notFound` 로 온다.
- 설정을 바꾸는 명령과 마찬가지로 첫 화면에만 허용한다. 호스트가 내려준 페이지는 부를 수 없다.

설정 화면 열기(`open_settings_target`): WebView 에서는 「어느 화면인가」만 받고 주소는 받지 않는다. 화면마다 여는 방법을 순서대로 두고, 앞의 것이 실패했을 때만 다음 것을 쓴다. 이 플랫폼에 없는 화면은 `notFound` 다.

| 플랫폼 | 화면 | 여는 방법 |
| --- | --- | --- |
| macOS | `localNetwork`, `filesAndFolders`, `paste` | 「개인정보 보호 및 보안」의 해당 화면 주소를 `open` 으로 열고, 안 되면 「개인정보 보호 및 보안」 화면 |
| Windows | `firewallApps` | 제어판의 방화벽 「허용되는 앱」 화면, 안 되면 Windows 보안 |
| Android | `appDetails`, `vpn` | Kotlin 플러그인이 인텐트로 연다(이 앱의 정보 화면, VPN 설정). 지금 첫 화면이 쓰는 것은 `vpn` 뿐이다 |
| Linux, iOS | — | 정해 둔 화면이 없다 |

그 밖:

- 설치 단계에서 막히는 것(macOS 의 확인되지 않은 개발자 경고, Windows SmartScreen, Galaxy 의 보안 위험 자동 차단)은 앱이 뜨기 전의 일이라 README 에 적는다.
- 설정값은 앱 데이터 폴더의 `settings.json` 에 둔다(`version`, `onboardingSeenVersion`, `lanDiscovery`, `pictureInPicture`, `swapCtrlCmd`, `inputSourceKey`, 그리고 사용자가 골랐을 때만 `viewerWindow`). 쓰는 방식과 깨진 파일을 다루는 방식은 `hosts.json` 과 같다. 필드 하나가 없거나 모르는 값이면 그 필드만 기본값으로 읽는다.
- 앱을 켤 때 `settings.json` 을 읽지 못하면(권한 없음 등) 기본값으로 뜨고 오류를 기록한다. 설정은 안내를 봤는지, 검색 여부, 원격 화면 창을 여는 방식, 작은 창으로 남길지, 키를 바꿔 보낼지뿐이라 그것 때문에 앱이 뜨지 않게 하지 않는다. `hosts.json` 은 다르다. 읽지 못한 채로 뜨면 다음 저장이 그 파일을 덮어쓸 수 있으므로 켜지 않는다.
- 첫 화면은 `get_setup_status` 를 처음 한 번, 안내 창이 열려 있는 동안, 그리고 버튼을 누른 뒤에만 읽는다.
- 안내와 알림의 문구는 한 문단에 한 가지만, 길어야 두 문장으로 쓴다. 사전(`src/i18n`)의 문구 안 줄바꿈이 문단을 가르고, 차례로 하는 일(Android 의 Tailscale 연결, 계정 전환 방법)은 한 줄이 한 단계인 번호 목록으로 보인다. 화면에 보이는 이름은 한국어는 낫표(「」), 영어는 굽은 따옴표(“”)로 감싸고, 첫 화면은 그 이름과 뒤에 붙은 조사를 줄 끝에서 가르지 않는다(`src/lib/prose.ts`). 붙임표나 빗금으로 이은 낱말(Wi-Fi, 한/영)도 이은 자리에서 가르지 않고, 로마자·숫자·닫는 괄호로 끝난 낱말 뒤에 띄어 쓴 조사(「Mac 의」, 「Ctrl+V 로,」)도 그 낱말과 한 줄에 둔다. 빈칸을 하나씩 두고 빗금으로 이은 낱말(「LAN / VPN」, 「LAN / VPN-mode」)도 한 줄에 함께 둔다. 줄이 「LAN /」 로 끝나거나 「/ VPN」 으로 시작하지 않는다. 끝 낱말에 붙은 문장부호와 닫는 괄호(거기에 붙여 쓴 조사까지), 로마자·숫자·닫는 괄호로 끝난 낱말 뒤에 띄어 쓴 조사(「LAN / VPN 을」)도 같은 조각에 넣는다. 조사까지 넣으면 폭 26 을 넘을 때는 조사만 풀어 둔다. 셋 이상 이은 것(「LAN / VPN / Wi-Fi」)도 통째로 폭 26 안에 들어갈 때만 묶고, 그보다 길면 나열로 보아 빗금 자리에서는 묶지 않는다(낱말 하나하나는 다른 규칙대로 묶는다). 빈칸이 한쪽에만 있거나 둘씩 있는 빗금, 주소나 경로의 한 토막 옆에 있는 빗금은 낱말을 잇는 빗금으로 보지 않는다. 띄어 쓴 조사로 보는 것은 정해 둔 열다섯 가지(이·가·은·는·을·를·과·와·로·으로·이나·나·의·에·에서)뿐이고, 폭 26(한글은 2 로 센다)을 넘는 조각은 묶지 않는다. 0.1.1 의 설정 화면을 데스크톱 Chrome 에서 대화 상자 폭 336 ~ 580 으로 재어, 조사만 줄 첫머리에 오는 줄과 빗금에서 갈리는 낱말이 없고 문단의 줄이 폭의 0.67 이상을 채우는 것을 보았다. 0.1.1 뒤에는 Android 의 안내문(「LAN / VPN 모드 호스트는 …」)을 Chrome 에서 손가락으로 쓰는 화면을 흉내 내어 대화 상자 폭 296 ~ 420 으로 재어, 「LAN / VPN」(영어는 「LAN / VPN-mode」)이 갈리는 폭과 넘치는 줄이 없는 것을 보았다. 이 폭에서는 그 말이 문단의 첫 줄에 있어서, 이 규칙을 넣기 전에도 거기서 갈리지 않았다. WebView2 와 Android 의 글꼴로는 재지 않았다. 두 사전의 문단 수와 이름 수가 같은지는 테스트가 본다.
- 문단의 끝 줄에 낱말 하나만 남는 것(손가락으로 쓰는 폭 475 의 화면에서 안내 첫 문단의 「모았습니다.」, 영어의 `for.`)을 줄이려고 문단에 `text-wrap: pretty` 를 주는 것을 재 보았고, 넣지 않았다. Chrome 159 에서 「권한 및 설정」과 「시작하기 전에」의 모든 문단을 macOS·Windows·Android, 한국어·영어, 대화 상자 폭 296 ~ 580 (1 간격)으로 그 규칙이 없을 때와 있을 때를 나란히 쟀다. 두 줄 이상인 문단 17,480 가운데 끝 줄에 낱말 하나만 남는 것이 4,510 에서 0 으로 없어졌고, 조사만 줄 첫머리에 오는 줄·갈린 조각·넘치는 줄은 어느 쪽에도 없었으며 줄 수가 늘어난 문단도 없었다. 그러나 앞줄의 낱말이 끝 줄로 내려가서 앞줄이 짧아진다. 끝 줄이 아닌 줄 가운데 가장 덜 찬 줄이 열두 화면 중 여덟에서 더 낮아졌고(「권한 및 설정」에서 macOS 한국어 0.72 → 0.60, 영어 0.74 → 0.64, Android 0.76 → 0.71, 0.68 → 0.63, Windows 0.56 → 0.55, 0.76 → 0.72), 폭의 0.70 을 못 채우는 줄이 146 에서 483 으로 늘었다. 지금보다 덜 찬 줄을 만들지 않는다는 기준에 걸려서 문단은 `text-wrap: wrap` 그대로 둔다. 다른 브라우저 엔진으로는 재지 않았다.
- 대화 상자의 닫기 버튼은 제목 첫 줄의 가운데 높이에 둔다. 제목이 여러 줄이거나 부제목이 있어도 첫 줄이 기준이다. 버튼을 그리는 위치만 옮기므로 머리의 높이와 본문의 자리는 바뀌지 않는다. 글자만 키워 보는 화면에서도 제목 첫 줄의 실제 높이를 따라간다(줄 높이 단위 lh 를 아는 브라우저). 높이 480 이하의 낮은 화면에서는 버튼이 대화 상자 위 끝 밖으로 나가지 않는 데까지만 올려서, 손가락으로 쓰는 화면에서는 가운데보다 0.7px 아래다. 폭 520 이하의 화면에서는 읽을 것이 많은 대화 상자(「시작하기 전에」, 「권한 및 설정」)의 바탕을 반투명 대신 화면 바탕색으로 채운다. 이 대화 상자는 화면의 위와 옆을 가는 띠(12px)만 남기고 덮어서, 반투명 바탕으로는 뒤에 있는 「장치 추가」 버튼의 파란 조각이 대화 상자 오른쪽 위 끝과 둥근 모서리에 비쳤기 때문이다(어두운 화면에서도 비치고, 밝은 화면에서 더 뚜렷하다). 대화 상자가 화면보다 짧으면 그 아래에 남는 자리에도 뒤 화면 대신 바탕색이 보인다(아래에 적은 세 크기에서 Android 와 Windows 의 「시작하기 전에」가 그렇고, 34 ~ 268px 가 남는다). 둘 다 Chrome 에서만 쟀다. 닫기 버튼은 360×800, 412×915, 475×800, 980×680, 1920×1080 의 화면과 글자 크기 100 ~ 150% 에서 두 가운데의 차이가 0 이었고, 바탕은 360×800, 412×915, 475×800 에서 밝은·어두운 화면, 한국어·영어로 찍어 뒤 화면이 비치는 점이 없었다. 폭 521 이상의 화면과 다른 대화 상자의 바탕은 그대로다.

## 13. 처음 보는 LAN 장치 확인

같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치(`saved` 가 거짓이고 `sources` 가 `['mdns']` 뿐)는, 그 네트워크의 누군가가 스스로 알린 것일 뿐이다. 이런 장치에 처음 연결할 때는 첫 화면이 이름과 주소를 보여 주며 한 번 확인을 받는다. 연결에 성공해 저장된 뒤에는 묻지 않는다. 그 장치의 Viewer 가 이미 열려 있어 창을 앞으로 가져오기만 할 때도 묻지 않는다.

확인 창에 넣는 이름은 그 장치가 스스로 정한 것이다. 제어 문자와 글자 방향을 바꾸는 문자를 빼고 64자까지만 보여 준다. 긴 이름이 같이 확인해야 할 주소를 화면 밖으로 밀어내거나 문장을 뒤집어 보이게 하지 못하게 하려는 것이다.

## 14. 하지 않는 것

- 원본 소스를 넣거나 고치지 않는다. 프로토콜을 직접 구현하지 않는다.
- LAN 모드 토큰을 저장하지 않는다.
- 자체 서명 인증서를 다루지 않는다. 원본에는 공인 인증서 HTTPS 와 평문 HTTP 만 있다.
- 앱 이름과 아이콘에 TailRemote 를 쓰지 않는다. 원본이 같은 이름의 공식 앱을 판다.
- Tailscale 과 TailRemote 를 스스로 켜거나 바꾸지 않는다. 사용자가 누른 버튼에 대해서만 실행한다. Tailscale 에서 로그인·로그아웃·끄기를 하지 않고, TailRemote 호스트를 끄거나 설치하지 않는다.
- 이 기기의 TailRemote 가 가진 비밀 파일, 공유 주소, 접속 코드를 읽지 않는다.

## 15. 창 없이 떠 있기와 바로 연결

데스크톱에서는 창을 모두 닫아도 앱이 끝나지 않는다. 창이 없는 동안에도 OS 가 내주는 자리(macOS 의 Dock 메뉴, Windows 의 트레이 메뉴와 작업 표시줄 점프 목록)에 「바로 연결」 목록을 보이고, 거기서 고른 장치는 목록 창을 띄우지 않고 바로 연다. 그 장치에 연결하지 못했을 때만 목록 창이 떠서 까닭을 알린다. Android 의 앱 바로 가기와 홈 화면 위젯도 같은 목록과 같은 입구를 쓴다(8절).

### 바로 연결 목록 (`src-tauri/src/quick_connect.rs`)

```rust
pub struct QuickEntry { pub id: String, pub label: String, pub os: Option<String> }
// id 는 Device.id(origin), label 은 메뉴에 보이는 이름, os 는 Device.os(`macos` | `windows` | `linux`, 모르면 None).
// os 는 Android 의 위젯과 앱 바로 가기가 그림을 고르는 데만 쓴다. 데스크톱의 메뉴는 쓰지 않는다.
pub const QUICK_ENTRY_LIMIT: usize = 10;                      // 데스크톱의 메뉴와 Android 의 위젯에 보이는 장치 수. Android 의 앱 바로 가기는 그 앞의 4대
pub fn quick_entries(report: &DiscoveryReport, limit: usize) -> Vec<QuickEntry>;
pub fn on_report_stored(app: &AppHandle, report: &DiscoveryReport);
pub async fn open_from_outside(app: &AppHandle, id: &str) -> CommandResult<Opened>;
// Opened 는 connect.rs 의 것이다: Started | Failed(FailureReason). 장치에 닿지 못한 것은 거절이 아니라 Failed 다(7절).
```

- **무엇이 들어가는가.** 끝난 탐색의 결과에서 첫 화면이 「연결 가능」 묶음에 보이는 장치(`online`)만 넣는다. 접속 코드를 물어야 하는 장치(`needsPairing`)와, 처음 연결할 때 확인을 받아야 하는 장치(13절: 저장된 적 없고 `sources` 가 `['mdns']` 뿐)는 뺀다. 메뉴에서는 묻거나 확인할 수 없기 때문이다.
- **순서와 이름.** 셸이 목록을 다듬을 때 쓰는 순서(이름, 그다음 주소. 대소문자는 가리지 않는다)로 앞에서부터 `limit` 대다. 첫 화면의 순서와 늘 같지는 않다. 첫 화면은 화면 언어의 사전 순서로 견주고 이름 안의 숫자를 수로 읽는다. 그래서 「PC 9」, 「PC 10」 같은 이름이나, 한글 이름과 영문 이름이 섞인 목록(한국어 화면의 첫 화면은 한글 이름을 먼저 둔다)에서는 순서가 다르고, 장치가 `limit` 대보다 많으면 들어가는 장치도 다를 수 있다. 이름은 호스트가 알려 준 이름과 같은 규칙으로 다듬고(5절 `text`), 40자를 넘으면 39자와 「…」로 줄인다. 다듬고 남는 글자가 없으면 주소(`hostLabel`)를 쓰고, 주소도 40자를 넘으면 같게 줄인다.
- **언제 다시 만드는가.** 셸이 끝난 탐색의 결과를 보관할 때마다 `on_report_stored` 를 부른다. 탐색이 끝났을 때와, 도는 탐색이 없을 때의 이름 바꾸기·삭제·추가가 여기에 든다. 탐색이 도는 중의 결과로는 만들지 않는다(아직 확인하지 못한 장치가 `probing` 으로 섞여 있어 목록이 10초마다 비었다 찬다). Android 에서는 같은 자리에서 목록 하나(10대)를 만들어 위젯에 넘기고, 그 앞의 4대를 앱 바로 가기로 올린다. Android 의 위젯은 앱이 떠 있지 않을 때도 같은 함수(`quick_entries`)로 목록을 새로 만든다(8절의 「앱 없이 다시 확인하기」).
- **열기.** `open_from_outside` 는 첫 화면의 「연결」과 같은 함수로 연다(`commands::open_device`, 7절의 「연결하는 차례」). 그 장치의 창이 이미 있으면 앞으로 가져오고, 없으면 호스트가 답하는지 확인한 뒤에 새 창을 만든다. 새 창은 숨긴 채로 시작하고, 그 페이지가 보고하면 설정(`viewerWindow`)대로 화면에 나온다. 확인하느라 몇 초 걸릴 수 있고, 창이 나올 때까지 화면에는 아무것도 뜨지 않는다. 목록 창은 만들지도 앞으로 가져오지도 않는다.
- **믿지 않는 입력.** `id` 는 메뉴 항목, 실행 인자, 바로 가기 인텐트에서 온다. 첫 화면의 명령과 같은 해석기(`HostAddress::parse_origin`)로 읽으므로 경로나 쿼리가 붙은 주소(접속 코드가 든 `/t/<코드>`, `token=` 포함)는 거절한다. 그다음 저장된 호스트이거나 탐색 결과에 있는 장치(6절의 「아는 장치」)인지 보고, 처음 연결할 때 확인이 필요한 장치(13절)는 열지 않는다. 저장된 장치는 확인이 끝난 것으로 본다. 접속 코드를 바깥에서 받는 길은 없다. 거절은 모두 `notFound` 다.
- **열지 못했을 때.** 요청이 거절됐을 때와 장치에 닿지 못했을 때다(`Opened::Failed`).
  - **데스크톱.** 기록(로그)에 까닭의 종류만 남기고(장치의 이름과 주소는 남기지 않는다) 목록 창을 보인다. 닿지 못한 까닭은 실패 기록에 남아 있고, 목록 창이 뜨면서 `list_viewers` 로 읽어 알림으로 보인다(7절의 「연결하지 못했을 때의 알림」). 창 없이 고른 연결이라 그것을 보여 줄 곳이 목록 창뿐이다. 확인은 통과했는데 호스트의 페이지가 뜨지 못한 경우에는 `open_from_outside` 가 이미 `Started` 로 답한 뒤다. 그때는 숨긴 창을 없애는 쪽이 목록 창을 챙긴다(7절의 「숨긴 채로 만들고, 첫 보고에 보인다」).
  - **Android, 목록 화면이 떠 있을 때.** 그 화면에 같은 알림이 뜬다. 앱을 막 켠 참이면 목록 화면이 다 뜬 뒤에 열므로(8절) 그때도 같다.
  - **Android, 다른 장치의 원격 화면을 보는 중일 때.** 그 화면을 떠나기 전에 고른 장치가 답하는지부터 확인한다(core 의 `preflight` 를 바로 부른다). 답하지 않으면 보던 화면을 그대로 두고 토스트 하나(「<이름>에 연결하지 못했습니다」 / `Could not connect to <name>`)만 띄운다(6절의 `notifyOpenFailed`). 닿지 못하는 장치를 열겠다고 떠나면 사용자는 알림을 읽으려고 잘 되던 원격 화면을 잃는다. 실패 기록은 남기지 않는다. 목록 화면이 떠 있지 않아 알릴 자리가 없고, 나중에 돌아왔을 때 지난 일의 알림이 보이면 안 된다. 답하면 전처럼 목록 화면으로 돌아간 다음에 연다(8절). 그때 길목이 한 번 더 확인한다.
  - 모르는 장치처럼 받지 않는 요청은 Android 에서 기록(logcat)에만 남고 지금 화면은 그대로다.

### 창을 모두 닫았을 때

Tauri 는 마지막 창이 없어지면 나가기를 묻고(`RunEvent::ExitRequested`), 막지 않으면 끝낸다. 셸은 그 요청의 까닭을 보고 정한다(tauri 2.13.1, tauri-runtime-wry 2.14 의 코드를 읽었다).

| 일어난 일 | `ExitRequested` 의 `code` | 셸이 하는 일 |
| --- | --- | --- |
| 마지막 창이 닫혔다 | `None` | 창 없이 돌아올 길이 있으면 막는다. 없으면 그대로 끝난다 |
| 코드가 `AppHandle::exit` 을 불렀다(트레이 메뉴의 「종료」) | `Some(코드)` | 막지 않는다 |
| macOS 의 ⌘Q, 앱 메뉴와 Dock 메뉴의 「종료」 | 요청이 오지 않는다(AppKit 의 `terminate:` 로 바로 끝난다) | — |

「돌아올 길」은 macOS 에서는 Dock 아이콘이고(늘 있다), Windows 에서는 트레이 아이콘이다. 트레이 아이콘을 만들지 못한 Windows 와, 둘 다 없는 Linux 에서는 전처럼 마지막 창과 함께 끝난다. 보이지 않는 채로 남아 끝낼 방법이 없는 앱이 되지 않게 하려는 것이다.

- **macOS.** 앱은 Dock 에 남는다. 창이 하나도 없을 때 Dock 아이콘을 누르면 목록 창이 다시 열린다(창이 있을 때는 아래 「앱으로 돌아올 때 보이는 창」). 끝내려면 ⌘Q, 앱 메뉴의 「종료」, Dock 메뉴의 「종료」를 쓴다. 메뉴 막대 아이콘은 두지 않는다.
- **Windows.** 앱은 알림 영역(트레이) 아이콘으로 남는다. 왼쪽 단추로 누르면 목록 창이 열리고, 오른쪽 단추로 누르면 메뉴가 뜬다. 끝내려면 그 메뉴의 「종료」를 쓴다. 앱을 다시 실행해도 목록 창이 열린다(3절).
- **목록 창으로 돌아오기(`desktop_menu::open_launcher`).** 다시 실행됐을 때(macOS 제외)와 트레이나 Dock 메뉴에서 목록 창을 열 때는, 창을 그 알림의 처리기 안에서 만들지 않고 비동기 작업에서 만든다. Windows 에서 그 처리기들은 주 스레드의 메시지 처리 안에서 불린다. 단일 실행 플러그인의 알림은 새로 실행된 프로세스가 `SendMessage` 로 보낸 `WM_COPYDATA` 를 받는 중이고, 보낸 쪽은 답을 기다리며 멈춰 있다. tauri 는 Windows 에서 그런 자리에서 WebView 창을 만들면 멈출 수 있다고 적고 있다(`WebviewWindowBuilder` 의 「Known issues」). Viewer 창을 다른 스레드에서 만드는 것과 같은 까닭이다. macOS 의 Dock 아이콘 누르기(`RunEvent::Reopen`)는 전처럼 그 자리에서 연다.

### 앱으로 돌아올 때 보이는 창 (`desktop_menu/reopen.rs`, `dock.rs`)

macOS 에서 Dock 아이콘을 누르거나 Finder, Spotlight, Launchpad, `open -a` 로 떠 있는 앱을 다시 열면 `RunEvent::Reopen` 이 온다. 전에는 늘 목록 창을 띄웠다. 그래서 장치에 연결하고 목록 창을 닫은 사람이 다른 앱을 쓰다 돌아오면 원격 화면이 아니라 목록 창이 새로 떴다. 지금은 위에서부터 처음 맞는 줄대로 한다.

| 있는 창 | 하는 일 |
| --- | --- |
| 화면에 나와 있는 창이 하나라도 있다(목록 창, Viewer 창) | 여느 Mac 앱과 같다. macOS 가 나와 있는 창을 모두 앞으로 가져오고 마지막에 쓴 창에 포커스를 준다. 셸은 창을 건드리지 않는다. 최소화한 창은 그대로 둔다 |
| 나와 있는 창은 없고 최소화한 Viewer 창이 있다 | 그 가운데 마지막에 쓴 창을 되돌려 앞으로 가져온다. 목록 창은 최소화돼 있어도 건드리지 않는다 |
| 그 밖(창이 없다, 목록 창만 최소화돼 있다) | 목록 창을 연다. 최소화돼 있으면 되돌린다 |

- **숨어 있는 Viewer 창**(페이지가 아직 보고하지 않은 창, 7절)은 없는 것으로 친다. 아직 보일 것이 없기 때문이다. 그것밖에 없으면 목록 창이 떠서 그 장치의 줄이 여는 중이라고 알리고, 페이지가 보고하면 그 창이 스스로 앞에 나온다.
- **마지막에 쓴 창.** 목록 창과 Viewer 창이 포커스를 받을 때마다 그 이름을 맨 앞에 적는다(`UseOrder`, `RunEvent::WindowEvent`). 창이 없어지면 지운다. 디스크에는 쓰지 않는다.
- **`has_visible_windows`.** `Reopen` 에 실려 오는 이 값은 최소화한 창만 있을 때도 참이었다(macOS 27 에서 쟀다). 그래서 이 값으로 고르지 않고, 고른 창을 macOS 가 앞으로 가져오는지 보는 데만 쓴다.
- **다시 실행됐을 때(단일 실행 플러그인).** macOS 에서는 `open -n` 이나 실행 파일을 직접 실행한 때다. 같은 규칙으로 고르고, 그때는 macOS 가 떠 있는 쪽을 앞으로 가져오지 않으므로 고른 창을 셸이 앞으로 가져온다. Windows 와 Linux 에서는 전처럼 목록 창을 연다. 원격 화면 창은 저마다 작업 표시줄 단추가 있어 그것으로 돌아가고, 시작 메뉴 등에서 앱을 또 켜는 것은 다른 장치를 고르려는 것으로 본다. 트레이 아이콘을 누를 때와도 같다.
- **목록 창으로 가는 길.** 원격 화면 창만 떠 있을 때는 Dock 메뉴의 「TailPilot 열기」 / `Open TailPilot` 이다. 앱 메뉴(tauri 의 기본 메뉴)에는 목록 창을 여는 항목이 없다.

### macOS: Dock 메뉴 (`desktop_menu/dock.rs`)

- AppKit 은 Dock 아이콘의 메뉴를 열 때마다 앱 대리자에게 `applicationDockMenu:` 로 메뉴를 묻는다. tao 0.38 의 대리자에는 이 메서드가 없고 tauri 2.13 과 muda 0.22 도 Dock 메뉴를 내주지 않는다. 그래서 앱을 켤 때 떠 있는 대리자의 클래스에 그 메서드 하나를 Objective-C 런타임으로 더한다. 대리자를 바꿔 끼우지는 않는다. 대리자가 이미 그 메서드를 가지고 있으면(tao 가 스스로 내주게 되면) 아무것도 더하지 않고 기록만 남긴다.
- 첫 줄은 목록 창을 여는 「TailPilot 열기」 / `Open TailPilot` 이고, 구분선 아래에 장치가 온다. 글과 자리는 Windows 의 트레이 메뉴와 같다. 원격 화면 창이 떠 있어도 목록 창을 연다. 열린 창이 있으면 macOS 가 그 목록을 이 메뉴 위에 붙인다.
- 메뉴는 물을 때마다 지금의 바로 연결 목록으로 새로 만든다. 장치마다 한 줄이고 글은 장치 이름이다. 목록이 비었으면 누를 수 없는 줄 하나(「연결할 수 있는 장치가 없습니다」 / `No devices to connect to`)를 둔다. 그 위의 창 목록과 그 아래의 「옵션」, 「종료」 같은 줄은 macOS 가 붙인다.
- 장치를 누르면 `open_from_outside` 로 연다.

### Windows: 트레이 아이콘 (`desktop_menu/tray.rs`)

- tauri 의 `tray-icon` 기능을 Windows 에서만 켠다. 아이콘은 앱 아이콘이고 풍선 도움말은 `TailPilot` 이다.
- 메뉴: 「TailPilot 열기」 / `Open TailPilot`, 「전체 화면 끝내기」 / `Exit full screen`, 구분선, 바로 연결할 장치들(없으면 누를 수 없는 「연결할 수 있는 장치가 없습니다」 / `No devices to connect to`), 구분선, 「종료」 / `Quit`.
- 「전체 화면 끝내기」는 전체 화면인 Viewer 창을 모두 평소 창으로 되돌린다(7절의 「전체 화면에서 나오기」). 셸의 기록이 아니라 창이 알려 주는 상태를 보고 되돌린다. 전체 화면인 창이 없으면 아무 일도 하지 않는다. 메뉴는 바로 연결 목록이 바뀔 때만 다시 만들므로 창의 상태에 따라 넣고 빼지 않고 늘 둔다. 장치 이름에 든 `&` 는 겹쳐 적어 그대로 보이게 한다(Windows 메뉴는 `&` 뒤의 글자를 단축 글자로 읽는다).
- 목록이 바뀌면 메뉴를 새로 만들어 단다.

### Windows: 점프 목록과 실행 인자 (`desktop_menu/jump_list.rs`, `launch_args.rs`)

- 작업 표시줄 단추를 오른쪽 단추로 누르면 뜨는 점프 목록의 「작업」에 바로 연결할 장치를 넣는다(`ICustomDestinationList::AddUserTasks`). 작업 하나는 이 앱의 실행 파일을 `--connect <장치 id>` 로 여는 바로 가기다. 제목은 장치 이름, 설명은 「<이름>에 연결」 / `Connect to <name>` 이다. 넣을 장치가 없으면 목록을 지운다.
- **실행 인자.** `--connect <장치 id>`. 처음 나오는 `--connect` 바로 뒤의 칸이 id 다. 그 칸이 없거나, 비었거나, `--` 로 시작하면 요청이 아니다. 인자는 따옴표 없이 쓴다. 그래서 장치 id 에 나오는 글자(영문자, 숫자, `:/.-_[]%`)가 아닌 것이 든 id 의 장치는 점프 목록에 넣지 않는다.
- **앱이 떠 있을 때.** 단일 실행 플러그인이 새로 실행된 쪽의 인자를 떠 있는 쪽으로 넘긴다. 떠 있는 쪽은 `--connect` 가 있으면 그 장치를 열고, 없으면 전처럼 목록 창을 앞으로 가져온다(macOS 에서는 쓰던 창으로 돌아간다. 위 「앱으로 돌아올 때 보이는 창」).
- **앱이 꺼져 있을 때.** `--connect` 로 켜지면 목록 창을 만들지 않는다. 저장된 장치는 바로 연다. 저장되지 않은 장치는 아직 아는 장치가 아니므로 탐색을 한 번 돌린 뒤에 다시 본다. 그래도 모르는 장치이거나 id 의 모양이 아니면 목록 창을 연다. 장치에 닿지 못했을 때도 목록 창을 연다(위 「열지 못했을 때」).
- **유니코드가 아닌 인자.** 켤 때도 다시 실행됐을 때도 대체 문자(U+FFFD)로 바꿔 읽는다(`launch_args::connect_request_os`, 단일 실행 플러그인의 변환과 같다). `std::env::args` 는 그런 인자에서 패닉하므로 쓰지 않는다. 대체 문자가 든 id 는 장치 id 의 모양이 아니라서 거절되고 목록 창이 열린다.
- 이 인자는 macOS 에서도 같은 뜻으로 읽는다. 점프 목록이 쓰는 것은 Windows 뿐이다. macOS 에서 이미 떠 있는 앱에 `open -a` 로 인자를 주면 OS 가 새 프로세스를 띄우지 않고 인자도 넘기지 않는다(Dock 아이콘을 누른 것과 같다). 떠 있는 앱에 인자를 주려면 `open -n -a` 로 새로 실행하거나 실행 파일을 직접 실행해야 한다.
- 점프 목록을 쓰는 일은 따로 만든 스레드에서 한다(COM 을 그 스레드에서 열고 닫는다). 실패는 기록만 남기고 앱은 그대로 돈다. 앱 사용자 모델 ID 는 따로 정하지 않는다.
- 이번 실행의 첫 목록은 비어 있어도 한 번은 쓴다. 점프 목록은 앱이 꺼진 뒤에도 남으므로, 앞선 실행이 남긴 항목을 지금 아는 것으로 맞추려는 것이다.

### 메뉴의 언어

메뉴의 글은 셸이 만든다. 첫 화면과 같은 규칙으로, OS 의 화면 언어가 한국어면 한국어로, 아니면 영어로 적는다. macOS 는 사용자가 고른 언어 목록의 첫째(`NSLocale.preferredLanguages`)를 보고, Windows 는 표시 언어(`GetUserDefaultUILanguage`)의 주 언어를 본다. 메뉴를 만들 때마다 읽는다.

### 창이 쉬는 동안의 탐색 (`src-tauri/src/background.rs`)

첫 화면은 창이 보이는 동안에만 탐색을 돌린다(6절). 목록 창을 닫았거나 최소화하면 바로 연결 목록이 낡는다. 그래서 목록을 보여 줄 자리가 있는 플랫폼(macOS, Windows)에서는 셸도 탐색을 돌린다.

- 마지막으로 끝난 탐색이 시작된 지 60초가 지났으면 탐색을 하나 돌린다. 첫 화면이 10초마다 돌리는 동안에는 그 조건이 차지 않으므로 겹쳐 돌지 않는다. 끝난 탐색이 아직 없으면 바로 돌린다.
- macOS 에서는 Dock 메뉴를 열 때 마지막으로 끝난 탐색이 15초보다 오래됐으면 하나를 더 돌린다. 메뉴에는 그때까지 알던 목록이 바로 나오고, 새 결과는 다음에 열 때 보인다.
- 첫 화면의 `refresh_devices` 와 같은 함수를 쓴다. 한 번에 하나만 돌고(6절), Tailscale 은 10절의 문지기를 거쳐 읽고, 같은 네트워크 검색은 켰을 때만 한다. 결과는 목록 창이 있으면 그 창에도 전해진다.
- Dock 메뉴를 붙이지 못한 macOS 와 Linux 에서는 돌지 않는다.
- **Windows 에서 Tailscale 트레이 앱이 꺼져 있을 때.** 문지기는 CLI 실행을 60초에 한 번으로 줄인다(10절). 이 탐색도 60초쯤마다 도므로, 창을 모두 닫아 TailPilot 이 트레이에만 남아 있는 동안에도 그 한 번(프로필을 올렸다 내리는 일)이 1분쯤마다 계속 일어난다. 전에는 목록 창이 보이는 동안에만 일어나던 일이다. 실제 PC 에서 그 영향을 본 적은 없다.

### 확인한 것과 확인하지 못한 것

- **macOS(27, 개발 빌드를 다른 식별자로 띄워 확인).** 목록 창을 닫아도 프로세스가 남고 Dock 에 있는 앱으로 남는 것, 창이 없는 60초 뒤에 탐색이 도는 것, Dock 메뉴에 장치가 실제로 나오는 것(System Events 로 메뉴를 열어 읽었다), 낡은 목록으로 메뉴를 물으면 탐색이 도는 것, 메뉴 항목의 동작이 목록 창 없이 Viewer 창만 여는 것, 다시 열기 요청에 목록 창이 돌아오는 것, 모든 창을 닫은 뒤의 `terminate:` 로 프로세스가 끝나는 것, `--connect` 로 켰을 때와 떠 있는 앱에 `--connect` 로 다시 실행했을 때의 동작. 항목 고르기, 다시 열기, `terminate:` 는 AppKit 이 하는 것과 같은 호출을 앱 안에서 해서 확인했다(대리자가 내준 메뉴에서 그 항목의 동작을 실행하고, 대리자에게 다시 열기 메시지를 보내고, `terminate:` 를 불렀다). 실제 Dock 메뉴에서 손으로 고르기, Dock 아이콘 누르기, ⌘Q 키로는 해 보지 않았다.
- **macOS, 앱으로 돌아올 때 보이는 창(27, 다른 식별자의 확인용 빌드와 대역 호스트).** 실제 Dock 의 아이콘을 System Events 로 눌렀다. 다른 앱을 앞에 둔 채로, 목록 창을 닫고 Viewer 창만 남겼을 때, 그 창을 최소화했을 때, 두 창이 다 떠 있고 마지막에 쓴 것이 Viewer 일 때와 목록일 때, Viewer 창이 둘일 때(나와 있을 때와 최소화했을 때), 앱을 가렸을 때, 창이 하나도 없을 때, 목록 창만 최소화했을 때, 숨어 있는 Viewer 창만 있을 때를 보았고 모두 위 표대로였다. Dock 메뉴의 「TailPilot 열기」를 눌러 목록 창이 Viewer 창 앞에 뜨는 것, `open -a` 로 다시 연 것, 실행 파일을 직접 다시 실행한 것도 보았다. 전체 화면인 Viewer 창(다른 Space)만 남겼을 때는 `open` 으로 다시 열어 그 창으로 돌아오는 것을 보았다. Finder, Spotlight, Launchpad 에서 손으로 열기는 해 보지 않았다.
- **Windows.** 실행해 본 것이 없다. 트레이 코드는 macOS 에서 같은 tauri API 로 컴파일하고 돌려 보았다(메뉴의 줄, 「TailPilot 열기」·장치·「종료」 처리기, 「종료」로 프로세스가 끝나는 것). 그 뒤 목록 창을 여는 두 자리를 `open_launcher` 로 바꿨고, 바꾼 파일은 macOS 에서 형식 검사와 clippy 만 다시 했다(돌려 보지는 않았다). Windows 의 트레이 아이콘이 실제로 보이고 눌리는지는 모른다. 점프 목록 코드(`jump_list.rs`)와 화면 언어를 읽는 Windows 쪽 코드는 Windows 에서 컴파일한 적이 없다. 대신 macOS 에서 `windows` 0.62.2 와 그것이 쓰는 크레이트의 사본에서 「Windows 에서만」 조건을 걷어 내고, `Cargo.toml` 에 적은 것과 같은 기능 목록으로 형식 검사와 clippy 를 통과시켰다(링크와 실행은 하지 않았다). 그래서 형식은 맞지만 동작은 모른다. 설치 프로그램이 만든 바로 가기로 켠 앱의 작업 표시줄 단추에 목록이 붙는지, 제목이 보이는지, 화면 언어 판단이 첫 화면과 같은지, 다시 실행하거나 트레이에서 목록 창을 열 때 창이 앞으로 나오는지도 모른다.
- **Windows, v0.1.0 을 실제 PC 에서 쓴 뒤.** 사용자가 Windows 11 에 설치해 장치 목록이 뜨는 것까지 보았다. 그 뒤에 더한 트레이의 「전체 화면 끝내기」는 실행해 본 적이 없다. `tray.rs` 는 고친 그대로 macOS 에서 같은 tauri API 로 형식 검사와 clippy 를 통과시켰고, 그 항목이 부르는 함수(`viewer::leave_fullscreen_everywhere`)는 「Windows 에서만」 조건을 걷어 낸 사본으로 형식 검사만 했다.
- **연결하지 못했을 때(모든 플랫폼).** 바로 연결로 고른 장치에 닿지 못했을 때 목록 창이 뜨고 알림이 보이는 것, Android 에서 보던 화면을 떠나지 않고 토스트가 뜨는 것은 메뉴나 타일에서 시작해 돌려 보지 않았다. 목록 창을 닫아 둔 채로 연 것이 실패하면 목록 창이 알림과 함께 뜨는 것은 Mac 의 실제 창에서 보았다(7절의 「확인한 것(연결)」). 판단(어느 결과에 목록 창을 여는가, 보던 화면을 떠나도 되는가, 목록 화면이 뜬 뒤에 다시 여는가)은 단위 테스트로 덮었고, 창과 WebView 를 움직이는 쪽은 컴파일하고 읽기만 했다(7절의 「확인한 것(연결)」). 위 macOS 의 확인은 연결 전 확인과 숨긴 창을 넣기 전의 빌드에서 한 것이다. 그때는 메뉴에서 고른 장치의 창이 만들자마자 보였고, 지금 그 길이 어떻게 보이는지는 다시 확인하지 않았다.
