//! 연결 전 확인(`Prober::preflight`)의 테스트.
//!
//! 이름 풀이와 TCP 상대는 가짜(`fake.rs`)가 맡는다. 무시해 둔 테스트 하나만 실제 이름 풀이를 쓴다.

use std::io;
use std::sync::{Mutex, mpsc};
use std::thread::{self, ThreadId};
use std::time::Duration;

use serde_json::json;

use super::fake::{
    DnsAnswer, FakeDns, LookupLog, Peer, RawHost, TEST_HOST_NAME, attempt_timeouts, http_response,
    keep_alive_response, named, patient_timeouts, prober_with_dns,
};
use super::{TEST_USER_AGENT, device_body, prober};
use crate::address::{HostAddress, HostKind, Scheme};
use crate::probe::{
    BROKEN_EXCHANGE_RETRIES, CONNECT_TIMEOUT, MAX_DEVICE_BODY_BYTES, NAME_LOOKUP_TIMEOUT,
    NameLookup, Preflight, PreflightLimits, Prober, RESPONSE_TIMEOUT_RETRIES, Timeouts,
    UnreachableCause, is_tls_failure, looked_up_within, resolve_name,
};
use crate::test_support::{MockHost, MockResponse, closed_port_address};

const NO_ANSWER: Preflight = Preflight::Unreachable(UnreachableCause::NoAnswer);
const FAILED_OTHERWISE: Preflight = Preflight::Unreachable(UnreachableCause::Other);

#[test]
fn preflight_limits_follow_the_decision() {
    let tailnet = PreflightLimits::for_kind(HostKind::Tailnet);
    let direct = PreflightLimits::for_kind(HostKind::Direct);

    assert_eq!(tailnet.connect_attempts, 2);
    assert_eq!(tailnet.overall, Duration::from_millis(5500));
    assert_eq!(direct.connect_attempts, 5);
    assert_eq!(direct.overall, Duration::from_secs(10));
    // 답이 없는 호스트를 기다리는 시간.
    assert_eq!(
        CONNECT_TIMEOUT * tailnet.connect_attempts,
        Duration::from_secs(3)
    );
    assert_eq!(
        CONNECT_TIMEOUT * direct.connect_attempts,
        Duration::from_millis(7500)
    );
    assert_eq!(RESPONSE_TIMEOUT_RETRIES, 1);
    assert_eq!(BROKEN_EXCHANGE_RETRIES, 1);
    assert_eq!(NAME_LOOKUP_TIMEOUT, Duration::from_secs(1));
}

#[tokio::test]
async fn preflight_is_ready_for_a_host_and_for_one_that_needs_pairing() {
    let pairing = json!({ "error": "Authentication required.", "authRequired": true });
    for response in [
        MockResponse::json(200, device_body()),
        MockResponse::json(401, pairing),
    ] {
        let host = MockHost::start(vec![("/api/device", response)]).await;

        let outcome = prober().preflight(&host.address()).await;

        assert_eq!(outcome, Preflight::Ready);
        let requests = host.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].path, "/api/device");
        assert_eq!(requests[0].header("user-agent"), Some(TEST_USER_AGENT));
        assert_eq!(requests[0].header("cookie"), None);
    }
}

#[tokio::test]
async fn preflight_reports_not_tailremote_without_asking_again() {
    let huge = "x".repeat(MAX_DEVICE_BODY_BYTES + 1);
    for response in [
        MockResponse::json(200, json!({ "service": "something-else" })),
        MockResponse::json(401, json!({ "error": "no" })),
        MockResponse::text(500, "oops".to_string()),
        MockResponse::text(200, huge),
    ] {
        let host = MockHost::start(vec![("/api/device", response)]).await;

        let outcome = prober().preflight(&host.address()).await;

        assert_eq!(outcome, Preflight::NotTailRemote);
        assert_eq!(host.requests().len(), 1);
    }
}

