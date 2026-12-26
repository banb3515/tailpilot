//! 호스트에 HTTP 로 물어보는 부분: TailRemote 인지 확인, 연결 전 확인, 상세 조회, 다른 장치 목록.

mod parse;
mod readiness;

use std::error::Error as _;
use std::io;
use std::net::{IpAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::address::{HostAddress, HostKind};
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

/// 연결 전 확인에서 tailnet 호스트에 연결을 시도하는 횟수. 답이 없으면 3.0초 뒤에 그만둔다.
const TAILNET_CONNECT_ATTEMPTS: u32 = 2;
/// 연결 전 확인에서 직접(LAN) 호스트에 연결을 시도하는 횟수. 답이 없으면 7.5초 뒤에 그만둔다.
/// 잠들어 있던 호스트가 연결 요청에 깨어나 7초쯤 뒤에야 답하는 경우까지 기다린다.
const DIRECT_CONNECT_ATTEMPTS: u32 = 5;
/// 연결은 됐는데 응답이 제때 끝나지 않았을 때 다시 물어보는 횟수.
const RESPONSE_TIMEOUT_RETRIES: u32 = 1;
/// 요청을 보낸 연결이 답을 주지 않고 끊겼을 때 다시 물어보는 횟수.
///
/// 조회기는 연결을 붙잡아 두고 다시 쓴다. 호스트가 그 연결을 닫는 바로 그때 요청이 나가면 멀쩡한 호스트인데도
/// 답 없이 끊긴다. 새 연결로 한 번 더 물으면 답한다.
const BROKEN_EXCHANGE_RETRIES: u32 = 1;
/// tailnet 호스트의 연결 전 확인 전체에 쓰는 시간.
const TAILNET_PREFLIGHT_CAP: Duration = Duration::from_millis(5500);
/// 직접(LAN) 호스트의 연결 전 확인 전체에 쓰는 시간.
const DIRECT_PREFLIGHT_CAP: Duration = Duration::from_secs(10);
/// 연결하지 못한 호스트의 이름을 찾아보는 데 쓰는 시간.
const NAME_LOOKUP_TIMEOUT: Duration = Duration::from_secs(1);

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

/// 연결하기 전에 호스트를 확인한 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preflight {
    /// TailRemote 호스트가 답했다. 인증이 필요한 호스트도 여기에 든다(코드는 호스트의 페이지가 받는다).
    Ready,
    /// 응답은 왔지만 TailRemote 가 아니다.
    NotTailRemote,
    /// 호스트에 닿지 못했다.
    Unreachable(UnreachableCause),
}

/// 호스트에 닿지 못한 까닭.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreachableCause {
    /// 이름에 해당하는 주소가 없다.
    NameNotFound,
    /// 연결이 거절됐거나 정해 둔 시간 안에 답이 없었다.
    NoAnswer,
    /// 그 밖의 실패. TLS 를 맺지 못했거나, 연결이 답 없이 끊겼거나, HTTP 가 아닌 답이 왔다.
    Other,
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

/// 연결 전 확인의 한도. 호스트 종류에 따라 다르다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreflightLimits {
    /// 연결 단계에서 시간이 지났을 때, 처음 것까지 쳐서 연결을 시도하는 횟수.
    connect_attempts: u32,
    /// 확인 전체에 쓰는 시간. 지나면 답이 없는 것으로 본다.
    overall: Duration,
}

impl PreflightLimits {
    const fn for_kind(kind: HostKind) -> Self {
        match kind {
            HostKind::Tailnet => Self {
                connect_attempts: TAILNET_CONNECT_ATTEMPTS,
                overall: TAILNET_PREFLIGHT_CAP,
            },
            HostKind::Direct => Self {
                connect_attempts: DIRECT_CONNECT_ATTEMPTS,
                overall: DIRECT_PREFLIGHT_CAP,
            },
        }
    }
}

