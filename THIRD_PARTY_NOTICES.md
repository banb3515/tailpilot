# 제3자 고지

TailPilot 이 방식을 옮겨 왔거나 실행 중에 기대는 다른 프로젝트의 출처와 라이선스를 적는다. TailPilot 자체의 라이선스는 [LICENSE](LICENSE)(MIT)다. 앱에 함께 묶이는 Rust 크레이트와 npm 패키지의 라이선스는 각 패키지에 들어 있다.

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