#[tokio::test]
async fn preflight_retries_a_silent_connect_up_to_the_limit_of_the_host_kind() {
    for (address, attempts) in [
        (named(Scheme::Https, 7443), 2),
        (named(Scheme::Http, 7444), 5),
    ] {
        let dns = FakeDns::new(vec![DnsAnswer::Hangs]);
        let prober = prober_with_dns(attempt_timeouts(60, 3000), &dns);

        let outcome = prober.preflight(&address).await;

        assert_eq!(outcome, NO_ANSWER, "{:?}", address.kind());
        assert_eq!(dns.calls(), attempts, "{:?}", address.kind());
    }
}

#[tokio::test]
async fn preflight_is_ready_when_a_later_connect_gets_through() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, device_body()),
    )])
    .await;
    let dns = FakeDns::new(vec![DnsAnswer::Hangs, DnsAnswer::Loopback]);
    let prober = prober_with_dns(attempt_timeouts(300, 3000), &dns);

    let outcome = prober
        .preflight(&named(Scheme::Http, host.address().port))
        .await;

    assert_eq!(outcome, Preflight::Ready);
    assert_eq!(dns.calls(), 2);
    assert_eq!(host.requests().len(), 1);
}

#[tokio::test]
async fn preflight_retries_a_response_timeout_once() {
    let slow = MockResponse::json(200, device_body()).with_delay(Duration::from_secs(5));
    let host = MockHost::start(vec![("/api/device", slow)]).await;
    let prober =
        Prober::with_timeouts(TEST_USER_AGENT, attempt_timeouts(3000, 150)).expect("조회기 생성");

    let outcome = prober.preflight(&host.address()).await;

    assert_eq!(outcome, NO_ANSWER);
    assert_eq!(host.requests().len(), 2);
}

#[tokio::test]
async fn preflight_is_ready_when_the_retry_after_a_response_timeout_is_answered() {
    let answer = http_response(200, &device_body());
    let host = RawHost::start(vec![Peer::Silent, Peer::Replies(answer)]).await;
    let prober =
        Prober::with_timeouts(TEST_USER_AGENT, attempt_timeouts(3000, 400)).expect("조회기 생성");

    let outcome = prober.preflight(&host.address(Scheme::Http)).await;

    assert_eq!(outcome, Preflight::Ready);
    assert_eq!(host.connections(), 2);
}

#[tokio::test]
async fn preflight_gives_up_at_the_overall_cap() {
    let dns = FakeDns::new(vec![DnsAnswer::Hangs]);
    let prober = prober_with_dns(attempt_timeouts(100, 3000), &dns);
    let limits = PreflightLimits {
        connect_attempts: 100,
        overall: Duration::from_millis(250),
    };
    let lookups = LookupLog::default();

    let outcome = prober
        .preflight_with(
            &named(Scheme::Http, 7444),
            limits,
            lookups.answering(NameLookup::Found),
        )
        .await;

    assert_eq!(outcome, NO_ANSWER);
    assert!(dns.calls() < 100, "{}", dns.calls());
}

#[tokio::test]
async fn preflight_does_not_retry_a_refused_connection() {
    let closed = closed_port_address().await;
    let dns = FakeDns::new(vec![DnsAnswer::Loopback]);
    let prober = prober_with_dns(patient_timeouts(), &dns);
    let lookups = LookupLog::default();
    let address = named(Scheme::Http, closed.port);

    let outcome = prober
        .preflight_with(
            &address,
            PreflightLimits::for_kind(address.kind()),
            lookups.answering(NameLookup::Found),
        )
        .await;

    assert_eq!(outcome, NO_ANSWER);
    assert_eq!(dns.calls(), 1);
    assert_eq!(
        lookups.asked(),
        vec![(TEST_HOST_NAME.to_string(), closed.port)]
    );
}

#[tokio::test]
async fn preflight_skips_the_name_lookup_for_an_ip_address() {
    let closed = closed_port_address().await;
    let prober = Prober::with_timeouts(TEST_USER_AGENT, patient_timeouts()).expect("조회기 생성");
    let lookups = LookupLog::default();

    let outcome = prober
        .preflight_with(
            &closed,
            PreflightLimits::for_kind(closed.kind()),
            lookups.answering(NameLookup::NotFound),
        )
        .await;

    assert_eq!(outcome, NO_ANSWER);
    assert_eq!(lookups.asked(), Vec::new());
}