/// 이름을 한 번 찾아본 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameLookup {
    /// 주소가 있다.
    Found,
    /// 주소가 없다.
    NotFound,
    /// 정해 둔 시간 안에 알아내지 못했다.
    Unknown,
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
        let client = client_builder(user_agent, timeouts)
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
            Err(FetchError::Transport { .. }) => ProbeOutcome::Unreachable,
        }
    }

    /// 연결하기 전에 `GET /api/device` 로 호스트를 확인한다. `probe` 와 같은 요청을 같은 연결 풀로 보낸다.
    ///
    /// 답이 없으면 호스트 종류에 따라 정해 둔 횟수만큼 다시 시도하고, 요청을 보낸 연결이 답 없이 끊겼으면
    /// 한 번 더 묻는다. 그래도 닿지 못하면 까닭을 가려 준다.
    /// 이 future 는 어느 `await` 에서 버려도 된다. 셸은 버리는 것으로 확인을 그만둔다.
    pub async fn preflight(&self, addr: &HostAddress) -> Preflight {
        let limits = PreflightLimits::for_kind(addr.kind());
        self.preflight_with(addr, limits, resolve_name).await
    }

    /// 한도와 이름 찾기를 받아서 하는 `preflight`. 테스트가 둘을 바꿔 끼운다.
    async fn preflight_with<L, F>(
        &self,
        addr: &HostAddress,
        limits: PreflightLimits,
        lookup: L,
    ) -> Preflight
    where
        L: FnOnce(String, u16) -> F,
        F: Future<Output = NameLookup>,
    {
        let started = Instant::now();
        let checking = self.check_host(addr, limits.connect_attempts, lookup);
        let outcome = tokio::time::timeout(limits.overall, checking)
            .await
            .unwrap_or(Preflight::Unreachable(UnreachableCause::NoAnswer));
        // 걸린 시간은 한도를 고칠 때 본다. 주소와 이름은 남기지 않는다.
        let elapsed_ms = started.elapsed().as_millis();
        log::info!("연결 전 확인을 마침: {outcome:?}, {elapsed_ms}ms");
        outcome
    }

    /// 답을 받거나 더 시도할 수 없게 될 때까지 `GET /api/device` 를 보낸다.
    async fn check_host<L, F>(
        &self,
        addr: &HostAddress,
        connect_attempts: u32,
        lookup: L,
    ) -> Preflight
    where
        L: FnOnce(String, u16) -> F,
        F: Future<Output = NameLookup>,
    {
        let url = addr.url(contract::DEVICE_PATH);
        let mut failures = Failures::default();
        loop {
            let fetched = self
                .fetch(&url, self.timeouts.probe, MAX_DEVICE_BODY_BYTES)
                .await;
            let cause = match fetched {
                Ok(fetched) => return preflight_of_answer(&fetched),
                Err(FetchError::TooLarge) => return Preflight::NotTailRemote,
                Err(FetchError::Transport { cause, .. }) => cause,
            };
            if !failures.allows_another(cause, connect_attempts) {
                return Preflight::Unreachable(unreachable_cause(cause, addr, lookup).await);
            }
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

/// 조회기가 쓰는 HTTP 클라이언트의 설정. 테스트가 같은 설정에 이름 풀이만 바꿔 끼울 수 있게 떼어 둔다.
fn client_builder(user_agent: &str, timeouts: Timeouts) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(user_agent)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(timeouts.connect)
}

/// 응답을 받지 못한 이유.
enum FetchError {
    Transport {
        reason: String,
        cause: TransportCause,
    },
    TooLarge,
}

impl FetchError {
    fn transport(error: reqwest::Error) -> Self {
        // 오류 문구에서 주소를 뺀다. 호스트 이름이 로그나 화면에 그대로 남지 않게 한다.
        let error = error.without_url();
        let cause = TransportCause::of(&error);
        let reason = if error.is_timeout() {
            "시간 초과".to_string()
        } else if error.is_connect() {
            "연결 실패".to_string()
        } else {
            error.to_string()
        };
        FetchError::Transport { reason, cause }
    }
}

impl From<FetchError> for ProbeError {
    fn from(error: FetchError) -> Self {
        match error {
            FetchError::Transport { reason, .. } => ProbeError::Unreachable(reason),
            FetchError::TooLarge => ProbeError::Parse("응답이 너무 큽니다".to_string()),
        }
    }
}

/// 전송이 실패한 자리. 연결 전 확인이 다시 시도할지, 무엇 때문이라고 알릴지 정하는 데 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransportCause {
    /// 연결 단계(이름 풀이, TCP, TLS)에서 제한 시간이 지났다.
    ConnectTimeout,
    /// 연결은 됐지만 응답이 제한 시간 안에 끝나지 않았다.
    ResponseTimeout,
    /// 연결하지 못했다. 거절됐거나 이름을 풀지 못했다.
    Connect,
    /// 연결 단계에서 TLS 를 맺지 못했다.
    Tls,
    /// 연결된 뒤의 실패. 요청을 보낸 연결이 답 없이 끊겼거나, 답이 HTTP 가 아니거나, 답을 받다가 끊겼다.
    BrokenExchange,
}

