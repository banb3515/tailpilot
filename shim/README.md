# Viewer shim

`viewer-shim.js` 는 TailRemote 호스트가 내려준 Viewer 페이지에 TailPilot 셸이 주입하는 스크립트다. 계약은 [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) 4절(DOM id)과 7절(설정, 명령, 기능)에 있다. 이 문서는 기능마다 무엇을 하는지, 원본의 어디에 기대는지, 어떻게 디버깅하는지를 적는다.

## 형태

- 고전 스크립트 한 개다. ES2020 문법만 쓰고 `import`/`export` 와 빌드 단계가 없다. 그래서 파일을 나누지 않았다.
- 셸이 설정(`window.__TAILPILOT_CONFIG__ = {...}`)을 앞에 붙여 문서 시작 시점에 넣는다. 페이지를 옮길 때마다 다시 실행된다. DOM 이 아직 없어도 된다.
- 다음 중 하나라도 해당하면 아무것도 하지 않고 끝낸다.
  - 설정이 없다.
  - 문서의 주소가 `http:` 도 `https:` 도 아니다(`location.protocol`). 엔진이 스스로 그린 문서(오류 화면 등)가 그렇고, 그런 문서의 `location.origin` 은 `"null"` 이다. 셸이 넣는 설정으로는 그런 문서에서 출처가 맞을 일이 없지만(데스크톱은 호스트의 출처를 적고, 모바일은 http(s) 문서에만 설정을 만든다), 설정이 무엇이든 돌지 않도록 본체가 따로 본다.
  - `location.origin` 이 `config.origin` 과 다르다. 대소문자와 기본 포트 표기(`:443`, `:80`)의 차이는 같은 출처로 본다.
  - 최상위 문서가 아니다(Windows 는 하위 프레임에도 주입한다).
  - HTML 문서가 아니다. `document.contentType` 이 비어 있지 않은데 `text/html` 도 `application/xhtml+xml` 도 아닐 때다(대소문자는 가리지 않는다). 값이 비었거나 없으면 HTML 로 본다. 호스트가 페이지 주소에 Viewer 대신 다른 것을 답하면(예: 접속 코드를 여러 번 틀린 뒤의 429 와 JSON 본문) 엔진은 그 답을 같은 출처의 문서로 띄운다. 그 문서는 Viewer 가 아니므로 `window.__tailpilot` 을 만들지 않고 보고도 하지 않는다. 셸은 `window.__tailpilot` 이 없는 것으로 그런 문서를 가려낸다(아래 「`window.__tailpilot`」).
  - 같은 문서에서 이미 실행됐다(`window.__tailpilot` 이 있다).
- 기능마다 따로 `try`/`catch` 로 감싼다. 하나가 실패해도 나머지와 Viewer 는 그대로 동작한다. 페이지로 예외를 던지지 않는다.
- Viewer 에 요소를 넣지 않고, 원본 요소를 옮기지 않는다. 가리는 것은 하나뿐이다. Android 에서 앱이 작은 창(PIP)인 동안 원격 화면 위에 겹쳐 뜨는 것들이고, 작은 창에서 나오면 되돌린다(아래 「작은 창」).
- 넣는 것은 글 둘뿐이고 이 파일에는 없다. 하나는 Windows 와 Linux 에서 `fullscreen-shortcut.js` 가, 창이 전체 화면이 될 때 나가는 단축키를 몇 초 동안 알리는 글이다(아래 「전체 화면 단축키와 안내」). 다른 하나는 `file-transfer.js` 가 붙여 넣은 파일과 폴더가 가는 동안과 끝났을 때 알리는 글이다(아래 「보내는 파일의 이름과 안내」). 둘 다 포인터 입력을 받지 않고 스스로 사라진다.
- 셸이 본체 뒤에 붙이는 스크립트는 넷이다. 순서는 설정, `viewer-shim.js`, `file-transfer.js` 와 `folder-paste.js`(데스크톱 어디서나), `key-remap.js`(Windows 에서 설정 `inputSourceKey` 가 켜져 있을 때만), `fullscreen-shortcut.js`(Windows 와 Linux)다. 뒤의 넷은 본체가 만든 `window.__tailpilot` 을 보고 돌고, 본체의 안쪽을 쓰지 않는다. `folder-paste.js` 는 `file-transfer.js` 가 만든 `window.__tailpilotFileTransfer` 도 쓴다. 넣는 플랫폼과 조건은 `src-tauri/src/shim.rs` 가 정한다.

## 읽는 설정

| 필드 | 쓰임 |
| --- | --- |
| `origin` | 이 창이 담당하는 호스트 출처. 다르면 끝낸다 |
| `engine` | `'webkit'` 이면 WebKit 보정을 넣고, 클립보드 읽기(`read`·`readText`)를 다리에만 맡긴다 |
| `features.clipboard` | 클립보드 연결 |
| `features.fullscreen` | 전체 화면 연결 |
| `features.webkitPatches` | WebKit 보정 두 가지(`engine` 이 `'webkit'` 일 때만) |
| `features.hevcSmoothPatch` | HEVC 보정(엔진과 무관) |
| `features.stats` | 스트림 정보를 읽는 `getStats()` 폴링 |
| `keys.swapCtrlCmd` | 참·거짓이면 Viewer 의 「Ctrl / Cmd 바꾸기」 저장 값을 그렇게 적는다. 없으면(Android) 적지 않는다 |
| `debug` | `true` 면 `console.debug` 로 기록을 남긴다 |

기능은 값이 정확히 `true` 일 때만 켜진다. 상태 보고, `RTCPeerConnection` 추적, 키 주입, 나가기, 작은 창은 끄는 설정이 없다. `deviceId`, `platform` 은 읽지 않는다. `key-remap.js` 와 `fullscreen-shortcut.js` 는 설정에서 `debug` 만 읽는다. 둘을 넣을지는 셸이 스크립트를 붙이느냐로 정한다.

## 네이티브 다리

네이티브 호출은 `bridge(command, args)` 한 함수로만 한다. `window.__TAURI_INTERNALS__.invoke` 를 부를 때마다 새로 찾는다. 다리가 없거나 거절하면 기능마다 브라우저의 원래 동작으로 돌아간다. 예외는 WebKit 의 클립보드 읽기 하나다(아래 「클립보드」).

| 명령 | 인자 | 기대하는 결과 |
| --- | --- | --- |
| `viewer_report` | `{ phase, title, codec, width, height, fps, origin }`. 이른 보고에만 `early: true` 가 더 붙는다 | 없음 |
| `viewer_clipboard_read` | `{}` | 문자열. 문자열이 아니면 빈 문자열로 본다 |
| `viewer_clipboard_write` | `{ text }` | 없음 |
| `viewer_set_fullscreen` | `{ on }` | 없음. 응답이 온 뒤에 `fullscreenchange` 를 낸다 |
| `viewer_exit` | `{}` | 없음 |

인자가 없는 명령은 빈 객체 `{}` 를 넘긴다.

## 기능

### 상태 보고

Viewer 가 지금 어떤 단계인지 `viewer_report` 로 알린다.

| 단계 | 조건 |
| --- | --- |
| `auth` | `#authForm` 이 보인다 |
| `failed` | `#connection` 이 보이고 클래스 `failed` 가 있다 |
| `connected` | `#connection` 이 보이지 않고 영상이 살아 있다. 가장 최근 `RTCPeerConnection` 이 `connected` 이거나 `video#screen` 이 재생 중이면 살아 있는 것으로 본다 |
| `connecting` | 그 밖의 모든 경우 |

- 「보인다」는 요소 자신과 조상 어디에도 `hidden` 속성이 없다는 뜻이다. 원본 CSS 가 `[hidden]` 을 `display: none` 으로 두기 때문이다.
- 원본은 인증이 필요할 때 `#authForm` 을 보인다. v2.4.0 은 `#connection` 에 `failed` 도 붙이고, v2.5.0 은 붙이지 않는다. 그래서 `auth` 를 먼저 판정한다.
- 원본 v2.5.0 은 잠긴 호스트가 원격 잠금 해제를 받으면 암호 입력란(`#unlockForm`)을 보인다. shim 은 그것을 보지 않아서, 암호를 기다리는 동안에도 `connecting` 으로 보고한다.
- 거는 곳: 문서 전체의 `MutationObserver`(`hidden`·`class` 속성, 자식 목록, 글자 변경), `RTCPeerConnection` 의 `connectionstatechange`, 문서 캡처 단계의 `playing`·`pause`·`emptied`·`ended`, `DOMContentLoaded`, `pageshow`(뒤로 가기 캐시에서 되살아났을 때). `document.title` 변경은 `<title>` 의 변경으로 같은 관찰자에 들어온다.
- 변화가 생기면 250ms 뒤에 한 번 평가한다. 그 사이의 변화는 한 번으로 합친다. 마지막으로 보낸 내용과 같으면 보내지 않는다.
- 모든 보고에 `origin` 을 싣는다. 그 문서 자신의 `location.origin` 그대로다(기본 포트는 적히지 않는다. `https://desk.tail1234.ts.net:443` 으로 연 문서는 `https://desk.tail1234.ts.net` 을 싣는다). `config.origin` 을 옮겨 적지 않는다. 셸은 이 값이 그 창의 열기에 등록한 출처와 같을 때만 보고를 받는다. 창이 다른 장치로 옮겨 갈 때 떠나는 문서가 `pagehide` 에 보내는 마지막 보고가, 새 열기의 첫 보고로 잘못 쓰이지 않게 하려는 것이다. `origin` 은 달라지지 않는 값이라 「상태가 달라졌는가」에는 영향이 없다.
- **이른 보고.** 문서가 시작될 때 들어온 shim 은(들어올 때 `document.readyState` 가 `loading`. 셸이 넣는 때가 그때다) 설치하는 그 자리에서 보고를 하나 보낸다. `early: true` 가 붙고, 페이지의 상태는 싣지 않는다(`phase` 는 언제나 `connecting`, `title` 과 스트림 값은 `null`). 문서마다 한 번뿐이다. 실패해도 다시 보내지 않고, 이 보고는 「마지막으로 보낸 내용」으로 치지 않아서 뒤의 상태 보고가 같은 내용이어도 그대로 나간다. 다른 보고에는 `early` 가 없다. 이미 읽은 문서에 들어온 shim 은 이른 보고를 보내지 않는다.
  - 쓰임: 데스크톱의 셸은 받아들인 첫 보고에(이른 보고든 아니든) 숨겨 둔 창을 보인다. 원본 Viewer 는 시작하고 처음 0.4초 동안 애니메이션 프레임으로 화면 주사율을 재고(`web/app.js` 의 `measureViewerHz`. v2.4.0 과 v2.5.0 이 같다), 재지 못하면 60Hz 로 친다. 보이지 않는 창의 페이지에는 애니메이션 프레임이 오지 않으므로, 창을 `DOMContentLoaded` 때에야 보이면 120Hz 화면에서도 60 으로 잡힐 수 있다. 엔진의 오류 화면은 호스트의 문서가 아니어서 shim 이 돌지 않고, 그래서 이른 보고도 없다.
  - Android 의 셸은 이른 보고로 가림 화면을 내리지 않는다. 다 읽은 문서의 보고(이른 보고가 아닌 첫 보고)를 기다린다.
