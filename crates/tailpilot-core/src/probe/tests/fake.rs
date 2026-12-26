//! 연결 전 확인의 테스트가 쓰는 가짜: 이름 풀이, HTTP 를 해석하지 않는 TCP 상대, 이름 찾기.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::TEST_USER_AGENT;
use crate::address::{HostAddress, Scheme};
use crate::probe::{NameLookup, Prober, Timeouts, client_builder};

/// 가짜 이름 풀이가 받는 이름.
pub(super) const TEST_HOST_NAME: &str = "desk.tail1234.ts.net";

/// 한 번의 요청에 쓰는 제한 시간만 바꾼 값.
pub(super) fn attempt_timeouts(connect_ms: u64, total_ms: u64) -> Timeouts {
    Timeouts {
        connect: Duration::from_millis(connect_ms),
        probe: Duration::from_millis(total_ms),
        ..Timeouts::default()
    }
}

/// 닫힌 포트의 거절이 늦게 돌아오는 운영체제에서도 시간 초과보다 거절이 먼저 오게 넉넉히 잡은 값.
/// Windows 는 닫힌 포트에 몇 번 더 연결해 본 뒤에야 거절을 알린다.
pub(super) fn patient_timeouts() -> Timeouts {
    attempt_timeouts(5000, 6000)
}

/// 정해 둔 순서에서 `index` 번째 것. 순서가 끝나면 마지막 것을 되풀이한다.
fn scripted<T: Clone>(script: &[T], index: usize) -> T {
    script[index.min(script.len() - 1)].clone()
}

/// 이름 풀이 한 번에 대한 가짜 답.
#[derive(Debug, Clone, Copy)]
pub(super) enum DnsAnswer {
    /// 이 기기(127.0.0.1)라고 답한다.
    Loopback,
    /// 찾지 못했다고 답한다.
    Fails,
    /// 답하지 않는다.
    Hangs,
}

/// HTTP 클라이언트에 끼우는 가짜 이름 풀이. 불린 순서대로 답하고, 몇 번 불렸는지 센다.
pub(super) struct FakeDns {
    answers: Vec<DnsAnswer>,
    calls: AtomicUsize,
}

impl FakeDns {
    pub(super) fn new(answers: Vec<DnsAnswer>) -> Arc<Self> {
        Arc::new(Self {
            answers,
            calls: AtomicUsize::new(0),
        })
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Resolve for FakeDns {
    fn resolve(&self, _name: Name) -> Resolving {
        let answer = scripted(&self.answers, self.calls.fetch_add(1, Ordering::SeqCst));
        Box::pin(async move {
            match answer {
                DnsAnswer::Loopback => {
                    let loopback = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
                    Ok(Box::new(std::iter::once(loopback)) as Addrs)
                }
                DnsAnswer::Fails => Err("가짜 이름 풀이가 실패했다".into()),
                DnsAnswer::Hangs => std::future::pending().await,
            }
        })
    }
}

/// 실제 조회기와 같은 설정에 이름 풀이만 가짜로 바꾼 조회기.
pub(super) fn prober_with_dns(timeouts: Timeouts, dns: &Arc<FakeDns>) -> Prober {
    let client = client_builder(TEST_USER_AGENT, timeouts)
        .dns_resolver(Arc::clone(dns))
        .build()
        .expect("조회기 생성");
    Prober { client, timeouts }
}

/// 이름으로 적은 주소. 이름은 가짜 이름 풀이가 받는다.
pub(super) fn named(scheme: Scheme, port: u16) -> HostAddress {
    HostAddress {
        scheme,
        host: TEST_HOST_NAME.to_string(),
        port,
    }
}

/// 연결 하나를 다루는 방식.
#[derive(Debug, Clone)]
pub(super) enum Peer {
    /// 받기만 하고 아무것도 보내지 않는다.
    Silent,
    /// 무엇이든 받으면 이 바이트를 보내고 끊는다.
    Replies(Vec<u8>),
    /// 처음 받은 것에는 이 바이트를 보내고 연결을 붙잡아 둔다. 그 연결로 다음 것이 오면 답 없이 끊는다.
    RepliesThenHangsUp(Vec<u8>),
    /// 무엇이든 받으면 그냥 끊는다.
    HangsUp,
    /// 무엇이든 받으면 연결을 끊어 버린다(FIN 없이 RST).
    Resets,
}

/// HTTP 를 해석하지 않고 정해 둔 대로만 움직이는 가짜 상대. 버려지면 멈춘다.
pub(super) struct RawHost {
    local_addr: SocketAddr,
    connections: Arc<AtomicUsize>,
    server: JoinHandle<()>,
}

impl RawHost {
    /// 받은 연결 순서대로 `script` 를 따른다.
    pub(super) async fn start(script: Vec<Peer>) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("가짜 상대 포트 열기");
        let local_addr = listener.local_addr().expect("가짜 상대 주소");
        let connections = Arc::new(AtomicUsize::new(0));
        let accepted = Arc::clone(&connections);
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let peer = scripted(&script, accepted.fetch_add(1, Ordering::SeqCst));
                tokio::spawn(act(stream, peer));
            }
        });
        Self {
            local_addr,
            connections,
            server,
        }
    }

    pub(super) fn address(&self, scheme: Scheme) -> HostAddress {
        HostAddress {
            scheme,
            host: self.local_addr.ip().to_string(),
            port: self.local_addr.port(),
        }
    }

    /// 지금까지 받은 연결 수.
    pub(super) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