impl TransportCause {
    fn of(error: &reqwest::Error) -> Self {
        match (error.is_timeout(), error.is_connect()) {
            (true, true) => Self::ConnectTimeout,
            (true, false) => Self::ResponseTimeout,
            (false, true) if failed_in_tls(error) => Self::Tls,
            (false, true) => Self::Connect,
            (false, false) => Self::BrokenExchange,
        }
    }
}

/// 연결 전 확인 한 번에서 지금까지 실패한 횟수. 실패한 자리마다 따로 센다.
#[derive(Debug, Default)]
struct Failures {
    connect_timeouts: u32,
    response_timeouts: u32,
    broken_exchanges: u32,
}

impl Failures {
    /// 방금의 실패를 세고, 한 번 더 물어봐도 되는지 답한다.
    ///
    /// 거절된 연결, 풀리지 않는 이름, 맺지 못한 TLS 는 다시 해도 같으므로 그 자리에서 끝낸다.
    fn allows_another(&mut self, cause: TransportCause, connect_attempts: u32) -> bool {
        match cause {
            TransportCause::ConnectTimeout => {
                self.connect_timeouts += 1;
                self.connect_timeouts < connect_attempts
            }
            TransportCause::ResponseTimeout => {
                self.response_timeouts += 1;
                self.response_timeouts <= RESPONSE_TIMEOUT_RETRIES
            }
            TransportCause::BrokenExchange => {
                self.broken_exchanges += 1;
                self.broken_exchanges <= BROKEN_EXCHANGE_RETRIES
            }
            TransportCause::Connect | TransportCause::Tls => false,
        }
    }
}

/// 연결 오류가 TLS 단계에서 났는가.
///
/// TLS 계층은 TLS 가 아닌 답과 인증서 문제를 `InvalidData` 로, 핸드셰이크 도중에 닫힌 연결을
/// `UnexpectedEof` 로 알린다. 이 오류는 `io::Error` 에 한 번 더 싸여 올라오는데 `io::Error::source()` 는
/// 싸인 오류를 건너뛴다. 그래서 `get_ref()` 로 안쪽을 본다. TCP 와 이름 풀이의 오류는 이렇게 겹쳐 있지
/// 않으므로, 겹쳐 있으면 종류가 무엇이든 TLS 단계에서 난 것으로 본다(핸드셰이크 도중에 상대가 연결을
/// 끊어 버린 경우가 그렇다).
fn failed_in_tls(error: &reqwest::Error) -> bool {
    let mut source = error.source();
    while let Some(current) = source {
        if current
            .downcast_ref::<io::Error>()
            .is_some_and(is_tls_failure)
        {
            return true;
        }
        source = current.source();
    }
    false
}

