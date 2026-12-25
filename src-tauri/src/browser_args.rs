//! Windows 의 WebView2 에 넘기는 인자 (`docs/ARCHITECTURE.md` 7절).

/// WebView2 에 넘기는 인자. 한 앱의 모든 창이 같은 값을 써야 한다
/// (값이 다르면 같은 데이터 폴더를 쓸 수 없어 창이 뜨지 않는다).
///
/// wry 가 스스로 넘기는 기본값과 같은 글이다. 인자를 따로 주면 wry 의 기본값이 통째로 빠지므로, 모든 창이 같은
/// 값을 쓴다는 것이 코드에 보이도록 여기 적어 둔다. 앞은 WebView2 의 작은 메뉴와 SmartScreen 을 끄는 값이고,
/// 뒤는 소리가 사용자 동작 없이도 나게 하는 값이다.
///
/// 브라우저 기능을 켜는 `--enable-features` 는 넣지 않는다. v0.1.0 은 WebRTC 의 H.265 수신
/// (`WebRtcAllowH265Receive`, `PlatformHEVCDecoderSupport`)을 억지로 켰다. Edge 는 그 수신을 기본으로 켜지 않는다고
/// 하는데(Microsoft Q&A 의 답이고 직접 재 보지는 않았다), 켜면 WebView2 가 H.265 를 받을 수 있다고 알리고,
/// 원본 Viewer 의 자동 코덱 선택이 H.265 를 골라 Mac 호스트가 HEVC 를 보낸다. 그 빌드를 Windows 11 PC 에서 처음 돌렸을 때 Mac 호스트에 연결하면 Viewer 의 페이지가
/// `STATUS_ACCESS_VIOLATION` 으로 죽었다. 이 인자만 뺀 빌드를 같은 PC 에 설치하자 원격 화면이 정상으로 나왔다.
/// 그래서 Edge 가 기본으로 협상하는 것만 하게 둔다. H.265 가 필요하면 이 인자가 아니라 Edge 가 켰을 때 따라간다.
pub(crate) const WEBVIEW2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

#[cfg(test)]
mod tests {
    use super::*;

    /// wry 0.58.2 가 인자를 따로 받지 않았을 때 스스로 넘기는 값(`src/webview2/mod.rs`).
    /// 자동 재생 쪽은 wry 의 `autoplay` 가 켜져 있을 때 붙고, tauri 는 그 기본값(켜짐)을 바꾸지 않는다.
    const WRY_DEFAULT_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

    #[test]
    fn webview2_gets_only_what_wry_passes_by_default() {
        assert_eq!(WEBVIEW2_ARGS, WRY_DEFAULT_ARGS);
    }

    #[test]
    fn no_browser_feature_is_forced_on() {
        // 코덱을 비롯한 브라우저 기능을 억지로 켜지 않는다. WebView2 는 Edge 가 기본으로 하는 것만 협상해야 한다.
        assert!(!WEBVIEW2_ARGS.contains("--enable-features"));
        for forced in ["H265", "HEVC"] {
            assert!(!WEBVIEW2_ARGS.contains(forced), "{forced}");
        }
    }
}
