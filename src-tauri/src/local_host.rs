//! 이 기기의 TailRemote 호스트 (`docs/ARCHITECTURE.md` 11절).
//!
//! 살피고 켜는 순서는 core 의 `LocalHost` 가 가진다. 여기서는 준비 상태를 읽는 데 쓸
//! 이 기기의 tailnet 이름을 넘겨 주기만 한다. 호스트가 없는 플랫폼에서는 core 가 `unsupported` 로 답한다.

use std::time::Duration;

use tailpilot_core::local_host::{LocalHostError, LocalHostStatus};
use tauri::{AppHandle, Manager};

use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::state::{AppState, SelfName};

/// 앱을 막 켰을 때 첫 탐색이 이 기기의 tailnet 이름을 알아내기를 기다려 주는 시간.
/// 기다리지 않으면 첫 상태가 준비 여부를 확인하지 못한 채로 나간다.
const SELF_NAME_WAIT: Duration = Duration::from_secs(3);

fn local_host_error(err: LocalHostError) -> CommandError {
    match err {
        LocalHostError::Unsupported | LocalHostError::NotInstalled => {
            CommandError::new(ErrorCode::NotFound, err.to_string())
        }
        LocalHostError::OpenFailed(_) => CommandError::internal(err),
    }
}

async fn self_name(state: &AppState) -> SelfName {
    // 모바일에는 호스트가 없어 이름이 쓰이지 않는다.
    if cfg!(mobile) {
        return None;
    }
    state.self_name(SELF_NAME_WAIT).await
}

#[tauri::command]
pub async fn local_host_status(app: AppHandle) -> LocalHostStatus {
    let state = app.state::<AppState>();
    let self_name = self_name(&state).await;
    state
        .local_host
        .status(&state.prober, self_name.as_deref())
        .await
}

/// 꺼져 있을 때만 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다.
///
/// 한 번에 하나만 켠다. 켜는 중에 또 부르면 아무것도 실행하지 않고 `starting` 상태를 돌려준다
/// (`LocalHost` 가 진행 중인 시작을 기억한다). Windows 에서는 관리자 승인 창 때문에 2분쯤 걸릴 수 있다.
#[tauri::command]
pub async fn local_host_start(app: AppHandle) -> LocalHostStatus {
    let state = app.state::<AppState>();
    let self_name = self_name(&state).await;
    let status = state
        .local_host
        .start(&state.prober, self_name.as_deref())
        .await;
    log::info!(
        "TailRemote 호스트를 켠 뒤의 상태: {:?} (준비 상태를 읽음: {})",
        status.phase,
        status.readiness_checked
    );
    status
}

#[tauri::command]
pub async fn local_host_open(app: AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    state
        .local_host
        .open_window()
        .await
        .map_err(local_host_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_host_errors_map_to_ui_codes() {
        assert_eq!(
            local_host_error(LocalHostError::Unsupported).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            local_host_error(LocalHostError::NotInstalled).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            local_host_error(LocalHostError::OpenFailed("x".into())).code,
            ErrorCode::Internal
        );
    }
}
