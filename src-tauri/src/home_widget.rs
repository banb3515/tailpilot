//! 홈 화면 위젯을 앱 안에서 놓기 (`docs/ARCHITECTURE.md` 12절의 「홈 화면 위젯」, 위젯 자체는 8절).
//!
//! 위젯이 있는 곳은 Android 뿐이다. 「권한 및 설정」의 버튼이 홈 화면에 위젯을 놓아 달라고 요청하고,
//! 놓을지는 홈 화면이 띄우는 확인 창에서 사용자가 정한다. 다른 플랫폼에서는 놓을 수 없다고만 답한다.

use serde::Serialize;
use tauri::AppHandle;

use crate::error::{CommandError, CommandResult, ErrorCode};

/// 홈 화면이 요청을 받지 않았을 때의 거절 문구.
const PIN_REFUSED: &str = "이 홈 화면은 앱의 요청으로 위젯을 추가하지 않습니다";

/// 첫 화면에 알려 주는 위젯의 형편.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeWidgetStatus {
    /// 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. 거짓이면 사용자가 홈 화면의 위젯 목록에서 직접 놓아야 한다.
    can_pin: bool,
}

/// 홈 화면이 요청을 받았는지를 명령의 답으로 바꾼다. 받지 않았으면 `notFound` 다.
fn pin_reply(requested: bool) -> CommandResult<()> {
    if requested {
        Ok(())
    } else {
        Err(CommandError::new(ErrorCode::NotFound, PIN_REFUSED))
    }
}

#[cfg(target_os = "android")]
mod platform {
    use tauri::AppHandle;

    use crate::android_bridge;

    pub async fn can_pin(app: &AppHandle) -> bool {
        match android_bridge::widget_pin_supported(app).await {
            Ok(supported) => supported,
            Err(reason) => {
                log::warn!("홈 화면이 위젯을 놓아 주는지 알 수 없음: {reason}");
                false
            }
        }
    }

    pub async fn request_pin(app: &AppHandle) -> Result<bool, String> {
        android_bridge::request_pin_widget(app).await
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    use tauri::AppHandle;

    pub async fn can_pin(_app: &AppHandle) -> bool {
        false
    }

    pub async fn request_pin(_app: &AppHandle) -> Result<bool, String> {
        Ok(false)
    }
}

#[tauri::command]
pub async fn home_widget_status(app: AppHandle) -> HomeWidgetStatus {
    HomeWidgetStatus {
        can_pin: platform::can_pin(&app).await,
    }
}

/// 홈 화면에 위젯을 놓아 달라고 요청한다. 요청이 받아들여지면 홈 화면이 확인 창을 띄운다.
/// 사용자가 거기서 놓았는지는 알 수 없다.
#[tauri::command]
pub async fn add_home_widget(app: AppHandle) -> CommandResult<()> {
    let requested = platform::request_pin(&app)
        .await
        .map_err(CommandError::internal)?;
    pin_reply(requested)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_serializes_as_camel_case() {
        let json = serde_json::to_value(HomeWidgetStatus { can_pin: true }).expect("직렬화");
        assert_eq!(json, serde_json::json!({ "canPin": true }));
    }

    #[test]
    fn request_taken_by_the_home_screen_is_a_success() {
        assert!(pin_reply(true).is_ok());
    }

    #[test]
    fn request_the_home_screen_did_not_take_is_reported_as_not_found() {
        // 첫 화면은 이 코드를 보고 위젯 목록에서 직접 놓는 방법을 안내한다.
        let refused = pin_reply(false).expect_err("거절");
        assert_eq!(refused.code, ErrorCode::NotFound);
        assert_eq!(refused.message, PIN_REFUSED);
    }
}
