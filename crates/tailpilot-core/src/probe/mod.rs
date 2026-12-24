//! 호스트에 HTTP 로 물어보는 부분: TailRemote 인지 확인, 상세 조회, 다른 장치 목록.

mod parse;
mod readiness;

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::address::HostAddress;
use crate::contract;
use crate::model::HostDetails;

pub(crate) use readiness::HostReadiness;

/// 연결 제한 시간. 원본의 프로브 값(1.5초)을 따른다.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);
/// `probe` 전체 제한 시간.
const PROBE_TIMEOUT: Duration = Duration::from_millis(2500);
/// `details` 전체 제한 시간.
const DETAILS_TIMEOUT: Duration = Duration::from_secs(4);
/// `peers` 전체 제한 시간. 호스트가 자기 피어를 직접 프로브하므로 오래 걸린다.
const PEERS_TIMEOUT: Duration = Duration::from_secs(20);
/// `/api/device` 응답 본문의 최대 크기.
const MAX_DEVICE_BODY_BYTES: usize = 256 * 1024;
/// `/api/status` 응답 본문의 최대 크기.
const MAX_STATUS_BODY_BYTES: usize = 2 * 1024 * 1024;
/// `/api/peers` 응답 본문의 최대 크기.
const MAX_PEERS_BODY_BYTES: usize = 2 * 1024 * 1024;

/// 프로브 한 번의 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// TailRemote 호스트가 답했다.
    Host {
        name: String,
        device_type: Option<String>,
        viewing: bool,
        latency_ms: u32,
    },
    /// LAN 모드 호스트이고 인증이 필요하다(401 + `authRequired: true`).
    NeedsPairing { latency_ms: u32 },
    /// 응답은 왔지만 TailRemote 가 아니다.
    NotTailRemote,
    /// 연결 실패 또는 시간 초과.
    Unreachable,
}

/// `/api/peers` 의 한 줄. 그 호스트가 본 다른 장치다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerRow {
    pub id: String,
    pub name: String,
    pub dns: String,
    pub os: String,
    /// 정규화한 origin(`https://x.ts.net:7443`).
    pub url: String,
    pub device_type: Option<String>,
    /// 그 호스트가 보기에 접속할 수 있는가.
    pub available: bool,
    pub viewing: bool,
    pub latency_ms: Option<u32>,
    pub network_path: Option<String>,
    pub last_seen: Option<String>,
}

/// 호스트 조회 실패.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProbeError {
    #[error("HTTP 클라이언트를 만들지 못했습니다: {0}")]
    Client(String),
    #[error("호스트에 연결하지 못했습니다: {0}")]
    Unreachable(String),
    #[error("호스트가 인증을 요구합니다")]
    NeedsPairing,
    #[error("TailRemote 호스트가 아닙니다")]
    NotTailRemote,
    #[error("호스트가 HTTP {0} 으로 답했습니다")]
    Status(u16),
    #[error("호스트 응답을 해석하지 못했습니다: {0}")]
    Parse(String),
}

/// 요청별 제한 시간. 테스트에서 짧게 바꿀 수 있게 묶어 둔다.
#[derive(Debug, Clone, Copy)]
struct Timeouts {
    connect: Duration,
    probe: Duration,
    details: Duration,
    peers: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: CONNECT_TIMEOUT,
            probe: PROBE_TIMEOUT,
            details: DETAILS_TIMEOUT,
            peers: PEERS_TIMEOUT,
        }
    }
}

/// 받은 응답. 본문은 정해 둔 크기까지만 읽는다.
struct Fetched {
    status: u16,
    body: Vec<u8>,
    latency_ms: u32,
}

/// 호스트 조회기. 내부의 연결 풀을 같이 쓰도록 하나를 만들어 계속 쓴다.
#[derive(Debug, Clone)]
pub struct Prober {
    client: reqwest::Client,
    timeouts: Timeouts,
}

