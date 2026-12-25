# 제3자 고지

TailPilot 이 방식을 옮겨 왔거나 실행 중에 기대는 다른 프로젝트의 출처와 라이선스를 적는다. TailPilot 자체의 라이선스는 [LICENSE](LICENSE)(MIT)다. 배포 파일에 컴파일되어 들어가는 Rust 크레이트, npm 패키지, Android 라이브러리는 맨 아래 「앱에 함께 묶이는 라이브러리」에 라이선스별로 정리했다.

## ethan-trackit/tailremote-viewer

- 저장소: <https://github.com/ethan-trackit/tailremote-viewer>
- 라이선스: MIT
- 살펴본 판: 커밋 `d989d6f` (2026-12-23)
- 쓰는 곳: `shim/viewer-shim.js`

TailRemote 의 Viewer 를 macOS 의 WKWebView 에 띄우는 macOS 전용 앱이다. TailPilot 의 주입 스크립트는 이 프로젝트의 아래 방식을 옮겼다. 코드를 그대로 가져오지는 않았고, 같은 일을 하는 로직을 다시 썼다. 참고한 파일과 자세한 내용은 [shim/NOTICE.md](shim/NOTICE.md) 에 있다.

- `createOffer` 가 만든 SDP 에서 playout-delay 확장 줄 지우기
- 포커스가 없는 `#softKeyboard` 의 `setSelectionRange` 호출 무시하기
- 클립보드 읽기를 웹 엔진에 맡기지 않고 네이티브 쪽에서 하기(WebKit 의 「붙여넣기」 확인을 피한다)
- `#stage` 에 합성 `KeyboardEvent` 를 보내 키를 주입하기(수식 키를 비트 합으로 넘긴다)

저작권 표시와 라이선스 전문:

