# 원본 계약

TailPilot 은 [TailRemote](https://github.com/LewisOrton/tailremote)(이하 원본)를 고치지 않고 감싼다. 그래서 원본에 기대는 부분이 작고, 그 전부를 이 폴더에 적어 둔다. 설계 배경은 [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) 4절과 9절에 있다.

| 파일 | 역할 |
| --- | --- |
| `upstream/contract.json` | 계약 항목, 검증한 원본 태그(`testedTag`), 항목마다 원본 소스의 어디를 보면 되는지(`where`) |
| `upstream/CONTRACT.md` | 이 문서. 항목이 무엇에 쓰이고, 깨지면 무엇을 해야 하는지 |
| `scripts/check-upstream-contract.mjs` | 계약 항목이 원본 소스에 아직 있는지 검사한다 |
| `crates/tailpilot-core/src/contract.rs` | 계약 값을 쓰는 우리 쪽 상수(주소, 경로, 토큰, mDNS) |
| `shim/viewer-shim.js` | 계약 값을 쓰는 우리 쪽 스크립트(Viewer 페이지의 DOM id 와 브라우저 API) |

원본이 바뀌었을 때 고칠 곳은 `contract.rs` 와 `shim/viewer-shim.js` 두 파일로 한정한다.

## 검사 돌리기

```sh
git clone --depth 1 --branch v2.4.0 https://github.com/LewisOrton/tailremote.git ../tailremote
node scripts/check-upstream-contract.mjs ../tailremote          # 사람이 읽는 보고서
node scripts/check-upstream-contract.mjs ../tailremote --json   # 기계가 읽는 결과
```

종료 코드는 `0` 모두 통과, `1` 원본이 계약에서 벗어남, `2` 사용법이나 입출력 오류다. `--json` 을 주면 종료 코드 `2` 일 때도 표준 출력은 JSON 이다(`{"ok": false, "error": {"kind": "usage" 또는 "input", "message": "…"}}`, 검사 결과와 달리 `items` 가 없다). 스크립트는 원본 파일을 읽기만 하고, 원본의 코드를 실행하지 않는다.

같은 검사가 세 군데에서 돈다.

- `.github/workflows/ci.yml`: push 와 PR 마다 `testedTag` 의 원본으로 검사한다. `contract.json` 을 잘못 고치면 여기서 걸린다.
- `.github/workflows/upstream-watch.yml`: 매일 원본의 새 정식 릴리스 태그를 찾는다. `testedTag` 보다 새 태그가 있으면 그 태그로 검사하고 결과를 「원본 <태그> 계약 검사: 통과」 또는 「…: 실패」 이슈로 남긴다. 같은 제목의 이슈가 이미 있으면(닫힌 것 포함) 다시 만들지 않으므로, 이슈를 닫아 두면 그 태그로는 더 알리지 않는다. 시험판(`v1.2.3-rc1`)처럼 `v1.2.3` 꼴이 아닌 태그는 보지 않는다.
- `pnpm test`: `contract.json` 의 형식과 값, 이 문서와의 일치를 검사한다(원본 소스는 필요 없다).

## 항목

값의 원본은 `contract.json` 이다. 아래 표는 그 값이 TailPilot 에서 무엇에 쓰이는지와, 원본에서 사라지면 무엇이 안 되는지를 적는다. 「쓰는 곳」의 core 는 `crates/tailpilot-core/src/contract.rs`, shim 은 `shim/viewer-shim.js` 다.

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
| `apiPaths.status` | `/api/status` | core | 장치 상세(모니터, 버전)를 못 읽는다 |
| `apiPaths.peers` | `/api/peers` | core | Android 에서 다른 장치를 못 찾는다(데스크톱은 Tailscale CLI 로 찾는다) |
| `apiPaths.pairingPrefix` | `/t/` | core | LAN 모드 토큰 링크로 인증하지 못한다 |
| `deviceServiceId` | `tailremote` | core | 호스트를 TailRemote 가 아니라고 판단한다 |
| `responses.deviceFields` | `service`, `name`, `deviceType`, `viewing` | core | 장치 이름, 종류, 「보는 중」 표시가 빈다 |
| `responses.deviceTypeValues` | `laptop`, `desktop` | core | 장치 아이콘이 틀린다 |
| `responses.status.platform` | `macos`, `windows`, `linux` | core | 장치의 OS 표시가 빈다 |
| `responses.status.displays` | `displays` | core | 모니터를 골라 열 수 없다 |
| `responses.status.version` | `update.current` | core | 호스트 버전을 못 보여 준다 |
| `responses.status.connections` | `connections` | core | 현재 연결 수를 못 보여 준다 |
| `responses.status.sameDevice` | `sameDevice` | core | 자기 자신인 호스트를 구분하지 못한다 |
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

### Viewer 페이지

| 항목 | 값 | 쓰는 곳 | 깨지면 |
| --- | --- | --- | --- |
| `viewer.paths.root` | `/` | core | Viewer 창이 빈 화면이나 오류를 연다 |
| `viewer.paths.display` | `/display/<displayId>` | core, shim | 모니터를 지정해 열 수 없고, 새 창 요청을 Viewer 창으로 못 잇는다 |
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

원본의 나머지(시그널링, 데이터 채널, 입력 프레임, 패널 UI)는 Viewer 가 알아서 하므로 계약에 넣지 않는다.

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
4. **기능이 사라졌다면** 위 표의 「깨지면」을 보고 정한다. shim 은 찾는 것이 없으면 그 기능만 끄므로 Viewer 는 계속 쓸 수 있다. core 쪽 값(`/api/device`, `service` 값, 포트)이 사라지면 장치 목록이 비므로 먼저 고친다.
5. 옛 호스트도 계속 지원해야 하는지 정한다. 호스트는 저마다 다른 버전일 수 있다. 값이 바뀐 경우 옛 값과 새 값을 둘 다 받게 할 수 있는지 본다(쿠키 이름이 호스트마다 다른 것이 그런 예다).
6. `node scripts/check-upstream-contract.mjs <새 원본>` 이 통과할 때까지 되풀이한 뒤, 아래 「원본이 새 릴리스를 냈을 때」로 간다.

## 원본이 새 릴리스를 냈을 때

감시 워크플로가 「원본 <태그> 계약 검사: 통과」 이슈를 남겼거나, 위 절차로 실패를 고친 뒤에 한다.

1. `upstream/contract.json` 의 `testedTag` 를 새 태그로 올린다.
2. `crates/tailpilot-core/src/contract.rs` 의 `TESTED_UPSTREAM` 을 같은 값으로 올린다(`pnpm test` 가 두 값이 같은지 본다).
3. 새 버전 호스트에 실제로 접속해 본다: 장치 목록, 화면, 키보드와 마우스, 클립보드, 전체 화면, LAN 모드 토큰 인증.
4. 이슈를 닫는다.

## 검사의 한계

- 소스에 문자열이 있는지만 본다. 동작이 같은지는 보지 않으므로 위 3번(실제 접속 확인)을 건너뛰지 않는다.
- 릴리스 호스트는 Viewer 를 하나로 묶고 줄인 `/app.js` 로 내려준다. 검사는 묶기 전 소스(`web/`)를 본다. shim 은 변수 이름이 아니라 DOM id 와 브라우저 API 에 기대므로 묶여도 영향이 없다.
- `name`, `id`, `url` 처럼 흔한 키는 혼자서는 확인할 수 없다. 같은 응답에만 있는 드문 키(`service`, `isVirtual`, `available`) 가까이에 있는지로 본다. 그래서 원본이 그 줄 묶음에 필드를 많이 끼워 넣으면 값이 그대로여도 실패할 수 있다. 그때는 `where` 의 글자 수 범위(`{0,500}` 등)만 늘린다. `/api/status` 최상위의 `name` 은 확인하지 않는다.
- 찾는 문자열은 통신에 드러나는 값을 우선하지만, 일부는 원본의 변수·함수 이름(`remotePort`, `replyAuthError` 등)이나 오류 문구(`Authentication required.`)에 기댄다. 원본이 이름만 바꿔도 실패하며, 그때는 `where` 만 고친다.
- `/api/peers` 와 `/api/device` 의 선택 필드(`latencyMs`, `networkPath`, `lastSeen`, `lan`)와 Tailscale CLI 의 출력 형식은 계약에 넣지 않았다. 없어도 동작하게 해석한다.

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
- 호스트가 내려주는 값은 `macos/`, `windows/`, `linux/` 세 호스트를 모두 `where` 에 넣는다.
- `usedBy` 에는 `contract.rs` 와 `shim/viewer-shim.js` 만 쓴다.
- 고친 뒤 `pnpm vitest run scripts` 와 `node scripts/check-upstream-contract.mjs <원본>` 을 돌린다.
