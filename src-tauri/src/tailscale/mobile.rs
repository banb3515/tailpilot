//! 모바일의 Tailscale. 다른 앱인 Tailscale 의 상태나 계정은 읽을 수 없다.
//!
//! Android 에서는 Kotlin 플러그인(`crate::android_bridge`)이 Tailscale 앱이 설치돼 있는지와 VPN 이
//! 켜져 있는지를 알려 주고, 연결 요청과 앱 열기를 해 준다. 단계는 늘 `unknown` 이다.
//! iOS 는 대상 플랫폼이 아니어서 아무것도 하지 않고 「알 수 없음」만 돌려준다.
//!
//! 플러그인 호출은 화면(UI) 스레드에 일을 맡기고 기다린다. 여기 함수들은 명령에서만 불리므로 괜찮지만,
//! 탐색·페이지 로드 핸들러처럼 UI 스레드에서 도는 곳에서는 부르면 안 된다.

use tailpilot_core::tailscale::{TailscaleControlError, TailscaleStatus};
use tauri::AppHandle;

#[cfg(not(target_os = "android"))]
pub use self::unsupported::{connect, open_app, status};
#[cfg(target_os = "android")]
pub use crate::android_bridge::{connect, open_app, status};

/// 계정 전환은 모바일에서 제공하지 않는다(`canSwitch` 가 늘 거짓이라 첫 화면도 부르지 않는다).
/// Tailscale 앱 안에서 바꾸도록 안내하고, 여기서는 아무것도 바꾸지 않은 지금 상태를 돌려준다.
pub async fn switch_account(
    app: &AppHandle,
    _id: &str,
) -> Result<TailscaleStatus, TailscaleControlError> {
    Ok(status(app).await)
}

#[cfg(not(target_os = "android"))]
mod unsupported {
    use tailpilot_core::Platform;

    use super::*;

    pub async fn status(_app: &AppHandle) -> TailscaleStatus {
        TailscaleStatus::unknown(Platform::current())
    }

    pub async fn connect(app: &AppHandle) -> TailscaleStatus {
        status(app).await
    }

    pub async fn open_app(_app: &AppHandle) -> Result<(), TailscaleControlError> {
        Err(TailscaleControlError::Unsupported)
    }
}