```text
MIT License

Copyright (c) 2026 Ethan

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## TailRemote

- 저장소: <https://github.com/LewisOrton/tailremote>
- 라이선스: AGPL-3.0

TailPilot 은 TailRemote 의 소스나 실행 파일을 담지 않고 다시 배포하지 않는다. 원격 화면(Viewer)은 쓰는 사람의 TailRemote 호스트가 실행 중에 직접 내려주며, TailPilot 은 그 페이지를 앱 창에 열 뿐이다. TailRemote 의 이름과 아이콘은 그 프로젝트의 것이다. TailPilot 은 앱의 이름과 아이콘에 그것을 쓰지 않고, 어떤 호스트에 접속하는 앱인지 설명할 때만 그 이름을 적는다.

## Tailscale

- 사이트: <https://tailscale.com>

TailPilot 은 Tailscale 의 코드를 담지 않는다. 사용자가 설치한 Tailscale 의 CLI 를 실행하고(데스크톱), Tailscale 앱에 연결을 요청할 뿐이다(Android). Tailscale 이라는 이름은 그 회사의 것이고, 무엇과 함께 쓰는 앱인지 설명할 때만 적는다.

## 앱에 함께 묶이는 라이브러리

배포 파일(`.dmg`, `.exe`, `.apk`)에는 아래 라이브러리가 컴파일되어 들어간다. GPL, AGPL, LGPL 로만 배포되는 것은 없다.

이 라이브러리들의 저작권 표시와 라이선스 전문은 [licenses/THIRD_PARTY_LICENSES.txt](licenses/THIRD_PARTY_LICENSES.txt) 한 파일에 모았고, 이 파일이 모든 배포 파일에 들어 있다. 세 배포 파일에 같은 파일을 넣으므로, 그 배포 파일에는 들어 있지 않은 라이브러리도 함께 적혀 있다.

| 배포 파일 | 파일이 있는 곳 |
| --- | --- |
| macOS (`.dmg` 와 `.app.tar.gz` 안의 `TailPilot.app`) | `TailPilot.app/Contents/Resources/THIRD_PARTY_LICENSES.txt` |
| Windows (설치 파일) | 설치한 폴더의 `tailpilot.exe` 옆. 설치할 때 폴더를 바꾸지 않았으면 `%LOCALAPPDATA%\TailPilot` 이다 |
| Android (`.apk`) | APK 안의 `assets/THIRD_PARTY_LICENSES.txt`. APK 는 zip 형식이라 압축 푸는 도구로 꺼낸다. 앱 화면에서 여는 메뉴는 아직 없다 |
| GitHub 릴리스 | 설치 파일 옆에 `THIRD_PARTY_LICENSES.txt` 로 붙는다 |

Tauri 가 `src-tauri/tauri.conf.json` 의 `bundle.resources` 를 두는 자리다(Tauri CLI 2.13.1: macOS 는 `Contents/Resources`, NSIS 설치 파일은 설치 폴더, Android 는 `assets`).

파일에는 다음이 들어 있다.

- TailPilot 자체의 라이선스([LICENSE](LICENSE))
- 아래의 Rust 크레이트, npm 패키지, Android 라이브러리
- Rust 표준 라이브러리(MIT 또는 Apache-2.0. Apache-2.0 으로 싣는다)
- Windows 빌드에 `webview2-com-sys` 크레이트가 정적으로 링크하는 Microsoft 의 WebView2 로더(BSD 형식 라이선스. 그 크레이트의 라이선스에는 들어 있지 않아 [licenses/WebView2-SDK-LICENSE.txt](licenses/WebView2-SDK-LICENSE.txt) 에 따로 둔다)
- 위의 ethan-trackit/tailremote-viewer 고지

### Rust 크레이트

목록은 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 이 `Cargo.lock` 에서 만든다. 세 대상(`aarch64-apple-darwin`, `x86_64-pc-windows-msvc`, `aarch64-linux-android`)의 앱 셸(`tailpilot`)이 쓰는 크레이트를 합친 것이고, 빌드 스크립트와 테스트에만 쓰는 크레이트는 뺀다. 실행 파일에 들어가는 크레이트는 모두 들어 있고(생성할 때 `cargo tree` 와 대조한다), 컴파일할 때만 도는 매크로 쪽 크레이트도 대부분 들어 있다. 개수는 파일의 2절에 있다.

라이선스를 고를 수 있는 크레이트(「MIT 또는 Apache-2.0」 등)는 아래 표의 위쪽 라이선스로 쓴다. 받아들이는 라이선스는 이 표가 전부이고 `licenses/about.toml` 의 `accepted` 와 같다. 다른 라이선스만 가진 크레이트가 들어오면 생성이 실패한다.

| 라이선스 | 크레이트 (v0.1.1 기준) |
| --- | --- |
| MIT | Tauri, wry, tokio, serde, reqwest 를 비롯한 대부분 |
| Apache-2.0 | `tao`, `sync_wrapper`, `dunce`, `ryu`, `moxcms`, `pxfm`, `dpi`(MIT 와 함께), `ring`(ISC 와 함께) |
| Unicode-3.0 | ICU4X(`icu_*`, `zerovec`, `yoke`, `tinystr`, `litemap`, `writeable`, `zerotrie`, `zerofrom`, `potential_utf`)과 `unicode-ident`(MIT 와 함께) |
| MPL-2.0 | `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext` |
| BSD-3-Clause | `subtle`, `alloc-no-stdlib`, `alloc-stdlib`, `brotli-decompressor`, `brotli`(MIT 와 함께) |
| ISC | `rustls-webpki`, `untrusted`, `ring`(Apache-2.0 과 함께) |
| BSL-1.0 | `clipboard-win`, `error-code` (Windows 에만 들어간다) |
| Zlib | `foldhash` |
| CDLA-Permissive-2.0 | `webpki-roots` (Mozilla 의 루트 인증서 목록) |

본문은 크레이트 꾸러미 안의 라이선스 파일에서 가져온다. 몇 가지는 따로 다룬다.

- 꾸러미에 라이선스 파일이 없고 원본 저장소에만 있는 크레이트(`jni-sys-macros`, `webview2-com` 계열, `alloc-stdlib`)는 저장소의 파일을 받아 쓴다(`licenses/about.toml` 의 `clarify`).
- 꾸러미에도 저장소에도 저작권 표시가 없는 크레이트(`objc2` 계열, `ndk` 계열, `cesu8`)는 라이선스의 표준 본문을 싣고, 꾸러미 정보에 적힌 작성자를 옆에 적는다.
- 크레이트가 따로 실어 보내는 고지 파일(`crossbeam-channel` 의 `LICENSE-THIRD-PARTY`)은 그대로 싣는다.

**MPL-2.0 크레이트.** 다섯 개 모두 고치지 않고 crates.io 에 공개된 그대로 쓴다. Tauri 가 끌어오는 의존성이다(`cssparser`, `selectors`, `dtoa-short` 는 `tauri-utils` 의 HTML 처리, `option-ext` 는 `dirs`). MPL-2.0 은 파일 단위 라이선스라서 TailPilot 의 코드에는 미치지 않는다. 소스는 crates.io 와 각 저장소에서 받을 수 있다: <https://github.com/servo/rust-cssparser>, <https://github.com/servo/stylo>, <https://github.com/upsuper/dtoa-short>, <https://github.com/soc/option-ext>. 배포 파일 안의 파일에도 3절에 버전별 주소가 적혀 있다.

### npm 패키지 (첫 화면)

| 패키지 | 버전 | 라이선스 |
| --- | --- | --- |
| `react`, `react-dom` | 19.3.1 | MIT |
| `scheduler` | 0.28.0 | MIT |
| `@tauri-apps/api` | 2.13.0 | Apache-2.0 또는 MIT (MIT 로 쓴다) |

### Android 라이브러리 (APK 에만)

모두 Apache-2.0 이다.

- 앱의 `build.gradle.kts` 가 부르는 것: AndroidX(`webkit` 1.14.0, `appcompat` 1.7.1, `activity-ktx` 1.10.1, `lifecycle-process` 2.10.0), Material Components 1.12.0, Kotlin 표준 라이브러리 2.2.10
- Tauri 와 그 플러그인의 Android 모듈이 부르는 것: AndroidX(`core-ktx`, `browser`), Jackson 2.15.3(`jackson-databind`, `jackson-datatype-json-org`)
- 이것들이 끌어오는 것: 그 밖의 AndroidX 라이브러리, kotlinx.coroutines, kotlinx.serialization, JetBrains 와 JSpecify 의 annotations, Guava ListenableFuture, Error Prone annotations

파일의 목록에는 위의 두 묶음이 Gradle 파일에 적힌 버전으로 들어가고, 셋째 묶음은 계열 이름으로 적힌다(Gradle 을 돌려야 알 수 있는 목록이다). Jackson 의 jar 는 `NOTICE` 를 싣고 있어서 그 글을 [licenses/android-notices.txt](licenses/android-notices.txt) 에 옮겨 두고 파일에 넣는다.

### 파일을 다시 만드는 법

`licenses/THIRD_PARTY_LICENSES.txt` 는 손으로 고치지 않는다. 아래가 바뀌면 다시 만들어 같이 커밋한다.

- `Cargo.lock`
- 앱에 실리는 npm 패키지(`package.json` 의 `dependencies` 와 그 의존성)의 버전
- Android 의 `build.gradle.kts` 가 부르는 라이브러리
- `LICENSE`, `licenses/` 의 다른 파일, 이 문서의 ethan-trackit/tailremote-viewer 라이선스 전문

```sh
# 한 번만: 생성 도구. 본문을 찾는 방식이 버전마다 달라질 수 있어 이 버전에 묶어 둔다.
cargo install --locked cargo-about@0.9.3 --features cli

