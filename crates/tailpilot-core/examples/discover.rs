//! 탐색을 한 번 돌리고 마지막 보고서를 JSON 으로 출력한다. 실제 네트워크에서 손으로 확인할 때 쓴다.
//!
//! ```text
//! cargo run -p tailpilot-core --example discover [hosts.json 경로]
//! ```
//!
//! 경로를 주지 않으면 저장된 호스트 없이 Tailscale 과 mDNS 만으로 찾는다.
//! 진행 상황은 표준 오류로, 마지막 보고서는 표준 출력으로 나간다.

use std::path::PathBuf;
use std::process::ExitCode;

use tailpilot_core::{
    DeviceStatus, DiscoveryOptions, DiscoveryReport, Prober, SavedHost, Store, discover,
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
    let saved = load_saved_hosts()?;
    let prober = Prober::new(USER_AGENT).map_err(|error| error.to_string())?;
    let options = DiscoveryOptions::default();
    let report = discover(&saved, &options, &prober, &print_progress).await;
    serde_json::to_string_pretty(&report).map_err(|error| error.to_string())
}

/// 첫 번째 인자가 있으면 그 `hosts.json` 을 읽는다.
fn load_saved_hosts() -> Result<Vec<SavedHost>, String> {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        return Ok(Vec::new());
    };
    let store = Store::load(path).map_err(|error| error.to_string())?;
    Ok(store.hosts().to_vec())
}

fn print_progress(report: &DiscoveryReport) {
    let count = |status: DeviceStatus| {
        report
            .devices
            .iter()
            .filter(|device| device.status == status)
            .count()
    };
    eprintln!(
        "online {} / needsPairing {} / probing {} / offline {}{}",
        count(DeviceStatus::Online),
        count(DeviceStatus::NeedsPairing),
        count(DeviceStatus::Probing),
        count(DeviceStatus::Offline),
        if report.complete { " (끝)" } else { "" }
    );
}
