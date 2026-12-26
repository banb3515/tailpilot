# 원본 계약

TailPilot 은 [TailRemote](https://github.com/LewisOrton/tailremote)(이하 원본)를 고치지 않고 감싼다. 그래서 원본에 기대는 부분이 작고, 그 전부를 이 폴더에 적어 둔다. 설계 배경은 [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) 4절과 9절, 이 기기의 호스트는 11절에 있다.

| 파일 | 역할 |
| --- | --- |
| `upstream/contract.json` | 계약 항목, 검증한 원본 태그(`testedTag`), 항목마다 원본 소스의 어디를 보면 되는지(`where`) |
| `upstream/CONTRACT.md` | 이 문서. 항목이 무엇에 쓰이고, 깨지면 무엇을 해야 하는지 |
| `scripts/check-upstream-contract.mjs` | 계약 항목이 원본 소스에 아직 있는지 검사한다 |
| `crates/tailpilot-core/src/contract.rs` | 계약 값을 쓰는 우리 쪽 상수(주소, 경로, 토큰, mDNS, 이 기기의 호스트) |
| `shim/viewer-shim.js` | 계약 값을 쓰는 우리 쪽 스크립트(Viewer 페이지의 DOM id 와 브라우저 API) |
| `shim/key-remap.js` | 계약 값을 쓰는 또 하나의 스크립트(Windows 에서 Mac 의 입력 소스를 바꾸는 키). 본체와 따로 붙으므로 값을 따로 가진다 |
| `shim/file-transfer.js` | 계약 값을 쓰는 세 번째 스크립트(데스크톱에서 보내는 파일의 이름과 안내). 올리기 요청의 주소와 헤더 이름은 이 파일과 다음 파일만 가진다 |
| `shim/folder-paste.js` | 계약 값을 쓰는 네 번째 스크립트(데스크톱에서 붙여 넣은 폴더). 끌어 놓은 폴더를 원본이 올리는 방법을 그대로 따른다 |

원본의 값이 바뀌었을 때 고칠 곳은 `contract.rs`, `shim/viewer-shim.js`, `shim/key-remap.js`, `shim/file-transfer.js`, `shim/folder-paste.js` 다섯 파일로 한정한다. 값이 아니라 파일 형식이나 동작이 바뀐 경우만 예외다. 지금은 둘이다. 호스트의 `Info.plist` 형식을 읽는 `crates/tailpilot-core/src/local_host/plist.rs` 와, Viewer 가 끌어 놓은 파일을 DOM 이벤트로 받는다는 데 기대어 창의 끌어 놓기 처리기를 끄는 `src-tauri/src/viewer/desktop.rs` 다.

## 검사 돌리기

```sh
git clone --depth 1 --branch v2.5.0 https://github.com/LewisOrton/tailremote.git ../tailremote
node scripts/check-upstream-contract.mjs ../tailremote          # 사람이 읽는 보고서
node scripts/check-upstream-contract.mjs ../tailremote --json   # 기계가 읽는 결과
```

종료 코드는 `0` 모두 통과, `1` 원본이 계약에서 벗어남, `2` 사용법이나 입출력 오류다. `--json` 을 주면 종료 코드 `2` 일 때도 표준 출력은 JSON 이다(`{"ok": false, "error": {"kind": "usage" 또는 "input", "message": "…"}}`, 검사 결과와 달리 `items` 가 없다). 스크립트는 원본 파일을 읽기만 하고, 원본의 코드를 실행하지 않는다.

같은 검사가 세 군데에서 돈다.

- `.github/workflows/ci.yml`: push 와 PR 마다 `testedTag` 의 원본으로 검사한다. `contract.json` 을 잘못 고치면 여기서 걸린다.
- `.github/workflows/upstream-watch.yml`: 매일 원본의 새 정식 릴리스 태그를 찾는다. `testedTag` 보다 새 태그가 있으면 그 태그로 검사하고 결과를 「원본 <태그> 계약 검사: 통과」 또는 「…: 실패」 이슈로 남긴다. 같은 제목의 이슈가 이미 있으면(닫힌 것 포함) 다시 만들지 않으므로, 이슈를 닫아 두면 그 태그로는 더 알리지 않는다. 시험판(`v1.2.3-rc1`)처럼 `v1.2.3` 꼴이 아닌 태그는 보지 않는다.
- `pnpm test`: `contract.json` 의 형식과 값, 이 문서와의 일치를 검사한다(원본 소스는 필요 없다).

## 항목

값의 원본은 `contract.json` 이다. 아래 표는 그 값이 TailPilot 에서 무엇에 쓰이는지와, 원본에서 사라지면 무엇이 안 되는지를 적는다. 「쓰는 곳」의 core 는 `crates/tailpilot-core/src/contract.rs`, shim 은 `shim/viewer-shim.js`, 키 는 `shim/key-remap.js`, 파일 은 `shim/file-transfer.js`, 폴더 는 `shim/folder-paste.js`, plist 는 `crates/tailpilot-core/src/local_host/plist.rs`, 창 은 `src-tauri/src/viewer/desktop.rs` 다.

### 주소와 포트

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `ports.tailnetHttps` | `7443` | core | Tailscale 모드 장치를 찾지 못하고 열지 못한다 |
| `ports.directHttpDefault` | `7444` | core | IP 만 입력한 LAN 모드 주소가 틀린 포트로 간다 |
| `addresses.tailnet` | `https://<MagicDNS 전체 이름>:7443` | core | 탐색 후보 주소와 주소 입력 해석이 틀린다 |
| `addresses.direct` | `http://<IP>:<포트>` | core | LAN 모드 주소 해석이 틀린다(평문 HTTP 전제가 바뀐다) |

### 호스트 API

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `apiPaths.device` | `/api/device` | core | 프로브가 실패해 모든 장치가 목록에서 빠진다 |
| `apiPaths.status` | `/api/status` | core, 키 | 장치 상세(모니터, 버전)를 못 읽는다. Windows 에서는 호스트가 Mac 인지 알 수 없어 Caps Lock 으로 Mac 의 한/영을 바꾸지 못한다 |
| `apiPaths.peers` | `/api/peers` | core | Android 에서 다른 장치를 못 찾는다(데스크톱은 Tailscale CLI 로 찾는다) |
| `apiPaths.pairingPrefix` | `/t/` | core | LAN 모드 토큰 링크로 인증하지 못한다 |
| `deviceServiceId` | `tailremote` | core | 호스트를 TailRemote 가 아니라고 판단한다 |
| `responses.deviceFields` | `service`, `name`, `deviceType`, `viewing` | core | 장치 이름, 종류, 「보는 중」 표시가 빈다 |
| `responses.deviceTypeValues` | `laptop`, `desktop` | core | 장치 아이콘이 틀린다 |
| `responses.status.platform` | `macos`, `windows`, `linux` | core, 키 | 장치의 OS 표시가 빈다. `macos` 라는 이름이 바뀌면 Caps Lock 으로 Mac 의 한/영을 바꾸지 못한다(키는 예전처럼 그대로 간다) |
| `responses.status.displays` | `displays` | core | 모니터를 골라 열 수 없다 |
| `responses.status.version` | `update.current` | core | 호스트 버전을 못 보여 준다 |
| `responses.status.connections` | `connections` | core | 현재 연결 수를 못 보여 준다 |
| `responses.status.sameDevice` | `sameDevice` | core | 자기 자신인 호스트를 구분하지 못한다 |
| `responses.status.screenRecording` | `screenRecording` | core | 이 기기의 호스트에 화면 기록 권한이 없다는 것을 알리지 못한다 |
| `responses.status.accessibility` | `accessibility` | core | 이 기기의 호스트에 손쉬운 사용 권한이 없다는 것을 알리지 못한다 |
| `responses.status.networkError` | `networkError` | core | 이 기기의 호스트가 알린 Tailscale 문제를 보여 주지 못한다 |
| `responses.displayFields` | `id`, `name`, `width`, `height`, `refreshRate`, `primary`, `isVirtual` | core | 모니터 목록의 일부 정보가 빈다. `id` 가 바뀌면 모니터를 지정해 열 수 없다 |
| `responses.peerRowFields` | `id`, `name`, `dns`, `os`, `url`, `deviceType`, `available`, `viewing` | core | `/api/peers` 로 얻은 장치의 주소나 상태가 틀린다 |

### LAN / VPN 모드 인증

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `directAuth.cookieNames` | macOS·Windows `tr_direct`, Linux `tr_auth` | core | 인증을 쿠키에 맡긴다는 전제를 다시 봐야 한다(이름만 바뀌면 영향 없다) |
| `directAuth.cookieMaxAgeSeconds` | `31536000` (1년) | core | 쿠키가 일찍 사라져 토큰을 자주 다시 넣어야 한다 |
| `directAuth.pairingRedirect` | `/` | core | `/t/<토큰>` 으로 연 Viewer 창이 Viewer 가 아닌 곳에서 멈춘다 |
| `directAuth.tokenAlphabet` | `0123456789ABCDEFGHJKMNPQRSTVWXYZ` | core | 올바른 토큰을 잘못됐다고 거절한다 |
| `directAuth.tokenLength` | `6` | core | 위와 같다 |
| `directAuth.unauthorized` | `401` + `authRequired` | core | 페어링이 필요한 호스트를 「TailRemote 아님」으로 본다 |
| `directAuth.qrUrlForm` | `HTTP://<IP>:<PORT>/T/<TOKEN>` | core | QR 로 읽은 주소를 해석하지 못한다 |
| `directAuth.tokenQueryKey` | `token` | core | `/?token=` 형태의 옛 공유 링크에서 토큰을 못 뽑는다 |

### mDNS

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `mdns.serviceType` | `_tailremote._tcp.local.` | core | 같은 LAN 의 호스트를 자동으로 못 찾는다(직접 추가는 된다) |
| `mdns.txtKeys` | `name`, `os`, `url`, `scheme`, `host`, `port` | core | 찾은 호스트의 주소를 만들지 못한다 |

### 이 기기의 호스트 프로그램

다른 장치의 호스트가 아니라, TailPilot 과 같은 기기에 설치된 호스트 프로그램을 찾고 켜는 데 쓰는 값이다(`docs/ARCHITECTURE.md` 11절). 호스트를 찾고 켜는 것은 macOS 와 Windows 에서만 하므로 이 묶음은 두 호스트의 소스만 본다. Linux 호스트는 이 기기 안의 포트가 7442 로 다르고, 계약에 넣지 않았다.

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `localHost.loopbackHost` | `127.0.0.1` | core | 떠 있는 호스트를 꺼져 있다고 본다 |
| `localHost.loopbackPort` | `17581` | core | 위와 같다. 「시작」을 눌러도 켜진 것을 알아채지 못한다 |
| `localHost.macos.bundleId` | `com.reddawn.tailremote` | core | macOS 에서 설치된 호스트를 「설치 안 됨」으로 보고, 호스트 창을 열지 못한다 |
| `localHost.macos.bundleName` | `TailRemote.app` (`/Applications`, 다음으로 `~/Applications`) | core | macOS 에서 설치된 호스트를 찾지 못한다 |
| `localHost.macos.executable` | `Contents/MacOS/TailRemote` | core | macOS 에서 호스트를 「설치 안 됨」으로 보고 켜지 못한다 |
| `localHost.macos.infoPlist` | `Contents/Info.plist`, XML 형식, 키 `CFBundleIdentifier`·`CFBundleShortVersionString` | core, plist | 번들 id 를 읽지 못해 「설치 안 됨」으로 본다. 버전 키만 바뀌면 버전 표시만 빈다 |
| `localHost.macos.sessionAssertion` | 세션이 하나라도 있는 동안 쥐는 전원 확인의 이름 `Active TailRemote remote desktop session` | core | 이 Mac 이 조종받는 것을 알지 못해, 「이전 입력 소스 선택」이 꺼진 Mac 에서 Control+Space 로 한/영이 바뀌지 않는다. 놓지 않게 바뀌면 조종이 끝난 뒤에도 그 키를 쥐고 있다 |
| `localHost.windows.installPath` | `%ProgramFiles%\TailRemote\TailRemote.exe` | core | Windows 에서 기본 자리의 호스트를 찾지 못한다(레지스트리로는 찾는다) |
| `localHost.windows.registry` | `Software\TailRemote` 의 `InstallLocation`, `Version` | core | 다른 폴더에 설치한 호스트를 찾지 못하고, 설치된 버전을 못 보여 준다 |
| `localHost.windows.serviceName` | `TailRemote` | core | 관리자 승인 창이 뜰 수 있다는 것을 미리 알리지 못하고, 승인을 기다리는 시간이 짧게 잡힌다 |
| `localHost.windows.adminApprovalCancelled` | `Administrator approval was cancelled` | core | 승인을 취소했을 때의 안내가 화면 언어가 아니라 영어 원문으로 나온다 |
| `localHost.cli.start` | `start` | core | 호스트를 켜지 못한다. 모르는 인자를 받은 실행 파일은 호스트 앱 창을 띄울 수 있다 |
| `localHost.cli.errorPrefix` | `Error:` (표준 오류) | core | 켜지 못한 이유를 보여 주지 못한다 |
| `localHost.downloadUrl` | `https://github.com/LewisOrton/tailremote/releases/latest` | core | 설치 안내가 없는 페이지로 간다 |

이 묶음이 깨져도 다른 장치를 찾고 여는 기능은 그대로다. 첫 화면의 「이 기기의 TailRemote」 상태와 「시작」만 영향을 받는다. `localHost.macos.sessionAssertion` 은 다르다. 이것이 깨지면 이 Mac 이 조종받을 때의 한/영 전환이 듣지 않는다.

### Viewer 페이지

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `viewer.paths.root` | `/` | core | Viewer 창이 빈 화면이나 오류를 연다 |
| `viewer.paths.display` | `/display/<displayId>` | core, shim | 모니터를 지정해 열 수 없고, 새 창 요청을 Viewer 창으로 못 잇는다 |
| `viewer.contentType` | `text/html` (호스트는 `text/html; charset=utf-8` 로 보낸다) | shim | Viewer 가 열리지 않는다. shim 은 HTML 문서에서만 돌고, 셸은 shim 이 없는 문서를 Viewer 가 아닌 것으로 보고 그 열기를 「화면을 불러오지 못함」으로 끝낸다 |
| `viewer.titleSuffix` | ` · TailRemote` | shim | 창 제목이 호스트 이름을 따르지 않는다 |
| `viewer.domIds.stage` | `stage` | shim | 키 주입(네이티브 단축키 전달)이 꺼진다 |
| `viewer.domIds.connection` | `connection` | shim | 연결 상태(연결 중, 실패)를 보고하지 못한다 |
| `viewer.domIds.authForm` | `authForm` | shim | 「인증 필요」 상태를 보고하지 못한다 |
| `viewer.domIds.softKeyboard` | `softKeyboard` | shim | WebKit 에서 붙여 넣은 글자가 두 번 들어갈 수 있다 |
| `viewer.domIds.screen` | `screen` | shim | 「연결됨」 판단이 덜 정확해진다 |
| `viewer.clientIdStorageKey` | `tailremote.clientId` | core | 우리 창끼리 서로 세션을 끊을 수 있다(창들이 저장소를 같이 쓰는 이유) |
| `viewer.pageApis.statusOverlay` | `#connection` 숨김·`failed`, `#authForm` 숨김 | shim | 상태 보고가 틀린다 |
| `viewer.pageApis.peerConnection` | `RTCPeerConnection` | shim | 코덱, 해상도, fps 를 못 읽는다 |
| `viewer.pageApis.clipboard` | `navigator.clipboard.readText` / `writeText` | shim | 클립보드가 네이티브로 이어지지 않는다 |
| `viewer.pageApis.fullscreen` | `requestFullscreen` 등 | shim | 전체 화면 버튼이 창 전체 화면으로 이어지지 않는다 |
| `viewer.pageApis.createOffer` | `RTCPeerConnection.createOffer` | shim | WebKit 에서 영상이 멈출 수 있다 |
| `viewer.pageApis.softKeyboardSelection` | `#softKeyboard.setSelectionRange` | shim | `viewer.domIds.softKeyboard` 와 같다 |
| `viewer.pageApis.hevcDecodingInfo` | `mediaCapabilities.decodingInfo` | shim | HEVC 보정이 듣지 않는다(H.264 로 연결된다) |
| `viewer.pageApis.stageKeyEvents` | `keydown`, `keyup`, `event.code`, `isTrusted` 검사 없음 | shim | 주입한 키를 Viewer 가 무시한다 |

### 키 설정과 파일 보내기

Ctrl 과 Cmd 맞바꾸기, Mac 의 입력 소스 전환 키, 파일 붙여넣기와 끌어 놓기(`docs/ARCHITECTURE.md` 7절의 「키 설정」과 「파일 보내기」)가 기대는 것이다. 이 묶음은 값뿐 아니라 Viewer 의 코드 모양(어떤 조건으로 바꾸는지, 언제 읽는지)까지 본다. TailPilot 이 그 일을 스스로 하지 않고 Viewer 가 하는 일에 맞춰 움직이기 때문이다. 그래서 원본이 코드를 다듬기만 해도 실패할 수 있고, 그때는 동작이 같은지 읽어 본 다음 `where` 만 고친다.

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `viewer.keys.swapPreference` | localStorage 의 `tailremote.swapCtrlCmd`. `'1'` 이면 켜짐. 시작할 때 `getItem` 으로 한 번 읽고, 바꿀 때 `setItem` 으로 적는다 | shim, 키 | 설정 「Ctrl 과 Cmd 맞바꾸기」가 듣지 않는다. 읽는 방법이나 횟수가 바뀌면 키 가 Viewer 의 값을 잘못 알아 Mac 에 Command+Space 를 보낼 수 있다 |
| `viewer.keys.swapRule` | 켜 둔 값이고 `canSwapCtrlCmd(호스트의 OS, 터치 Viewer)` 일 때만 바꾼다. Control↔Meta 코드와 수식 비트 2↔8 | 키 | 위와 같다. 조건이 바뀌면 키 가 같은 조건으로 고쳐질 때까지 Mac 에 Command+Space 가 갈 수 있다 |
| `viewer.keys.touchModeClass` | `<body>` 의 `touch-mode` | 키 | 터치 화면이 달린 Windows PC 에서 Mac 에 Command+Space 가 갈 수 있다 |
| `viewer.keys.capsLockBit` | `getModifierState('CapsLock')` → 수식 바이트 16 | 키 | 이 PC 의 Caps Lock 이 켜져 있으면 Mac 에 대문자가 쳐진다 |
| `viewer.keys.macControlSpace` | Mac 호스트의 키 표에 `ControlLeft`, `Space`. 수식 비트 2 가 Control. 이벤트를 HID 단계에 넣는다 | 키 | Caps Lock 을 눌러도 Mac 의 입력 소스가 바뀌지 않는다 |
| `viewer.keys.inputSourceUnhandled` | 원본이 Mac 의 입력 소스를 스스로 바꾸지 않는다 | 키 | (원본이 바꾸기 시작하면) Caps Lock 한 번에 두 번 바뀐다. 키 를 걷어 낸다 |
| `viewer.files.nativePaste` | 이 컴퓨터의 붙여넣기 단축키를 막지 않고 `paste` 이벤트의 `clipboardData.files` 를 올린 뒤 V 를 보낸다 | shim | 복사한 파일과 이미지가 붙여넣기로 넘어가지 않는다(글자는 넘어간다) |
| `viewer.files.upload` | `POST /api/files/upload`(XMLHttpRequest). 이름은 퍼센트로 적은 `X-Filename`·`X-Relative-Path`, 묶음은 `X-Transfer-Id`, 놓을 곳은 `X-Destination` | 파일, 폴더 | macOS 에서 보낸 한글 이름이 Windows 에서 자모로 풀려 보인다. 붙여 넣은 파일의 안내가 뜨지 않는다. 파일은 평소대로 간다. 붙여 넣은 폴더는 가지 않는다 |
| `viewer.files.clipboardCommit` | `POST /api/clipboard`(fetch) 의 JSON 본문 `files`. 자리는 `<X-Transfer-Id>/<이름>` | 파일, 폴더 | 한글 이름의 폴더를 클립보드에 끌어 놓으면 호스트가 찾지 못한다. 「파일을 보냈습니다」가 뜨지 않는다 |
| `viewer.files.pasteUpload` | 붙여넣기는 `X-Destination: clipboard` 이고 `X-Relative-Path` 가 없다. 하나씩 차례로 올린다. 포커스를 잃어 끊기면 말이 없고, 10초 멈추거나 클립보드 요청이 5초 걸리면 오류를 알린다 | 파일 | 끌어 놓은 파일에도 안내가 떠 원본의 진행 표시와 겹치거나, 원본이 오류를 알릴 때 「취소됐습니다」가 같이 뜬다 |
| `viewer.files.folderUpload` | 끌어 놓은 폴더는 안의 파일마다 `X-Relative-Path`(`폴더/하위/파일`)를 붙이고, 빈 폴더는 `X-Entry-Type: directory` 로 본문 없이 올린다. 작은 것부터 한꺼번에 둘. 세 호스트 모두 폴더의 자리를 클립보드에 둔다 | 폴더 | 붙여 넣은 폴더가 오류로 끝나거나 빈 폴더가 빠진다 |
| `viewer.files.pastedFolder` | Viewer 는 `clipboardData.files` 의 File 을 그대로 보낸다. 답에서는 `status` 와 `responseText` 의 `path` 만 읽고, 진행 이벤트의 `loaded` 로 살아 있는지 본다. 이름, 크기, 날짜가 지난번과 같으면 다시 보내지 않는다 | 폴더 | 붙여 넣은 폴더가 크기가 0인 파일로 가거나, 10초 뒤에 끊기거나, 안의 파일을 고친 뒤에도 옛것이 붙는다 |
| `viewer.files.dropHandlers` | `window` 의 `dragenter`·`dragover`·`drop`, 파일일 때만, 연결됐을 때만 | 창 | 창에 끌어 놓은 파일이 넘어가지 않는다 |

`viewer.keys.*` 가운데 「Mac 에 Command+Space 가 갈 수 있다」고 적은 셋은 서둘러 본다. Mac 에서 Command+Space 는 Spotlight 를 연다. 급하면 설정 「Caps Lock 으로 Mac 의 한/영 전환」을 끄면 키 가 붙지 않는다. `viewer.files.nativePaste` 와 `viewer.files.dropHandlers` 는 TailPilot 의 코드가 그 값을 쓰지 않는다. Viewer 가 파일을 그 길로 받는다는 사실에 기댈 뿐이라, 실패하면 README 와 설계 문서의 설명이 여전히 맞는지를 본다. 나머지는 파일 과 폴더 가 그 값을 쓴다. `viewer.files.upload` 와 `viewer.files.clipboardCommit` 은 이름을 똑같이 바꿔야 하므로 언제나 같이 본다.

원본의 나머지(시그널링, 데이터 채널, 입력 프레임의 형식, 패널 UI)는 Viewer 가 알아서 하므로 계약에 넣지 않는다.

## 검사가 실패했을 때

실패한 항목마다 보고서에 「우리 쪽 파일」과, 원본의 어디에서 무엇을 찾지 못했는지가 나온다. 이유는 다음 가운데 하나다.

| 이유 | 뜻 |
| --- | --- |
| 찾지 못했다 | 파일이나 디렉터리는 있는데 그 문자열이 없다 |
| 파일이 없다 / 디렉터리가 없다 | 원본이 파일을 옮겼거나 지웠다 |
| 없어야 하는데 있다 | `absent` 항목. 예: Viewer 에 `isTrusted` 검사가 생겼다 |

아래 순서로 본다.

1. 실패한 문자열을 새 원본에서 찾는다. 보고서에 「다른 파일에는 있다」가 나오면 그 파일부터 본다. 없으면 `git grep` 으로 값만 찾아본다(예: `git grep -n "tr_direct"`).
2. **코드가 옮겨졌을 뿐이고 값은 같다면** `contract.json` 의 그 `where` 만 새 위치에 맞게 고친다. 우리 코드는 고치지 않는다.
3. **값이 바뀌었다면**(포트, 경로, 필드 이름, DOM id 등) 보고서의 「우리 쪽 파일」을 고친다. `contract.rs` 라면 상수를, `shim/viewer-shim.js` 라면 그 기능이 찾는 이름을 고친다. 그런 다음 `contract.json` 의 `value` 와 `where`, 이 문서의 표, `docs/ARCHITECTURE.md` 4절을 같이 고친다.
4. **기능이 사라졌다면** 위 표의 「깨지면」을 보고 정한다. shim 은 찾는 것이 없으면 그 기능만 끄므로 Viewer 는 계속 쓸 수 있다. core 쪽 값(`/api/device`, `service` 값, 포트)이 사라지면 장치 목록이 비므로 먼저 고친다. `localHost` 묶음은 이 기기의 호스트를 찾고 켜는 데만 쓰므로 그다음에 고친다.
5. 옛 호스트도 계속 지원해야 하는지 정한다. 호스트는 저마다 다른 버전일 수 있다. 값이 바뀐 경우 옛 값과 새 값을 둘 다 받게 할 수 있는지 본다(쿠키 이름이 호스트마다 다른 것이 그런 예다).
6. `node scripts/check-upstream-contract.mjs <새 원본>` 이 통과할 때까지 되풀이한 뒤, 아래 「원본이 새 릴리스를 냈을 때」로 간다.

## 원본이 새 릴리스를 냈을 때

감시 워크플로가 「원본 <태그> 계약 검사: 통과」 이슈를 남겼거나, 위 절차로 실패를 고친 뒤에 한다.

1. `upstream/contract.json` 의 `testedTag` 를 새 태그로 올린다.
2. `crates/tailpilot-core/src/contract.rs` 의 `TESTED_UPSTREAM` 을 같은 값으로 올린다(`pnpm test` 가 두 값이 같은지 본다).
3. 새 버전 호스트에 실제로 접속해 본다: 장치 목록, 화면, 키보드와 마우스, 클립보드, 전체 화면, LAN 모드 토큰 인증.
4. 새 버전 호스트를 설치한 macOS 와 Windows 에서 TailPilot 의 첫 화면을 본다: 설치된 버전이 보이는지, 호스트를 끈 뒤 「시작」으로 켜지는지, 권한이 없을 때 안내가 나오는지.
5. 이슈를 닫는다.

## 검사의 한계

- 소스에 문자열이 있는지만 본다. 동작이 같은지는 보지 않으므로 위 3번(실제 접속 확인)을 건너뛰지 않는다.
- 릴리스 호스트는 Viewer 를 하나로 묶고 줄인 `/app.js` 로 내려준다. 검사는 묶기 전 소스(`web/`)를 본다. shim 은 변수 이름이 아니라 DOM id 와 브라우저 API 에 기대므로 묶여도 영향이 없다. `shim/key-remap.js` 도 같다. 실행 중에 보는 것은 `localStorage` 의 `getItem`·`setItem` 호출과 그 키, `<body>` 의 클래스, `getModifierState` 호출, `/api/status` 의 답이고, `viewer.keys.*` 의 `where` 가 변수 이름으로 찾는 것은 그 동작이 어떤 조건에서 일어나는지를 붙잡기 위해서다. `shim/file-transfer.js` 가 실행 중에 보는 것은 요청의 주소, 헤더, JSON 본문과 그 결과뿐이다. `shim/folder-paste.js` 는 `paste` 이벤트의 파일 목록과, 거기에 넣은 대역을 보내는 요청만 본다.
- `viewer.keys.*` 와 `viewer.files.*` 는 `testedTag` 의 소스에서만 확인한다. 쓰는 사람의 호스트는 그보다 새 버전일 수 있다. 새 원본이 「Ctrl / Cmd 바꾸기」의 조건을 바꾸면 TailPilot 을 고쳐 내기 전까지 그 호스트에서 Caps Lock 이 Command+Space 를 보낼 수 있다(감시 워크플로의 이슈가 먼저 알려 준다).
- `name`, `id`, `url` 처럼 흔한 키는 혼자서는 확인할 수 없다. 같은 응답에만 있는 드문 키(`service`, `isVirtual`, `available`) 가까이에 있는지로 본다. 그래서 원본이 그 줄 묶음에 필드를 많이 끼워 넣으면 값이 그대로여도 실패할 수 있다. 그때는 `where` 의 글자 수 범위(`{0,500}` 등)만 늘린다. `/api/status` 최상위의 `name` 은 확인하지 않는다.
- 찾는 문자열은 통신에 드러나는 값을 우선하지만, 일부는 원본의 변수·함수 이름(`remotePort`, `replyAuthError` 등)이나 오류 문구(`Authentication required.`)에 기댄다. 원본이 이름만 바꿔도 실패하며, 그때는 `where` 만 고친다.
- `/api/peers` 와 `/api/device` 의 선택 필드(`latencyMs`, `networkPath`, `lastSeen`, `lan`)와 Tailscale CLI 의 출력 형식은 계약에 넣지 않았다. 없어도 동작하게 해석한다.
- `localHost` 묶음은 원본의 소스와 빌드 스크립트를 본다. 배포된 설치 파일을 열어 보지는 않는다. 예를 들어 `Info.plist` 는 소스 파일이 XML 이고 빌드가 그대로 복사하며 `binary1` 로 바꾸는 단계가 없다는 것까지만 확인한다. 원본은 릴리스할 때 버전 값을 따로 써넣으므로 소스의 버전 값은 보지 않고 키 이름만 본다.
- `localHost.downloadUrl` 은 원본의 `README.md` 에 그 주소가 적혀 있는지만 본다. 그 페이지가 살아 있는지는 보지 않는다. v2.4.0 까지 쓰던 `https://tailremote.com/download` 는 v2.5.0 의 원본 문서에서 빠져서 바꿨다.
- 호스트 CLI 의 출력은 `Error:` 머리말과 관리자 승인 취소 문구만 확인한다. 그 밖의 실패 문구는 받은 대로 보여 준다.
- Windows 의 `reg.exe`·`sc.exe` 출력 형식과 macOS 의 `open -b` 는 원본이 아니라 OS 의 것이라 계약에 넣지 않았다. 이 기기 안의 포트에 호스트가 무엇이라고 답하는지(지금은 403)도 넣지 않았다. 어떤 HTTP 응답이든 오면 떠 있는 것으로 본다.

## 항목을 더하거나 고칠 때

`contract.json` 의 항목은 아래 형태다. 묶음 안에 묶음을 둘 수 있고, 항목의 이름은 경로를 점으로 이은 것이다(예: `viewer.domIds.stage`).

```json
{
  "value": 7443,
  "purpose": "무엇에 쓰는 값인지 한 문장",
  "usedBy": ["crates/tailpilot-core/src/contract.rs"],
  "where": [
    { "dir": "macos/Sources/TailRemote", "pattern": "remotePort\\s*=\\s*7443", "note": "macOS: 포트 상수" },
    { "file": "web/index.html", "literal": "id=\"stage\"" },
    { "dir": "web", "literal": "isTrusted", "absent": true }
  ]
}
```

- `where` 한 줄은 `file`(그 파일) 또는 `dir`(그 디렉터리 아래 어느 파일이든) 가운데 하나와, `literal`(그대로 들어 있어야 하는 문자열) 또는 `pattern`(JavaScript 정규식, `flags` 는 `i` `m` `s` `u`) 가운데 하나를 쓴다. `absent: true` 면 반대로 없어야 통과한다. 파일이나 디렉터리가 없으면 `absent` 여도 실패다.
- 항목의 `where` 가 모두 맞아야 그 항목이 통과한다.
- 원본은 파일을 자주 쪼개고 옮긴다. 그래서 되도록 `dir` 로 범위를 잡고, 변수 이름보다 통신에 드러나는 문자열(경로, JSON 키, 쿠키 이름)을 찾는다. `web/index.html` 처럼 파일 자체가 계약일 때만 `file` 을 쓴다.
- 호스트가 내려주는 값은 `macos/`, `windows/`, `linux/` 세 호스트를 모두 `where` 에 넣는다. Viewer 묶음에 있어도 호스트가 정하는 값(`viewer.contentType`)은 같다. `scripts/__tests__/contract-viewer-page.test.mjs` 가 그 항목을 가짜 원본에 대어 보고, 호스트 하나가 종류를 바꾸면 실패하는지 본다. `localHost` 묶음은 호스트 프로그램을 찾고 켜는 macOS 와 Windows 만 넣는다(`localHost.macos.*` 는 macOS 만, `localHost.windows.*` 는 Windows 만).
- `usedBy` 에는 `contract.rs`, `shim/viewer-shim.js`, `shim/key-remap.js`, `shim/file-transfer.js`, `shim/folder-paste.js` 만 쓴다. 값이 아니라 형식이나 동작에 기대는 항목(`localHost.macos.infoPlist`, `viewer.files.dropHandlers`)만 그것에 기대는 파일을 함께 적는다. `pnpm test` 가 이 목록을 지킨다.
- `shim/key-remap.js` 가 쓰는 값(`viewer.keys.*`, `viewer.domIds.stage`, `apiPaths.status`)을 고치면 그 파일 맨 위의 상수와, 원본의 키 처리를 줄여 옮긴 `shim/__tests__/fake-page.js` 도 같이 고친다. `viewer.keys.swapPreference` 와 `viewer.keys.inputSourceUnhandled` 의 `where` 를 고치면 `scripts/__tests__/contract-viewer-keys.test.mjs` 의 가짜 원본도 고친다.
- `shim/file-transfer.js` 가 쓰는 값(`viewer.files.upload`, `viewer.files.clipboardCommit`, `viewer.files.pasteUpload`)을 고치면 그 파일 맨 위의 상수와, 원본이 올리는 차례를 옮긴 `shim/__tests__/file-transfer.test.js` 도 같이 고친다.
- `shim/folder-paste.js` 가 쓰는 값(`viewer.files.upload`, `viewer.files.clipboardCommit`, `viewer.files.folderUpload`, `viewer.files.pastedFolder`)을 고치면 그 파일 맨 위의 상수와, 원본이 붙여 넣은 파일을 올리는 차례를 줄여 옮긴 `shim/__tests__/fake-paste.js` 도 같이 고친다.
- `localHost` 묶음이나 `/api/status` 의 준비 상태 필드를 더하거나 고치면 `scripts/__tests__/fixtures/local-host-upstream.mjs`(계약을 만족하는 가짜 원본)와 `scripts/__tests__/contract-local-host.test.mjs` 의 표(사실을 하나씩 지웠을 때 실패해야 하는 항목)도 같이 고친다. `where` 한 줄이라도 표에 빠지면 테스트가 알려 준다.
- 고친 뒤 `pnpm vitest run scripts` 와 `node scripts/check-upstream-contract.mjs <원본>` 을 돌린다.