fn is_tls_failure(error: &io::Error) -> bool {
    let reported_by_tls = matches!(
        error.kind(),
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
    );
    reported_by_tls || error.get_ref().is_some_and(|inner| inner.is::<io::Error>())
}

/// 응답을 받았을 때의 결과. 인증이 필요한 호스트도 열 수 있다. 코드는 호스트의 페이지가 받는다.
fn preflight_of_answer(fetched: &Fetched) -> Preflight {
    match parse::classify_device(fetched.status, &fetched.body, fetched.latency_ms) {
        ProbeOutcome::Host { .. } | ProbeOutcome::NeedsPairing { .. } => Preflight::Ready,
        ProbeOutcome::NotTailRemote => Preflight::NotTailRemote,
        // 응답을 분류한 결과에는 나오지 않는다. 나온다면 까닭을 모르는 실패다.
        ProbeOutcome::Unreachable => Preflight::Unreachable(UnreachableCause::Other),
    }
}

/// 더 시도하지 않기로 한 전송 실패를 닿지 못한 까닭으로 바꾼다.
async fn unreachable_cause<L, F>(
    cause: TransportCause,
    addr: &HostAddress,
    lookup: L,
) -> UnreachableCause
where
    L: FnOnce(String, u16) -> F,
    F: Future<Output = NameLookup>,
{
    match cause {
        TransportCause::ConnectTimeout | TransportCause::ResponseTimeout => {
            UnreachableCause::NoAnswer
        }
        TransportCause::Tls | TransportCause::BrokenExchange => UnreachableCause::Other,
        TransportCause::Connect => connect_failure_cause(addr, lookup).await,
    }
}

/// 연결하지 못한 호스트의 이름을 한 번 찾아보고 까닭을 가린다. IP 주소로 적은 호스트는 찾아볼 이름이 없다.
async fn connect_failure_cause<L, F>(addr: &HostAddress, lookup: L) -> UnreachableCause
where
    L: FnOnce(String, u16) -> F,
    F: Future<Output = NameLookup>,
{
    if addr.host.parse::<IpAddr>().is_ok() {
        return UnreachableCause::NoAnswer;
    }
    match lookup(addr.host.clone(), addr.port).await {
        NameLookup::NotFound => UnreachableCause::NameNotFound,
        // 알아내지 못했으면 이름 탓으로 돌리지 않는다.
        NameLookup::Found | NameLookup::Unknown => UnreachableCause::NoAnswer,
    }
}

/// 운영체제에 이름을 한 번 물어본다. 찾지 못했다는 오류와 주소가 없는 답을 똑같이 주소가 없는 것으로 본다.
async fn resolve_name(host: String, port: u16) -> NameLookup {
    let has_address = move || {
        (host.as_str(), port)
            .to_socket_addrs()
            .is_ok_and(|mut addresses| addresses.next().is_some())
    };
    looked_up_within(NAME_LOOKUP_TIMEOUT, has_address).await
}

/// 이름에 주소가 있는지 알아보는 일(`has_address`)을 따로 돌리고 `limit` 까지만 기다린다.
///
/// 운영체제의 이름 풀이는 막히는 호출이고 길게는 수십 초 걸린다. 그 안에 끝나지 않으면 알아내지 못한 것이다.
/// 나중에 무엇이라고 답하든 쓰지 않는다.
async fn looked_up_within(
    limit: Duration,
    has_address: impl FnOnce() -> bool + Send + 'static,
) -> NameLookup {
    let lookup = tokio::task::spawn_blocking(has_address);
    match tokio::time::timeout(limit, lookup).await {
        Ok(Ok(true)) => NameLookup::Found,
        Ok(Ok(false)) => NameLookup::NotFound,
        Ok(Err(error)) => {
            log::warn!("이름을 찾아보는 작업이 끝나지 못했습니다: {error}");
            NameLookup::Unknown
        }
        Err(_) => NameLookup::Unknown,
    }
}

#[cfg(test)]
mod tests;