- 이른 보고를 빼면, 문서를 다 읽기 전에는 보내지 않는다. `pagehide` 때도 같다. 셸은 이른 보고가 아닌 첫 보고를 「호스트의 문서가 다 떴다」는 신호로 받는다(Android 는 그때 가림 화면을 내린다). 읽다 만 문서가 그 보고를 보내면 빈 화면이 보이므로, 상태 보고는 언제나 다 읽은 문서에서 나간다.
- 「다 읽었다」는 것은 `DOMContentLoaded` 를 지났다는 뜻이다. shim 이 들어올 때 `document.readyState` 가 `loading` 이면 그 이벤트를 기다리고, 아니면(이미 읽은 문서에 들어왔다) 처음부터 다 읽은 것으로 친다. 보낼 때의 `readyState` 는 보지 않는다. 읽는 중인 문서를 떠나면(다른 주소로 이동, 뒤로 가기) 엔진이 읽기를 그만두면서 그 값을 곧바로 `complete` 로 바꾸기 때문이다. 그때 `DOMContentLoaded` 는 오지 않는다. Chrome 에서는 본문도 없는 문서가 `complete` 인 채로 `pagehide` 를 맞았고, 다음 문서의 답이 늦으면 그 문서는 그동안 살아 있어서 걸려 있던 평가도 돈다.
- `DOMContentLoaded` 때는 250ms 를 기다리지 않고 바로 평가해 보낸다. 셸이 이 보고를 받아야 페이지를 보이므로 타이머에 기대지 않는다(아직 보이지 않은 창에서는 엔진이 타이머를 늦출 수 있다). 그때 걸려 있던 평가는 지우지 않는다. 같은 내용이면 아무것도 보내지 않고, 바로 보낸 보고가 실패했으면 그 평가가 다시 보낸다.
- 이미 읽은 문서에 shim 이 들어왔고 뒤로 미룬 스크립트가 아직 도는 동안(`readyState` 가 `interactive`)에는 `DOMContentLoaded` 전이라도 걸려 있던 평가가 보고를 보낼 수 있다. 그때 화면에 있는 것은 원본 HTML 그대로다. 문서가 시작될 때 들어온 shim 은(셸이 넣는 때가 그때다) `DOMContentLoaded` 전에는 이른 보고 말고는 보내지 않는다. 원본의 스크립트(`app.js` 와 그것이 불러오는 모듈)는 그 이벤트 전에 돌므로, 그것들을 받아 오는 것이 늦으면 첫 보고도 그만큼 늦는다.
- 첫 보고가 `failed` 여도 다른 단계와 똑같이 보낸다. 원본은 자기 안내(같은 장치, 화면 없음, 화면 기록 권한 없음)를 `failed` 로 띄우고, 문서를 다 읽기 전에 띄울 수도 있다. 그 안내가 사용자에게 보여야 하므로 shim 은 단계를 보고 보고를 미루거나 빼지 않는다.
- 보고가 실패하면 그 내용을 잊어서, 다음 평가 때 같은 상태라도 다시 보낸다.
- 뒤로 가기 캐시에서 되살아난 문서(`pageshow` 의 `persisted`)는 같은 상태라도 한 번 다시 보낸다. 셸이 떠날 때 이 Viewer 를 닫힌 것으로 처리했을 수 있기 때문이다.
- `pagehide` 때는 기다리지 않고 그 순간의 상태를 한 번 더 보낸다. 도착은 보장되지 않는다. shim 은 `opening`, `closed` 를 보내지 않는다. 그 두 단계는 셸이 창을 열고 닫을 때 정한다.
- `title` 은 `document.title` 이고 비어 있으면 `null` 이다. 이른 보고의 `title` 은 언제나 `null` 이다.

### 스트림 정보

`connected` 인 동안 2초마다 가장 최근 `RTCPeerConnection` 의 `getStats()` 를 읽어 `codec`, `width`, `height`, `fps` 를 채운다. 값이 바뀌었을 때만 보고한다.

- 거는 곳: `window.RTCPeerConnection` 생성자. `Proxy` 로 감싸서 `prototype`, 정적 멤버(`generateCertificate`), `instanceof`, `name` 이 원래대로 보인다. `prototype.constructor` 는 감싼 생성자로 바꾼다.
- 읽는 값: 영상 `inbound-rtp` 의 `frameWidth`, `frameHeight`, `framesPerSecond`(반올림), 그리고 `codecId` 가 가리키는 `mimeType`. `video/H265` 와 `video/HEVC` 는 `'H265'`, `video/H264` 는 `'H264'` 가 된다. 다른 코덱은 대문자 이름을 그대로 넘긴다.
- 통계에 크기가 없으면 `video#screen` 의 `videoWidth`, `videoHeight` 를 쓴다.
- `connected` 가 아니면 네 값은 모두 `null` 이고 폴링을 멈춘다. 다시 연결되면 새 값을 읽을 때까지 `null` 이다.
- fps 는 마지막으로 보고한 값과 2 넘게 차이 날 때만 바뀐 것으로 본다. 엔진이 주는 fps 는 고정 스트림에서도 1~2 씩 흔들려서, 이 여유가 없으면 폴링 때마다 보고가 나간다(헤드리스 Chrome 의 30fps 연결에서 12.5초 동안 7번 → 2번). 그래서 보고된 fps 는 실제 값과 2 까지 다를 수 있다.
- 화면이 얼마나 바뀌는지에 따라 fps 가 크게 달라지면 그때는 2초마다 보고가 한 번씩 나갈 수 있다.

### 클립보드

`navigator.clipboard` 를 네이티브 클립보드에 잇는다.

| 메서드 | 순서 |
| --- | --- |
| `readText()` | WebKit: 다리. 다리가 거절하면 그대로 거절한다. 그 밖의 엔진: 다리 → 실패하면 원래 `readText` |
| `writeText(text)` | 다리 → 실패하면 원래 `writeText` |
| `read()` | WebKit: 다리(글자만). 다리가 거절하면 그대로 거절한다. 그 밖의 엔진: 원래 `read` → 실패하면 다리(글자만) |
| `write(items)` | 원래 `write` → 실패하면 `text/plain` 만 뽑아 다리로 |

- 평문 HTTP(LAN 모드)는 보안 컨텍스트가 아니라서 `navigator.clipboard` 가 없다. 이때는 같은 네 메서드를 가진 객체를 새로 정의한다. 돌아갈 원래 구현이 없으므로 다리가 실패하면 거절한다. 원본은 거절을 받으면 자체 안내(토스트)로 넘어간다.
- 다리로 읽은 `read()` 는 `text/plain` 항목 하나짜리 목록이다. 글자가 없거나 `ClipboardItem` 이 없는 환경이면 빈 목록이다. 원본은 `read()` 에서 이미지나 HTML 을 찾지 못하면 `readText()` 를 다시 부르므로 글자는 그쪽으로 전달된다.
- WebKit 에서 읽기를 다리에만 맡기는 이유: WebKit 의 원래 `read()`·`readText()` 는 사용자 동작 중에 불리면 「붙여넣기」 확인 단추를 띄우고, 사용자가 누를 때까지 페이지의 스크립트를 통째로 멈춘다(창 없는 WKWebView 에서 타이머도 돌지 않는 것을 확인했다). 원본은 복사 단축키를 누를 때마다 로컬 클립보드를 읽고, 그 읽기가 끝날 때까지 다음 입력을 미룬다. 그래서 다리가 있는 한, 셸이 거절해도(클립보드에 글자가 없음, 창이 뒤에 있음) 원래 구현을 부르지 않는다. 원본은 거절을 「읽지 못함」으로 받아 자체 붙여넣기 안내로 넘어간다.
- WebKit 에서도 다리가 아예 없으면(`window.__TAURI_INTERNALS__` 가 없음) 원래 `read`·`readText` 를 쓴다. 다리가 있는지는 부를 때마다 본다.
- 거는 곳: `Clipboard.prototype` 의 네 메서드. 엔진이 래퍼 객체를 다시 만들어도 남도록 객체가 아니라 프로토타입을 고친다. `navigator.clipboard` 가 없을 때는 `Navigator.prototype` 에 `clipboard` 접근자를 둔다.

### 전체 화면