#[tokio::test]
async fn preflight_tells_a_name_without_an_address_from_a_host_that_does_not_answer() {
    for (lookup, cause) in [
        (NameLookup::NotFound, UnreachableCause::NameNotFound),
        (NameLookup::Found, UnreachableCause::NoAnswer),
        (NameLookup::Unknown, UnreachableCause::NoAnswer),
    ] {
        let dns = FakeDns::new(vec![DnsAnswer::Fails]);
        let prober = prober_with_dns(Timeouts::default(), &dns);
        let lookups = LookupLog::default();
        let address = named(Scheme::Https, 7443);

        let outcome = prober
            .preflight_with(
                &address,
                PreflightLimits::for_kind(address.kind()),
                lookups.answering(lookup),
            )
            .await;

        assert_eq!(outcome, Preflight::Unreachable(cause), "{lookup:?}");
        assert_eq!(dns.calls(), 1, "{lookup:?}");
        assert_eq!(lookups.asked(), vec![(TEST_HOST_NAME.to_string(), 7443)]);
    }
}

#[tokio::test]
async fn preflight_reports_other_when_tls_fails_against_a_plain_http_server() {
    let bad_request = http_response(400, &json!({ "error": "Bad request." }));
    for peer in [Peer::Replies(bad_request), Peer::HangsUp, Peer::Resets] {
        let host = RawHost::start(vec![peer.clone()]).await;
        let lookups = LookupLog::default();
        let address = host.address(Scheme::Https);

        let outcome = prober()
            .preflight_with(
                &address,
                PreflightLimits::for_kind(address.kind()),
                lookups.answering(NameLookup::NotFound),
            )
            .await;

        assert_eq!(outcome, FAILED_OTHERWISE, "{peer:?}");
        assert_eq!(host.connections(), 1, "{peer:?}");
        assert_eq!(lookups.asked(), Vec::new(), "{peer:?}");
    }
}

/// `MockHost` 는 HTTP 요청 머리를 끝까지 기다린다. TLS 핸드셰이크에는 답하지 않으므로 답이 없는 호스트와 같다.
#[tokio::test]
async fn preflight_reports_no_answer_when_a_tls_hello_is_never_answered() {
    let host = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, device_body()),
    )])
    .await;
    let address = HostAddress {
        scheme: Scheme::Https,
        ..host.address()
    };
    let prober =
        Prober::with_timeouts(TEST_USER_AGENT, attempt_timeouts(60, 3000)).expect("조회기 생성");

    let outcome = prober.preflight(&address).await;

    assert_eq!(outcome, NO_ANSWER);
    assert_eq!(host.requests().len(), 0);
}

#[tokio::test]
async fn preflight_connects_again_to_a_host_that_accepts_and_stays_silent() {
    let host = RawHost::start(vec![Peer::Silent]).await;
    let prober =
        Prober::with_timeouts(TEST_USER_AGENT, attempt_timeouts(60, 3000)).expect("조회기 생성");

    let outcome = prober.preflight(&host.address(Scheme::Https)).await;

    assert_eq!(outcome, NO_ANSWER);
    assert_eq!(host.connections(), 2);
}

#[test]
fn tls_failures_are_told_by_their_kind_or_by_being_wrapped() {
    let wrapped_reset = io::Error::other(io::Error::from(io::ErrorKind::ConnectionReset));
    for tls in [
        io::Error::from(io::ErrorKind::InvalidData),
        io::Error::from(io::ErrorKind::UnexpectedEof),
        wrapped_reset,
    ] {
        assert!(is_tls_failure(&tls), "{tls:?}");
    }
    for other in [
        io::Error::from(io::ErrorKind::ConnectionRefused),
        io::Error::from(io::ErrorKind::ConnectionReset),
        io::Error::other("failed to lookup address information"),
    ] {
        assert!(!is_tls_failure(&other), "{other:?}");
    }
}

