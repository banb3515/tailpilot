//! 데스크톱의 Tailscale: 이 기기에 설치된 Tailscale CLI 를 쓴다. 순서와 규칙은 core 가 가진다.

use tailpilot_core::tailscale::{self, TailscaleControlError, TailscaleStatus};
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// 주기적으로 불리므로 문지기를 거쳐 읽는다. Windows 에서 트레이 앱이 꺼져 있을 때만 읽기가 줄어든다.
pub async fn status(app: &AppHandle) -> TailscaleStatus {
    let state = app.state::<AppState>();
    state.tailscale.poll_gate().status().await
}

pub async fn connect(_app: &AppHandle) -> TailscaleStatus {
    tailscale::connect().await
}

pub async fn switch_account(
    _app: &AppHandle,
    id: &str,
) -> Result<TailscaleStatus, TailscaleControlError> {
    tailscale::switch_account(id).await
}

pub async fn open_app(_app: &AppHandle) -> Result<(), TailscaleControlError> {
    tailscale::open_app().await
}
