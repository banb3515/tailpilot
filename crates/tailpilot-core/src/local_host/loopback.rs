//! 호스트가 떠 있는지 이 기기 안의 포트로 확인한다.
//!
//! 호스트는 `127.0.0.1:17581` 을 이 기기 안에서만 연다. 비밀값(`local.key`) 없이 요청하면 403 으로 답하는데,
//! 어떤 HTTP 응답이든 오면 떠 있는 것이다. 호스트의 비밀 파일은 읽지 않는다.

use std::time::Duration;

use crate::contract::local_host as upstream;
use crate::probe::ProbeError;

/// 연결 제한 시간. Windows 는 닫힌 포트에 바로 거절하지 않고 다시 보내 보기 때문에 짧게 둔다.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(400);
/// 요청 전체 제한 시간.
const TOTAL_TIMEOUT: Duration = Duration::from_secs(1);

/// 호스트의 포트에 요청을 보내 보는 확인기.
#[derive(Debug, Clone)]
pub(super) struct LoopbackProbe {
    client: reqwest::Client,
    url: String,
}

impl LoopbackProbe {
    /// 시스템 프록시를 쓰지 않고 리다이렉트를 따라가지 않는다.
    pub(super) fn new(user_agent: &str) -> Result<Self, ProbeError> {
        Self::for_port(user_agent, upstream::LOOPBACK_PORT)
    }

    fn for_port(user_agent: &str, port: u16) -> Result<Self, ProbeError> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .build()
            .map_err(|error| ProbeError::Client(error.to_string()))?;
        Ok(Self {
            client,
            url: format!("http://{}:{port}/", upstream::LOOPBACK_HOST),
        })
    }

    /// 어떤 HTTP 응답이든 오면 `true`. 연결 거절과 시간 초과는 `false`.
    pub(super) async fn is_listening(&self) -> bool {
        self.client.get(&self.url).send().await.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use serde_json::json;

    use super::*;
    use crate::test_support::{MockHost, MockResponse, closed_port_address};

    const USER_AGENT: &str = "TailPilot-test/0.0";
    /// 제한 시간 뒤 정리에 걸려도 되는 여유.
    const GRACE: Duration = Duration::from_secs(2);

    fn probe_for(port: u16) -> LoopbackProbe {
        LoopbackProbe::for_port(USER_AGENT, port).expect("확인기")
    }

    #[test]
    fn default_probe_targets_the_host_port_by_number() {
        let probe = LoopbackProbe::new(USER_AGENT).expect("확인기");
        assert_eq!(probe.url, "http://127.0.0.1:17581/");
        assert_eq!(CONNECT_TIMEOUT, Duration::from_millis(400));
        assert_eq!(TOTAL_TIMEOUT, Duration::from_secs(1));
    }

    #[tokio::test]
    async fn forbidden_answer_without_the_key_means_running() {
        let body = json!({ "error": "Unknown host." });
        let host = MockHost::start(vec![("/", MockResponse::json(403, body))]).await;
        assert!(probe_for(host.address().port).is_listening().await);
        let requests = host.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].path, "/");
        assert_eq!(requests[0].header("user-agent"), Some(USER_AGENT));
        assert_eq!(requests[0].header("x-tailremote-local"), None);
    }

    #[tokio::test]
    async fn any_http_status_means_running() {
        for status in [200, 404, 500] {
            let response = MockResponse::text(status, "whatever".to_string());
            let host = MockHost::start(vec![("/", response)]).await;
            assert!(
                probe_for(host.address().port).is_listening().await,
                "{status}"
            );
        }
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let redirect = MockResponse::text(302, String::new()).with_header("location", "/elsewhere");
        let host = MockHost::start(vec![("/", redirect)]).await;
        assert!(probe_for(host.address().port).is_listening().await);
        assert_eq!(host.requests().len(), 1);
    }

    #[tokio::test]
    async fn closed_port_means_stopped() {
        let closed = closed_port_address().await;
        assert!(!probe_for(closed.port).is_listening().await);
    }

    #[tokio::test]
    async fn silent_listener_means_stopped_within_the_time_limit() {
        let slow = MockResponse::text(200, "late".to_string()).with_delay(Duration::from_secs(5));
        let host = MockHost::start(vec![("/", slow)]).await;
        let started = Instant::now();
        assert!(!probe_for(host.address().port).is_listening().await);
        assert!(started.elapsed() < TOTAL_TIMEOUT + GRACE);
    }
}