# 다시 만든다. 크레이트 몇 개의 라이선스 파일을 GitHub 에서 받으므로 네트워크가 필요하다.
pnpm licenses:generate

# 커밋된 파일이 지금의 입력으로 만든 것인지 본다. cargo 가 필요 없다.
pnpm licenses:check
```

같은 검사가 `pnpm test` 에 들어 있어서(`scripts/__tests__/third-party-licenses.cli.test.mjs`), 다시 만들지 않고 의존성만 바꾸면 CI 가 실패한다. 검사는 파일 끝의 생성 기록(입력 파일의 해시, npm 과 Android 의 버전 목록, 본문의 해시)을 지금의 값과 견준다. 같은 입력으로 다시 만들면 바이트까지 같은 파일이 나온다.

npm 패키지의 버전과 본문은 `node_modules` 에서 읽는다. 설치된 것이 `pnpm-lock.yaml` 과 다르면 검사도 생성도 그 사실을 알리고 멈추므로, 먼저 `pnpm install` 로 맞춘다.

생성이 멈추는 경우와 할 일:

- 받아들이지 않는 라이선스의 크레이트가 들어왔다: 라이선스를 확인하고, 받아들일 것이면 `licenses/about.toml` 의 `accepted` 와 위의 표에 더한다.
- 크레이트의 라이선스 본문을 찾지 못했다, 또는 cargo-about 이 경고를 냈다: `licenses/about.toml` 에 그 크레이트의 `clarify` 를 넣거나 checksum 을 고친다.
- 모르는 계열의 Android 라이브러리가 들어왔다, 또는 Jackson 버전이 바뀌었다: 라이선스와 jar 안의 `META-INF/NOTICE` 를 확인하고 `scripts/lib/licenses-sources.mjs` 의 표와 `licenses/android-notices.txt` 를 고친다.

Android 라이브러리가 끌어오는 목록은 생성 스크립트가 알 수 없다. Tauri 나 AndroidX 를 올린 뒤에는 APK 를 한 번 빌드하고 아래로 확인한다(위의 셋째 묶음과 다르면 이 문서와 `scripts/lib/licenses-render.mjs` 의 문장을 고친다).

```sh
cd src-tauri/gen/android
./gradlew :app:dependencies --configuration arm64ReleaseRuntimeClasspath
```