페이지의 Fullscreen API 를 네이티브 창 전체 화면으로 잇는다. 원본의 전체 화면 단추가 그대로 동작한다. Android 에는 창이 따로 없으므로 같은 명령이 상태 표시줄과 내비게이션 바를 숨긴다.

- `element.requestFullscreen()`, `element.webkitRequestFullscreen()` → `viewer_set_fullscreen { on: true }`.
- `document.exitFullscreen()`, `document.webkitExitFullscreen()` → `viewer_set_fullscreen { on: false }`. 네이티브 전체 화면이 아니면 다리를 부르지 않고 원래 구현으로 넘긴다.
- 다리가 응답하면 `document.fullscreenElement`, `document.webkitFullscreenElement` 가 요청한 요소(나갈 때는 `null`)가 되고, `fullscreenchange` 와 `webkitfullscreenchange` 가 그 요소에서 발생해 문서까지 올라간다.
- `document.fullscreenEnabled` 는 항상 참이다. 원본은 이 값이 거짓이면 전체 화면 단추를 숨긴다. 엔진에 Fullscreen API 가 없어도(WKWebView 기본 설정) 위 메서드를 정의한다.
- 다리가 거절하면 원래 구현을 부른다. 이때는 shim 이 이벤트를 만들지 않고, `fullscreenElement` 도 원래 값을 따른다. 원래 구현도 없으면 거절한다.
- `window.__tailpilot.onNativeFullscreen(on)`: OS 가 스스로 전체 화면에 들어가거나 나왔을 때 셸이 부른다. 페이지 상태를 맞추고 이벤트를 낸다. 이미 같은 상태면 아무것도 하지 않으므로, 셸은 페이지가 요청한 전환에도 그대로 불러도 된다. OS 가 시작한 전체 화면의 `fullscreenElement` 는 `document.documentElement` 다.
- 거는 곳: `Element.prototype.requestFullscreen`·`webkitRequestFullscreen`, 그리고 `document` 객체의 `exitFullscreen`·`webkitExitFullscreen`·`fullscreenElement`·`webkitFullscreenElement`·`fullscreenEnabled`.
- CSS 의 `:fullscreen` 은 바뀌지 않는다. v2.5.0 원본 CSS 는 `:fullscreen` 을 쓰지 않는다.

### WebKit 보정

`engine` 이 `'webkit'` 이고 `features.webkitPatches` 가 켜졌을 때만 넣는다.

- **playout-delay 확장 제거.** `RTCPeerConnection.prototype.createOffer` 가 돌려준 SDP 에서 `a=extmap:… /playout-delay` 줄을 뺀다. WebKit 에서 이 확장과 원본의 `jitterBufferTarget` 조정이 겹치면 영상이 멈출 수 있다.
- **`#softKeyboard` 선택 범위 보호.** `HTMLTextAreaElement.prototype.setSelectionRange` 가 `#softKeyboard` 에 불렸는데 그 요소가 포커스를 갖고 있지 않으면 아무것도 하지 않는다. WebKit 은 이 함수를 부른 입력란에 포커스를 주기 때문에, 막지 않으면 포커스가 `#softKeyboard` 에 갇혀 붙여넣은 글자가 원격에 두 번 입력된다.

### HEVC 보정

`features.hevcSmoothPatch` 가 켜졌을 때만 넣는다. `navigator.mediaCapabilities.decodingInfo` 의 결과가 다음을 모두 만족하면 `smooth` 만 참으로 바꾼 사본을 돌려준다.

- 질의의 `type` 이 `'webrtc'` 이고 `video.contentType` 이 `video/H265` 또는 `video/HEVC` 로 시작한다.
- 결과가 `supported && powerEfficient && !smooth` 다.

원본의 자동 코덱 선택은 세 값이 모두 참일 때만 HEVC 를 고른다. 거는 곳은 `MediaCapabilities.prototype.decodingInfo` 다.

주의: 원본은 판정 결과를 `localStorage` 의 `tr.mc.v1` 에 User-Agent 별로 저장해 두고 다시 묻지 않는다. 이미 저장된 호스트에서는 이 보정을 켜거나 꺼도 저장된 값이 지워질 때까지 결과가 바뀌지 않는다.

### 키 주입

`window.__tailpilot.key(code, down, mods)` 는 `#stage` 에 `keydown` 또는 `keyup` 을 보낸다. 네이티브 단축키 가로채기가 쓰는 입구다. 원본 키 처리기는 `isTrusted` 를 보지 않는다.

- `code`: `KeyboardEvent.code` 값(`'KeyA'`, `'MetaLeft'`, `'Tab'` …).
- `mods`: 비트 합. shift 1, ctrl 2, alt 4, meta 8, caps 16. 원본 입력 프레임의 수식 바이트와 같다.
- 이벤트에 채우는 값: `code`, 알 수 있는 만큼의 `key`(모르면 `'Unidentified'`), `location`(왼쪽 1, 오른쪽 2, 숫자 패드 3), `shiftKey`·`ctrlKey`·`altKey`·`metaKey`, `repeat: false`, `bubbles`·`cancelable`·`composed`.
- `getModifierState('CapsLock')` 은 caps 비트를 따른다. 엔진이 `modifierCapsLock` 초기값을 무시하면 이벤트 객체의 메서드를 덮어써서 맞춘다.
- 이벤트를 보냈으면 `true`, `#stage` 가 없거나 `code` 가 빈 값이면 `false` 를 돌려준다. 포커스는 옮기지 않는다.
- 수식 키를 누른 상태를 원격에 전하려면 수식 키 자체의 `keydown`/`keyup` 도 순서대로 보내야 한다. 예: `MetaLeft` 누름 → `Tab` 누름 → `Tab` 뗌 → `MetaLeft` 뗌.
- 이벤트를 보내는 동안에만 `window.__tailpilot.injecting` 이 참이다. 전체 화면 단축키와 `key-remap.js` 가 이 값을 보고, 이 입구로 넣는 키는 듣지 않는다. 그래서 Ctrl+Alt+Enter 도 Caps Lock 도 이 입구로는 원격에 보낼 수 있다.
- 지금 이 입구를 쓰는 것은 `key-remap.js` 하나다(Control+Space 넣기). 셸은 부르지 않는다.

### Ctrl 과 Cmd 맞바꾸기

설정에 `keys.swapCtrlCmd` 가 참·거짓으로 있으면, 본체가 다른 어떤 일보다 먼저 `localStorage` 의 `tailremote.swapCtrlCmd` 를 `'1'`(참)이나 `'0'`(거짓)으로 적는다. 원본 Viewer(v2.3.0 이상)는 시작하면서 이 값을 한 번 읽어 「Ctrl / Cmd 바꾸기」를 켠다. 셸은 스크립트를 문서 시작 시점에 넣으므로 Viewer 의 어느 스크립트보다 먼저다.

- 키를 바꿔 보내는 일은 Viewer 가 한다. 본체는 값 하나를 적을 뿐이고 키 이벤트에 손대지 않는다. 그래서 Viewer 가 이 컴퓨터의 붙여넣기 단축키를 알아보고 엔진의 `paste` 이벤트로 파일을 받는 길이 그대로다.
- Viewer 는 보는 쪽과 호스트가 서로 다른 계열일 때만 바꾼다(Mac ↔ Windows·Linux). 같은 계열이면 값이 `'1'` 이어도 아무것도 바뀌지 않는다.
- 문서가 뜰 때마다 설정값으로 덮어쓴다. 사용자가 Viewer 의 패널에서 바꾼 것은 그 문서가 떠 있는 동안에만 남는다. 같은 문서에서 본체가 두 번 실행돼도 다시 적지 않는다.
- 값이 없거나 참·거짓이 아니면 적지 않는다. Android 의 설정에는 `keys` 가 없다(원본이 Android 에서는 바꾸지 않는다).
- 적지 못해도(저장소를 쓸 수 없는 문서) 나머지 기능은 그대로 돈다.
- 출처가 다른 문서, 하위 프레임, HTML 이 아닌 문서에는 적지 않는다(본체가 돌지 않는다).

### Mac 의 입력 소스 전환 키

본체가 아니라 `key-remap.js` 에 있다. 셸이 Windows 에서만, 설정 `inputSourceKey` 가 켜져 있을 때만 본체와 `file-transfer.js` 뒤에 붙여 넣는다(`src-tauri/src/shim.rs` 의 `has_input_source_key`). 설정이 꺼져 있거나 다른 플랫폼이면 코드가 아예 가지 않는다.

Windows 키보드의 Caps Lock 과 한/영 키로는 원격 Mac 의 한/영이 바뀌지 않는다. 그래서 원격이 Mac 인 동안 그 두 키를 원본보다 먼저 삼키고, 대신 Control+Space(macOS 의 「이전 입력 소스 선택」)를 한 번 넣는다.

- 다음 중 하나라도 해당하면 아무것도 하지 않는다.
  - 이 문서에서 본체가 돌지 않았다(`window.__tailpilot` 이 없다).
  - 같은 문서에서 이미 실행됐다(`window.__tailpilotKeyRemap` 이 있다).
  - `localStorage` 를 쓸 수 없다. Viewer 가 Ctrl 과 Cmd 를 바꾸는지 따라갈 수 없으면 Mac 에 Command+Space 가 갈 수 있으므로, 그때는 아무것도 걸지 않는다.