impl Prober {
    /// 조회기를 만든다. 시스템 프록시를 쓰지 않고, 리다이렉트를 따라가지 않고, 쿠키를 보내지 않는다.
    pub fn new(user_agent: &str) -> Result<Self, ProbeError> {
        Self::with_timeouts(user_agent, Timeouts::default())
    }

    fn with_timeouts(user_agent: &str, timeouts: Timeouts) -> Result<Self, ProbeError> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(timeouts.connect)
            .build()
            .map_err(|error| ProbeError::Client(error.to_string()))?;
        Ok(Self { client, timeouts })
    }

    /// `GET /api/device` 로 TailRemote 호스트인지 확인한다.
    pub async fn probe(&self, addr: &HostAddress) -> ProbeOutcome {
        let url = addr.url(contract::DEVICE_PATH);
        match self
            .fetch(&url, self.timeouts.probe, MAX_DEVICE_BODY_BYTES)
            .await
        {
            Ok(fetched) => {
                parse::classify_device(fetched.status, &fetched.body, fetched.latency_ms)
            }
            Err(FetchError::TooLarge) => ProbeOutcome::NotTailRemote,
            Err(FetchError::Transport(_)) => ProbeOutcome::Unreachable,
        }
    }

    /// `GET /api/status` 로 이름, 버전, 모니터 목록을 얻는다.
    pub async fn details(&self, addr: &HostAddress) -> Result<HostDetails, ProbeError> {
        let url = addr.url(contract::STATUS_PATH);
        let fetched = self
            .fetch(&url, self.timeouts.details, MAX_STATUS_BODY_BYTES)
            .await?;
        parse::parse_details(fetched.status, &fetched.body)
    }

    /// `GET /api/status` 에서 호스트가 쓸 준비가 됐는지 알려 주는 값만 읽는다.
    pub(crate) async fn readiness(&self, addr: &HostAddress) -> Result<HostReadiness, ProbeError> {
        let url = addr.url(contract::STATUS_PATH);
        let fetched = self
            .fetch(&url, self.timeouts.details, MAX_STATUS_BODY_BYTES)
            .await?;
        readiness::parse_readiness(fetched.status, &fetched.body)
    }

    /// `GET /api/peers` 로 그 호스트가 아는 다른 장치를 얻는다(Tailscale 모드, v2.4.0 이상).
    pub async fn peers(&self, addr: &HostAddress) -> Result<Vec<PeerRow>, ProbeError> {
        let url = addr.url(contract::PEERS_PATH);
        let fetched = self
            .fetch(&url, self.timeouts.peers, MAX_PEERS_BODY_BYTES)
            .await?;
        parse::parse_peers(fetched.status, &fetched.body)
    }

    async fn fetch(
        &self,
        url: &str,
        total: Duration,
        max_body: usize,
    ) -> Result<Fetched, FetchError> {
        let started = Instant::now();
        let mut response = self
            .client
            .get(url)
            .timeout(total)
            .send()
            .await
            .map_err(FetchError::transport)?;
        let latency_ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(FetchError::transport)? {
            if body.len() + chunk.len() > max_body {
                return Err(FetchError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Fetched {
            status,
            body,
            latency_ms,
        })
    }
}

/// 응답을 받지 못한 이유.
enum FetchError {
    Transport(String),
    TooLarge,
}

impl FetchError {
    fn transport(error: reqwest::Error) -> Self {
        // 오류 문구에서 주소를 뺀다. 호스트 이름이 로그나 화면에 그대로 남지 않게 한다.
        let error = error.without_url();
        let reason = if error.is_timeout() {
            "시간 초과".to_string()
        } else if error.is_connect() {
            "연결 실패".to_string()
        } else {
            error.to_string()
        };
        FetchError::Transport(reason)
    }
}

impl From<FetchError> for ProbeError {
    fn from(error: FetchError) -> Self {
        match error {
            FetchError::Transport(reason) => ProbeError::Unreachable(reason),
            FetchError::TooLarge => ProbeError::Parse("응답이 너무 큽니다".to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
