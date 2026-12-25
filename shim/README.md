# Viewer shim

`viewer-shim.js` 는 TailRemote 호스트가 내려준 Viewer 페이지에 TailPilot 셸이 주입하는 스크립트다. 계약은 [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) 4절(DOM id)과 7절(설정, 명령, 기능)에 있다. 이 문서는 기능마다 무엇을 하는지, 원본의 어디에 기대는지, 어떻게 디버깅하는지를 적는다.

## 형태

- 고전 스크립트 한 개다. ES2020 문법만 쓰고 `import`/`export` 와 빌드 단계가 없다. 그래서 파일을 나누지 않았다.
- 셸이 설정(`window.__TAILPILOT_CONFIG__ = {...}`)을 앞에 붙여 문서 시작 시점에 넣는다. 페이지를 옮길 때마다 다시 실행된다. DOM 이 아직 없어도 된다.
- 다음 중 하나라도 해당하면 아무것도 하지 않고 끝낸다.
  - 설정이 없다.
  - `location.origin` 이 `config.origin` 과 다르다. 대소문자와 기본 포트 표기(`:443`, `:80`)의 차이는 같은 출처로 본다.
  - 최상위 문서가 아니다(Windows 는 하위 프레임에도 주입한다).
  - 같은 문서에서 이미 실행됐다(`window.__tailpilot` 이 있다).
- 기능마다 따로 `try`/`catch` 로 감싼다. 하나가 실패해도 나머지와 Viewer 는 그대로 동작한다. 페이지로 예외를 던지지 않는다.
- Viewer 에 요소를 넣지 않고, 원본 요소를 옮기지 않는다. 가리는 것은 하나뿐이다. Android 에서 앱이 작은 창(PIP)인 동안 원격 화면 위에 겹쳐 뜨는 것들이고, 작은 창에서 나오면 되돌린다(아래 「작은 창」).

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
| `debug` | `true` 면 `console.debug` 로 기록을 남긴다 |

기능은 값이 정확히 `true` 일 때만 켜진다. 상태 보고, `RTCPeerConnection` 추적, 키 주입, 나가기, 작은 창은 끄는 설정이 없다. `deviceId`, `platform` 은 읽지 않는다.

## 네이티브 다리

네이티브 호출은 `bridge(command, args)` 한 함수로만 한다. `window.__TAURI_INTERNALS__.invoke` 를 부를 때마다 새로 찾는다. 다리가 없거나 거절하면 기능마다 브라우저의 원래 동작으로 돌아간다. 예외는 WebKit 의 클립보드 읽기 하나다(아래 「클립보드」).

| 명령 | 인자 | 기대하는 결과 |
| --- | --- | --- |
| `viewer_report` | `{ phase, title, codec, width, height, fps }` | 없음 |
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
- 원본은 인증이 필요할 때 `#connection` 에 `failed` 를 붙이고 `#authForm` 을 보인다. 그래서 `auth` 를 먼저 판정한다.
- 거는 곳: 문서 전체의 `MutationObserver`(`hidden`·`class` 속성, 자식 목록, 글자 변경), `RTCPeerConnection` 의 `connectionstatechange`, 문서 캡처 단계의 `playing`·`pause`·`emptied`·`ended`, `DOMContentLoaded`, `pageshow`(뒤로 가기 캐시에서 되살아났을 때). `document.title` 변경은 `<title>` 의 변경으로 같은 관찰자에 들어온다.
- 변화가 생기면 250ms 뒤에 한 번 평가한다. 그 사이의 변화는 한 번으로 합친다. 마지막으로 보낸 내용과 같으면 보내지 않는다.
- 보고가 실패하면 그 내용을 잊어서, 다음 평가 때 같은 상태라도 다시 보낸다.
- 뒤로 가기 캐시에서 되살아난 문서(`pageshow` 의 `persisted`)는 같은 상태라도 한 번 다시 보낸다. 셸이 떠날 때 이 Viewer 를 닫힌 것으로 처리했을 수 있기 때문이다.
- `pagehide` 때는 기다리지 않고 그 순간의 상태를 한 번 더 보낸다. 도착은 보장되지 않는다. shim 은 `opening`, `closed` 를 보내지 않는다. 그 두 단계는 셸이 창을 열고 닫을 때 정한다.
- `title` 은 `document.title` 이고 비어 있으면 `null` 이다.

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
- CSS 의 `:fullscreen` 은 바뀌지 않는다. v2.4.0 원본 CSS 는 `:fullscreen` 을 쓰지 않는다.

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

## `window.__tailpilot`

```js
window.__tailpilot = Object.freeze({
  version,                 // shim 버전 문자열
  key(code, down, mods),   // boolean
  exit(),                  // Promise<boolean>
  onNativeFullscreen(on),  // void
  onPictureInPicture(on),  // void
});
```