- **호스트의 OS.** 문서가 시작될 때 `fetch('/api/status', { cache: 'no-store' })` 를 한 번 보내 `platform` 을 읽는다. Viewer 가 스스로 하는 요청과 같다. 답을 받지 못하면(LAN 모드에서 토큰을 넣기 전의 401, 네트워크 오류) 2초 쉬었다가, 원격 화면에 키나 마우스 단추가 눌릴 때 다시 묻는다. 답을 알면 더 묻지 않는다. `platform` 이 `'macos'` 가 아니거나 아직 모르면 키도 Caps Lock 상태도 건드리지 않는다. 쿠키 없는 요청은 호스트가 인증 실패로 세지 않는다. 예전 토큰의 쿠키가 남아 있으면 창을 열 때의 이 요청이 한 번 세어진다(Viewer 의 요청에 더해서다. 한도는 1분에 5번이고, 호스트가 첫 답에서 그 쿠키를 지운다).
- **듣는 키.** `event.code === 'CapsLock'` 이거나 `event.key === 'HangulMode'` 다. 한/영 키는 자판에 따라 `code` 가 `Lang1` 이거나 `AltRight` 라서 `key` 로 가린다. 한자 키(`HanjaMode`)와 일본어 자판의 가나 키(`KanaMode`)는 건드리지 않는다.
  - 거는 곳: 캡처 단계의 `window` 의 `keydown`·`keyup`. `preventDefault()` 와 `stopImmediatePropagation()` 으로 삼킨다.
  - 원본이 원격으로 보낼 수 있는 키일 때만 듣는다. 대상이 `#stage` 안이거나, 아무것도 포커스를 갖지 않았을 때(`<body>`, `<html>`, 문서)다. 토큰 입력란이나 패널 안의 요소에서 누른 것은 건드리지 않는다. `#stage` 가 없으면 삼키지 않는다.
  - 원본보다 조금 넓게 듣는다. 원본은 포커스 없는 키를 패널이 열려 있거나 연결 안내(`#connection`)가 떠 있는 동안에는 보내지 않는데, 이 스크립트는 그 둘을 보지 않는다(그 요소들의 id 까지 알지 않으려는 것이다). 그래서 그때 누른 Caps Lock 도 Control+Space 가 된다. 원본이 보낼 키를 놓치는 일은 없다.
  - 삼킨 키는 뗄 때까지 따라간다(`code` 마다 적어 둔다). 되풀이되는 `keydown` 과 그 `keyup` 도 삼킨다. 뗌이 다른 모습으로 오면(빈 `code` 등) 그대로 지나가지만, 원본은 누름을 받은 적 없는 키의 뗌을 보내지 않는다.
  - 되풀이는 처음 누름을 삼키지 않았어도 삼킨다(다른 입력란에서 누른 채 원격 화면으로 옮겨 온 키, Mac 인 것을 알기 전에 누른 키). 넘기면 원본이 그것을 Caps Lock 누름으로 보낸다. 이렇게 삼킨 것은 적어 두지 않으므로 그 키의 `keyup` 은 원본으로 간다.
  - Mac 인 것을 알기 전에 원본이 이미 받은 누름의 `keyup` 은 삼키지 않는다. 같은 키를 새로 누르면 앞선 기록을 지우고 다시 정한다.
  - `window.__tailpilot.injecting` 이 참인 동안의 이벤트는 듣지 않는다.
- **보내는 것.** 처음 누를 때 `window.__tailpilot.key` 를 네 번 부른다. 수식 키 누름, `Space` 누름, `Space` 뗌, 수식 키 뗌(마지막은 수식 비트 0)이다. 첫 호출이 `false` 면(`#stage` 가 없다) 거기서 멈춘다. Shift, Ctrl, Alt, Windows 키가 같이 눌렸으면 삼키기만 하고 보내지 않는다. `code` 가 `AltLeft`·`AltRight` 인 키 자신의 Alt 는 세지 않는다.
- **Control 인가 Meta 인가.** Viewer 가 Ctrl 과 Cmd 를 바꾸는 중이면 `MetaLeft`(비트 8), 아니면 `ControlLeft`(비트 2)로 넣는다. 어느 쪽이든 Mac 이 받는 것은 Control 을 누른 Space 다. 바꾸는 중인지는 셋으로 안다.
  - Viewer 가 가진 값: `Storage.prototype.getItem`·`setItem` 을 감싸 `localStorage` 의 `tailremote.swapCtrlCmd` 를 읽고 쓰는 것을 지켜본다. 읽은 값이 `'1'` 이면 켜짐, 쓰는 값이 `'1'` 이면 켜짐이다. 쓰기는 원래 함수를 부르기 전에 적어 둔다(Viewer 는 쓰기가 실패해도 메모리의 값을 이미 바꿨다). 한 번도 읽지 않았으면 꺼짐이다(그 기능이 없는 Viewer). 다른 키와 `sessionStorage` 는 보지 않고, 모든 호출을 그대로 넘긴다.
  - 터치 Viewer 가 아닌가: `<body>` 에 `touch-mode` 클래스가 없다.
  - 보는 쪽: `navigator.userAgent` 가 iPhone·iPad·iPod·Android 가 아니고 `navigator.platform` 이 Mac 이 아니다(Viewer 의 `canSwapCtrlCmd` 와 같은 정규식).
- **Caps Lock 상태.** `KeyboardEvent.prototype.getModifierState` 와 `MouseEvent.prototype.getModifierState` 를 감싸, 호스트가 Mac 인 동안 `'CapsLock'` 에 거짓을 답한다. 휠과 포인터 이벤트는 `MouseEvent` 의 것을 물려받는다. 다른 이름은 엔진의 답을 그대로 넘긴다. 키 주입이 이벤트 객체에 직접 정의한 `getModifierState`(caps 비트 16)는 프로토타입보다 앞서므로 그대로 듣는다.
- Viewer 에 요소도 스타일도 넣지 않는다. 네이티브 다리를 부르지 않는다.
- Windows 는 Caps Lock 을 누를 때마다 이 PC 의 Caps Lock 을 켜고 끈다. 페이지는 막을 수 없다. 토큰 입력란처럼 브라우저가 직접 글자를 넣는 곳에는 그 상태가 그대로 듣는다.

### 나가기

`window.__tailpilot.exit()` 는 `viewer_exit` 을 부른다. 성공하면 `true`, 실패하면 `false` 로 끝나는 프라미스를 돌려주고 거절하지 않는다.

### 작은 창

`window.__tailpilot.onPictureInPicture(on)` 은 Android 의 화면 쪽이 부른다. 원격 화면을 보다가 앱을 벗어나 앱이 작은 창(PIP)이 됐을 때 `true`, 거기서 나왔을 때 `false` 다. 작은 창인 채로 호스트의 새 문서가 떴을 때도 `true` 로 다시 부른다.

작은 창은 가로 200px 안팎이다. 원본의 도구 막대, 터치용 마우스 단추, 키보드 단추는 크기가 정해져 있어 그대로 두면 화면의 큰 부분을 덮는다. 작은 창에서는 입력할 수도 없다. 그래서 그동안에는 원격 화면만 남긴다.

- `true`: `<html>` 에 `tailpilot-pip` 클래스를 붙이고, 아래 규칙 하나를 담은 스타일시트를 문서에 붙인다(처음 한 번).

  ```css
  html.tailpilot-pip #stage ~ *:not(#connection) { visibility: hidden !important; }
  ```

  `#stage` 뒤에 이어지는 형제 요소(도구 막대, 단추, 패널 등)가 보이지 않게 된다. `#stage` 와 그 안의 `#screen`, 연결 상태와 접속 코드 입력을 보여 주는 `#connection` 은 그대로다.
- `false`: 클래스를 뗀다. 스타일시트는 붙여 둔 채로 두지만 클래스가 없으면 아무것도 고르지 않는다.
- 스타일시트는 스크립트로 만들어 `document.adoptedStyleSheets` 에 더한다. 페이지에 `<style>` 요소를 넣지 않고, 원본 요소의 속성(`hidden`, `style`, `class`)도 건드리지 않는다. 그래서 원본이 그 사이에 요소를 보이거나 숨겨도 서로 엇갈리지 않는다.
- 다음 경우에는 아무것도 하지 않고 페이지를 그대로 둔다.
  - `#stage` 나 `#screen` 이 없거나, `#screen` 이 `#stage` 안에 있지 않다. 원본의 구조가 달라졌다는 뜻이고, 그대로 가리면 화면까지 가릴 수 있다.
  - 엔진이 스크립트로 만드는 스타일시트(`new CSSStyleSheet()`, `adoptedStyleSheets`)를 받지 않는다. Chromium 73 부터 있다.
- 셸에 아무것도 보내지 않는다. 화면의 모양(가로세로 비)은 셸이 상태 보고에 실린 스트림 크기로 맞춘다.
- `#connection` 이 `#stage` 의 형제가 아니게 되면(다른 요소 안으로 들어가면) 작은 창에서 연결 상태가 보이지 않을 수 있다.

### 전체 화면 단축키와 안내

본체가 아니라 `fullscreen-shortcut.js` 에 있다. 셸이 Windows 와 Linux 에서만 본체 뒤에, 다른 스크립트가 들면 그 뒤에 붙여 넣는다(`src-tauri/src/shim.rs` 의 `has_fullscreen_shortcut`). macOS 와 Android 에는 넣지 않는다. 따로 둔 까닭은 둘이다. 넣지 않는 플랫폼에는 코드가 아예 가지 않고, 본체가 800줄을 넘지 않는다.

Windows 의 전체 화면 창에는 제목 막대도 닫기 단추도 없다. 그래서 호스트의 페이지가 무엇을 보이든 듣는 단축키 하나와, 그 단축키를 알리는 글을 둔다.

- 다음 중 하나라도 해당하면 아무것도 하지 않는다.
  - 이 문서에서 본체가 돌지 않았다(`window.__tailpilot` 이 없다). 본체가 설정, 출처, 최상위 문서인지, HTML 문서인지를 이미 확인했으므로 다시 보지 않는다. 오류 화면, 다른 출처의 문서, HTML 이 아닌 문서가 여기에 든다.
  - 같은 문서에서 이미 실행됐다(`window.__tailpilotFullscreenShortcut` 이 있다).