#[tokio::test]
async fn preflight_reports_other_after_asking_twice_when_the_answer_is_not_http() {
    let garbage = b"\x00\x01\x02 not http\r\n\r\n".to_vec();
    for peer in [Peer::HangsUp, Peer::Resets, Peer::Replies(garbage)] {
        let host = RawHost::start(vec![peer.clone()]).await;

        let outcome = prober().preflight(&host.address(Scheme::Http)).await;

        assert_eq!(outcome, FAILED_OTHERWISE, "{peer:?}");
        // 요청을 보낸 뒤에 끊긴 것은 한 번만 다시 묻는다. 두 번째도 같으면 거기서 끝낸다.
        assert_eq!(host.connections(), 2, "{peer:?}");
    }
}

/// 요청을 보낸 연결이 답 없이 끊겼다. 멀쩡한 호스트도 붙잡아 둔 연결을 닫는 바로 그때 요청을 받으면 이렇게 된다.
#[tokio::test]
async fn preflight_asks_once_more_when_the_connection_ends_before_the_answer() {
    let answer = http_response(200, &device_body());
    for broken in [Peer::HangsUp, Peer::Resets] {
        let host = RawHost::start(vec![broken.clone(), Peer::Replies(answer.clone())]).await;

        let outcome = prober().preflight(&host.address(Scheme::Http)).await;

        assert_eq!(outcome, Preflight::Ready, "{broken:?}");
        assert_eq!(host.connections(), 2, "{broken:?}");
    }
}

#[tokio::test]
async fn preflight_is_ready_when_the_host_closes_a_kept_connection_as_it_is_used_again() {
    let kept = keep_alive_response(200, &device_body());
    let answer = http_response(200, &device_body());
    let host = RawHost::start(vec![Peer::RepliesThenHangsUp(kept), Peer::Replies(answer)]).await;
    let prober = prober();
    let address = host.address(Scheme::Http);
    // 첫 확인이 답을 받고 그 연결을 붙잡아 둔다.
    assert_eq!(prober.preflight(&address).await, Preflight::Ready);
    assert_eq!(host.connections(), 1);

    // 붙잡아 둔 연결로 다시 물었는데 호스트가 답 없이 끊는다. 새 연결로 한 번 더 묻는다.
    let outcome = prober.preflight(&address).await;

    assert_eq!(outcome, Preflight::Ready);
    assert_eq!(host.connections(), 2);
}

#[tokio::test]
async fn preflight_can_be_dropped_while_it_waits_and_the_prober_keeps_working() {
    let slow = MockResponse::json(200, device_body()).with_delay(Duration::from_secs(5));
    let stalled = MockHost::start(vec![("/api/device", slow)]).await;
    let healthy = MockHost::start(vec![(
        "/api/device",
        MockResponse::json(200, device_body()),
    )])
    .await;
    let dns = FakeDns::new(vec![DnsAnswer::Hangs, DnsAnswer::Fails]);
    let prober = prober_with_dns(Timeouts::default(), &dns);
    let name = named(Scheme::Http, 7444);
    let limits = PreflightLimits::for_kind(name.kind());
    let never = |_: String, _: u16| std::future::pending::<NameLookup>();
    let brief = Duration::from_millis(50);

    // 차례로 연결하는 중, 응답을 기다리는 중, 이름을 찾아보는 중에 버린다.
    let connecting = tokio::time::timeout(brief, prober.preflight(&name)).await;
    let waiting = tokio::time::timeout(brief, prober.preflight(&stalled.address())).await;
    let looking_up = tokio::time::timeout(brief, prober.preflight_with(&name, limits, never)).await;

    assert!(connecting.is_err() && waiting.is_err() && looking_up.is_err());
    assert_eq!(dns.calls(), 2);
    assert_eq!(prober.preflight(&healthy.address()).await, Preflight::Ready);
}

#[test]
fn preflight_future_is_send() {
    fn assert_send<T: Send>(_: &T) {}
    let prober = prober();
    let address = named(Scheme::Https, 7443);

    // 실행하지 않고 타입만 확인한다. 셸은 이 future 를 다른 스레드로 넘긴다.
    assert_send(&prober.preflight(&address));
}