`window` 에 쓰기 금지, 재정의 금지로 둔다.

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
| 페이지 동작 | `navigator.clipboard.read`/`readText`/`writeText` 로 클립보드를 다룬다 | 클립보드 |
| 페이지 동작 | `#viewer.requestFullscreen()`, `document.exitFullscreen()`, `document.fullscreenElement`, `document.fullscreenEnabled`, `fullscreenchange` 로 전체 화면을 다룬다 | 전체 화면 |
| 페이지 동작 | `navigator.mediaCapabilities.decodingInfo({ type: 'webrtc', video })` 로 HEVC 를 판정한다 | HEVC 보정 |
| 페이지 구조 | `#screen` 이 `#stage` 안에 있고 창을 가득 채워 그려진다(`object-fit: contain`). 화면 위에 겹쳐 뜨는 것들과 `#connection` 은 `#stage` 뒤에 이어지는 형제 요소다 | 작은 창 |

요소가 없으면 그 기능만 조용히 꺼진다. 예를 들어 `#connection` 이 없어지면 `failed` 는 더 보고되지 않지만 `connected` 는 `RTCPeerConnection` 상태로 계속 판정한다.

## 디버깅

1. 설정에 `debug: true` 를 넣는다. 콘솔에 `[tailpilot]` 로 시작하는 `console.debug` 줄이 나온다. 브라우저 콘솔에서 Verbose(디버그) 단계를 켜야 보인다.
   - `installed: <기능>` / `skipped: <기능> <오류>`: 기능을 넣었는지, 왜 건너뛰었는지.
   - `report {...}`: 보낸 상태. `viewer_report failed`: 다리가 거절함.
   - `falling back after <오류>`: 다리나 원래 구현이 실패해 다음 후보로 넘어감.
2. Viewer 창의 웹 검사기를 연다. 여는 방법은 셸 쪽 설정에 달려 있다. 원본이 `#stage` 의 우클릭 메뉴를 막으므로 화면 위에서는 우클릭으로 열 수 없다.
3. 콘솔에서 직접 확인한다.

   ```js
   window.__tailpilot.version;                      // shim 이 들어왔는지
   window.__TAILPILOT_CONFIG__;                     // 셸이 넘긴 설정
   location.origin === __TAILPILOT_CONFIG__.origin; // 출처가 맞는지
   window.__tailpilot.key('KeyA', true, 0);         // true 면 #stage 에 전달됨
   window.__tailpilot.key('KeyA', false, 0);
   await navigator.clipboard.readText();            // 네이티브 클립보드 글자
   document.fullscreenEnabled;                      // 전체 화면 연결이 들어왔는지
   ```

4. `window.__tailpilot` 이 없으면 위 「형태」의 네 조건을 차례로 본다. 가장 흔한 원인은 출처 불일치다.

## 테스트

```sh
pnpm vitest run shim
```

`shim/__tests__/` 의 테스트는 테스트마다 새 jsdom 창을 만들고, 설정과 가짜 `window.__TAURI_INTERNALS__.invoke` 를 넣은 뒤 shim 원문을 그 창 안에서 실행한다(`harness.js`). jsdom 에 없는 `RTCPeerConnection`, Fullscreen API, `navigator.clipboard`, `mediaCapabilities` 는 가짜로 채운다.

| 파일 | 내용 |
| --- | --- |
| `guards.test.js` | 출처 확인, 중복 실행, 공개 API, 요소·다리가 없을 때, 원문 제약 |
| `report.test.js` | 단계 판정, 디바운스, 중복 제거, `pagehide`, `pageshow` |
| `stream.test.js` | `RTCPeerConnection` 감싸기, 스트림 정보 |
| `clipboard.test.js` | 보안 컨텍스트 유무, 다리 실패 시 되돌리기, `read`/`write` |
| `fullscreen.test.js` | 요청·해제 흐름, `onNativeFullscreen`, 원래 구현으로 되돌리기 |
| `patches.test.js` | SDP 줄 제거, `#softKeyboard` 보호, `decodingInfo` |
| `key.test.js` | 키 이벤트 필드, `exit` |
| `pip.test.js` | 작은 창인 동안 가리기와 되돌리기, 구조가 다르거나 엔진이 받지 않을 때 |

## 알려진 한계

- 다리로 주고받는 클립보드는 글자뿐이다. WebKit 에서는 `read()` 로 이미지를 읽지 않는다. 로컬 이미지 붙여넣기는 원본의 붙여넣기 이벤트 경로(실제 `⌘V`)로만 된다.
- 키 주입은 `repeat` 을 항상 `false` 로 보낸다.
- 실제 TailRemote 호스트에 붙여 본 적은 없다. 창 없는 WKWebView(macOS 27.3)와 헤드리스 Chrome 에서 가짜 페이지로 각 기능이 엔진 위에서 동작하는 것까지만 확인했다.

## 출처

WebKit 보정과 클립보드·키 주입 방식의 일부는 MIT 라이선스 프로젝트에서 옮겼다. [NOTICE.md](NOTICE.md) 를 본다.