- **단축키.** Ctrl+Alt+Enter 다. `Enter` 와 `NumpadEnter` 둘 다 듣는다. 누르면 페이지의 전체 화면 단추와 같은 길로 바꾼다. 전체 화면이면 `document.exitFullscreen()`, 아니면 `document.documentElement.requestFullscreen()` 을 부른다. 본체가 그 호출을 네이티브 창으로 잇고 `fullscreenchange` 를 낸다.
  - 거는 곳: 캡처 단계의 `window` 의 `keydown`·`keyup`. 문서가 시작될 때 붙으므로 원본의 처리기(`#stage` 와 `window`)보다 먼저 듣고, 단축키면 `preventDefault()` 와 `stopImmediatePropagation()` 으로 삼킨다. 원본은 그 키를 보지 못하므로 원격으로 가지 않는다.
  - Shift 나 Meta 가 같이 눌렸으면 단축키가 아니다. AltGr 로 눌린 것(`getModifierState('AltGraph')`)도 아니다. Windows 는 AltGr 을 Ctrl+Alt 로 알리므로, 가리지 않으면 글자를 치다가 누른 Enter 가 화면을 바꾼다. AltGr 이 있는 자판(독일어, 프랑스어 등)에서는 오른쪽 Alt 가 AltGr 이라 왼쪽 Alt 로 눌러야 한다. 글자를 치는 키 조합은 어느 자판에서도 건드리지 않는다(듣는 키는 Enter 둘뿐이다).
  - 단축키로 삼킨 Enter 는 뗄 때까지 따라간다(`code` 마다 적어 둔다). 누르고 있어 되풀이되는 `keydown` 과 그 `keyup` 은 수식 키를 먼저 뗐어도 삼키고, 화면은 다시 바꾸지 않는다. 넘기면 원격에는 아직 눌린 수식 키와 함께 Enter 가 간다.
  - 단축키가 되기 전부터 눌려 있던 Enter(원본이 이미 받은 누름)의 되풀이와 `keyup` 은 삼키지 않는다. 삼키면 원격에 Enter 가 눌린 채로 남는다. 같은 키를 새로 누르면 앞선 기록을 지우고 다시 정한다(누른 채 다른 창으로 가서 `keyup` 을 받지 못했을 때).
  - 먼저 누른 Ctrl 과 Alt 는 단축키가 될지 알 수 없을 때 이미 원격으로 갔다. 되돌릴 수 없다. 뗄 때도 평소대로 간다.
  - 셸이 넣는 키(`window.__tailpilot.injecting` 이 참인 동안의 이벤트)는 듣지 않는다.
  - 다리가 거절하면 본체가 브라우저의 원래 Fullscreen API 로 넘어간다. 그것도 없으면 아무 일도 일어나지 않는다. 페이지로 예외를 던지지 않는다.
- **안내.** `document` 의 `fullscreenchange` 를 듣고, `document.fullscreenElement` 가 있으면 글을 보인다. 페이지의 단추, 단축키, 셸의 `onNativeFullscreen(true)` 어느 길로 들어갔든 같다.
  - 글: 「Ctrl+Alt+Enter 를 누르면 전체 화면에서 나갑니다」 / `Press Ctrl+Alt+Enter to exit full screen`. 언어는 첫 화면과 같은 규칙이다. `navigator.language` 가 `ko` 나 `ko-…` 면 한국어, 다른 언어면 영어, 비어 있으면 한국어.
  - 4초 뒤에 치운다. 전체 화면에서 나오면 바로 치운다. 다시 들어가면 4초를 새로 센다.
  - `<div role="status">` 하나를 `<html>` 바로 아래(`<body>` 밖)에 붙인다. 원본은 `#stage` 의 형제 요소를 고르는 규칙을 쓰므로 원본 요소 안이나 사이에 넣지 않는다. 보이지 않을 때는 문서에서 뗀다.
  - 모양은 요소의 `style` 에 `!important` 로 넣는다(`position: fixed`, 위쪽 가운데, `pointer-events: none`, `user-select: none`, `all: initial` 로 페이지의 규칙을 끊는다). 스타일시트를 더하지 않는다. 포인터 입력은 아래의 원격 화면으로 그대로 간다.
  - 붙이고 뗄 때 본체의 `MutationObserver` 가 한 번 돌지만 상태가 같으므로 보고는 나가지 않는다.
- 원본의 DOM id 는 쓰지 않는다. 원본에 기대는 것은 「키를 DOM 의 `keydown`·`keyup` 으로 받는다」 하나이고, 키 주입과 같은 계약 항목(`viewer.pageApis.stageKeyEvents`)이 지켜본다.
- 페이지가 죽었으면 이 스크립트도 돌지 않는다. 그때는 셸이 창을 전체 화면에서 꺼낸다(계약 문서 7절의 「전체 화면에서 나오기」). 호스트의 문서가 처음부터 뜨지 않은 창은 화면에 나오지 않고, 화면에 나온 창에 호스트의 문서가 아닌 것이 뜨면 셸이 그 창을 닫는다(계약 문서 7절의 「숨긴 채로 만들고, 첫 보고에 보인다」).

### 보내는 파일의 이름과 안내

본체가 아니라 `file-transfer.js` 에 있다. 셸이 데스크톱(macOS, Windows, Linux) 어디서나 본체 바로 뒤에 붙여 넣는다. Android 에는 넣지 않는다(터치 Viewer 에는 파일을 붙여 넣는 길이 없다). 본체가 돌지 않은 문서와 이미 실행된 문서(`window.__tailpilotFileTransfer`)에서는 아무것도 하지 않는다.

파일을 올리는 것은 원본이다. 원본은 파일마다 `XMLHttpRequest` 로 `POST /api/files/upload` 를 보내고, 원격의 클립보드로 보낼 때는 이어서 `fetch` 로 `POST /api/clipboard` 에 `{ "files": [...] }` 를 보낸다. 스크립트는 `XMLHttpRequest.prototype` 의 `open`·`setRequestHeader`·`send` 와 `window.fetch` 를 감싸 그 두 요청만 본다. 다른 요청은 인자, 돌려주는 값, 던지는 오류까지 엔진의 것 그대로다. 파일의 내용은 보지 않는다.

- **이름.** macOS 는 파일 이름의 한글을 자모로 풀어서(NFD) 준다. Windows 호스트는 받은 이름 그대로 저장하고, 탐색기는 풀린 자모를 따로 보여 준다. 그래서 완성형(NFC)으로 바꿔 보낸다.
  - `X-Filename` 과 `X-Relative-Path` 의 값을 풀고(`decodeURIComponent`) 완성형으로 바꾼 다음 다시 적는다. 이미 완성형이면 다시 적지 않고 받은 값을 그대로 보낸다. 풀리지 않는 값도 그대로 둔다. 붙여넣기와 끌어 놓기 모두, 놓을 곳이 어디든 같다.
  - `X-Destination-Path` 는 건드리지 않는다. 원격 컴퓨터에 이미 있는 폴더의 경로다.
  - `/api/clipboard` 본문의 `files` 도 똑같이 바꾼다. 원본은 끌어 놓은 폴더의 자리(`<전송 id>/<폴더 이름>`)를 자기가 가진 풀린 이름으로 만들므로, 올릴 때의 이름만 바꾸면 호스트가 그 폴더를 찾지 못한다. 바꿀 것이 없으면 요청에 손대지 않는다. 둘 중 하나라도 감쌀 수 없는 엔진이면 둘 다 그대로 둔다.
  - 완성형은 유니코드의 NFC 다. 한글 말고도 풀린 글자(é 등)가 합쳐지고, 호환용으로 따로 있는 한자 몇은 보통 한자로 바뀐다.
- **안내.** 붙여 넣은 파일에만 띄운다. 끌어 놓은 파일은 원본이 오른쪽 아래에 진행과 결과를 보이지만, 붙여 넣은 파일은 원본이 실패만 알린다. 둘은 헤더로 가른다. 붙여넣기는 `X-Destination: clipboard` 이고 `X-Relative-Path` 가 없다. 끌어 놓은 것에는 파일 하나라도 상대 경로가 붙는다.

  | 언제 | 한국어 | 영어 | 얼마나 |
  | --- | --- | --- | --- |
  | 첫 파일을 보낸 지 250ms 가 지나도 가는 중 | 파일을 보내는 중: report.pdf 42% | Sending report.pdf 42% | 끝날 때까지 |
  | 이어진 `/api/clipboard` 가 성공 | 파일을 보냈습니다: report.pdf / 파일 3개를 보냈습니다 | Sent report.pdf / Sent 3 files | 3초 |
  | 취소됨(원본은 창이 포커스를 잃으면 말없이 취소한다) | 파일 보내기가 취소됐습니다 | Sending the file was cancelled | 4초 |
  | 실패 | (치우기만 한다. 원본이 오른쪽 아래에 까닭을 알린다) | | |

  - 퍼센트는 전체 크기를 알 때만 붙고, 지금 가는 파일 하나의 것이다. 여러 파일은 같은 `X-Transfer-Id` 로 하나씩 간다.
  - 새로 보내는 것이 앞의 글을 밀어낸다. 언어를 고르는 규칙은 전체 화면 안내와 같다.
  - 이름이 40자를 넘으면 가운데를 `…` 로 줄여 확장자를 남긴다. 이름은 `textContent` 로만 넣는다.
  - 원본이 스스로 끊은 것은 취소라고 하지 않는다. 원본은 전송이 10초 멈추거나 `/api/clipboard` 가 5초 걸리면 요청을 끊고 네트워크 오류를 알린다. 요청만 보면 취소와 똑같이 끊긴 것이라, 멈춰 있던 시간으로 가른다. 한 번도 움직이지 않은 전송은 원본도 말없이 끊으므로 취소라고 알린다.
  - 올리기가 끝났는데 1초 안에 다음 요청이 없으면 글을 치운다.
  - 자리와 모양은 전체 화면 안내와 같은 방식이다(`<html>` 바로 아래의 `<div role="status">` 하나, `!important` 스타일, `pointer-events: none`). 포커스를 받지 않는다. 원격 화면이 포커스를 잃으면 원본이 붙여넣기를 취소하기 때문이다. 위에서 72px 아래, 가운데다. 원본의 도구 막대는 54px(너비 720px 이하이거나 터치 화면이 있으면 62px)에서, 전체 화면 안내는 58px 에서 끝나므로 셋이 같이 떠도 겹치지 않는다.
