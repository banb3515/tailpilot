# TailPilot

TailPilot 은 [TailRemote](https://github.com/LewisOrton/tailremote) 호스트에 접속하는 클라이언트 앱이다. 첫 화면에서 연결할 수 있는 장치를 보여 주고, 장치를 고르면 그 호스트의 원격 화면(Viewer)을 브라우저 탭이 아니라 앱 자체 창에 띄운다. macOS(주 사용), Windows 11, Android 에서 돈다.

## TailRemote 와의 관계

TailPilot 은 TailRemote 를 **감싸는 앱**이다. fork 가 아니다.

- TailRemote 의 Viewer 는 각 호스트가 자기 버전에 맞게 직접 내려주는 웹 페이지다. TailPilot 은 그 페이지를 앱 창에 그대로 열고, 작은 스크립트(`shim/viewer-shim.js`)를 주입해 클립보드, 전체 화면, 창 제목을 네이티브와 잇는다.
- 이 저장소에는 TailRemote 의 소스가 없다. TailRemote 를 다시 배포하지도 않는다.
- 호스트가 업데이트되면 Viewer 도 같이 바뀌므로 따라갈 코드가 없다. TailPilot 이 원본에 기대는 부분은 작은 「계약」뿐이고, 원본의 새 릴리스가 계약을 깼는지는 자동으로 검사한다([원본 따라가기](#원본-따라가기)).

왜 이렇게 정했는지는 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) 1절에 있다.

## 기능

- **장치 목록**: Tailscale 의 장치, 같은 LAN 의 호스트(mDNS), 직접 추가한 호스트를 한 화면에 모으고 연결할 수 있는지 확인해 보여 준다.
- **앱 창으로 보기**: 데스크톱에서는 장치마다 창을 하나씩 연다. 같은 장치를 다시 열면 기존 창을 앞으로 가져온다. Android 에서는 한 화면에서 목록과 Viewer 를 오간다.
- **주소로 추가**: `desk.tail1234.ts.net`, `192.168.0.10`, `http://192.168.0.10:7444/t/ABC123` 같은 주소나 QR 코드의 주소를 넣으면 알아서 해석한다. 장치에 별칭을 붙일 수 있다.
- **LAN / VPN 모드 인증**: 토큰이 든 링크로 한 번 열면 호스트가 심는 쿠키가 기억한다. TailPilot 은 토큰을 저장하지 않는다.
- **모니터 지정**: 호스트의 모니터 목록에서 골라 그 모니터만 연다.
- **네이티브 연동**: 클립보드와 전체 화면을 OS 와 잇고, 연결 상태와 코덱·해상도·fps 를 앱이 안다.
- **WebKit 보정**: macOS 의 웹 엔진에서 원본 Viewer 가 멈추거나 글자가 두 번 들어가는 문제를 주입 스크립트로 피한다.

## 필요한 것

- 조종할 컴퓨터에 **TailRemote 호스트**가 깔려 있고 켜져 있어야 한다(macOS, Windows, Linux). 검증한 버전은 `upstream/contract.json` 의 `testedTag` 다.
- TailPilot 을 쓰는 기기에서 그 호스트에 닿을 수 있어야 한다. 둘 중 하나면 된다.
  - **Tailscale**: 두 기기가 같은 tailnet 에 있고, tailnet 에 MagicDNS 와 HTTPS 인증서가 켜져 있다. 주소는 `https://<MagicDNS 전체 이름>:7443` 이다.
  - **LAN / VPN**: 호스트에서 Direct(LAN / VPN) 모드를 켠다. 주소는 `http://<IP>:7444` 이고, 처음 한 번은 호스트가 보여 주는 토큰이 필요하다. 평문 HTTP 이므로 믿을 수 있는 네트워크에서만 쓴다.
- 데스크톱에서 Tailscale 장치를 자동으로 찾으려면 Tailscale 앱(CLI 포함)이 깔려 있어야 한다. 없으면 직접 추가한 호스트와 mDNS 로 찾은 호스트만 나온다.

## 개발

준비물: Node 22, pnpm 10, Rust(stable, 1.92 이상), 그리고 [Tauri v2 의 플랫폼별 준비물](https://tauri.app/start/prerequisites/).

```sh
pnpm install                    # 의존성 설치
pnpm tauri dev                  # 앱을 개발 모드로 실행
pnpm dev                        # 첫 화면만 브라우저에서 보기 (가짜 데이터)
pnpm test                       # 프런트엔드, shim, 스크립트 테스트 (vitest)
pnpm exec tsc --noEmit          # 타입 검사
cargo test -p tailpilot-core    # core 크레이트 테스트
cargo clippy -p tailpilot-core --all-targets -- -D warnings
```

## 빌드

서명과 공증은 하지 않는다. 다른 기기로 옮긴 앱은 OS 가 「확인되지 않은 개발자」로 막을 수 있다.

| 플랫폼 | 방법 | 결과물 |
| --- | --- | --- |
| macOS (Apple Silicon) | 로컬에서 `pnpm tauri build`, 또는 GitHub Actions 의 **Build** 워크플로 | `target/release/bundle/dmg/*.dmg`, Actions 에서는 `tailpilot-macos-arm64` |
| Windows 11 (x64) | GitHub Actions 의 **Build** 워크플로 | `tailpilot-windows-x64` (NSIS 설치 파일) |
| Android (arm64) | 로컬에서 `pnpm tauri android build --apk --target aarch64`, 또는 **Build** 워크플로에서 `android` 를 켜고 실행 | `tailpilot-android-aarch64` (APK) |

**Build** 워크플로(`.github/workflows/build.yml`)는 GitHub 의 Actions 탭에서 직접 실행하거나 `v*` 태그를 올리면 돈다. 태그로는 macOS 와 Windows 만 빌드하고, Android 는 직접 실행할 때만 빌드한다. 결과물은 실행 화면의 Artifacts 에서 받고, 30일 뒤에 지워진다. macOS 결과물에는 `.dmg` 와 `.app` 을 묶은 `tar.gz` 가 같이 들어 있다.

Android 빌드에는 JDK 21, Android SDK, NDK 27, Rust 타깃 `aarch64-linux-android` 가 필요하다. `pnpm tauri android init` 이 만든 `src-tauri/gen/android` 가 저장소에 있어야 Actions 에서도 빌드된다. 서명 설정을 넣기 전의 릴리스 APK 는 서명이 없어 설치되지 않는다. 설치해 볼 APK 가 필요하면 워크플로의 `android_debug` 를 같이 켠다.

## 저장소 구성

| 경로 | 역할 |
| --- | --- |
| `crates/tailpilot-core/` | 주소 해석, 장치 탐색, 저장소 (Rust, Tauri 에 의존하지 않는다) |
| `src-tauri/` | 앱 셸: 명령, Viewer 창, 권한 설정 (Rust, Tauri v2) |
| `src/` | 첫 화면(장치 목록) UI (React + TypeScript) |
| `shim/viewer-shim.js` | 호스트가 내려준 Viewer 에 주입하는 스크립트 |
| `upstream/` | 원본 계약(`contract.json`)과 그 설명(`CONTRACT.md`) |
| `scripts/` | 원본 계약 검사 스크립트 (Node, 의존성 없음) |
| `.github/workflows/` | 테스트(`ci.yml`), 빌드(`build.yml`), 원본 릴리스 감시(`upstream-watch.yml`) |

모듈 사이의 형식과 동작은 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) 가 정한다.

## 원본 따라가기

TailPilot 이 원본에 기대는 것(포트, API 경로, 토큰 형식, mDNS 이름, Viewer 페이지의 DOM id 등)은 모두 `upstream/contract.json` 에 있다. 항목마다 원본 소스의 어디에 무엇이 있어야 하는지가 적혀 있고, 스크립트가 그것을 검사한다.

```sh
git clone --depth 1 --branch v2.4.0 https://github.com/LewisOrton/tailremote.git ../tailremote
node scripts/check-upstream-contract.mjs ../tailremote    # pnpm check:upstream ../tailremote 와 같다
```

종료 코드는 `0` 모두 통과, `1` 원본이 계약에서 벗어남, `2` 검사를 돌리지 못함이다.

- **CI**(`ci.yml`)는 `main` 으로의 push 와 PR 마다 `testedTag` 의 원본으로 이 검사를 돌린다.
- **감시**(`upstream-watch.yml`)는 매일 원본의 새 정식 릴리스 태그를 찾는다. 새 태그가 있으면 그 태그로 검사하고, 결과를 「원본 <태그> 계약 검사: 통과」 또는 「…: 실패」 이슈로 이 저장소에 남긴다. 같은 제목의 이슈가 이미 있으면(닫힌 것 포함) 다시 만들지 않는다. 저장소 설정에서 Issues 가 켜져 있어야 한다.

원본이 새 릴리스를 내면 할 일:

1. 이슈가 **통과**면 `upstream/contract.json` 의 `testedTag` 와 `crates/tailpilot-core/src/contract.rs` 의 `TESTED_UPSTREAM` 을 새 태그로 올리고, 새 버전 호스트에 실제로 접속해 확인한 뒤 이슈를 닫는다.
2. 이슈가 **실패**면 이슈에 나온 항목을 본다. 원본에서 코드만 옮겨졌으면 `contract.json` 의 `where` 를, 값이 바뀌었으면 `contract.rs` 나 `shim/viewer-shim.js` 를 고친다. 자세한 순서는 [upstream/CONTRACT.md](upstream/CONTRACT.md) 의 「검사가 실패했을 때」에 있다.

검사는 소스에 문자열이 있는지만 본다. 동작까지 보장하지는 않으므로 실제 접속 확인을 건너뛰지 않는다.

## GitHub Actions 사용 시간

비공개 저장소에서는 워크플로가 계정의 Actions 사용 시간과 보관 용량을 쓴다. 워크플로는 저장소에 기본으로 주어지는 토큰만 쓰고, 따로 넣어야 하는 비밀 값은 없다.

- `upstream-watch.yml` 은 매일 한 번 돈다(Linux 러너, 보통 1분 안쪽).
- `build.yml` 은 macOS 러너(사용 시간 10배로 계산)와 Windows 러너(2배)를 쓴다. 필요할 때만 돌린다. 결과물은 30일 동안 보관된다.
- `ci.yml` 은 `main` 으로의 push 와 PR 마다 Linux 러너에서 돈다.

감시를 멈추려면 GitHub 의 Actions 탭에서 **Upstream watch** 워크플로를 끈다.

## 라이선스와 고지

- **TailPilot** 자체의 코드는 MIT 라이선스다([LICENSE](LICENSE)).
- **TailRemote** 는 AGPL-3.0 으로 배포된다. 이 저장소는 TailRemote 의 소스나 실행 파일을 담지 않고 다시 배포하지 않는다. Viewer 는 쓰는 사람의 호스트가 실행 중에 직접 내려준다.
- `shim/viewer-shim.js` 의 일부 동작(WebKit 보정, 클립보드, 키 주입)은 MIT 라이선스 프로젝트 [ethan-trackit/tailremote-viewer](https://github.com/ethan-trackit/tailremote-viewer) 의 방식을 옮긴 것이다. 코드를 그대로 가져오지는 않았다. 무엇을 옮겼는지와 라이선스 전문은 [shim/NOTICE.md](shim/NOTICE.md) 와 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 에 있다.
- 빌드한 앱을 **TailRemote 라는 이름이나 아이콘으로 내놓지 않는다.** 원본이 같은 이름의 공식 앱을 따로 제공한다. TailPilot 은 원본과 관계없는 별도 프로젝트다.
