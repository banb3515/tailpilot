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

배포 파일(`.dmg`, `.exe`, `.apk`)에는 아래 라이브러리가 컴파일되어 들어간다. v0.1.0 의 `Cargo.lock`, `pnpm-lock.yaml`, `src-tauri/gen/android/app/build.gradle.kts` 를 기준으로 셌다. GPL, AGPL, LGPL 로만 배포되는 것은 없다.

### Rust 크레이트

앱 셸(`tailpilot`)이 실행에 쓰는 다른 사람의 크레이트는 macOS 282개, Windows 273개, Android 261개이고, 세 대상을 합치면 328개다(버전이 다른 같은 크레이트는 따로 세고, 컴파일할 때만 쓰는 매크로 크레이트도 포함한다).

| 라이선스 | 개수 | 크레이트 |
| --- | --- | --- |
| MIT 또는 Apache-2.0 (둘 중 고름) | 196 | Tauri, wry, tokio, serde, reqwest 를 비롯한 대부분 |
| MIT | 61 | |
| MIT 나 Apache-2.0 을 고를 수 있는 그 밖의 조합 (Zlib, Unlicense, ISC, BSD, 0BSD, CC0-1.0, BSL-1.0 과의 선택) | 33 | objc2 계열, bytemuck, memchr, rustls, hyper-rustls, miniz_oxide, zerocopy, ryu 등 |
| Unicode-3.0 | 19 | ICU4X(`icu_*`, `zerovec`, `yoke`, `tinystr`, `litemap`, `writeable`, `zerotrie`, `zerofrom`, `potential_utf`)과 `unicode-ident`(MIT 또는 Apache-2.0 과 함께) |
| MPL-2.0 | 5 | `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext` |
| BSD-3-Clause | 4 | `subtle`, `alloc-no-stdlib`, `alloc-stdlib`, `brotli`(MIT 와 함께) |
| ISC | 3 | `rustls-webpki`, `untrusted`, `ring`(Apache-2.0 과 함께) |
| Apache-2.0 | 3 | `tao`, `sync_wrapper`, `dpi`(MIT 와 함께) |
| BSL-1.0 | 2 | `clipboard-win`, `error-code` (Windows 에만 들어간다) |
| Zlib | 1 | `foldhash` |
| CDLA-Permissive-2.0 | 1 | `webpki-roots` (Mozilla 의 루트 인증서 목록) |

**MPL-2.0 크레이트.** 다섯 개 모두 고치지 않고 crates.io 에 공개된 그대로 쓴다. Tauri 가 끌어오는 의존성이다(`cssparser`, `selectors`, `dtoa-short` 는 `tauri-utils` 의 HTML 처리, `option-ext` 는 `dirs`). MPL-2.0 은 파일 단위 라이선스라서 TailPilot 의 코드에는 미치지 않는다. 소스는 crates.io 와 각 저장소에서 받을 수 있다: <https://github.com/servo/rust-cssparser>, <https://github.com/servo/stylo>, <https://github.com/upsuper/dtoa-short>, <https://github.com/soc/option-ext>.

### npm 패키지 (첫 화면)

| 패키지 | 버전 | 라이선스 |
| --- | --- | --- |
| `react`, `react-dom` | 19.3.1 | MIT |
| `scheduler` | 0.28.0 | MIT |
| `@tauri-apps/api` | 2.13.0 | Apache-2.0 또는 MIT |

### Android 라이브러리 (APK 에만)

AndroidX(`webkit` 1.14.0, `appcompat` 1.7.1, `activity-ktx` 1.10.1, `lifecycle-process` 2.10.0)와 그 의존성, Material Components 1.12.0, Kotlin 표준 라이브러리. 모두 Apache-2.0 이다.

### 목록을 다시 만드는 법

의존성을 바꾸면 이 절의 숫자도 같이 고친다.

```sh
# Rust: 대상마다 한 번씩 (aarch64-apple-darwin, x86_64-pc-windows-msvc, aarch64-linux-android)
# 결과에는 이 저장소의 크레이트 둘(tailpilot, tailpilot-core)도 들어 있다.
cargo tree --locked -p tailpilot --edges normal --target aarch64-apple-darwin --prefix none --format '{p} | {l}' | sed 's/ (\*)$//' | sort -u
# npm: 앱에 들어가는 것만
pnpm licenses list --prod
```

각 라이브러리의 저작권 표시와 라이선스 전문은 그 라이브러리의 소스 배포본(crates.io, npm, Maven)에 들어 있다. 배포 파일 안에는 아직 따로 넣지 않는다.
