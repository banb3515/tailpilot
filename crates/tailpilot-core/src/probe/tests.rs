//! `mod.rs` 의 테스트. 연결 전 확인(`preflight`)의 테스트는 `tests/preflight.rs` 에 있다.

mod fake;
mod preflight;

use serde_json::json;

use super::*;
use crate::test_support::{MockHost, MockResponse, closed_port_address};

const TEST_USER_AGENT: &str = "TailPilot-test/0.0";

fn prober() -> Prober {
    Prober::new(TEST_USER_AGENT).expect("조회기 생성")
}

fn fast_prober() -> Prober {
    let timeouts = Timeouts {
        connect: Duration::from_millis(300),
        probe: Duration::from_millis(300),
        details: Duration::from_millis(300),
        peers: Duration::from_millis(300),
    };
    Prober::with_timeouts(TEST_USER_AGENT, timeouts).expect("조회기 생성")
}

fn device_body() -> serde_json::Value {
    json!({ "service": "tailremote", "name": "Desk", "deviceType": "laptop", "viewing": false })
}

#[test]
fn default_timeouts_follow_the_spec() {
    let timeouts = Timeouts::default();
    assert_eq!(timeouts.connect, Duration::from_millis(1500));
    assert_eq!(timeouts.probe, Duration::from_millis(2500));
    assert_eq!(timeouts.details, Duration::from_secs(4));
    assert_eq!(timeouts.peers, Duration::from_secs(20));
}

#[tokio::test]
async fn probe_recognizes_a_host() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, device_body()),
    )])
    .await;
    let outcome = prober().probe(&host.address()).await;
    let ProbeOutcome::Host {
        name,
        device_type,
        viewing,
        ..
    } = outcome
    else {
        panic!("Host 여야 한다: {outcome:?}");
    };
    assert_eq!(name, "Desk");
    assert_eq!(device_type.as_deref(), Some("laptop"));
    assert!(!viewing);
}

#[tokio::test]
async fn probe_sends_user_agent_and_no_cookie() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, device_body()),
    )])
    .await;
    prober().probe(&host.address()).await;
    let requests = host.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/device");
    assert_eq!(requests[0].header("user-agent"), Some(TEST_USER_AGENT));
    assert_eq!(requests[0].header("cookie"), None);
}

#[tokio::test]
async fn probe_reports_needs_pairing_on_auth_required() {
    let body = json!({ "error": "Authentication required.", "authRequired": true });
    let host = MockHost::start(vec![("/api/device", MockResponse::json(401, body))]).await;
    assert!(matches!(
        prober().probe(&host.address()).await,
        ProbeOutcome::NeedsPairing { .. }
    ));
}

#[tokio::test]
async fn probe_treats_plain_401_as_not_tailremote() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(401, json!({ "error": "no" })),
    )])
    .await;
    assert_eq!(
        prober().probe(&host.address()).await,
        ProbeOutcome::NotTailRemote
    );
}

#[tokio::test]
async fn probe_treats_other_servers_as_not_tailremote() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, json!({ "service": "something-else" })),
    )])
    .await;
    assert_eq!(
        prober().probe(&host.address()).await,
        ProbeOutcome::NotTailRemote
    );
    let empty = MockHost::start(Vec::new()).await;
    assert_eq!(
        prober().probe(&empty.address()).await,
        ProbeOutcome::NotTailRemote
    );
}

#[tokio::test]
async fn probe_does_not_follow_redirects() {
    let redirect = MockResponse::json(302, json!({})).with_header("Location", "/elsewhere");
    let host = MockHost::start(vec![
        ("/api/device", redirect),
        ("/elsewhere", MockResponse::json(200, device_body())),
    ])
    .await;
    assert_eq!(
        prober().probe(&host.address()).await,
        ProbeOutcome::NotTailRemote
    );
    assert_eq!(host.requests().len(), 1);
}

#[tokio::test]
async fn probe_reports_unreachable_when_nothing_listens() {
    let address = closed_port_address().await;
    assert_eq!(prober().probe(&address).await, ProbeOutcome::Unreachable);
}

#[tokio::test]
async fn probe_reports_unreachable_when_the_host_is_too_slow() {
    let slow = MockResponse::json(200, device_body()).with_delay(Duration::from_secs(5));
    let host = MockHost::start(vec![("/api/device", slow)]).await;
    let started = Instant::now();
    assert_eq!(
        fast_prober().probe(&host.address()).await,
        ProbeOutcome::Unreachable
    );
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn probe_rejects_oversized_bodies() {
    let huge = "x".repeat(MAX_DEVICE_BODY_BYTES + 1);
    let host = MockHost::start(vec![("/api/device", MockResponse::text(200, huge))]).await;
    assert_eq!(
        prober().probe(&host.address()).await,
        ProbeOutcome::NotTailRemote
    );
}

#[tokio::test]
async fn details_reads_status() {
    let status = json!({
        "name": "Desk", "platform": "windows", "connections": 1, "sameDevice": false,
        "update": { "current": "2.4.0" },
        "displays": [{ "id": "DISPLAY1", "name": "DISPLAY1", "width": 2560, "height": 1440,
                       "refreshRate": 144, "primary": true, "isVirtual": false }]
    });
    let host = MockHost::start(vec![("/api/status", MockResponse::json(200, status))]).await;
    let details = prober().details(&host.address()).await.expect("상세");
    assert_eq!(details.name, "Desk");
    assert_eq!(details.platform.as_deref(), Some("windows"));
    assert_eq!(details.version.as_deref(), Some("2.4.0"));
    assert_eq!(details.connections, 1);
    assert_eq!(details.displays.len(), 1);
    assert_eq!(details.displays[0].refresh_rate, Some(144.0));
}

#[tokio::test]
async fn details_reports_pairing_and_transport_errors() {
    let host = MockHost::start(vec![(
        "/api/status",
        MockResponse::json(401, json!({ "authRequired": true })),
    )])
    .await;
    assert_eq!(
        prober().details(&host.address()).await,
        Err(ProbeError::NeedsPairing)
    );
    let closed = closed_port_address().await;
    assert!(matches!(
        prober().details(&closed).await,
        Err(ProbeError::Unreachable(_))
    ));
}

#[tokio::test]
async fn peers_reads_rows() {
    let rows = json!([
        { "id": "n1", "name": "Desk", "dns": "desk.tail1234.ts.net", "os": "macOS",
          "url": "https://desk.tail1234.ts.net:7443", "deviceType": "desktop",
          "available": true, "viewing": false },
        { "id": "n2", "name": "broken", "url": "" }
    ]);
    let host = MockHost::start(vec![("/api/peers", MockResponse::json(200, rows))]).await;
    let rows = prober().peers(&host.address()).await.expect("피어");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].url, "https://desk.tail1234.ts.net:7443");
    assert!(rows[0].available);
}

#[tokio::test]
async fn peers_reports_http_errors() {
    let host = MockHost::start(vec![(
        "/api/peers",
        MockResponse::text(403, "Tailnet access required.".to_string()),
    )])
    .await;
    assert_eq!(
        prober().peers(&host.address()).await,
        Err(ProbeError::Status(403))
    );
}

#[tokio::test]
async fn transport_errors_do_not_leak_the_address() {
    let closed = closed_port_address().await;
    let Err(ProbeError::Unreachable(reason)) = prober().details(&closed).await else {
        panic!("Unreachable 이어야 한다");
    };
    assert!(!reason.contains("127.0.0.1"), "{reason}");
}
