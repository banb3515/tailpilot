# 기여 안내

이슈와 PR 을 환영합니다. English speakers: a short summary is at the end of this file.

## 시작하기

준비물과 빌드 명령은 [README 의 「소스에서 빌드」](README.ko.md#소스에서-빌드)에 있습니다. 첫 화면만 고칠 때는 `pnpm dev` 로 충분합니다. 가짜 데이터로 돌기 때문에 Tailscale 이나 TailRemote 가 없어도 됩니다.

## 지켜 주세요

- **구조 문서가 기준입니다.** 모듈 사이의 형식과 동작은 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) 가 정합니다. 동작을 바꾸는 PR 은 그 문서도 같이 고칩니다. `src/lib/types.ts` 와 core 의 타입은 문서의 형식과 같아야 합니다.
- **TailRemote 의 코드를 가져오지 않습니다.** TailRemote 는 AGPL-3.0 이고 이 저장소는 MIT 입니다. 원본에 기대는 값은 `crates/tailpilot-core/src/contract.rs`, `upstream/contract.json`, `shim/viewer-shim.js` 에만 둡니다. 값을 더하거나 바꾸면 [upstream/CONTRACT.md](upstream/CONTRACT.md) 의 절차를 따릅니다.
- **아무것도 자동으로 하지 않습니다.** Tailscale 이나 TailRemote 의 상태를 바꾸는 일은 사용자가 버튼을 눌렀을 때만 합니다. 그런 명령(`tailscale up`, `tailscale switch`, TailRemote `start`)은 테스트에서 실제로 실행하지 않고 가짜 실행기로 확인합니다.
- **실제 이름과 주소를 넣지 않습니다.** 공개 저장소입니다. 코드, 테스트, 문서, 화면 그림에 실제 호스트 이름, tailnet 이름, IP 주소, 계정, 접속 코드를 넣지 않습니다. 자리표시 값을 씁니다: `desk.tail1234.ts.net`, `192.168.0.10`, `ABC123`, `user@example.com`.
- **주석과 화면 문구는 한국어입니다.** 화면 문구는 `src/i18n/ko.ts` 와 `src/i18n/en.ts` 를 같이 고칩니다. OS 메뉴 이름은 확인한 것만 적습니다.
- **작게 나눕니다.** 파일과 함수를 작게 유지하고, 새 동작에는 테스트를 같이 넣습니다. 버그를 고칠 때는 실패하는 테스트를 먼저 씁니다.
- **의존성을 바꾸면 라이선스 모음을 다시 만듭니다.** `Cargo.lock`, 앱에 실리는 npm 패키지, Android 의 Gradle 의존성을 바꿨다면 `pnpm licenses:generate` 로 `licenses/THIRD_PARTY_LICENSES.txt` 를 다시 만들어 같이 커밋합니다. 이 파일은 배포 파일에 들어가는 제3자 라이선스 전문이고, 다시 만들지 않으면 `pnpm test` 가 실패합니다. 준비물과 받아들이는 라이선스는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md#파일을-다시-만드는-법) 에 있습니다.

## PR 을 올리기 전에

```sh
pnpm exec tsc --noEmit
pnpm test
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Windows 와 Android 에서만 컴파일되는 코드는 CI 가 확인합니다. 원본 계약을 건드렸다면 `pnpm check:upstream <원본 체크아웃>` 도 돌립니다.

커밋 메시지는 기존 이력의 형식(`✨ Feat: 무엇이 어떻게 달라지는지 한국어 한 문장`)을 따릅니다.

## 화면 그림

README 는 영어(`README.md`)와 한국어(`README.ko.md`) 두 벌이고, 한쪽을 고치면 다른 쪽도 같은 구조로 고칩니다. 화면 그림은 `pnpm dev` 의 가짜 데이터로 찍습니다. 기기 픽셀 비율 2 로 찍어 `docs/screenshots/` 에 두고, 한국어와 영어(`-en`) 두 벌을 맞춥니다.

| 파일 | 주소 | 화면 크기 |
| --- | --- | --- |
| `launcher-light`, `launcher-dark` | `?mock=default` | 1100×720 |
| `account-menu` | `?mock=default` 에서 계정 메뉴를 연 상태 | 1100×720 |
| `setup-guide` | `?mock=first-run` | 1100×1060 |
| `launcher-android` | `?mock=android` | 412×915 |

## 이슈를 올릴 때

TailPilot 버전, OS 와 버전, 호스트의 TailRemote 버전, 연결 방식(Tailscale 또는 LAN / VPN), 재현 순서를 적어 주세요. 원격 화면 안에서 생기는 문제는 같은 호스트를 브라우저에서 열었을 때도 생기는지 알려 주면 원인을 가르는 데 도움이 됩니다. 실제 주소와 계정은 가리고 올려 주세요.

## In English

- The spec is [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (Korean). A change in behaviour updates that document in the same pull request.
- Never copy TailRemote code into this repository (TailRemote is AGPL-3.0, this project is MIT). Values that depend on upstream live only in `contract.rs`, `upstream/contract.json` and the shim.
- Nothing runs automatically: commands that change Tailscale or TailRemote run only on a click, and tests use a fake runner for them.
- No real host names, tailnet names, IP addresses, accounts or pairing codes anywhere. Use `desk.tail1234.ts.net`, `192.168.0.10`, `ABC123`, `user@example.com`.
- Code comments are Korean; UI strings go into both `src/i18n/ko.ts` and `src/i18n/en.ts`.
- The README exists in English (`README.md`) and Korean (`README.ko.md`). Change both, keeping the same structure.
- A change to `Cargo.lock`, to the npm packages the app ships or to the Android Gradle dependencies needs `pnpm licenses:generate`. `pnpm test` fails until the regenerated `licenses/THIRD_PARTY_LICENSES.txt` (the third-party license texts inside every package) is committed.
- Run the commands listed above before opening a pull request.
