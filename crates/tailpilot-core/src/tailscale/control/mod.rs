//! Tailscale 상태 읽기, 연결, 계정 전환, 앱 열기(`docs/ARCHITECTURE.md` 10절).
//!
//! 아무것도 자동으로 하지 않는다. [`connect`], [`switch_account`], [`open_app`] 은 사용자가 눌렀을 때만 부른다.
//! 명령이 실패해도 가능한 한 오류 대신 바뀐 [`TailscaleStatus`] 를 돌려준다. 상태가 곧 안내다.
//!
//! Android 와 iOS 에서는 다른 앱의 상태를 읽을 수 없어서 `unknown` 을 돌려준다.
//! Android 의 VPN 정보는 셸의 Kotlin 플러그인이 읽고, [`android_status`] 로 상태를 만든다.

mod accounts;
mod backend;
mod driver;
mod env;
mod hint;
mod types;

use crate::platform::{DesktopOs, Platform};
use crate::process::SystemRunner;
use driver::Controller;
use env::TailscaleEnv;

pub use types::{
    AndroidVpnFacts, TailscaleAccount, TailscalePhase, TailscaleStatus, android_status,
    download_url,
};

/// Tailscale 조작을 시작하지도 못한 이유. 시작한 뒤의 실패는 [`TailscaleStatus`] 로 알린다.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TailscaleControlError {
    #[error("이 플랫폼에서는 Tailscale 을 조작할 수 없습니다")]
    Unsupported,
    #[error("Tailscale 이 설치되어 있지 않습니다")]
    NotInstalled,
    #[error("Tailscale 계정 id 가 올바르지 않습니다")]
    InvalidAccountId,
    #[error("Tailscale 앱을 열지 못했습니다: {0}")]
    OpenFailed(String),
}

/// 이 기기의 Tailscale 상태와 계정 목록을 읽는다. 아무것도 바꾸지 않는다.
pub async fn status() -> TailscaleStatus {
    match controller() {
        Some(controller) => controller.status().await,
        None => unsupported_status(),
    }
}

/// **시스템 상태를 바꾼다.** `stopped` 일 때만 인자 없는 `tailscale up` 으로 연결하고, 끝난 뒤의 상태를 돌려준다.
///
/// 다른 단계에서는 아무것도 실행하지 않고 지금 상태를 돌려준다. 길게는 1분쯤 걸린다.
/// 연결하지 못해 꺼진 채로 남으면 CLI 가 알린 이유를 `detail` 에 싣는다.
/// Android 의 연결은 셸의 Kotlin 플러그인이 한다. 거기서는 `unknown` 을 돌려줄 뿐이다.
pub async fn connect() -> TailscaleStatus {
    match controller() {
        Some(controller) => controller.connect().await,
        None => unsupported_status(),
    }
}

/// **시스템 상태를 바꾼다.** `tailscale switch <id>` 로 계정을 바꾸고, 꺼져 있으면 이어서 연결한다.
///
/// `id` 는 [`TailscaleAccount::id`] 다. 모양이 틀리면 `InvalidAccountId`, 지금 목록에 없는 id 면
/// 아무것도 실행하지 않고 지금 상태를 돌려준다. 계정을 바꾸면 열려 있는 tailnet 연결이 모두 끊긴다.
/// 이어서 하는 연결은 계정이 정말 바뀐 것을 목록에서 확인했을 때만 한다. 바뀌지 않았으면
/// 원래 계정을 건드리지 않고, CLI 가 알린 이유를 `detail` 에 싣는다.
/// Android 에서는 계정을 바꿀 수 없다. Tailscale 앱 안에서 한다.
pub async fn switch_account(id: &str) -> Result<TailscaleStatus, TailscaleControlError> {
    match controller() {
        Some(controller) => controller.switch_account(id).await,
        None => Ok(unsupported_status()),
    }
}

/// **다른 앱을 띄운다.** Tailscale 앱(macOS 메뉴 막대 앱, Windows 트레이 앱)을 연다.
///
/// Android 의 앱 열기는 셸의 Kotlin 플러그인이 한다. 거기서는 `Unsupported` 다.
pub async fn open_app() -> Result<(), TailscaleControlError> {
    match controller() {
        Some(controller) => controller.open_app().await,
        None => Err(TailscaleControlError::Unsupported),
    }
}

/// Windows 에서 Tailscale 트레이 앱이 떠 있는가. 주기적인 읽기를 줄일지 정하는 데 쓴다(`tailscale::poll`).
///
/// 프로세스 목록만 보고 Tailscale 백엔드에는 연결하지 않는다. 다른 플랫폼에서는 아무것도 실행하지 않고
/// `None` 이다. 트레이 앱을 찾지 못했거나 목록을 읽지 못했을 때도 `None` 이다.
pub(crate) async fn tray_app_running() -> Option<bool> {
    if DesktopOs::current() != Some(DesktopOs::Windows) {
        return None;
    }
    controller()?.tray_state().await
}

/// 주기적으로 읽는 상태. `tray_running` 은 [`tray_app_running`] 의 결과다.
///
/// 트레이 앱이 꺼져 있을 때(`Some(false)`)만 [`status`] 와 다르다. 그때는 CLI 를 한 번만 실행하고,
/// 연결돼 있지 않으면 계정 목록을 읽지 않는다.
pub(crate) async fn polled_status(tray_running: Option<bool>) -> TailscaleStatus {
    match controller() {
        Some(controller) => controller.polled_status(tray_running).await,
        None => unsupported_status(),
    }
}

/// 이 기기의 실제 Tailscale 을 다루는 조작기. CLI 가 없는 플랫폼(Android, iOS)에서는 `None`.
fn controller() -> Option<Controller<SystemRunner>> {
    let os = DesktopOs::current()?;
    Some(Controller::new(SystemRunner, TailscaleEnv::detect(os)))
}

/// CLI 가 없는 플랫폼의 답.
fn unsupported_status() -> TailscaleStatus {
    TailscaleStatus::unknown(Platform::current())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platforms_without_a_cli_report_unknown_with_no_capabilities() {
        let status = unsupported_status();
        assert_eq!(status.phase, TailscalePhase::Unknown);
        assert!(!status.can_connect && !status.can_switch && !status.can_open_app);
        assert!(status.accounts.is_empty());
    }

    #[test]
    fn a_controller_exists_exactly_on_desktop_platforms() {
        // 조작기를 만들기만 한다. 파일이 있는지만 보고 아무것도 실행하지 않는다.
        assert_eq!(controller().is_some(), !Platform::current().is_mobile());
    }

    // `connect`, `switch_account`, `open_app` 은 여기서 부르지 않는다. 실제 Tailscale 을 바꾸기 때문이다.
    // 그 순서는 `driver/tests.rs` 가 가짜 실행기로 확인한다.
}