/// `probe` 모듈이 남긴 로그를 모으는 테스트용 로거. 어느 스레드가 남겼는지 같이 적는다.
struct CapturedLog(Mutex<Vec<(ThreadId, String)>>);

static CAPTURED_LOG: CapturedLog = CapturedLog(Mutex::new(Vec::new()));

impl log::Log for CapturedLog {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        if record.target().starts_with("tailpilot_core::probe") {
            let line = (thread::current().id(), record.args().to_string());
            self.0.lock().expect("로그 잠금").push(line);
        }
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn preflight_logs_how_long_it_took_and_never_the_host() {
    log::set_logger(&CAPTURED_LOG).expect("로거 설치");
    log::set_max_level(log::LevelFilter::Info);
    let closed = closed_port_address().await;
    let dns = FakeDns::new(vec![DnsAnswer::Loopback]);
    let prober = prober_with_dns(patient_timeouts(), &dns);
    let lookups = LookupLog::default();
    let address = named(Scheme::Http, closed.port);

    prober
        .preflight_with(
            &address,
            PreflightLimits::for_kind(address.kind()),
            lookups.answering(NameLookup::NotFound),
        )
        .await;

    let lines = CAPTURED_LOG.0.lock().expect("로그 잠금").clone();
    let own_thread = thread::current().id();
    assert!(
        lines.iter().any(|(thread, line)| *thread == own_thread
            && line.contains("NameNotFound")
            && line.ends_with("ms")),
        "{lines:?}"
    );
    // 다른 테스트가 같은 때에 남긴 줄도 같이 본다. 이름도 주소도 없어야 한다.
    assert!(
        lines
            .iter()
            .all(|(_, line)| !line.contains("tail1234") && !line.contains("127.0.0.1")),
        "{lines:?}"
    );
}

#[tokio::test]
async fn name_lookup_that_does_not_end_in_time_is_unknown_and_does_not_hold_the_caller() {
    const LIMIT: Duration = Duration::from_millis(30);
    /// 이름 찾기가 풀려나기를 기다리는 가장 긴 시간. 테스트가 그 전에 풀어 준다.
    const HELD_AT_MOST: Duration = Duration::from_secs(5);
    let (release, held) = mpsc::channel::<()>();
    // 운영체제의 이름 풀이가 붙잡혀 있다. 나중에 「없다」고 답하더라도 그 답은 쓰지 않는다.
    let stuck = move || {
        let _ = held.recv_timeout(HELD_AT_MOST);
        false
    };

    let outcome = looked_up_within(LIMIT, stuck).await;

    // 이름이 없다고 단정하지 않는다. 그 사이 부른 쪽은 붙잡히지 않았다.
    assert_eq!(outcome, NameLookup::Unknown);
    release.send(()).expect("붙잡아 둔 이름 찾기를 풀어 준다");
}

#[tokio::test]
async fn name_lookup_that_ends_in_time_says_whether_the_name_has_an_address() {
    let patient = Duration::from_secs(5);

    assert_eq!(looked_up_within(patient, || true).await, NameLookup::Found);
    assert_eq!(
        looked_up_within(patient, || false).await,
        NameLookup::NotFound
    );
}

#[tokio::test]
async fn name_lookup_finds_this_device() {
    assert_eq!(
        resolve_name("localhost".to_string(), 7444).await,
        NameLookup::Found
    );
}

#[tokio::test]
#[ignore = "실제 이름 풀이에 기댄다. 없는 이름에도 주소를 돌려주는 DNS 에서는 실패한다"]
async fn name_lookup_finds_no_address_for_a_name_that_cannot_exist() {
    let address = HostAddress {
        scheme: Scheme::Http,
        host: "tailpilot-test.invalid".to_string(),
        port: 7444,
    };

    assert_eq!(
        resolve_name(address.host.clone(), address.port).await,
        NameLookup::NotFound
    );
    assert_eq!(
        prober().preflight(&address).await,
        Preflight::Unreachable(UnreachableCause::NameNotFound)
    );
}
