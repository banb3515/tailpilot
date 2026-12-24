//! 테스트용 가짜 호스트. 이 프로세스 안에서 도는 아주 작은 HTTP 서버다.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::address::{HostAddress, Scheme};

/// 요청 머리의 최대 크기.
const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;
const HEAD_END: &[u8] = b"\r\n\r\n";

/// 경로 하나에 돌려줄 응답.
#[derive(Debug, Clone)]
pub(crate) struct MockResponse {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    headers: Vec<(String, String)>,
    delay: Option<Duration>,
}

impl MockResponse {
    pub(crate) fn json(status: u16, body: serde_json::Value) -> Self {
        Self {
            status,
            content_type: "application/json",
            body: body.to_string().into_bytes(),
            headers: Vec::new(),
            delay: None,
        }
    }

    pub(crate) fn text(status: u16, body: String) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            body: body.into_bytes(),
            headers: Vec::new(),
            delay: None,
        }
    }

    pub(crate) fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    /// 응답을 보내기 전에 기다릴 시간.
    pub(crate) fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }
}

/// 서버가 받은 요청 한 건.
#[derive(Debug, Clone)]
pub(crate) struct RecordedRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    headers: Vec<(String, String)>,
}

impl RecordedRequest {
    /// 헤더 값. 이름은 대소문자를 가리지 않는다.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

type Routes = Arc<HashMap<String, MockResponse>>;
type RequestLog = Arc<Mutex<Vec<RecordedRequest>>>;

/// 가짜 호스트. 버려지면 서버도 멈춘다.
pub(crate) struct MockHost {
    local_addr: SocketAddr,
    requests: RequestLog,
    server: JoinHandle<()>,
}

impl MockHost {
    /// `127.0.0.1` 의 빈 포트에서 서버를 띄운다. 등록하지 않은 경로는 404 로 답한다.
    pub(crate) async fn start(routes: Vec<(&str, MockResponse)>) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("가짜 호스트 포트 열기");
        let local_addr = listener.local_addr().expect("가짜 호스트 주소");
        let routes: Routes = Arc::new(
            routes
                .into_iter()
                .map(|(path, response)| (path.to_string(), response))
                .collect(),
        );
        let requests: RequestLog = Arc::default();
        let server = tokio::spawn(accept_loop(listener, routes, Arc::clone(&requests)));
        Self {
            local_addr,
            requests,
            server,
        }
    }

    /// 이 서버의 주소(LAN 모드 모양).
    pub(crate) fn address(&self) -> HostAddress {
        HostAddress {
            scheme: Scheme::Http,
            host: self.local_addr.ip().to_string(),
            port: self.local_addr.port(),
        }
    }

    /// 지금까지 받은 요청.
    pub(crate) fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("요청 기록 잠금").clone()
    }
}

impl Drop for MockHost {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// 아무도 듣지 않는 포트의 주소. 연결이 바로 거절된다.
pub(crate) async fn closed_port_address() -> HostAddress {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("포트 열기");
    let local_addr = listener.local_addr().expect("주소");
    drop(listener);
    HostAddress {
        scheme: Scheme::Http,
        host: local_addr.ip().to_string(),
        port: local_addr.port(),
    }
}

async fn accept_loop(listener: TcpListener, routes: Routes, requests: RequestLog) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(serve(stream, Arc::clone(&routes), Arc::clone(&requests)));
    }
}

async fn serve(mut stream: TcpStream, routes: Routes, requests: RequestLog) {
    let Some(request) = read_request(&mut stream).await else {
        return;
    };
    let response = routes
        .get(&request.path)
        .cloned()
        .unwrap_or_else(|| MockResponse::json(404, serde_json::json!({ "error": "Not found." })));
    requests.lock().expect("요청 기록 잠금").push(request);
    if let Some(delay) = response.delay {
        tokio::time::sleep(delay).await;
    }
    // 테스트가 먼저 끊으면 쓰기가 실패할 수 있다. 가짜 서버라서 그냥 넘어간다.
    let _ = stream.write_all(&encode_response(&response)).await;
    let _ = stream.shutdown().await;
}

async fn read_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head
        .windows(HEAD_END.len())
        .any(|window| window == HEAD_END)
    {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 || head.len() + read > MAX_REQUEST_HEAD_BYTES {
            return None;
        }
        head.extend_from_slice(&chunk[..read]);
    }
    parse_request_head(&String::from_utf8_lossy(&head))
}

fn parse_request_head(head: &str) -> Option<RecordedRequest> {
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let method = request_line.next()?.to_string();
    let target = request_line.next()?;
    let path = target.split('?').next()?.to_string();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .collect();
    Some(RecordedRequest {
        method,
        path,
        headers,
    })
}

fn encode_response(response: &MockResponse) -> Vec<u8> {
    let mut head = format!(
        "HTTP/1.1 {} Mock\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let mut bytes = head.into_bytes();
    bytes.extend_from_slice(&response.body);
    bytes
}