- 원본의 DOM id 는 쓰지 않는다. 기대는 것은 `upstream/contract.json` 의 `viewer.files.upload`, `viewer.files.clipboardCommit`, `viewer.files.pasteUpload` 다. 원본이 그 요청을 바꾸면 이름과 안내만 예전으로 돌아가고 파일은 평소대로 간다.
- **다른 스크립트에 내주는 것.** `window.__tailpilotFileTransfer` 는 이미 돌았다는 표시이자 `folder-paste.js` 가 쓰는 고리다. `headersOf(xhr)` 는 올리기 요청에 붙은 헤더(이름은 소문자)를, `holdFolder(xhr)` 는 붙든 폴더 요청의 안내를 시작하는 것을, `countFolder(xhr, 보낸 수, 모두)` 는 안내의 「 12/120」을 맡는다.

### 폴더 붙여넣기

본체가 아니라 `folder-paste.js` 에 있다. 셸이 데스크톱 어디서나 `file-transfer.js` 바로 뒤에 붙여 넣는다. `window.__tailpilotFileTransfer` 가 없는 문서와 이미 실행된 문서(`window.__tailpilotFolderPaste`)에서는 아무것도 하지 않는다.

원본은 끌어 놓은 폴더는 안의 파일까지 올리지만, 붙여 넣은 폴더는 크기가 0인 파일로 보고 올린다. 스크립트가 붙여 넣은 폴더를 끌어 놓은 것과 똑같은 요청으로 올린다.

1. `paste` 이벤트를 캡처 단계의 `window` 에서 먼저 듣는다. `clipboardData.items` 의 `webkitGetAsEntry()` 가 폴더를 주면, 그 이벤트의 `clipboardData.files` 를 폴더의 자리만 빈 대역 `File` 로 바꾼 배열로 덮는다. 폴더가 없으면 손대지 않는다. 이벤트를 막지 않는다.
2. 원본이 대역을 `XMLHttpRequest.prototype.send` 로 보내면 보내지 않고 붙들어 둔다. 폴더를 끝까지 읽고, 작은 것부터 한꺼번에 둘까지 올린다. 헤더는 끌어 놓은 것과 같다. 빈 폴더는 `X-Entry-Type: directory` 와 빈 본문으로 간다. `.DS_Store` 는 없는 것으로 친다.
3. 다 올리면 붙든 요청에 `status` 200 과 `{ "path": "<전송 id>/<폴더 이름>" }` 를 채우고 `load` 를 낸다. 그다음의 `/api/clipboard` 와 V 는 원본이 보낸다.

- **살아 있다는 표시.** 원본은 진행 이벤트의 `loaded` 가 10초 동안 그대로면 끊는다. 우리 요청의 바이트가 가거나, 하나를 다 보내거나, 폴더의 목록이나 파일 하나를 읽을 때마다 붙든 요청의 `upload` 에 `progress` 를 낸다. `loaded` 는 바이트가 아니라 움직인 횟수다.
- **취소.** 원본이 붙든 요청에 `abort()` 를 부르면 우리 요청을 모두 끊고 그 요청에 `abort` 를 낸다. 보내지 않은 요청이라 엔진은 스스로 내지 않는다.
- **실패.** 첫 실패에서 나머지를 끊는다. 호스트가 거절했으면 그 답(`status`, `responseText`)을 그대로 돌려주어 원본이 까닭을 알리고, 연결이 끊겼으면 `error` 를 낸다. 파일이나 폴더를 읽지 못했으면 일부만 보내지 않고 원본의 「업로드 실패」로 끝낸다.
- **다시 붙여 넣기.** 원본은 이름, 크기, 날짜가 지난번과 같으면 다시 보내지 않는다. 폴더의 날짜는 안의 파일이 바뀌어도 그대로일 수 있어, 대역의 날짜를 붙여 넣은 때로 적는다. 그래서 언제나 다시 보낸다.
- 안내는 `file-transfer.js` 가 띄운다. 「폴더를 보내는 중: 사진 12/120」(`Sending folder 사진 12/120`), 「폴더를 보냈습니다: 사진」(`Sent folder 사진`). 숫자는 파일과 빈 폴더의 수이고, 폴더를 다 읽기 전에는 이름만 보인다. 여럿을 붙여 넣었을 때, 취소와 실패는 파일과 같다.
- 원본의 DOM id 는 쓰지 않는다. 기대는 것은 `upstream/contract.json` 의 `viewer.files.upload`, `viewer.files.clipboardCommit`, `viewer.files.folderUpload`, `viewer.files.pastedFolder` 다.

## `window.__tailpilot`

```js
window.__tailpilot = Object.freeze({
  version,                 // shim 버전 문자열
  key(code, down, mods),   // boolean
  exit(),                  // Promise<boolean>
  onNativeFullscreen(on),  // void
  onPictureInPicture(on),  // void
  injecting,               // boolean(읽기 전용). key() 가 이벤트를 보내는 동안에만 참
});
```

`window` 에 쓰기 금지, 재정의 금지로 둔다. 셸도 이 값을 읽는다. 데스크톱의 셸은 5초마다 `window.__tailpilot ? 1 : 0` 을 실행해 호스트의 문서가 살아 있는지 본다(계약 문서 7절의 「페이지 감시」). 이름을 바꾸면 셸의 `PROBE_SCRIPT`(`src-tauri/src/viewer_registry.rs`)도 같이 고친다.

본체가 돌지 않은 문서에는 이 값이 없으므로 그 물음의 답은 `0` 이다. 엔진이 스스로 그린 오류 화면, 다른 출처의 문서, HTML 이 아닌 문서(위 「형태」)가 그렇다. 셸은 호스트의 주소로 문서를 다 불러왔을 때 같은 것을 물어, 답이 `0` 이면 Viewer 가 아닌 것이 뜬 것으로 보고 그 열기를 실패로 처리한다. 사용자에게 그 문서를 보이지 않으려는 것이다.

## 원본에 기대는 것

원본이 아래를 바꾸면 고칠 곳이다. `upstream/contract.json` 과 같이 관리한다.

| 종류 | 값 | 쓰는 기능 |
| --- | --- | --- |
| DOM id | `stage` | 키 주입, 작은 창 |
| DOM id | `connection` (+ `hidden` 속성, 클래스 `failed`) | 상태 보고, 작은 창 |
| DOM id | `authForm` (+ `hidden` 속성) | 상태 보고 |
| DOM id | `screen` (`<video>`) | 상태 보고, 스트림 정보, 작은 창 |
| DOM id | `softKeyboard` (`<textarea>`) | WebKit 보정 |
| 페이지 동작 | `[hidden]` 이 화면에서 감춰진다 | 상태 보고 |
| 페이지 동작 | `new RTCPeerConnection()` 으로 연결을 만들고 `createOffer()` 를 프라미스 형태로 부른다 | 스트림 정보, WebKit 보정 |
| 페이지 동작 | `#stage` 의 `keydown`/`keyup` 처리기가 `code`, 수식 키 플래그, `getModifierState('CapsLock')` 을 읽고 `isTrusted` 를 보지 않는다 | 키 주입 |
| 페이지 동작 | 키를 DOM 의 `keydown`/`keyup` 으로 받는다(캡처 단계의 `window` 에서 먼저 삼킨 키는 원격으로 가지 않는다) | 전체 화면 단축키, Mac 의 입력 소스 전환 키 |
| DOM id | `stage` (`key-remap.js` 가 따로 가진다) | Mac 의 입력 소스 전환 키 |
| 저장 값 | `localStorage` 의 `tailremote.swapCtrlCmd`. `'1'` 이면 켜짐. 시작할 때 `getItem` 으로 한 번 읽고 바꿀 때 `setItem` 으로 적는다 | Ctrl 과 Cmd 맞바꾸기, Mac 의 입력 소스 전환 키 |
| 페이지 동작 | 켜 둔 값이고 `canSwapCtrlCmd(호스트의 OS, 터치 Viewer)` 일 때만 Control↔Meta 코드와 수식 비트 2↔8 을 바꾼다. 터치 Viewer 는 `<body>` 의 `touch-mode` 로 알린다 | Mac 의 입력 소스 전환 키 |
| 페이지 동작 | 키·포인터·휠 이벤트의 `getModifierState('CapsLock')` 을 수식 바이트 16 으로 보낸다 | Mac 의 입력 소스 전환 키 |
| 호스트 | `GET /api/status` 의 `platform` 이 Mac 에서 `'macos'` 다. Mac 호스트가 키 이름 `ControlLeft`·`Space` 를 알고 수식 비트 2 를 Control 로 넣는다 | Mac 의 입력 소스 전환 키 |
| 페이지 동작 | 이 컴퓨터의 붙여넣기 단축키를 막지 않고 `paste` 이벤트의 파일을 올린다. 창에 끌어 놓은 파일을 `window` 의 `dragenter`/`dragover`/`drop` 으로 받는다 | (shim 이 하는 일은 없다. 막지 않을 뿐이다) |
| 요청 | 파일마다 `XMLHttpRequest` 로 `POST /api/files/upload` 를 보내고 이름을 `X-Filename`·`X-Relative-Path` 헤더에 퍼센트로 적는다. 묶음은 `X-Transfer-Id`, 놓을 곳은 `X-Destination` | 보내는 파일의 이름과 안내 |
| 요청 | 클립보드로 보낼 때는 이어서 `fetch('/api/clipboard', { method: 'POST', body: '{"files":[…]}' })` 를 보낸다. 자리는 `<전송 id>/<이름>` 이다 | 보내는 파일의 이름과 안내 |
| 페이지 동작 | 붙여 넣은 파일에는 상대 경로를 붙이지 않는다. 창이 포커스를 잃으면 말없이 끊고, 10초 멈추거나 클립보드 요청이 5초 걸리면 오류를 알린다 | 보내는 파일의 이름과 안내 |
| 요청 | 끌어 놓은 폴더는 안의 파일마다 상대 경로를 붙여 작은 것부터 한꺼번에 둘까지 올리고, 빈 폴더는 `X-Entry-Type: directory` 로 올린다 | 폴더 붙여넣기 |
| 페이지 동작 | `clipboardData.files` 의 `File` 을 그대로 보낸다. 답의 `status` 와 `responseText` 만 읽고, 진행 이벤트의 `loaded` 로 살아 있는지 본다. 이름, 크기, 날짜가 지난번과 같으면 다시 보내지 않는다 | 폴더 붙여넣기 |
| 페이지 동작 | `navigator.clipboard.read`/`readText`/`writeText` 로 클립보드를 다룬다 | 클립보드 |
| 페이지 동작 | `#viewer.requestFullscreen()`, `document.exitFullscreen()`, `document.fullscreenElement`, `document.fullscreenEnabled`, `fullscreenchange` 로 전체 화면을 다룬다 | 전체 화면 |
| 페이지 동작 | `navigator.mediaCapabilities.decodingInfo({ type: 'webrtc', video })` 로 HEVC 를 판정한다 | HEVC 보정 |
| 페이지 구조 | `#screen` 이 `#stage` 안에 있고 창을 가득 채워 그려진다(`object-fit: contain`). 화면 위에 겹쳐 뜨는 것들과 `#connection` 은 `#stage` 뒤에 이어지는 형제 요소다 | 작은 창 |

