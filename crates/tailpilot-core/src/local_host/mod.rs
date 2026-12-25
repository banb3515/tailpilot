//! 이 기기에 설치된 TailRemote 호스트(`docs/ARCHITECTURE.md` 11절).
//!
//! 이 기기를 제어당하게 하는 쪽이 꺼져 있으면 첫 화면에서 켤 수 있게 한다.
//! 호스트가 있는 곳은 macOS 와 Windows 다. Android·iOS·Linux 에서는 `unsupported` 를 돌려준다
//! (Linux 호스트는 나중에 더할 수 있다).
//!
//! 구성:
//! - `install`: 설치된 호스트 찾기. `plist`, `windows` 가 파일과 도구 출력을 해석한다.
//! - `loopback`: 호스트가 떠 있는지 이 기기 안의 포트로 확인한다.
//! - `system`: 위의 일을 하는 창구(프로세스, 파일, 포트). 테스트는 가짜를 끼운다.
//! - `manager`: 살피고 켜는 순서.

mod install;
mod loopback;
mod manager;
mod plist;
mod system;
mod windows;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::address::HostAddress;
use crate::contract::local_host as upstream;
use crate::discovery::tailnet_address;
use crate::probe::{HostReadiness, ProbeError, Prober};
use manager::{Manager, ReadinessSource};
use system::{HostEnv, RealSystem};

/// Windows 에서 관리자 승인 창을 취소해 켜지 못했을 때 `issues[].detail` 에 들어가는 고정 문구.
/// 화면은 이 값과 같은지 보고 그 언어의 안내로 바꿔 보여 준다.
pub const ADMIN_APPROVAL_CANCELLED: &str = "Administrator approval was cancelled.";

/// 이 기기의 호스트가 어떤 단계에 있는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LocalHostPhase {
    /// 이 플랫폼에는 호스트가 없다. 화면에 이 항목을 보이지 않는다.
    Unsupported,
    NotInstalled,
    /// 설치돼 있지만 꺼져 있다. 「시작」을 낼 수 있다.
    Stopped,
    /// 켜는 중이다.
    Starting,
    Running,
    /// 떠 있지만 손봐야 할 것이 있다(`issues`).
    NeedsAttention,
}

/// 손봐야 할 것의 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LocalHostIssueKind {
    /// macOS 의 화면 기록 권한이 꺼져 있다.
    ScreenRecording,
    /// macOS 의 손쉬운 사용 권한이 꺼져 있다.
    Accessibility,
    /// Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있다.
    Tailscale,
    /// 모니터를 찾지 못했다.
    NoDisplay,
    /// 그 밖의 것. 켜지 못한 이유도 여기에 담는다.
    Other,
}

/// 손봐야 할 것 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalHostIssue {
    pub kind: LocalHostIssueKind,
    /// 호스트가 준 설명(있을 때만).
    pub detail: Option<String>,
}

/// 이 기기의 호스트 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalHostStatus {
    pub phase: LocalHostPhase,
    /// 떠 있으면 호스트가 알려 준 버전, 아니면 설치된 버전.
    pub version: Option<String>,
    pub issues: Vec<LocalHostIssue>,
    /// 떠 있는 호스트의 준비 상태를 그 호스트의 `/api/status` 답에서 실제로 읽었는가.
    ///
    /// 포트는 답하는데 준비 상태를 읽지 못했을 때만 거짓이다(이 기기의 tailnet 이름을 아직 모르거나,
    /// 그 주소에 닿지 못했거나, 답을 알아보지 못했을 때). 그때의 `running` 은 「떠 있다」는 뜻일 뿐
    /// 「준비됐다」는 뜻이 아니다. 떠 있지 않은 단계에서는 확인할 것이 없어 늘 참이다.
    pub readiness_checked: bool,
    /// Windows: 시작할 때 관리자 승인 창이 뜰 수 있다.
    pub needs_admin_approval: bool,
    /// 설치 안내 주소(https).
    pub download_url: String,
}

impl LocalHostStatus {
    /// 호스트가 없을 때(`unsupported`, `notInstalled`)의 상태.
    pub(crate) fn without_host(phase: LocalHostPhase) -> Self {
        Self {
            phase,
            version: None,
            issues: Vec::new(),
            readiness_checked: true,
            needs_admin_approval: false,
            download_url: upstream::DOWNLOAD_URL.to_string(),
        }
    }
}

/// 호스트 창을 열지 못한 이유.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocalHostError {
    #[error("이 플랫폼에는 TailRemote 호스트가 없습니다")]
    Unsupported,
    #[error("TailRemote 가 설치되어 있지 않습니다")]
    NotInstalled,
    #[error("TailRemote 를 열지 못했습니다: {0}")]
    OpenFailed(String),
}

/// 이 기기의 호스트를 살피고 켜는 창구. 하나를 만들어 계속 쓴다.
#[derive(Debug)]
pub struct LocalHost {
    manager: Manager<RealSystem>,
}

impl LocalHost {
    /// 창구를 만든다. 아무것도 실행하거나 읽지 않는다.
    pub fn new(user_agent: &str) -> Result<Self, ProbeError> {
        Ok(Self {
            manager: Manager::new(RealSystem::new(user_agent)?, HostEnv::detect()),
        })
    }

    /// 지금 상태를 읽는다. 아무것도 바꾸지 않는다.
    ///
    /// `self_dns_name` 은 Tailscale 이 알려 준 이 기기의 MagicDNS 전체 이름이다
    /// (`TailnetInfo::self_name`). 주면 호스트의 `https://<이름>:7443/api/status` 를 읽어
    /// 준비됐는지와 손볼 것을 알아낸다. 없으면 떠 있는지만 안다(`readiness_checked` 가 거짓).
    pub async fn status(&self, prober: &Prober, self_dns_name: Option<&str>) -> LocalHostStatus {
        let readiness = TailnetReadiness::new(prober, self_dns_name);
        self.manager.status(&readiness).await
    }

    /// **시스템 상태를 바꾼다.** 꺼져 있을 때만 호스트를 켜고, 준비되거나 실패한 뒤의 상태를 돌려준다.
    ///
    /// 찾은 실행 파일에 `start` 만 넘긴다. macOS 는 길게 25초쯤, Windows 는 45초(관리자 승인 창이
    /// 뜰 수 있으면 120초)쯤 걸릴 수 있다. 켜지 못하면 `stopped` 와 함께 `issues` 에 이유를 담는다.
    pub async fn start(&self, prober: &Prober, self_dns_name: Option<&str>) -> LocalHostStatus {
        let readiness = TailnetReadiness::new(prober, self_dns_name);
        self.manager.start(&readiness).await
    }

    /// **다른 앱의 창을 띄운다.** 호스트의 자체 창을 연다. 권한 부여는 그 창에서 한다.
    pub async fn open_window(&self) -> Result<(), LocalHostError> {
        self.manager.open_window().await
    }
}

/// 이 기기의 tailnet 주소로 호스트의 준비 상태를 읽는다.
struct TailnetReadiness<'a> {
    prober: &'a Prober,
    address: Option<HostAddress>,
}

impl<'a> TailnetReadiness<'a> {
    fn new(prober: &'a Prober, self_dns_name: Option<&str>) -> Self {
        Self {
            prober,
            address: self_dns_name.and_then(tailnet_address),
        }
    }
}

impl ReadinessSource for TailnetReadiness<'_> {
    async fn read(&self) -> Option<Result<HostReadiness, ProbeError>> {
        let address = self.address.as_ref()?;
        Some(self.prober.readiness(address).await)
    }
}
