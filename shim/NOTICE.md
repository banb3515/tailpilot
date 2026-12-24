# 출처 고지

`viewer-shim.js` 의 일부 동작은 아래 MIT 라이선스 프로젝트의 방식을 옮긴 것이다. 코드를 그대로 가져오지는 않았고, 같은 일을 하는 로직을 이 저장소의 구조에 맞게 다시 썼다.

## TailRemote Viewer (ethan-trackit/tailremote-viewer)

- 저장소: <https://github.com/ethan-trackit/tailremote-viewer>
- 참고한 파일: `Sources/ViewerKit/PageScripts.swift`, `Tests/ViewerKitTests/PageStateTests.swift`
- 라이선스: MIT

옮긴 것:

| shim 의 기능 | 옮긴 내용 |
| --- | --- |
| WebKit 보정: playout-delay | `createOffer` 가 만든 SDP 에서 playout-delay 확장(`a=extmap`) 줄을 빼는 것 |
| WebKit 보정: `#softKeyboard` | 포커스가 없는 `#softKeyboard` 에 대한 `setSelectionRange` 를 무시하는 것 |
| 클립보드 | WebKit 의 「붙여넣기」 확인을 피하려고 `read()` 를 엔진에 맡기지 않고 네이티브 쪽에서 읽는 것 |
| 키 주입 | `#stage` 에 합성 `KeyboardEvent` 를 보내고, 수식 키를 비트 합(shift 1, ctrl 2, alt 4, meta 8, caps 16)과 `modifierCapsLock` 으로 넘기는 것 |

라이선스 전문:

```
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

## 옮기지 않은 것

- 원본 TailRemote 의 코드는 넣지 않았다. shim 은 원본의 DOM id 와 웹 표준 API 에만 기댄다. 원본 소스는 그 동작을 맞추기 위해 읽기만 했다.
- AGPL 프로젝트(taildesk, tailremote-custom)의 코드는 읽지도 옮기지도 않았다.
