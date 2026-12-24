//! 이 기기의 Tailscale 상태, TailRemote 호스트 상태, 안내 항목을 JSON 으로 출력한다. 손으로 확인할 때 쓴다.
//!
//! ```text
//! cargo run -p tailpilot-core --example doctor
//! ```
//!
//! 읽기만 한다. 실행하는 것은 `tailscale status --json` 과 `tailscale switch --list --json`(옛 버전이면
//! `switch --list`)뿐이고, 호스트에는 이 기기 안의 포트와 `/api/status` 에 GET 만 보낸다.
//! 연결, 계정 전환, 호스트 시작, 앱 열기는 하지 않는다.
//!
//! 출력에는 이 기기의 계정 이름과 tailnet 이름이 들어 있다. 공개된 곳에 그대로 붙여 넣지 않는다.

use std::process::ExitCode;

use serde_json::json;
use tailpilot_core::{
    AppSettings, LocalHost, Platform, Prober, SetupInputs, build_setup_status, tailscale,
};

const USER_AGENT: &str = concat!("TailPilot-example/", env!("CARGO_PKG_VERSION"));

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, String> {
    let prober = Prober::new(USER_AGENT).map_err(|error| error.to_string())?;
    let local_host = LocalHost::new(USER_AGENT).map_err(|error| error.to_string())?;

    let tailscale_status = tailscale::status().await;
    // 이 기기의 MagicDNS 이름을 알면 호스트가 준비됐는지도 읽는다.
    let self_name = match tailscale::snapshot().await {
        Ok(snapshot) => snapshot.self_dns_name,
        Err(error) => {
            eprintln!("tailnet 스냅숏 없음: {error}");
            None
        }
    };
    let local_host_status = local_host.status(&prober, self_name.as_deref()).await;
    // 탐색을 돌리지 않았으므로 mDNS 쪽은 「아직 모름」으로 둔다.
    let setup = build_setup_status(&SetupInputs::from_report(
        Platform::current(),
        AppSettings::default(),
        &tailscale_status,
        None,
    ));

    let report = json!({
        "tailscale": tailscale_status,
        "localHost": local_host_status,
        "setup": setup,
    });
    serde_json::to_string_pretty(&report).map_err(|error| error.to_string())
}
