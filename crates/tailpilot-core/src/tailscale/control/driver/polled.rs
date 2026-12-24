//! 주기적인 읽기가 쓰는 부분: Windows 트레이 앱이 떠 있는지 보기, 그 결과에 맞춘 상태 읽기.
//!
//! 언제 읽고 언제 아끼는지는 `tailscale::poll` 이 정한다. 여기는 그 규칙이 시키는 읽기만 한다.

use super::{AccountsReading, AppLauncher, Controller, TailscalePhase, TailscaleStatus, compose};
use crate::process::ProcessRunner;

impl<R: ProcessRunner> Controller<R> {
    /// Windows: 트레이 앱이 떠 있는가.
    ///
    /// 프로세스 목록만 본다. Tailscale 백엔드에는 연결하지 않는다.
    /// 트레이 앱이 없는 플랫폼·설치이거나 목록을 읽지 못했으면 `None` 이다.
    pub(in crate::tailscale::control) async fn tray_state(&self) -> Option<bool> {
        let Some(AppLauncher::WindowsTray { exe }) = &self.env.app else {
            return None;
        };
        self.tray_running(exe).await
    }

    /// 주기적으로 읽는 상태. `tray_running` 은 [`Self::tray_state`] 의 결과다.
    ///
    /// 트레이 앱이 꺼져 있으면(`Some(false)`) CLI 를 한 번만 실행한다. 연결돼 있지 않으면 계정 목록은
    /// 묻지 않는다. 그 상태는 어차피 「Tailscale 열기」 안내로 바뀌어 나가고, CLI 를 실행할 때마다
    /// 백엔드가 프로필을 올렸다 내리기 때문이다. 그 밖에는 [`Self::status`] 와 같다.
    pub(in crate::tailscale::control) async fn polled_status(
        &self,
        tray_running: Option<bool>,
    ) -> TailscaleStatus {
        if tray_running != Some(false) {
            return self.status().await;
        }
        let Some(cli) = self.env.cli.as_deref() else {
            return self.not_installed();
        };
        let reading = self.read_backend(cli).await;
        if reading.phase() == TailscalePhase::Running {
            return self.finish(cli, reading).await;
        }
        compose(&self.env, reading, AccountsReading::Unavailable)
    }
}
