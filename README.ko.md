<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TailPilot 아이콘" />

# TailPilot

**TailRemote 호스트에 접속하는 클라이언트 앱**

tailnet 의 컴퓨터를 한 화면에 모아 보여 주고, 원격 화면을 브라우저 탭이 아니라 앱 창으로 엽니다.

[![CI](https://github.com/banb3515/tailpilot/actions/workflows/ci.yml/badge.svg)](https://github.com/banb3515/tailpilot/actions/workflows/ci.yml)
[![최신 릴리스](https://img.shields.io/github/v/release/banb3515/tailpilot?include_prereleases&label=release)](https://github.com/banb3515/tailpilot/releases)
[![라이선스: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![플랫폼](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Android-lightgrey)](#지원-플랫폼)

[English](README.md) · **한국어**

[내려받기](https://github.com/banb3515/tailpilot/releases) · [설치](#설치) · [사용법](#사용법) · [동작 방식](#동작-방식) · [자주 묻는 질문](#자주-묻는-질문) · [소스에서 빌드](#소스에서-빌드)

<img src="docs/screenshots/launcher-light.png" width="820" alt="TailPilot 첫 화면: Tailscale 상태 줄, 연결할 수 있는 장치 목록, 이 기기의 TailRemote 상태" />

</div>

> [!IMPORTANT]
> - TailPilot 은 **비공식** 프로젝트입니다. [TailRemote](https://github.com/LewisOrton/tailremote), [Tailscale](https://tailscale.com) 과 제휴하거나 후원받는 관계가 아닙니다.
> - 조종할 컴퓨터에는 **TailRemote 가 설치되어 실행 중**이어야 합니다. TailPilot 은 접속하는 쪽(클라이언트)일 뿐입니다.
> - 같은 tailnet 에서 TailRemote 를 켜 둔 컴퓨터는 목록에 **자동으로** 나타납니다(Android 에서는 장치 하나를 먼저 추가해야 합니다).
> - 원격 화면 자체는 TailRemote 의 Viewer 입니다. 각 호스트가 내려주는 그 페이지를 TailPilot 이 앱 창에 그대로 엽니다.

## 화면

화면 그림은 모두 0.1.1 을 데스크톱 브라우저에서 개발용 가짜 데이터로 띄워 찍은 것입니다. 원격 조종 화면은 TailRemote 의 것이므로 싣지 않았습니다.

| 어두운 테마 | 계정 전환 |
| --- | --- |
| <img src="docs/screenshots/launcher-dark.png" width="380" alt="어두운 테마의 첫 화면" /> | <img src="docs/screenshots/account-menu.png" width="380" alt="Tailscale 계정 전환 메뉴" /> |

| 처음 실행 안내 | Android |
| --- | --- |
| <img src="docs/screenshots/setup-guide.png" width="380" alt="처음 실행할 때 보여 주는 권한과 설정 안내" /> | <img src="docs/screenshots/launcher-android.png" width="200" alt="Android 의 첫 화면" /> |

| 설정 (Windows) |
| --- |
| <img src="docs/screenshots/settings-windows.png" width="380" alt="Windows 의 권한 및 설정 화면: Ctrl 과 Cmd 맞바꾸기, Caps Lock 으로 Mac 의 한/영 전환 스위치" /> |

## 기능

- **장치 목록.** Tailscale 로 연결된 컴퓨터 가운데 TailRemote 가 켜진 것을 자동으로 찾아 「연결 가능 / 인증 필요 / 확인 중 / 오프라인」으로 묶어 보여 줍니다. 지연 시간과 연결 경로(직접, 릴레이, LAN)도 같이 나옵니다.
- **같은 네트워크 검색(선택).** 데스크톱에서는 같은 Wi-Fi·유선 네트워크의 TailRemote 호스트도 찾을 수 있습니다. 직접 켰을 때만 동작합니다.
- **주소로 추가.** 장치 이름, `desk.tail1234.ts.net`, `192.168.0.10`, 공유 URL(`http://192.168.0.10:7444/t/ABC123`)을 넣으면 알아서 해석합니다. 장치에 표시 이름을 붙일 수 있습니다.
- **Tailscale 상태 줄.** 이 기기의 Tailscale 이 연결됐는지 보여 주고, 꺼져 있으면 「연결」, Tailscale 이 실행 중이 아니면 「Tailscale 열기」처럼 지금 할 수 있는 일을 버튼으로 줍니다. 데스크톱에서는 Tailscale 계정도 여기서 바꿀 수 있습니다. Android 에서는 VPN 이 켜져 있는지로 짐작해 보여 주고, 연결은 Tailscale 앱에 요청합니다.
- **이 컴퓨터의 TailRemote 시작.** 이 컴퓨터에 설치된 TailRemote 호스트가 꺼져 있으면 첫 화면에서 켤 수 있고, 호스트가 알린 문제(예: macOS 의 화면 기록 권한이 꺼져 있음)를 보여 줍니다(macOS, Windows). TailRemote 가 준비됐는지는 Tailscale 이 연결돼 있을 때만 확인할 수 있어서, 그렇지 않으면 「실행 중」이라고만 보여 줍니다.
- **처음 실행 안내.** 시스템이 권한을 묻기 전에, 무엇을 위한 권한이고 어디서 바꾸는지를 OS 별로 먼저 설명합니다. 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.
- **Viewer 창.** 데스크톱에서는 장치마다(모니터를 고르면 모니터마다) 창을 엽니다. 클립보드, 전체 화면, 파일 받기를 OS 와 잇고, 연결 상태와 코덱·해상도·fps 를 목록에 보여 줍니다. 새 창은 최대화한 창으로 열리고, 「권한 및 설정」에서 전체 화면, 최대화, 창 가운데 고를 수 있습니다. 원격 화면의 페이지가 죽거나 끝내 뜨지 않으면 20초쯤 안에 목록의 그 장치에 「연결 실패」가 표시됩니다.
- **Mac 과 Windows 사이에서 쓰던 단축키 그대로.** Mac 에서 누른 ⌘V 는 원격 Windows·Linux 에 Ctrl+V 로, Windows 에서 누른 Ctrl+V 는 원격 Mac 에 ⌘V 로 갑니다(「권한 및 설정」의 「Ctrl 과 Cmd 맞바꾸기」, 기본값은 켜짐). 키를 바꾸는 일은 TailRemote 의 Viewer 가 하고, TailPilot 은 그 기능을 켜 둡니다. Mac 과 Windows PC 사이에서 복사와 붙여넣기로 양쪽 방향 모두 확인했습니다.
- **Caps Lock 으로 Mac 의 한/영 전환.** Windows 에서 Mac 을 조종할 때 Caps Lock 이나 한/영 키를 누르면 Mac 의 한/영이 바뀝니다. 그 Mac 에도 TailPilot 이 켜져 있으면 Mac 의 단축키 설정과 상관없이 바뀝니다(양쪽 모두 기본값은 켜짐). 한/영을 바꾸는 일은 Mac 에서 확인했고, Windows PC 에서 누른 키로 끝까지 바뀌는 것은 아직 확인하지 못했습니다.
- **파일 보내기.** TailRemote 의 Viewer 는 복사한 파일을 이 컴퓨터의 붙여넣기 단축키(Mac 은 ⌘V, Windows 는 Ctrl+V)로 받고, 원격 화면에 끌어 놓은 파일과 폴더도 받습니다. TailPilot 은 데스크톱에서 그 두 길을 막지 않게 하고, 폴더도 붙여 넣을 수 있게 했습니다. 복사한 파일과 폴더를 붙여 넣는 것은 Mac 과 실제 Windows PC 사이에서 양쪽 방향 모두 확인했고(Mac 에서 보낸 한글 이름 포함), 끌어 놓기는 아직 확인하지 못했습니다.
- **Windows 에서 전체 화면 나오기.** Ctrl+Alt+Enter 로 원격 화면 창의 전체 화면을 켜고 끕니다. 창이 전체 화면이 될 때마다 그 단축키를 몇 초 동안 알려 주고, 트레이 메뉴에 「전체 화면 끝내기」가 있으며, 페이지가 실패한 창은 전체 화면에서 저절로 나옵니다. 단축키는 실제 PC 에서 확인했고, 알려 주는 글과 트레이 메뉴, 페이지가 실패한 창은 아직 확인하지 못했습니다.
- **창을 닫아도 꺼지지 않습니다.** 마지막 창을 닫아도 TailPilot 은 끝나지 않습니다. macOS 에서는 Dock 에, Windows 에서는 알림 영역(트레이) 아이콘으로 남습니다. macOS 에서 Dock 아이콘을 누르면 쓰던 원격 화면으로 돌아가고, 열린 창이 없으면 목록 창이 열립니다. 끝내려면 macOS 는 ⌘Q 나 Dock 메뉴의 「종료」를, Windows 는 트레이 메뉴의 「종료」를 씁니다.
- **목록 창 없이 바로 연결.** 지금 연결할 수 있는 장치가 macOS 에서는 Dock 메뉴(Dock 아이콘을 오른쪽 단추로 누르기)에, Windows 에서는 트레이 메뉴와 작업 표시줄의 점프 목록에, Android 에서는 앱 아이콘을 길게 누르면 나오는 메뉴와 홈 화면 위젯에 나옵니다. 하나를 고르면 그 장치의 원격 화면이 바로 열립니다.
- **Android 의 작은 창(PIP).** 원격 화면을 보다가 앱을 벗어나면 원격 화면이 작은 창으로 남습니다. 「권한 및 설정」에서 끌 수 있습니다.
- **Android 의 홈 화면 위젯.** Tailscale 연결 상태와 지금 연결할 수 있는 장치를 홈 화면에 보여 줍니다. 장치를 누르면 그 장치의 원격 화면이 열립니다. 장치마다 OS(macOS, Windows, Linux)에 맞는 그림이 붙고, 위젯의 크기에 따라 짜임이 달라집니다. Tailscale 이 꺼져 있으면 위젯의 「연결」 단추로 Tailscale 앱에 켜 달라고 요청합니다.
- **밝은 테마와 어두운 테마.** 시스템 설정을 따릅니다.
- **한국어와 영어.** 시스템 언어가 한국어면 한국어로, 아니면 영어로 나옵니다.
- **원본 호환성 추적.** TailRemote 의 새 릴리스가 TailPilot 이 기대는 부분을 바꿨는지 GitHub Actions 워크플로가 매일 검사합니다.

## 지원 플랫폼

| | macOS | Windows | Android |
| --- | --- | --- | --- |
| 대상 | macOS 13 이상, Apple Silicon | Windows 11 (x64) | Android 7.0 이상, arm64 |
| 배포 형식 | `.dmg` | 설치 파일(`.exe`) | `.apk` |
| Tailscale 장치 자동 찾기 | 예 | 예 | 저장된 Tailscale 장치 하나를 통해 |
| 같은 네트워크 검색 | 예(선택) | 예(선택) | 아니요 |
| Tailscale 연결 | 예 | 예 | Tailscale 앱에 요청 |
| Tailscale 계정 전환 | 예 | 예 | 아니요(Tailscale 앱에서) |
| 이 기기의 TailRemote 시작 | 예 | 예 | 아니요(Android 용 호스트가 없음) |
| Viewer | 장치마다 창 | 장치마다 창 | 한 화면에서 목록과 오감 |
| 전체 화면 | 창 전체 화면(기본값은 꺼짐) | 창 전체 화면(기본값은 꺼짐) | 시스템 막대 숨김 |
| 전체 화면 단축키 | 아니요(화면 맨 위의 제목 막대를 씁니다) | Ctrl+Alt+Enter | 아니요 |
| Ctrl 과 Cmd 맞바꾸기 | 예(기본값은 켜짐) | 예(기본값은 켜짐) | 아니요 |
| Caps Lock 으로 원격 Mac 의 한/영 전환 | 아니요 | 예(기본값은 켜짐) | 아니요 |
| 파일 보내기 | 붙여넣기, 끌어 놓기(끌어 놓기는 아직 확인하지 못함) | 붙여넣기, 끌어 놓기(끌어 놓기는 아직 확인하지 못함) | 아니요 |
| 파일 받기 | 다운로드 폴더 | 다운로드 폴더 | 시스템 다운로드 관리자 |
| 마지막 창을 닫은 뒤 | Dock 에 남음 | 트레이에 남음 | 해당 없음 |
| 바로 연결 메뉴 | Dock 메뉴 | 트레이 메뉴, 작업 표시줄 점프 목록 | 앱 아이콘 길게 누르기(4대까지), 홈 화면 위젯(10대까지) |
| 작은 창(PIP) | 아니요 | 아니요 | 예(Android 8.0 이상) |
| 홈 화면 위젯 | 아니요 | 아니요 | 예(앱 안에서 놓기는 Android 8.0 이상) |

Linux 와 iOS 용 앱은 만들지 않습니다. 조종당하는 쪽(TailRemote 호스트)은 macOS, Windows, Linux 어느 것이든 됩니다.

### 프로젝트 상태

초기 버전(0.1.1)입니다. 코드는 자동 테스트(Rust, TypeScript, Kotlin)로 검사하지만, 실제 기기에서의 확인은 아직 일부만 했습니다. 0.1.1 은 Android 휴대폰, Mac, Windows 11 PC 한 대씩에서 확인용 빌드로 확인했습니다. 기기마다 무엇을 해 보았는지는 아래에 적었습니다.

- **macOS**: 이 저장소에서 빌드해 설치한 앱이 켜지고 장치를 찾는 것을 확인했습니다. 확인용 빌드에서는 Viewer 창이 전체 화면으로 열리고, 나오면 보통 창이 되고, 다시 들어가는 것, 마지막 창을 닫아도 Dock 에 남는 것, Dock 메뉴에서 고른 장치의 Viewer 만 열리는 것을 확인했습니다. 배포 파일(`.dmg`)을 직접 열어 설치하는 것은 확인하지 못했습니다. 0.1.1 에서는 확인용 빌드의 실제 원격 화면 창을, 실제 호스트 없이 TailRemote v2.4.0 의 키·붙여넣기 규칙을 쓰는 대역 페이지를 상대로 Mac 에서 쟀습니다. 맞바꾸기 설정은 페이지의 첫 스크립트보다 먼저 들어가 있었습니다. 파일 하나나 둘을 복사하고 ⌘V 를 누르면 Viewer 가 기다리는 80ms 안에 그 파일이 담긴 붙여넣기 이벤트가 페이지에 왔습니다(75번 가운데 75번, 1 ~ 67ms, 보통 창과 전체 화면). ⌘W, ⌘Q, ⌘H, ⌘M 은 페이지로 갔고 TailPilot 에는 듣지 않았습니다. 멀쩡한 전체 화면 창은 50초 동안 그대로 두어도 전체 화면과 「연결됨」을 지켰고, 답을 멈춘 페이지는 약 17초 뒤에 「연결 실패」가 되면서 전체 화면에서 나왔습니다. 다른 확인용 빌드를 대역 호스트에 붙였을 때, 여러 방식으로 실패한 연결 32번에 원격 화면 창이 한 번도 화면에 나오지 않고 목록에 까닭이 나왔으며, 멀쩡한 호스트의 창은 0.1초 안에 나와 누르지 않아도 키를 받았습니다. 설치한 확인용 빌드로 실제 Windows PC 를 조종할 때 원격 화면, ⌘C·⌘V, Finder 에서 복사한 파일과 폴더의 붙여넣기가 되는 것을 확인했습니다. 원격 화면은 작은 창이 커지는 모습 없이 최대화된 채로 열립니다. Mac 에서 확인하지 못한 것은 Finder 에서 실제로 끌어 놓기입니다.
- **Android**: Galaxy 휴대폰(Android 17)에서 Tailscale 로 실제 TailRemote 호스트를 상대로 확인했습니다. 저장한 장치 하나를 통한 장치 찾기, 화면이 나오는 원격 세션, 뒤로 가기, 홈과 최근 앱에서의 작은 창(PIP), 앱 바로가기로 연결하기입니다. 연결에 실패하는 경우는 같은 휴대폰에서 대역 호스트를 상대로 화면을 녹화해 확인했습니다. 호스트가 꺼진 경우, 페이지가 끊기거나 비어 온 경우, 끝내 답하지 않는 경우(20초 뒤 포기)에 웹 엔진의 오류 페이지가 화면에 나온 적이 없습니다. Tailscale 을 끄고 연결하면 목록에 까닭이 나옵니다. 파일 받기와 전체 화면은 에뮬레이터(Android 16)에서만 확인했습니다. 작은 창을 손으로 닫는 경우와 Android 7 ~ 11 은 확인하지 못했습니다. 홈 화면 위젯은 같은 휴대폰에서 어두운 모드, 장치 두 대로 확인했습니다. 2×1 부터 펼친 화면까지의 여러 크기, OS 그림, Tailscale 이 꺼진 모양, 앱이 떠 있지 않을 때의 새로 고침, Tailscale 이 켜질 때 저절로 다시 확인하기, 장치를 눌러 원격 화면 열기입니다. 밝은 모드, 장치 세 대 이상, 긴 이름, 큰 글자는 그려 낸 그림으로만 보았고, 기기를 다시 켠 뒤의 다시 확인은 해 보지 못했습니다.
- **Windows**: GitHub Actions 에서 컴파일되고 단위 테스트를 통과합니다. 0.1.0 을 실제 Windows 11 PC 에 설치했더니 장치 목록은 나왔지만, Mac 호스트에 연결하면 원격 화면의 페이지가 죽었습니다. 0.1.1 의 확인용 빌드를 그 PC 에 설치하니 Mac 의 원격 화면이 최대화한 창으로 나오고, Ctrl+Alt+Enter 로 전체 화면에 들어가고 나오며, Tailscale 이 꺼져 있으면 오류 페이지 대신 안내가 나왔습니다. 그 단축키를 알려 주는 글, 트레이 메뉴의 「전체 화면 끝내기」, 페이지가 죽은 창 닫기, 트레이 아이콘, 작업 표시줄의 점프 목록은 실제 PC 에서 확인하지 못했습니다.
- **키와 파일**: Mac 에서 실제 Windows PC 로 ⌘C·⌘V 복사와 붙여넣기, 복사한 파일과 폴더의 붙여넣기가 되고 한글 파일 이름이 온전히 도착하는 것을 확인했습니다. Windows 에서 Mac 으로도 Ctrl+C·Ctrl+V 복사와 붙여넣기, 복사한 파일과 폴더의 붙여넣기를 확인했습니다. 실제 Windows PC 에서 누른 Caps Lock 과, 모든 OS 의 끌어 놓기는 아직 확인하지 못했습니다.
- **시스템을 바꾸는 버튼**(Tailscale 「연결」과 계정 전환, TailRemote 「시작」)은 자동 테스트의 가짜 환경에서만 확인했습니다.
- **글의 줄 바꿈**: 안내와 설정의 문단이 줄을 넘기는 방식을 고친 것은 데스크톱 Chrome 에서만 재 보았습니다.

문제를 만나면 [이슈](https://github.com/banb3515/tailpilot/issues)로 알려 주세요.

## 필요한 것

- **조종할 컴퓨터**: [TailRemote](https://github.com/LewisOrton/tailremote) 호스트가 설치되어 켜져 있어야 합니다. TailPilot 이 기대는 항목은 TailRemote v2.5.0 의 소스를 기준으로 검사했습니다([`upstream/contract.json`](upstream/contract.json) 의 `testedTag`).
- **연결 방법**(둘 중 하나):
  - **Tailscale**: 두 기기가 같은 tailnet 에 있고, tailnet 에 MagicDNS 와 HTTPS 인증서가 켜져 있어야 합니다. 주소는 `https://<MagicDNS 전체 이름>:7443` 입니다.
  - **LAN / VPN**: TailRemote 에서 LAN / VPN 모드를 켭니다. 주소는 `http://<IP>:7444` 이고, 처음 한 번은 호스트가 보여 주는 코드가 필요합니다. 암호화하지 않는 HTTP 이므로 믿을 수 있는 네트워크에서만 쓰세요.
- **TailPilot 을 쓰는 기기**: Tailscale 로 연결하려면 Tailscale 앱이 설치되어 있어야 합니다. 없어도 직접 추가한 장치와 같은 네트워크에서 찾은 장치에는 연결할 수 있습니다.

## 설치

[릴리스 페이지](https://github.com/banb3515/tailpilot/releases)에서 받습니다.

배포 파일에는 Apple 공증과 Windows 코드 서명이 없고, Android APK 는 Play 스토어를 거치지 않습니다. 그래서 OS 가 처음 한 번 막습니다. 아래 순서로 엽니다. 내려받은 파일이 이 저장소의 릴리스에서 온 것인지 먼저 확인하세요.

### macOS

1. `.dmg` 파일을 열고 TailPilot 을 「응용 프로그램」 폴더로 끌어 놓습니다.
2. TailPilot 을 엽니다. 확인되지 않은 개발자의 앱이라는 경고가 나오고 열리지 않습니다. 경고 창을 닫습니다.
3. Apple 메뉴 > **시스템 설정** > **개인정보 보호 및 보안**으로 가서 **보안** 부분의 **그래도 열기**를 누릅니다. 이 버튼은 앱을 열려고 한 뒤 약 1시간 동안만 보입니다.
4. 로그인 암호를 입력합니다. 다음부터는 그냥 열립니다.

메뉴 이름은 Apple 의 안내 [알 수 없는 개발자의 Mac 앱 열기](https://support.apple.com/ko-kr/guide/mac-help/mh40616/mac)를 따랐습니다.

**그래도 열기** 버튼이 나오지 않고 앱이 아예 열리지 않으면, 터미널에서 내려받은 파일에 붙은 격리 표시를 지우는 방법이 있습니다. Apple 이 안내하는 절차는 아닙니다.

```sh
xattr -dr com.apple.quarantine /Applications/TailPilot.app
```

Intel Mac 용 파일은 제공하지 않습니다.

### Windows

1. 설치 파일(`.exe`)을 실행합니다.
2. Microsoft Defender SmartScreen 이 서명되지 않은 앱이라는 경고 창을 띄웁니다. 창 안의 자세한 정보 링크를 누르면 실행 버튼이 나타나고, 그 버튼을 누르면 설치가 시작됩니다. 영어 Windows 에서는 창 제목이 **Windows protected your PC** 이고, **More info** 다음에 **Run anyway** 를 누릅니다.

**스마트 앱 컨트롤**이 켜진 PC 에서는 서명되지 않은 앱이 차단될 수 있습니다. Microsoft 는 [개별 앱에 대해 이 보호를 우회하는 방법은 없다](https://support.microsoft.com/ko-kr/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003)고 안내합니다. 이 경우 TailPilot 을 쓰려면 **Windows 보안** > **앱 & 브라우저 컨트롤** > **스마트 앱 컨트롤 설정**에서 끄는 수밖에 없고, 그러면 다른 앱에 대한 보호도 함께 꺼집니다. 받아들일 수 있을 때만 그렇게 하세요.

### Android

APK 는 arm64 기기용입니다. 릴리스에 APK 가 올라와 있지 않으면 [소스에서 빌드](#android-apk)합니다.

1. **Galaxy**: **설정** > **보안 및 개인정보 보호** > **보안 위험 자동 차단**을 잠시 끕니다. 켜져 있으면 Play 스토어와 Galaxy Store 밖에서 받은 앱은 설치되지 않습니다. One UI 버전에 따라 메뉴 위치가 조금 다를 수 있습니다.
2. APK 파일을 엽니다. 파일을 연 앱(브라우저나 파일 앱)에 앱 설치를 허용할지 묻는 화면이 나오면, 안내를 따라 설정으로 가서 그 앱에 허용을 켠 뒤 돌아옵니다.
3. Play 프로텍트가 앱 검사를 권하거나 경고할 수 있습니다. 내용을 읽고 설치를 계속합니다.
4. 설치가 끝나면 1번에서 끈 **보안 위험 자동 차단**을 다시 켭니다.

APK 는 빌드한 컴퓨터의 디버그 키로 서명됩니다. 다른 컴퓨터에서 빌드한 APK 로는 기존 설치를 덮어쓸 수 없습니다. 그때는 앱을 지우고 다시 설치하며, 저장된 장치 목록도 함께 지워집니다.

앱이 요구하는 Android 권한은 `INTERNET` 과 `ACCESS_NETWORK_STATE` 둘이고, 둘 다 설치할 때 주어져 따로 묻지 않습니다. 홈 화면 위젯도 다른 권한을 요구하지 않습니다.

## 사용법

1. 조종할 컴퓨터에서 TailRemote 를 켭니다. Tailscale 로 연결하려면 두 기기 모두 같은 tailnet 에 로그인돼 있어야 합니다.
2. TailPilot 을 엽니다. 처음에는 「시작하기 전에」 안내가 한 번 나옵니다. 닫아도 앱은 그대로 쓸 수 있습니다.
3. 목록에 나타난 장치의 **연결**을 누르면 그 장치의 원격 화면이 열립니다. 목록은 창이 보이는 동안 10초마다 새로 고쳐집니다.
4. 장치가 보이지 않으면 **장치 추가**에 장치 이름, 주소 또는 공유 URL 을 넣습니다.
5. 장치 오른쪽의 `⋯` 메뉴에서 모니터 선택, 이름 바꾸기, 주소 복사, 목록에서 삭제, 연결 끊기를 할 수 있습니다.

알아 둘 것:

- **「코드 필요」로 나오는 장치**는 LAN / VPN 모드 호스트입니다. 연결하면 TailRemote 의 화면이 코드를 묻습니다. 코드가 든 공유 URL 로 추가했다면 처음 연결할 때 그 코드로 인증합니다. 한 번 인증하면 호스트가 심은 쿠키가 기억합니다.
- **Android** 에서는 Tailscale 의 장치 목록을 직접 읽을 수 없습니다. Tailscale 장치 하나를 전체 이름(예: `desk.tail1234.ts.net`)으로 추가하면, 나머지 장치는 그 장치를 통해 찾습니다(TailRemote v2.4.0 이상).
- **같은 네트워크 검색으로만 찾은 처음 보는 장치**에 연결할 때는 이름과 주소를 보여 주며 한 번 확인을 받습니다.
- 데스크톱 단축키: 새로 고침 `⌘R` / `Ctrl+R`, 장치 추가 `⌘N` / `Ctrl+N`.
- Android 에서 뒤로 가기는 원격 화면에서 목록으로 돌아오고, 목록에서는 열려 있는 대화상자나 메뉴를 먼저 닫습니다.
- **연결하지 못했을 때.** **연결**을 누르면 그 줄에 「연결 중」이 표시되고, TailPilot 이 먼저 조종할 컴퓨터가 응답하는지 확인합니다. 응답하지 않으면 원격 화면으로 넘어가지 않고, 목록 맨 위에 까닭(Tailscale 이 연결돼 있지 않음, 주소를 찾지 못함, 응답 없음, TailRemote 가 아님, 화면을 불러오지 못함)과 할 일을 적은 알림이 남습니다. 보통 몇 초, 길어도 10초쯤 안에 알립니다. 알림의 **다시 시도**로 다시 연결하고 **닫기**로 지웁니다. 그 장치의 줄에는 「연결 실패」가 표시되고, `⋯` 메뉴의 「연결 실패 표시 지우기」로도 지울 수 있습니다. 응답은 했는데 원격 화면의 페이지가 끝내 오지 않으면 늦어도 20초 뒤에는 포기하고 목록에 같은 알림을 띄웁니다. Android 에서는 원격 화면이 뜨거나 목록으로 돌아올 때까지 「…에 연결하는 중…」 화면이 앱을 가리고, **취소**나 뒤로 가기로 그만둘 수 있습니다. 웹 엔진이 스스로 띄우는 오류 페이지(「웹페이지를 사용할 수 없음」 같은 화면)를 보이지 않으려고 이렇게 만들었습니다.
- **최대화한 창과 전체 화면.** 원격 화면은 제목 막대와 메뉴 막대(Windows 는 작업 표시줄)를 남긴 채 화면을 채운 최대화한 창으로 열립니다. 전체 화면이나 보통 창으로 열고 싶으면 「권한 및 설정」에서 「전체 화면으로 열기」나 「창으로 열기」를 고릅니다. Mac 의 전체 화면에서 나오려면 원격 화면의 전체 화면 단추를 쓰거나, 포인터를 화면 맨 위로 올려 초록색 단추를 누릅니다.
- **Windows 에서 전체 화면 나오기.** Ctrl+Alt+Enter 를 누릅니다. 같은 키로 다시 들어갑니다. 창이 전체 화면이 될 때마다 화면 위쪽에 이 단축키가 4초쯤 보이고, 이 키는 원격 컴퓨터로 보내지 않습니다. AltGr 키가 있는 자판(독일어, 프랑스어 등)에서는 왼쪽 Alt 로 누릅니다. 페이지가 죽었으면 단축키도 같이 없어집니다. 그때는 20초쯤 안에 TailPilot 이 그 창을 닫고, 그 전에 나오려면 Windows 키를 누르고 TailPilot 트레이 아이콘의 메뉴에서 「전체 화면 끝내기」를 고릅니다. 단축키는 실제 PC 에서 확인했고, 페이지가 죽었을 때의 일은 아직 보지 못했습니다.
- **죽은 원격 화면.** 데스크톱에서 TailPilot 은 열려 있는 원격 화면 창마다 5초에 한 번씩 페이지가 살아 있는지 묻습니다. 물음 셋에 잇달아 답이 없으면(15 ~ 20초) Mac 에서는 그 장치의 줄에 「연결 실패」와 「창 보기」가 나오고, 전체 화면이던 창은 보통 창으로 돌아옵니다. 창은 닫지 않으며, 페이지가 다시 답하면 줄은 앞서의 상태로 돌아갑니다. Windows 에서는 죽은 창에 웹 엔진이 자기 오류 화면을 그리므로, TailPilot 이 그 창을 닫고 목록에 알림을 띄웁니다. Mac 의 동작은 확인용 빌드에서 답을 멈춘 대역 페이지로 보았고, 실제 원격 화면과 Windows 에서는 아직 보지 못했습니다.
- **목록 창 없이 연결하기.** Dock 의 TailPilot 아이콘(macOS)이나 트레이 아이콘·작업 표시줄 단추(Windows)를 오른쪽 단추로 누르고 장치를 고릅니다. 연결할 수 있는 장치가 10대까지 나옵니다. 접속 코드를 묻는 장치와, 같은 네트워크 검색으로만 찾았고 아직 연결한 적 없는 장치는 여기에 나오지 않으니 목록 창에서 한 번 연결하세요. Android 에서는 앱 아이콘을 길게 누르면 4대까지 나옵니다(Android 7.1 이상).
- **macOS 에서 목록 창으로 돌아가기.** 원격 화면이 열려 있으면 Dock 아이콘을 눌러도 목록 창이 열리지 않고 마지막에 쓴 창으로 돌아갑니다. 목록 창은 Dock 아이콘을 오른쪽 단추로 누르고 「TailPilot 열기」를 골라 엽니다.
- **창을 닫아도 앱은 끝나지 않습니다.** 끝내려면 macOS 는 ⌘Q 나 Dock 메뉴의 「종료」를, Windows 는 트레이 메뉴의 「종료」를 씁니다. 원격 화면이 키보드를 받고 있는 동안에는 ⌘Q 가 원격 컴퓨터로 갑니다(「알려진 한계」 참고). Windows 의 작업 표시줄 단추는 창이 열려 있는 동안에만 있습니다. 창을 모두 닫았을 때는 트레이 아이콘을 쓰거나, TailPilot 을 작업 표시줄에 고정해 두면 점프 목록을 계속 쓸 수 있습니다.
- **Mac 과 Windows 사이의 단축키.** 「Ctrl 과 Cmd 맞바꾸기」가 켜져 있으면(기본값) Mac 에서 누른 ⌘ 단축키는 원격 Windows·Linux 에 Ctrl 단축키로, Windows 에서 누른 Ctrl 단축키는 원격 Mac 에 ⌘ 단축키로 갑니다. Mac 에서 Mac, Windows 에서 Windows 는 그대로입니다. 한 창에서만 바꾸려면 원격 화면 자체의 패널에 있는 「Ctrl / Cmd 바꾸기」를 씁니다. 그 창을 다음에 열 때는 설정값으로 돌아갑니다.
- **Windows 에서 Mac 의 한/영 바꾸기.** 「Caps Lock 으로 Mac 의 한/영 전환」이 켜져 있으면(기본값) Mac 의 원격 화면에서 누른 Caps Lock 이나 한/영 키가 Mac 에 Control+Space 로 갑니다. 그 Mac 에 TailPilot 을 켜 두세요. Mac 이 조종받는 동안 TailPilot 이 Control+Space 를 받아 바로 앞에 쓰던 입력 소스로 바꿉니다(Mac 의 「원격으로 조종받을 때 한/영 전환」, 기본값은 켜짐). Mac 에 TailPilot 이 켜져 있지 않으면 Mac 의 시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스에서 「이전 입력 소스 선택」(⌃Space)을 켜야 합니다. Windows PC 에서 누른 키로 끝까지 바뀌는 것은 아직 확인하지 못했습니다.
- **파일 보내기.** 이 컴퓨터에서 파일이나 폴더를 복사하고 원격 화면을 누른 다음 이 컴퓨터의 붙여넣기 단축키(Mac 은 ⌘V, Windows 는 Ctrl+V)를 누릅니다. 보내는 동안과 끝났을 때 화면 위쪽에 짧은 글이 뜹니다. 큰 파일과 큰 폴더는 원격 화면 창에 끌어 놓습니다. 그 길에서는 보내는 동안에도 원격 화면을 쓸 수 있고, TailRemote 의 Viewer 가 진행 상황을 보여 주고 취소할 수 있습니다. 파일과 폴더를 붙여 넣는 것은 Mac 과 Windows PC 사이에서 양쪽 방향 모두 확인했고, 창에 끌어 놓기는 아직 확인하지 못했습니다.
- **Android 의 작은 창(PIP).** 원격 화면을 보다가 앱을 벗어나면(홈, 최근 앱) 원격 화면이 작은 창으로 남고, 앱을 다시 열면 원래 크기로 돌아옵니다. 작은 창을 닫으면 연결을 끝내도록 만들었습니다. 「권한 및 설정」의 「작은 창으로 계속 보기(PIP)」로 켜고 끕니다(기본값은 켜짐, Android 8.0 이상).
- **Android 의 홈 화면 위젯.** 「권한 및 설정」에서 「홈 화면에 위젯 추가」를 누르고 홈 화면의 확인 창에서 추가합니다(Android 8.0 이상). 홈 화면의 빈 곳을 길게 눌러 위젯 목록에서 TailPilot 의 「바로 연결」을 골라도 됩니다. 장치를 누르면 그 장치의 원격 화면이 열리고, 장치는 앱 아이콘 메뉴와 같은 규칙으로 10대까지 나옵니다. 오른쪽 위의 화살표는 앱을 열지 않고 장치를 다시 확인하고, 위젯은 30분마다 스스로 다시 확인합니다. 목록이 오래됐거나 다시 확인하지 못했으면 화살표 옆에 마지막으로 확인한 시각이 보입니다. 위젯이 Tailscale 을 꺼짐으로 보이는 동안 Tailscale 이 켜지면(기기를 다시 켠 뒤 포함) 그때도 다시 확인하도록 만들었지만, 휴대폰에서 돌려 보지는 못했습니다. 위젯은 줄일 수 있고, 작아지면 덜 보입니다.

### 알려진 한계

- **키 설정은 새로 여는 창부터 적용됩니다.** 「Ctrl 과 Cmd 맞바꾸기」와 Caps Lock 설정은 원격 화면 창을 열 때 읽습니다. 이미 열린 창은 새로 고쳐도 앞서의 동작을 그대로 씁니다. 조종받는 Mac 의 「원격으로 조종받을 때 한/영 전환」은 바로 적용됩니다.
- **맞바꾸기는 두 키를 통째로 바꿉니다.** 단축키를 하나씩 옮기는 표가 아닙니다. Windows 에서 Mac 으로는 Ctrl 조합이 모두 ⌘ 조합으로 가므로, Ctrl+Q 는 ⌘Q(종료)로, Ctrl+Space 는 ⌘Space(바꾸지 않았다면 Spotlight)로 도착합니다. Mac 의 터미널에 진짜 Control+C 를 보내려면 원격 화면의 패널에서 「Ctrl / Cmd 바꾸기」를 잠깐 끕니다.
- **Mac 에서 누르는 ⌘W, ⌘Q, ⌘H, ⌘M.** 원격 화면이 키보드를 받고 있는 동안 이 키들은 원격 컴퓨터로 가고, TailPilot 을 닫거나 끝내거나 가리거나 최소화하지 않습니다. TailRemote 의 Viewer 가 가져가는 것이며 맞바꾸기를 켜든 끄든 같습니다(Mac 에서 대역 페이지로 쟀습니다). 맞바꾸기가 켜져 있으면 Ctrl+W, Ctrl+Q, Ctrl+H, Ctrl+M 으로 도착하도록 되어 있는데, 원격 컴퓨터에서 확인하지는 못했습니다. TailPilot 자체를 끝내거나 가리려면 Dock 메뉴를 쓰거나 첫 화면을 먼저 누르세요.
- **맞바꾸기는 조종할 컴퓨터의 TailRemote 가 2.3.0 이상일 때** 듣습니다. 그보다 오래된 호스트에서는 아무것도 달라지지 않습니다.
- **Caps Lock 설정은 한국어를 쓰지 않아도 기본으로 켜져 있습니다.** 켜져 있는 동안에는 Windows 에서 Mac 으로 Caps Lock 을 보낼 수 없고(대문자는 Shift 로 칩니다), 이 PC 의 Caps Lock 표시등은 그대로 바뀝니다. Mac 에 TailPilot 이 켜져 있지 않고 ⌃Space 단축키도 꺼져 있으면 Control+Space 가 Mac 의 앞에 있는 앱으로 갑니다. Caps Lock 을 그대로 보내려면 설정을 끕니다.
- **조종받는 Mac 의 Control+Space.** TailPilot 은 누군가 연결해 있고 macOS 가 그 키를 스스로 쓰지 않을 때만 Control+Space 를 받습니다. 그동안 그 Mac 의 편집기에는 Control+Space(코드 자동 완성 등)가 가지 않습니다. 그대로 쓰려면 Mac 에서 설정을 끕니다.
- **한국어로 바꾼 것이 가끔 듣지 않습니다.** 메뉴 막대는 한국어인데 영문이 그대로 나옵니다. 짧은 간격으로 240번 바꿔 본 가운데 20번 그랬고, 영문으로 돌아올 때는 없었습니다. 키를 두 번 더 누르거나 입력란을 다시 클릭하면 됩니다.
- **파일과 폴더 붙여넣기**는 Mac 과 Windows·Linux 사이에서 **Ctrl 과 Cmd 맞바꾸기**가 켜져 있어야 됩니다. 꺼져 있으면 파일은 상대 컴퓨터의 클립보드까지 가지만 붙여넣기 단축키가 다른 키로 도착합니다(⌘V 는 Win+V). 보내는 동안에는 키보드와 마우스 입력이 모두 기다렸다가 끝난 뒤에 전해지고, 원격 화면 창이 포커스를 잃으면 취소됩니다. 파일이 도착할 때까지 창을 앞에 두세요. 또 Viewer 는 키를 누른 뒤 80ms 만 파일을 기다립니다. 측정한 Mac 에서는 새로 연 창의 첫 붙여넣기가 67ms 까지 걸렸고 그 뒤로는 1 ~ 18ms 였습니다. 복사한 파일이 도착하지 않으면 단축키를 한 번 더 누르세요. TailRemote 의 Viewer 가 가진 한계입니다. 폴더는 바뀐 것이 없어도 붙여 넣을 때마다 다시 보냅니다. Mac 에서는 폴더 안의 숨긴 파일(점으로 시작하는 이름)과 심볼릭 링크가 빠지고, 끌어 놓아도 같습니다.
- **Viewer 가 받지 않는 끌어 놓기.** 다른 앱에서 끌어 온 웹 링크를 원격 화면 창에 놓으면 기본 브라우저가 그 링크를 열 수 있습니다. 창은 호스트의 페이지에 그대로 남습니다.
- **Android 에서는 파일을 보낼 수 없습니다.**
- **Windows 에서 Ctrl+Alt+Enter 는 TailPilot 이 씁니다.** 원격 컴퓨터의 프로그램에는 TailPilot 으로 이 키를 보낼 수 없습니다. macOS 에는 이 단축키가 없으니 포인터를 화면 맨 위로 올려 제목 막대를 씁니다.
- **답이 늦는 페이지.** 살아 있는 원격 화면이라도 페이지가 15 ~ 20초 동안 답하지 못하면 Mac 에서는 「연결 실패」로 보이고 전체 화면에서 나옵니다. 줄은 저절로 돌아오지만 전체 화면에는 다시 들어가야 합니다. Windows 에서는 그 창이 닫히고, 다시 연결해야 합니다.
- **위젯은 Tailscale 이 꺼지는 것을 알지 못합니다.** Android 가 알려 주지 않기 때문입니다. 위젯 밖에서 Tailscale 을 끄면 다음 갱신(길게는 30분)이나 새로 고침 화살표를 누를 때까지 Tailscale 이 연결된 것으로, 목록은 앞서의 것으로 남습니다. 다른 VPN 을 쓰다가 Tailscale 로 바꾼 것도 다음 갱신 때 반영됩니다.
- **「강제 중지」한 뒤**에는 TailPilot 을 한 번 열 때까지 Android 가 위젯을 회색으로 가립니다.

## 권한

앱 안의 「권한 및 설정」이 같은 내용을 상태와 함께 보여 줍니다. 허용됐는지 시스템이 알려 주지 않는 항목은 앱도 「확인할 수 없음」이라고 표시합니다.

### macOS

| 항목 | 무엇을 위한 것인가 | 시스템이 묻는 때 | 나중에 바꾸는 곳 |
| --- | --- | --- | --- |
| Tailscale 연결 | Tailscale 모드 호스트는 이 기기가 tailnet 에 연결돼 있어야 보입니다 | 묻지 않습니다. Tailscale 앱에서 연결을 켭니다 | Tailscale 앱 |
| 같은 네트워크에서 장치 찾기(선택) | 같은 Wi-Fi·유선 네트워크의 호스트를 자동으로 찾습니다. Tailscale 로 연결할 때는 필요 없습니다 | 안내에서 「허용 요청」을 눌렀을 때. 「허용」을 고릅니다 | 시스템 설정 > 개인정보 보호 및 보안 > 로컬 네트워크 |
| 파일 받기 | 호스트에서 받은 파일을 다운로드 폴더에 저장합니다 | 처음 받을 때 물을 수 있습니다 | 시스템 설정 > 개인정보 보호 및 보안 > 파일 및 폴더 > TailPilot > 다운로드 |
| 붙여넣기 | 이 Mac 에서 복사한 글을 원격 화면에 붙여 넣을 때 클립보드를 읽습니다 | TailPilot 이 클립보드를 읽을 때 물을 수 있습니다 | 시스템 설정 > 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기 |

### Windows

| 항목 | 무엇을 위한 것인가 | 시스템이 묻는 때 | 나중에 바꾸는 곳 |
| --- | --- | --- | --- |
| Tailscale 연결 | Tailscale 모드 호스트는 이 기기가 tailnet 에 연결돼 있어야 보입니다 | 묻지 않습니다. Tailscale 앱에서 연결을 켭니다 | Tailscale 앱 |
| 같은 네트워크에서 장치 찾기(선택) | 같은 네트워크의 호스트를 자동으로 찾으려면 Windows 방화벽이 TailPilot 을 허용해야 합니다. Tailscale 로 연결할 때는 필요 없습니다 | 안내에서 「찾기 시작」을 누른 뒤 Windows 보안 창이 뜨면 「허용」(또는 「액세스 허용」)을 누릅니다 | Windows 보안 > 방화벽 및 네트워크 보호 > 방화벽에서 앱 허용 > 설정 변경 |

이 컴퓨터의 TailRemote 를 TailPilot 에서 「시작」할 때 Windows 가 관리자 승인을 요청할 수 있습니다. 승인을 요청하는 쪽은 TailRemote 입니다.

### Android

- **Tailscale**: Tailscale 앱을 열어 같은 계정으로 로그인하고 연결을 켭니다. 상태 표시줄에 열쇠(VPN) 아이콘이 보이면 됩니다. 안내의 「VPN 설정 열기」로 시스템의 VPN 설정을 열 수 있습니다.
- **LAN / VPN 모드 호스트**는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다. 권한은 필요 없습니다. 모바일 데이터에서는 열리지 않습니다.
- 계정은 Tailscale 앱 안에서 바꿉니다.

### 설정

「권한 및 설정」에는 앱의 설정도 같이 있습니다. 설정마다 쓰이는 플랫폼에서만 보이고, 처음 실행 안내에는 나오지 않습니다.

| 설정 | 보이는 곳 | 기본값 | 하는 일 |
| --- | --- | --- | --- |
| 원격 화면 창 | macOS, Windows | 「최대화해서 열기」 | 새 원격 화면 창을 여는 방식 |
| Ctrl 과 Cmd 맞바꾸기 | macOS, Windows | 켜짐 | Mac 과 Windows·Linux 사이에서 ⌘ 단축키를 Ctrl 단축키로, Ctrl 단축키를 ⌘ 단축키로 보냅니다 |
| Caps Lock 으로 Mac 의 한/영 전환 | Windows | 켜짐 | Caps Lock 이나 한/영 키를 누르면 원격 Mac 에 Control+Space 를 보냅니다 |
| 원격으로 조종받을 때 한/영 전환 | macOS | 켜짐 | 이 Mac 이 조종받는 동안 Control+Space 로 한/영을 바꿉니다. macOS 의 단축키가 꺼져 있어도 됩니다 |
| 작은 창으로 계속 보기(PIP) | Android | 켜짐 | 앱을 벗어나면 원격 화면을 작은 창으로 남깁니다 |
| 홈 화면 위젯 | Android | — | 홈 화면에 위젯을 놓아 달라고 요청하는 버튼 |

앞의 셋은 다음에 여는 원격 화면 창부터 적용됩니다. 같은 네트워크 검색은 위 표의 「같은 네트워크에서 장치 찾기」 항목에서 켭니다.

## 동작 방식

TailRemote 의 원격 화면(Viewer)은 각 호스트가 자기 버전에 맞게 직접 내려주는 웹 페이지입니다. TailPilot 은 그 페이지를 앱 창의 최상위 문서로 그대로 열고, 작은 스크립트([`shim/viewer-shim.js`](shim/viewer-shim.js))를 주입해 클립보드, 전체 화면, 연결 상태를 네이티브 쪽과 잇습니다. Windows 에서는 그 뒤에 더 작은 스크립트 둘이 붙습니다. 전체 화면 단축키를 맡는 [`shim/fullscreen-shortcut.js`](shim/fullscreen-shortcut.js)와, 그 설정이 켜져 있을 때 Caps Lock 키를 맡는 [`shim/key-remap.js`](shim/key-remap.js)입니다. 장치 목록은 TailPilot 이 직접 만듭니다. Tailscale 이 알려 준 장치와 같은 네트워크에서 찾은 장치에 `GET /api/device` 를 보내 TailRemote 호스트인지 확인합니다.

```mermaid
flowchart LR
  subgraph app["TailPilot (이 기기)"]
    ui["첫 화면<br/>장치 목록"]
    shell["앱 셸<br/>Tauri"]
    core["tailpilot-core<br/>탐색, 저장소"]
    viewer["Viewer 창<br/>호스트의 페이지 + shim"]
    ui -->|"명령"| shell
    shell --> core
    shell -->|"shim 주입"| viewer
  end
  tailscale["Tailscale CLI"]
  host["TailRemote 호스트<br/>조종할 컴퓨터"]
  core -->|"상태 읽기"| tailscale
  core -->|"TailRemote 인지 확인"| host
  host -->|"Viewer 페이지, 화면 스트림"| viewer
  viewer -->|"키보드, 마우스"| host
```

**왜 fork 하지 않고 감싸는가.** TailRemote 의 Viewer 와 호스트 사이 프로토콜에는 버전 협상이 없어서, Viewer 사본을 앱에 넣으면 호스트가 업데이트되는 순간 어긋납니다. 호스트는 다른 출처에서 띄운 페이지의 요청을 받지 않고 iframe 으로 끼워 넣는 것도 막으므로, 호스트가 내려준 페이지를 그대로 여는 것이 유일하게 깨지지 않는 방법입니다. 이렇게 하면 호스트가 업데이트될 때 Viewer 도 함께 바뀌어 따라갈 코드가 없고, 이 저장소에는 TailRemote 의 코드가 한 줄도 들어가지 않습니다. TailPilot 이 원본에 기대는 것은 포트, API 경로, 페이지의 요소 id 같은 작은 「계약」뿐이며, 그 목록을 [`upstream/contract.json`](upstream/contract.json) 에 두고 원본의 새 릴리스마다 자동으로 검사합니다.

모듈 사이의 형식과 플랫폼별 동작은 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) 에, 원본에 기대는 항목은 [upstream/CONTRACT.md](upstream/CONTRACT.md) 에 있습니다.

## 보안과 개인정보

- **저장하는 것.** 앱 데이터 폴더에 파일 두 개를 둡니다. `hosts.json` 에는 저장한 장치(주소, 표시 이름, 호스트가 알려 준 이름, OS 와 장치 종류, 마지막 연결 시각)가, `settings.json` 에는 안내를 봤는지, 같은 네트워크 검색을 켰는지, 원격 화면 창을 어떻게 여는지, 작은 창(PIP)을 켰는지, 그리고 키 설정 둘이 들어갑니다. 바로 연결 메뉴는 장치 이름과 주소를 앱 밖에도 남깁니다. Windows 에서는 사용자 프로필의 점프 목록 저장소에, Android 에서는 런처의 바로가기 저장소에 남습니다. Android 의 홈 화면 위젯은 보여 줄 장치의 이름, 주소, OS 와 마지막으로 확인한 시각을 앱 데이터에 둡니다. 원격 화면 페이지가 남기는 쿠키와 저장소는 앱의 WebView 가 보관합니다. 앱은 작은 진단 로그(경고와 오류, 최대 약 40 KB)도 시스템의 로그 폴더에 남깁니다. macOS 는 `~/Library/Logs/app.tailpilot`, Windows 는 `%LOCALAPPDATA%\app.tailpilot\logs` 입니다. 어디로도 보내지 않습니다.
- **접속 코드는 저장하지 않습니다.** 공유 URL 에 든 코드는 메모리에만 두었다가 다음 연결 한 번에 쓰고 버립니다. 그 뒤의 인증은 호스트가 WebView 에 심는 쿠키가 기억합니다.
- **읽는 것과 바꾸는 것.** 상태를 보여 주려고 이 기기의 Tailscale CLI 로 상태와 계정 목록을 주기적으로 읽습니다. Tailscale 을 연결하거나 계정을 바꾸는 명령, TailRemote 를 시작하거나 그 창을 여는 일은 버튼을 눌렀을 때만 실행합니다. 로그인, 로그아웃, 끄기는 하지 않습니다. 창 없이 떠 있는 동안에도 바로 연결 메뉴가 낡지 않게 같은 장치 확인을 1분쯤마다 되풀이합니다. Windows 에서 Tailscale 트레이 앱이 꺼져 있으면, TailPilot 이 트레이에 남아 있는 동안 그 확인이 Tailscale CLI 를 1분쯤마다 실행합니다.
- **이 기기의 TailRemote.** 켜져 있는지는 이 기기 안의 포트에 요청을 보내 봅니다. TailRemote 의 비밀 파일, 공유 주소, 접속 코드는 읽지 않습니다.
- **나가는 통신.** TailPilot 의 서버는 없고 사용 기록을 수집하지 않습니다. 앱이 스스로 보내는 요청은 TailRemote 호스트에 보내는 확인 요청(호스트인지, 모니터 목록, 다른 장치 목록), 켰을 때의 같은 네트워크 검색, 이 기기 안의 포트 확인뿐입니다. Windows 에서 Caps Lock 설정이 켜져 있는 동안에는 원격 화면 창마다 자기 호스트에 상태를 한 번 묻습니다(`GET /api/status`, Viewer 도 보내는 요청). 호스트가 Mac 인지 알기 위한 것이고, 호스트가 답할 때까지는 원격 화면을 쓰는 동안 2초에 한 번까지 다시 묻습니다. 도움말 링크는 눌렀을 때 기본 브라우저로 엽니다.
- **원격 화면 페이지의 권한.** 호스트가 내려준 페이지는 상태 보고, 클립보드 읽기·쓰기, 전체 화면, 나가기 다섯 가지만 앱에 요청할 수 있습니다. 장치 목록, 설정, Tailscale 을 다루는 명령은 부를 수 없습니다. 데스크톱에서 클립보드 읽기와 쓰기는 그 창이 앞에 있을 때만 허용합니다. 믿는 호스트에만 연결하세요.
- **보내는 파일.** 호스트의 페이지가 받는 것은 그 창에 붙여 넣거나 끌어 놓은 파일뿐이고, 브라우저에서 그 호스트를 열었을 때와 같습니다. 파일을 올리는 것은 TailRemote 의 Viewer 이고, 붙여 넣은 폴더만 TailPilot 이 그 페이지 안에서 같은 호스트로 올립니다. TailPilot 은 파일의 내용을 들여다보지 않습니다. 폴더를 붙여 넣거나 끌어 놓으면 그 안의 파일이 원격 컴퓨터로 갑니다.
- **Android 의 홈 화면 위젯.** 위젯을 놓으면 장치 이름이 홈 화면에 그대로 보입니다(잠금 화면에는 놓을 수 없습니다). 위젯을 놓아 둔 동안에는 앱을 열지 않아도 30분마다, 새로 고침을 누를 때, VPN 이 켜질 때 앱과 같은 확인 요청을 보냅니다(저장한 호스트와 그 호스트를 통해 찾은 장치에). 접속 코드는 위젯에 저장되지도, 위젯을 거쳐 가지도 않습니다.
- **LAN / VPN 모드**는 TailRemote 의 설계대로 암호화하지 않는 HTTP 를 씁니다. 보내는 파일도 암호화되지 않은 채 갑니다. 믿을 수 있는 네트워크에서만 쓰세요.
- **Android 의 파일 받기**는 시스템 다운로드 관리자에 맡깁니다. LAN / VPN 모드 호스트가 요구하는 쿠키를 그 요청에 같이 넘깁니다.
- **Android 의 백업.** 앱 데이터는 클라우드 백업과 기기 간 옮기기에서 뺍니다. 인증을 기억하는 쿠키가 그 안에 있기 때문입니다. 그래서 저장한 장치 목록도 새 휴대폰으로 옮겨지지 않습니다.

## 자주 묻는 질문

**TailPilot 만 설치하면 되나요?**
아니요. 조종할 컴퓨터에 TailRemote 가 있어야 합니다. TailPilot 은 TailRemote 를 대신하지 않고, TailRemote 를 포함하지도 않습니다.

**장치가 목록에 나타나지 않습니다.**
조종할 컴퓨터에서 TailRemote 가 켜져 있는지, 두 기기가 같은 tailnet 에 있는지, tailnet 에 HTTPS 인증서가 켜져 있는지 확인하세요. Android 에서는 Tailscale 장치 하나를 전체 이름으로 먼저 추가해야 나머지가 보입니다. 주소를 알면 **장치 추가**로 직접 넣을 수 있습니다.

**TailRemote 가 업데이트되면 TailPilot 도 업데이트해야 하나요?**
대부분은 아닙니다. 원격 화면은 호스트가 내려주므로 호스트와 함께 바뀝니다. TailPilot 이 기대는 부분이 바뀐 경우에만 고쳐야 하고, 그 여부는 GitHub Actions 워크플로가 매일 검사해 이 저장소의 이슈로 남깁니다.

**Android 에서 Tailscale 계정을 바꿀 수 있나요?**
TailPilot 에서는 안 됩니다. Android 에서는 다른 앱이 Tailscale 의 상태나 계정을 읽을 수 없어서, Tailscale 앱 안에서 바꿉니다.

**다른 컴퓨터의 TailRemote 를 멀리서 켤 수 있나요?**
아니요. 「시작」은 TailPilot 이 떠 있는 그 컴퓨터의 TailRemote 만 켭니다.

**창을 닫았는데 TailPilot 이 계속 떠 있습니다. 어떻게 끝내나요?**
바로 연결 메뉴를 계속 쓸 수 있게 일부러 그렇게 했습니다. macOS 는 ⌘Q 를 누르거나 Dock 메뉴에서 「종료」를, Windows 는 트레이 아이콘을 오른쪽 단추로 눌러 「종료」를 고르세요. ⌘Q 는 첫 화면이 키보드를 받고 있을 때 TailPilot 을 끝냅니다. 원격 화면이 받고 있을 때는 원격 컴퓨터로 가므로 Dock 메뉴를 쓰세요.

**Dock·트레이·점프 목록 메뉴에 장치가 보이지 않습니다.**
메뉴에는 지금 연결할 수 있는 장치만 나오고, 목록 창을 닫아 둔 동안에는 1분쯤마다 새로 고칩니다. macOS 에서는 Dock 메뉴를 열 때도 새로 고침이 시작되니 몇 초 뒤에 다시 열어 보세요.

**업데이트한 뒤로 ⌘ 과 Ctrl 단축키가 원격 컴퓨터에서 다르게 듣습니다.**
「Ctrl 과 Cmd 맞바꾸기」는 0.1.1 에서 새로 생겼고 기본으로 켜져 있습니다. Mac 의 ⌘V 가 Windows 에서, Windows 의 Ctrl+V 가 Mac 에서 붙여넣기로 듣게 하려는 것입니다. 예전처럼 쓰려면 「권한 및 설정」에서 끄고 원격 화면을 다시 엽니다.

**Windows 에서 Caps Lock 이 Mac 으로 가지 않습니다.**
Windows 에서는 「Caps Lock 으로 Mac 의 한/영 전환」이 기본으로 켜져 있어서 Caps Lock 대신 Control+Space 를 보냅니다. 「권한 및 설정」에서 끄고 원격 화면을 다시 엽니다.

**Windows 에서 원격 화면이 「이 페이지에 문제가 있습니다」로 멈췄습니다.**
0.1.0 은 H.265 영상을 강제로 켰고, 한 Windows 11 PC 에서 Mac 호스트에 연결할 때 페이지가 죽었습니다(`STATUS_ACCESS_VIOLATION`). 0.1.1 은 코덱을 Edge 의 기본값에 맡기고, 그렇게 바꾼 확인용 빌드는 그 PC 에서 원격 화면이 나왔습니다. 그래도 죽으면 같은 주소를 그 PC 의 Edge 로 열어 보고, Edge 에서도 죽는지 알려 주세요.

**위젯은 Tailscale 이 연결됐다고 하는데 저는 껐습니다.**
VPN 이 꺼지는 것은 Android 가 위젯에 알려 주지 않습니다. 새로 고침 화살표를 누르거나 다음 갱신(길게는 30분)을 기다리세요.

**자동 업데이트가 있나요?**
없습니다. 새 버전은 [릴리스 페이지](https://github.com/banb3515/tailpilot/releases)에서 받습니다.

**왜 서명이 없나요?**
유료 개발자 인증서 없이 배포하기 때문입니다. 내려받은 파일을 믿기 어렵다면 소스에서 직접 빌드할 수 있습니다.

## 소스에서 빌드

준비물: Node 22, pnpm 10, Rust(stable, 1.92 이상), 그리고 [Tauri v2 의 플랫폼별 준비물](https://tauri.app/start/prerequisites/).

```sh
pnpm install          # 의존성 설치
pnpm tauri dev        # 앱을 개발 모드로 실행
pnpm dev              # 첫 화면만 브라우저에서 보기 (가짜 데이터, http://localhost:1420)
pnpm tauri build      # 이 컴퓨터용 꾸러미 만들기
```

`pnpm dev` 는 실제 Tailscale 이나 호스트를 건드리지 않습니다. 주소 뒤에 `?mock=<시나리오>` 를 붙여 상태를 고릅니다(예: `?mock=first-run`, `?mock=android`, `?mock=tailscale-off`). 시나리오 목록은 [`src/lib/mock/scenarios.ts`](src/lib/mock/scenarios.ts) 에 있습니다.

| 플랫폼 | 명령 | 결과물 |
| --- | --- | --- |
| macOS (Apple Silicon) | `pnpm tauri build` | `target/release/bundle/dmg/*.dmg`, `target/release/bundle/macos/TailPilot.app` |
| Windows 11 (x64) | `pnpm tauri build --bundles nsis` | `target/release/bundle/nsis/*.exe` |
| Android (arm64) | `pnpm tauri android build --apk --target aarch64` | `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk` |

GitHub Actions 의 **Build** 워크플로([`.github/workflows/build.yml`](.github/workflows/build.yml))도 같은 명령을 씁니다. 직접 실행하거나 `v*` 태그를 올리면 macOS 와 Windows 를 빌드하고, 태그로 돌았을 때는 그 둘과 서드파티 라이선스 파일을 초안 릴리스에 붙입니다. Android 는 직접 실행하면서 `android` 를 켰을 때만 빌드하고 릴리스에는 붙이지 않습니다.

### Android APK

Android SDK(플랫폼 36), NDK 27, JDK 21 이상, Rust 타깃이 더 필요합니다.

```sh
rustup target add aarch64-linux-android
export NDK_HOME="$ANDROID_HOME/ndk/<설치한 NDK 버전>"
pnpm tauri android build --apk --target aarch64
```

Android 프로젝트는 [`src-tauri/gen/android`](src-tauri/gen/android) 에 들어 있어 `tauri android init` 을 다시 돌릴 필요가 없습니다. 릴리스 빌드도 그 컴퓨터의 디버그 키로 서명합니다. 네이티브 라이브러리는 페이지 크기가 16 KB 인 기기에서도 불러올 수 있게 정렬해 링크합니다([`src-tauri/build.rs`](src-tauri/build.rs)).

### 직접 만든 파일을 남에게 줄 때

Rust 는 빌드한 폴더의 절대 경로를 실행 파일 안에 남깁니다. 홈 폴더 아래에서 빌드하면 그 경로에 계정 이름이 들어갑니다. 만든 파일을 남에게 줄 생각이면 경로를 바꿔 적게 한 뒤 빌드합니다(zsh, bash).

```sh
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$PWD=tailpilot"
pnpm tauri build      # Android 는 pnpm tauri android build --apk --target aarch64
```

- 저장소 루트에서 실행합니다. `$HOME` 규칙을 먼저, 빌드 폴더 규칙을 나중에 적습니다. rustc 는 맞는 규칙 가운데 마지막 것을 씁니다.
- `RUSTFLAGS` 는 값을 공백으로 나누므로, 경로에 공백이 있으면 쓸 수 없습니다.
- 확인은 `strings -a <실행 파일> | grep -c -F "$HOME"` 으로 하고, `0` 이 나와야 합니다. 실행 파일은 macOS 에서 `TailPilot.app/Contents/MacOS/tailpilot`, Android 에서 APK 를 풀면 나오는 `lib/arm64-v8a/libtailpilot_lib.so` 입니다.
- 이 변수를 처음 주면 모든 크레이트를 한 번 다시 컴파일합니다.

GitHub Actions 로 만든 파일에는 빌드 서버의 경로만 들어갑니다.

### 테스트

```sh
pnpm test                         # 첫 화면, shim, 스크립트 (vitest)
pnpm exec tsc --noEmit            # 타입 검사
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked   # core 와 앱 셸
```

앱 셸은 컴파일할 때 `dist/` 폴더가 있어야 합니다. 없으면 `pnpm build` 를 한 번 돌립니다. Kotlin 단위 테스트는 APK 를 한 번 빌드한 뒤에 `src-tauri/gen/android` 에서 `./gradlew :app:testArm64DebugUnitTest` 로 돌립니다.

### 원본 계약 검사

```sh
git clone --depth 1 --branch v2.5.0 https://github.com/LewisOrton/tailremote.git ../tailremote
pnpm check:upstream ../tailremote
```

종료 코드는 `0` 모두 통과, `1` 원본이 계약에서 벗어남, `2` 검사를 돌리지 못함입니다. 스크립트는 원본 파일을 읽기만 합니다. 검사가 실패했을 때와 원본이 새 릴리스를 냈을 때 할 일은 [upstream/CONTRACT.md](upstream/CONTRACT.md) 에 있습니다.

### 저장소 구성

| 경로 | 역할 |
| --- | --- |
| `crates/tailpilot-core/` | 주소 해석, 장치 탐색, 저장소, Tailscale 과 이 기기의 호스트 다루기 (Rust, Tauri 에 의존하지 않음) |
| `src-tauri/` | 앱 셸: 명령, Viewer 창, 권한 설정 (Rust, Tauri v2) |
| `src-tauri/gen/android/` | Android 프로젝트 (Kotlin, Gradle) |
| `src/` | 첫 화면 UI (React + TypeScript) |
| `shim/viewer-shim.js` | 호스트가 내려준 Viewer 에 주입하는 스크립트 |
| `shim/fullscreen-shortcut.js` | Windows 와 Linux 에서 shim 뒤에 붙여 넣는 전체 화면 단축키와 그 안내 |
| `shim/key-remap.js` | Windows 에서 설정이 켜져 있을 때 shim 뒤에 붙여 넣는, 원격 Mac 을 위한 Caps Lock 키 처리 |
| `upstream/` | 원본 계약(`contract.json`)과 그 설명(`CONTRACT.md`) |
| `licenses/` | 배포 파일에 넣는 서드파티 라이선스 전문(`THIRD_PARTY_LICENSES.txt`)과 그것을 만드는 입력 |
| `scripts/` | 원본 계약 검사와 서드파티 라이선스 파일 생성 스크립트 (Node) |
| `.github/workflows/` | 테스트(`ci.yml`), 빌드(`build.yml`), 원본 릴리스 감시(`upstream-watch.yml`) |
| `docs/` | 구조 문서와 화면 그림 |

## 기여

이슈와 PR 을 환영합니다. 시작하기 전에 [CONTRIBUTING.md](CONTRIBUTING.md) 를 읽어 주세요. 원격 화면 안에서 생기는 문제는 대부분 TailRemote 쪽의 것이므로, 브라우저에서 같은 호스트를 열었을 때도 생기는지 먼저 확인해 주세요.

## 라이선스와 고지

TailPilot 의 코드는 [MIT 라이선스](LICENSE)입니다.

- **[TailRemote](https://github.com/LewisOrton/tailremote)** 는 AGPL-3.0 으로 배포됩니다. 이 저장소와 TailPilot 의 배포 파일은 TailRemote 의 소스나 실행 파일을 담지 않습니다. 원격 화면은 쓰는 사람의 호스트가 실행 중에 직접 내려줍니다.
- **[ethan-trackit/tailremote-viewer](https://github.com/ethan-trackit/tailremote-viewer)** (MIT): 주입 스크립트의 WebKit 보정, 클립보드, 키 주입은 이 프로젝트의 방식을 옮겨 다시 쓴 것입니다. 자세한 내용과 라이선스 전문은 [shim/NOTICE.md](shim/NOTICE.md) 와 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 에 있습니다.
- **[Tailscale](https://tailscale.com)**: TailPilot 은 사용자가 설치한 Tailscale 의 CLI 를 실행할 뿐, Tailscale 의 코드를 담지 않습니다.
- **[Tauri](https://tauri.app)** 와 **[React](https://react.dev)** 로 만들었습니다. 배포 파일에는 이 둘을 비롯한 오픈소스 Rust·npm·Android 라이브러리가 들어갑니다. 대부분 MIT 또는 Apache-2.0 이고, 나머지는 다른 허용적 라이선스이거나 MPL-2.0(고치지 않고 쓰는 다섯 개)이며, GPL·AGPL·LGPL 은 없습니다. 이 라이브러리들의 저작권 표시와 라이선스 전문은 [licenses/THIRD_PARTY_LICENSES.txt](licenses/THIRD_PARTY_LICENSES.txt) 에 모았고, 같은 파일이 모든 배포 파일 안에 들어 있습니다. 라이선스별 요약과 배포 파일에서 그 파일이 있는 자리는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 에 있습니다.

TailRemote 와 Tailscale 은 각 소유자의 이름이자 상표입니다. TailPilot 은 어떤 호스트에 접속하는 앱인지 설명할 때만 그 이름을 쓰고, 앱의 이름과 아이콘에는 쓰지 않습니다.