impl Drop for RawHost {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn act(mut stream: TcpStream, peer: Peer) {
    let mut received = [0_u8; 1024];
    // 테스트가 먼저 끊으면 읽기·쓰기가 실패할 수 있다. 가짜 상대라서 그냥 넘어간다.
    match peer {
        Peer::Silent => {
            let _ = tokio::io::copy(&mut stream, &mut tokio::io::sink()).await;
        }
        Peer::Replies(bytes) => {
            let _ = stream.read(&mut received).await;
            let _ = stream.write_all(&bytes).await;
            let _ = stream.shutdown().await;
        }
        Peer::RepliesThenHangsUp(bytes) => {
            let _ = stream.read(&mut received).await;
            let _ = stream.write_all(&bytes).await;
            let _ = stream.read(&mut received).await;
            let _ = stream.shutdown().await;
        }
        Peer::HangsUp => {
            let _ = stream.read(&mut received).await;
            let _ = stream.shutdown().await;
        }
        Peer::Resets => {
            let _ = stream.read(&mut received).await;
            let _ = stream.set_zero_linger();
        }
    }
}

/// 가짜 상대가 그대로 보낼 HTTP 응답.
pub(super) fn http_response(status: u16, body: &serde_json::Value) -> Vec<u8> {
    let body = body.to_string();
    format!(
        "HTTP/1.1 {status} Mock\r\ncontent-type: application/json\r\n\
         content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// 연결을 닫겠다는 말이 없는 HTTP 응답. 받은 쪽은 그 연결을 붙잡아 두었다가 다음 요청에 다시 쓴다.
pub(super) fn keep_alive_response(status: u16, body: &serde_json::Value) -> Vec<u8> {
    let body = body.to_string();
    format!(
        "HTTP/1.1 {status} Mock\r\ncontent-type: application/json\r\n\
         content-length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// 이름 찾기를 대신하는 가짜. 무엇을 물었는지 적어 둔다.
#[derive(Default)]
pub(super) struct LookupLog(Arc<Mutex<Vec<(String, u16)>>>);

impl LookupLog {
    /// `answer` 로 답하는 가짜 이름 찾기.
    pub(super) fn answering(
        &self,
        answer: NameLookup,
    ) -> impl FnOnce(String, u16) -> std::future::Ready<NameLookup> + use<> {
        let asked = Arc::clone(&self.0);
        move |host, port| {
            asked.lock().expect("기록 잠금").push((host, port));
            std::future::ready(answer)
        }
    }

    pub(super) fn asked(&self) -> Vec<(String, u16)> {
        self.0.lock().expect("기록 잠금").clone()
    }
}