요소가 없으면 그 기능만 조용히 꺼진다. 예를 들어 `#connection` 이 없어지면 `failed` 는 더 보고되지 않지만 `connected` 는 `RTCPeerConnection` 상태로 계속 판정한다.

## 디버깅

1. 설정에 `debug: true` 를 넣는다. 콘솔에 `[tailpilot]` 로 시작하는 `console.debug` 줄이 나온다. 브라우저 콘솔에서 Verbose(디버그) 단계를 켜야 보인다.
   - `installed: <기능>` / `skipped: <기능> <오류>`: 기능을 넣었는지, 왜 건너뛰었는지.
   - `report {...}`: 보낸 상태. `viewer_report failed`: 다리가 거절함. `early report {...}` 와 `early viewer_report failed` 는 이른 보고의 같은 두 줄이다.
   - `falling back after <오류>`: 다리나 원래 구현이 실패해 다음 후보로 넘어감.
2. Viewer 창의 웹 검사기를 연다. 여는 방법은 셸 쪽 설정에 달려 있다. 원본이 `#stage` 의 우클릭 메뉴를 막으므로 화면 위에서는 우클릭으로 열 수 없다.
3. 콘솔에서 직접 확인한다.

   ```js
   window.__tailpilot.version;                      // shim 이 들어왔는지
   window.__TAILPILOT_CONFIG__;                     // 셸이 넘긴 설정
   location.origin === __TAILPILOT_CONFIG__.origin; // 출처가 맞는지
   document.contentType;                            // 'text/html' 이 아니면 본체가 돌지 않는다
   location.protocol;                               // 'http:' 나 'https:' 가 아니면 본체가 돌지 않는다
   document.readyState;                             // shim 이 들어올 때 'loading' 이면 이른 보고를 하나 보내고, 상태 보고는 DOMContentLoaded 뒤에 나간다
   window.__tailpilot.key('KeyA', true, 0);         // true 면 #stage 에 전달됨
   window.__tailpilot.key('KeyA', false, 0);
   await navigator.clipboard.readText();            // 네이티브 클립보드 글자
   document.fullscreenEnabled;                      // 전체 화면 연결이 들어왔는지
   localStorage.getItem('tailremote.swapCtrlCmd');  // '1' 이면 Ctrl 과 Cmd 맞바꾸기를 켜 둔 창이다
   window.__tailpilotKeyRemap;                      // true 면 key-remap.js 가 들어왔다(Windows, 설정이 켜진 창)
   window.__tailpilotFileTransfer;                  // 객체가 있으면 file-transfer.js 가 들어왔다(데스크톱)
   window.__tailpilotFolderPaste;                   // true 면 folder-paste.js 가 들어왔다(데스크톱)
   ```

4. `window.__tailpilot` 이 없으면 위 「형태」의 여섯 조건을 차례로 본다. 가장 흔한 원인은 출처 불일치다.

## 테스트

```sh
pnpm vitest run shim
```

`shim/__tests__/` 의 테스트는 테스트마다 새 jsdom 창을 만들고, 설정과 가짜 `window.__TAURI_INTERNALS__.invoke` 를 넣은 뒤 shim 원문을 그 창 안에서 실행한다(`harness.js`). jsdom 에 없는 `RTCPeerConnection`, Fullscreen API, `navigator.clipboard`, `mediaCapabilities` 는 가짜로 채운다.

jsdom 은 HTML·XML 이 아닌 종류의 문서를 만들지 못하고(만들 때 던진다), 문서를 만들자마자 `readyState` 가 `interactive` 다. 그래서 문서의 종류와 읽는 중인 문서는 `harness.js` 의 `setContentType`, `setReadyState` 로 값만 덮어쓰고, 다 읽은 순간은 `finishParsing` 이 `DOMContentLoaded` 를 직접 내서 만든다. jsdom 은 가짜 시계를 처음 돌릴 때 스스로 `DOMContentLoaded` 를 내므로, `setReadyState` 는 `loading` 으로 둘 때 그 이벤트가 문서에 닿지 않게 막는다. 읽다 말고 떠나는 문서는 `abandonParsing` 이 만든다(`readyState` 를 `complete` 로 바꾸고 `readystatechange` 만 낸다).

| 파일 | 내용 |
| --- | --- |
| `guards.test.js` | 출처 확인, http(s) 가 아닌 문서(설정의 출처가 그 문서의 `"null"` 과 같아도 아무것도 넣지 않고 보내지 않는다), 문서의 종류(HTML 이 아니면 아무것도 넣지 않고 셸의 물음에 `0` 을 답한다. 읽는 중이어도 이른 보고가 없다), 중복 실행, 공개 API, 요소·다리가 없을 때, 원문 제약 |
| `report.test.js` | 단계 판정, 디바운스, 중복 제거, 보고마다 실리는 `origin`(`location.origin` 그대로), 읽는 중인 문서(이른 보고 하나: 설치하는 자리에서, 문서마다 한 번, 상태를 싣지 않고, 거절돼도 다시 보내지 않는다. 상태 보고는 없음, 읽다 말고 떠날 때도 없음, `DOMContentLoaded` 때 한 번, `failed` 인 첫 보고), `pagehide`, `pageshow` |
| `stream.test.js` | `RTCPeerConnection` 감싸기, 스트림 정보 |
| `clipboard.test.js` | 보안 컨텍스트 유무, 다리 실패 시 되돌리기, `read`/`write` |
| `fullscreen.test.js` | 요청·해제 흐름, `onNativeFullscreen`, 원래 구현으로 되돌리기 |
| `patches.test.js` | SDP 줄 제거, `#softKeyboard` 보호, `decodingInfo` |
| `key.test.js` | 키 이벤트 필드, `exit` |
| `pip.test.js` | 작은 창인 동안 가리기와 되돌리기, 구조가 다르거나 엔진이 받지 않을 때 |
| `shortcut.test.js` | `fullscreen-shortcut.js`: 단축키로 켜고 끄기, 원본에 닿지 않는 것, 단축키가 아닌 키, 셸이 넣은 키, 안내의 글·시간·모양, 본체가 없는 문서, 원문 제약. `key-remap.js` 를 같이 넣은 묶음으로 한 번 더 돈다 |
| `swap.test.js` | Ctrl 과 Cmd 맞바꾸기: 값을 적는 때와 순서, 덮어쓰기, 값이 없거나 참·거짓이 아닐 때, 다른 출처와 하위 프레임, 저장소를 쓸 수 없을 때 |
| `key-remap.test.js` | `key-remap.js`: Caps Lock 과 한/영 키가 Control+Space 로 나가는 것(Viewer 가 맞바꾸든 아니든, 패널에서 바꾼 뒤, 터치 Viewer, 오래된 Viewer), 삼키는 범위, 수식 키와 같이 눌렀을 때, Caps Lock 상태 가리기, 호스트를 알기 전과 Mac 이 아닐 때, 다시 묻기, 다른 스크립트와 같이 돌 때, 원문 제약 |
| `file-transfer.test.js` | `file-transfer.js`: 풀린 이름이 두 헤더와 클립보드 본문에서 완성형으로 나가는 것, 이미 완성형이거나 풀리지 않는 값과 다른 요청이 그대로인 것, 안내의 글·시간·자리, 여러 파일, 끌어 놓기에는 뜨지 않는 것, 취소와 실패, 본체가 없는 문서, 원문 제약 |
| `folder-paste.test.js` | `folder-paste.js`: 하위 폴더와 빈 폴더, 헤더와 차례, 한꺼번에 올리는 수, 완성형 이름, `.DS_Store`, 파일과 섞거나 폴더 둘을 붙여 넣은 것, 다시 붙여 넣기, 취소와 실패, 원본의 시계, 안내, 폴더가 없는 붙여넣기가 그대로인 것, 원문 제약 |
| `files.test.js` | 파일 보내기를 막지 않는 것: 본체와 `key-remap.js`, `fullscreen-shortcut.js` 가 클립보드·끌어 놓기 이벤트를 듣지 않고, 플랫폼마다 넣는 묶음에서 붙여넣기 단축키와 `paste`·`drop` 이벤트가 기본 동작이 막히지 않은 채 원본에 닿는다 |
| `fake-page.js` | 테스트가 아니다. 원본 v2.5.0 이 키와 포인터를 원격으로 보내는 부분(`web/app.js`, `web/input.js`, `web/input-soft-keyboard.js`)을 줄여 옮긴 것이고, `key-remap.test.js` 가 원격에 나가는 프레임을 보는 데 쓴다 |
| `fake-paste.js` | 테스트가 아니다. 엔진의 파일과 폴더, 요청의 대역과, 원본 v2.5.0 이 붙여 넣은 파일을 올리는 부분(`web/clipboard-data.js`, `web/transfer-clipboard.js`, `web/transfer-queue.js`)을 줄여 옮긴 것이고, `folder-paste.test.js` 가 쓴다 |

## 알려진 한계

- 다리로 주고받는 클립보드는 글자뿐이다. WebKit 에서는 `read()` 로 이미지를 읽지 않는다. 로컬 이미지 붙여넣기는 원본의 붙여넣기 이벤트 경로(실제 `⌘V`)로만 된다.
- 키 주입은 `repeat` 을 항상 `false` 로 보낸다.
- 전체 화면 단축키와 안내는 jsdom 에서만 확인했다. WebView2 에서 눌러 본 적이 없다. 원격에서 Ctrl+Alt+Enter 를 쓰는 프로그램에는 Windows 와 Linux 의 이 창으로 그 키를 보낼 수 없다.
- Ctrl 과 Cmd 맞바꾸기는 통째로 바꾸는 것이다. 단축키마다 뜻을 옮기지 않는다. Windows 에서 Mac 을 조종할 때 진짜 Control(터미널의 Control+C 등)은 Windows 키 자리로 가는데, Windows 가 그 키의 조합을 대부분 스스로 쓴다. 그 창에서만 끄려면 Viewer 의 패널에 있는 같은 항목을 쓴다. v2.3.0 보다 오래된 호스트에서는 아무것도 바뀌지 않는다.
- Mac 의 입력 소스 전환 키는 jsdom 에서만 확인했다(가짜 페이지와, 원본 v2.4.0 과 v2.5.0 의 `web/input.js` 를 그대로 올린 jsdom). WebView2 에서 Caps Lock 과 한/영 키가 어떤 `code`·`key` 로 오는지, 호스트가 넣은 Control+Space 로 macOS 가 입력 소스를 바꾸는지는 해 보지 않았다. Mac 에서 「이전 입력 소스 선택」(⌃Space) 단축키가 꺼져 있으면 한/영은 바뀌지 않고 Control+Space 가 Mac 의 앱으로 간다(편집기에서는 자동 완성 같은 다른 일을 할 수 있다).
- 그 키가 켜져 있는 동안 Windows 에서 Mac 으로 Caps Lock 을 보낼 수 없고, 이 PC 의 Caps Lock 표시등은 누를 때마다 바뀐다. Shift, Ctrl, Alt, Windows 키와 같이 누른 Caps Lock 은 아무것도 보내지 않는다.
- 원본이 「Ctrl / Cmd 바꾸기」의 조건이나 저장 방법을 바꾸면 `key-remap.js` 가 Mac 에 Command+Space 를 보낼 수 있다. `upstream/contract.json` 의 `viewer.keys.*` 가 검증한 태그에서 그것을 붙잡지만, 쓰는 사람의 호스트가 그보다 새 버전이면 TailPilot 을 고쳐 내기 전까지 그럴 수 있다. 그때는 설정에서 이 키를 끈다.
- HTML 이 아닌 문서를 가려내는 것과 읽는 중에 보고하지 않는 것은 jsdom 에서 값을 덮어쓴 테스트와, 데스크톱 Chrome 한 곳에서만 확인했다. Chrome 에서는 원본 v2.4.0 의 `web/` 을 원본 호스트와 같은 종류(`text/html; charset=utf-8`, `nosniff`)로 내려주고 shim 을 문서가 시작될 때 넣었다. Viewer 문서는 `document.contentType` 이 `text/html` 이었고 첫 보고가 `DOMContentLoaded` 때 한 번 나갔다. 본문을 1.5초 늦게 준 문서는 그동안 보고가 없었고, 그 문서를 읽는 중에 떠났을 때도 없었다. 429 와 JSON 본문은 문서로 떴고(`application/json`) shim 은 아무것도 넣지 않았다. 앱이 실제로 쓰는 엔진(WKWebView, WebView2, Android WebView)에서는 해 보지 않았다. 그 엔진들이 JSON 이나 글자뿐인 답을 문서로 띄우는지 내려받기로 넘기는지, 띄울 때 `document.contentType` 이 무엇인지, 그 문서에 스크립트를 넣기는 하는지, 읽는 중인 문서를 떠날 때 `DOMContentLoaded` 가 오지 않는지는 확인하지 않았다. 호스트가 Viewer 를 `text/html` 이나 `application/xhtml+xml` 이 아닌 종류로 내려주면 그 Viewer 는 열리지 않는다(원본 v2.4.0 의 macOS, Windows, Linux 호스트는 `text/html; charset=utf-8` 로 준다).
- 이른 보고와 보고의 `origin` 은 jsdom 에서만 확인했다. 앱이 쓰는 엔진에서, 문서가 시작될 때 넣은 스크립트가 도는 그 순간에 다리(`window.__TAURI_INTERNALS__.invoke`)가 이미 있는지, 그때 보낸 호출이 셸에 닿는지는 해 보지 않았다. Tauri 는 자기 스크립트를 셸이 넣는 스크립트보다 먼저 넣으므로(tauri 2.13 의 `manager/webview.rs`) 있을 것으로 본다. 다리가 아직 없으면 이른 보고는 조용히 빠지고, 데스크톱의 창은 예전처럼 `DOMContentLoaded` 의 보고에 보인다(그때는 주사율이 60 으로 잡힐 수 있다). 엔진의 오류 화면에서 `location.protocol` 과 `location.origin` 이 무엇인지도 Chromium 의 알려진 값(`chrome-error:`, `"null"`)으로 적었을 뿐 세 엔진에서 읽어 보지 않았다.
- 파일을 올리는 것은 원본이고 shim 은 이름만 고친다. 붙여 넣은 폴더만 shim 이 올린다. 붙여넣기와 끌어 놓기에서 확인한 것은 계약 문서 7절의 「파일 보내기」에 있다.
- 같은 파일을 바꾸지 않고 다시 붙여 넣으면 안내가 뜨지 않는다. 원본이 앞서 보낸 것과 이름·크기·고친 시각이 같으면 다시 올리지 않고 V 만 보내기 때문이다. 원격의 클립보드에 그 파일이 그대로 있으므로 붙여넣기는 된다.
- 이름과 안내는 jsdom 과, 데스크톱 Chrome 에서 원본 v2.4.0 의 `web/transfer-queue.js` 를 그대로 불러 가짜 호스트에 올려 본 것(풀린 한글 이름의 파일과 폴더, 여러 파일, 취소, 호스트의 거절, 1920px 과 560px 너비에서의 자리), 그리고 macOS(27)에서 띄운 확인용 빌드의 Viewer 창으로 확인했다(풀린 한글 이름의 파일을 ⌘V 로 붙여 넣기, 2초 걸리는 파일의 퍼센트와 끝났다는 글, 앱을 옮겨 갔을 때의 취소). WebView2 와 실제 호스트에서는 해 보지 않았다.
- 폴더를 붙여 넣어 보내는 동안 원격으로 가는 키와 마우스 입력이 모두 기다린다. 원본이 붙여넣기가 끝날 때까지 입력을 줄 세우기 때문이고, 큰 폴더면 그만큼 길다. 끌어 놓기에는 이 한계가 없다.
- WebKit 은 폴더 안의 숨긴 파일(점으로 시작하는 이름)과 심볼릭 링크를 목록에 넣지 않는다. macOS 에서 폴더를 붙여 넣거나 끌어 놓으면 그것들은 말없이 빠진다(WKWebView, macOS 27 에서 쟀다).
- 폴더 붙여넣기는 jsdom 과 WKWebView(원본 v2.4.0 의 웹 코드와 가짜 호스트)에서 확인했다. WebView2 와 실제 호스트에서는 해 보지 않았다. 엔진이 폴더라고 알려 주지 않으면 원본이 하던 대로 크기가 0인 파일로 간다.
- 완성형으로 바꾸기 전에 이미 자모로 풀린 채 저장된 원격의 파일은 그대로다. 원격에서 이 기기로 받는 파일의 이름은 고치지 않는다.
- 실제 TailRemote 호스트에 붙여 본 적은 없다. 창 없는 WKWebView(macOS 27.3)와 헤드리스 Chrome 에서 가짜 페이지로 각 기능이 엔진 위에서 동작하는 것까지만 확인했다.

## 출처

WebKit 보정과 클립보드·키 주입 방식의 일부는 MIT 라이선스 프로젝트에서 옮겼다. [NOTICE.md](NOTICE.md) 를 본다.
