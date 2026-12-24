//! 문지기(`PollGate`) 테스트. 입출력은 가짜이고 시간은 멈춰 두고 손으로 넘긴다.
//! Windows 용 경로도 여기서 같이 돈다. 플랫폼은 값으로 넘기기 때문이다.

use std::sync::Mutex;

use tokio::sync::Notify;
use tokio::time::advance;

use super::*;

const CYCLE: Duration = Duration::from_secs(10);
const TRAY: &str = "tray";
const SNAPSHOT: &str = "snapshot";
const STATUS_CLOSED_TRAY: &str = "status(Some(false))";
const STATUS_OPEN_TRAY: &str = "status(Some(true))";
const STATUS_UNCHECKED: &str = "status(None)";

/// 가짜 Tailscale. 정해 둔 답을 돌려주고 받은 요청을 적어 둔다.
struct FakeSource {
    tray: Mutex<Option<bool>>,
    /// CLI 로 읽으면 나오는 단계.
    phase: Mutex<TailscalePhase>,
    calls: Mutex<Vec<String>>,
    /// 있으면 상태 읽기가 이 신호를 받을 때까지 끝나지 않는다.
    hold_status: Option<Notify>,
}

impl FakeSource {
    fn new(tray: Option<bool>, phase: TailscalePhase) -> Self {
        Self {
            tray: Mutex::new(tray),
            phase: Mutex::new(phase),
            calls: Mutex::default(),
            hold_status: None,
        }
    }

    fn closed_tray(phase: TailscalePhase) -> Self {
        Self::new(Some(false), phase)
    }

    fn set_tray(&self, tray: Option<bool>) {
        *self.tray.lock().expect("잠금") = tray;
    }

    fn set_phase(&self, phase: TailscalePhase) {
        *self.phase.lock().expect("잠금") = phase;
    }

    fn phase(&self) -> TailscalePhase {
        *self.phase.lock().expect("잠금")
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("잠금").clone()
    }

    fn count(&self, name: &str) -> usize {
        self.calls().iter().filter(|call| *call == name).count()
    }

    /// Tailscale CLI 를 실행한 횟수(트레이 앱 확인은 CLI 가 아니다).
    fn cli_runs(&self) -> usize {
        self.calls().iter().filter(|call| *call != TRAY).count()
    }

    fn record(&self, call: impl Into<String>) {
        self.calls.lock().expect("잠금").push(call.into());
    }
}

impl PollSource for FakeSource {
    async fn tray_running(&self) -> Option<bool> {
        self.record(TRAY);
        tokio::task::yield_now().await;
        *self.tray.lock().expect("잠금")
    }

    async fn status(&self, tray_running: Option<bool>) -> TailscaleStatus {
        self.record(format!("status({tray_running:?})"));
        match &self.hold_status {
            Some(release) => release.notified().await,
            None => tokio::task::yield_now().await,
        }
        read(self.phase())
    }

    async fn snapshot(&self) -> Result<TailnetSnapshot, TailscaleError> {
        self.record(SNAPSHOT);
        tokio::task::yield_now().await;
        match self.phase() {
            TailscalePhase::Running => Ok(connected()),
            other => Err(TailscaleError::NotRunning(format!("{other:?}"))),
        }
    }
}

/// CLI 가 읽어 온 상태.
fn read(phase: TailscalePhase) -> TailscaleStatus {
    TailscaleStatus {
        phase,
        installed: true,
        can_open_app: true,
        can_connect: phase == TailscalePhase::Stopped,
        tailnet: Some("example.com".to_string()),
        ..TailscaleStatus::unknown(Platform::Windows)
    }
}

fn connected() -> TailnetSnapshot {
    TailnetSnapshot {
        backend_state: "Running".to_string(),
        self_dns_name: Some("desk.tail1234.ts.net".to_string()),
        ..TailnetSnapshot::default()
    }
}

fn windows() -> PollGate {
    PollGate::new(Platform::Windows)
}

fn offers_only_open_tailscale(status: &TailscaleStatus) -> bool {
    status.phase == TailscalePhase::Unreachable
        && status.can_open_app
        && !status.can_connect
        && !status.can_switch
}

fn says_not_running(result: &Result<TailnetSnapshot, TailscaleError>) -> bool {
    matches!(result, Err(TailscaleError::NotRunning(_)))
}

#[tokio::test(start_paused = true)]
async fn other_platforms_read_every_time_and_never_check_the_tray() {
    for platform in [
        Platform::Macos,
        Platform::Linux,
        Platform::Android,
        Platform::Ios,
    ] {
        let gate = PollGate::new(platform);
        // 꺼진 트레이 앱이 있다고 답하는 가짜여도, Windows 가 아니면 묻지도 않는다.
        let source = FakeSource::closed_tray(TailscalePhase::Stopped);

        for _ in 0..3 {
            let status = gate.status_from(&source).await;
            assert_eq!(status, read(TailscalePhase::Stopped), "{platform:?}");
            let snapshot = gate.snapshot_from(&source).await;
            assert_eq!(
                snapshot,
                Err(TailscaleError::NotRunning("Stopped".to_string()))
            );
        }
        assert_eq!(source.count(TRAY), 0, "{platform:?}");
        assert_eq!(source.count(STATUS_UNCHECKED), 3);
        assert_eq!(source.count(SNAPSHOT), 3);
    }
}

#[tokio::test(start_paused = true)]
async fn closed_tray_runs_the_cli_once_a_minute_for_the_status_line_and_discovery_together() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Starting);

    // 한 주기: 탐색과 상태 줄이 같이 읽는다. 그렇게 여섯 주기(1분)가 지난다.
    for cycle in 0..6 {
        let status = gate.status_from(&source).await;
        let snapshot = gate.snapshot_from(&source).await;
        assert!(offers_only_open_tailscale(&status), "{cycle}: {status:?}");
        assert!(says_not_running(&snapshot), "{cycle}: {snapshot:?}");
        advance(CYCLE).await;
    }
    assert_eq!(source.cli_runs(), 1, "{:?}", source.calls());
    assert_eq!(source.count(STATUS_CLOSED_TRAY), 1);

    // 1분이 지났다. 다음 읽기 하나만 CLI 를 실행한다.
    gate.status_from(&source).await;
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    assert_eq!(source.cli_runs(), 2, "{:?}", source.calls());
}

#[tokio::test(start_paused = true)]
async fn discovery_can_be_the_one_read_and_the_status_line_needs_no_cli() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Stopped);

    let snapshot = gate.snapshot_from(&source).await;
    let status = gate.status_from(&source).await;

    assert!(says_not_running(&snapshot));
    assert!(offers_only_open_tailscale(&status), "{status:?}");
    // 그 한 번은 탐색이 먼저 와도 상태 읽기로 한다. 상태 줄이 내줄 값이 그것으로 새로워진다.
    assert_eq!(source.calls(), [TRAY, STATUS_CLOSED_TRAY]);
}

#[tokio::test(start_paused = true)]
async fn discovery_gets_a_real_snapshot_once_its_read_finds_tailscale_connected() {
    // 무인 모드인데 앱을 막 켰다. 탐색이 먼저 온다.
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Running);

    assert_eq!(gate.snapshot_from(&source).await, Ok(connected()));
    assert_eq!(source.calls(), [TRAY, STATUS_CLOSED_TRAY, SNAPSHOT]);

    // 그 뒤로는 평소처럼 읽는다.
    assert_eq!(gate.snapshot_from(&source).await, Ok(connected()));
    assert_eq!(source.count(SNAPSHOT), 2);
    assert_eq!(source.count(TRAY), 1);
}

#[tokio::test(start_paused = true)]
async fn overlapping_status_and_discovery_reads_share_one_cli_run_and_one_tray_check() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::NeedsLogin);

    let (status, snapshot) = tokio::join!(gate.status_from(&source), gate.snapshot_from(&source));

    assert!(offers_only_open_tailscale(&status), "{status:?}");
    assert!(says_not_running(&snapshot));
    assert_eq!(source.count(TRAY), 1);
    assert_eq!(source.cli_runs(), 1, "{:?}", source.calls());
}

#[tokio::test(start_paused = true)]
async fn connected_backend_is_read_every_time_even_with_a_closed_tray() {
    // 무인 모드: 트레이 앱 없이도 연결돼 있다.
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Running);

    for _ in 0..3 {
        let status = gate.status_from(&source).await;
        assert_eq!(status, read(TailscalePhase::Running));
        assert_eq!(gate.snapshot_from(&source).await, Ok(connected()));
        advance(CYCLE).await;
    }
    assert_eq!(source.cli_runs(), 6);
    // 연결돼 있는 동안에는 트레이 앱을 다시 확인할 필요도 없다.
    assert_eq!(source.count(TRAY), 1);
}

#[tokio::test(start_paused = true)]
async fn limit_comes_back_as_soon_as_the_backend_stops_saying_connected() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Running);
    gate.status_from(&source).await;
    advance(CYCLE).await;

    // 그 사이에 연결이 끊겼다. 트레이 앱을 확인하지 않고 읽었으므로 읽고 나서 확인한다.
    // 꺼져 있으면 CLI 가 본 것(프로필이 내려간 상태)을 그대로 내지 않는다.
    source.set_phase(TailscalePhase::NeedsLogin);
    let status = gate.status_from(&source).await;
    assert!(offers_only_open_tailscale(&status), "{status:?}");
    assert_eq!(source.count(TRAY), 2);
    let runs_before = source.cli_runs();

    // 그 뒤로는 아낀다.
    advance(CYCLE).await;
    let status = gate.status_from(&source).await;
    let snapshot = gate.snapshot_from(&source).await;
    assert!(offers_only_open_tailscale(&status), "{status:?}");
    assert!(says_not_running(&snapshot));
    assert_eq!(source.cli_runs(), runs_before, "{:?}", source.calls());
}

#[tokio::test(start_paused = true)]
async fn status_line_does_not_repeat_connected_after_discovery_saw_the_connection_drop() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Running);
    assert_eq!(
        gate.status_from(&source).await,
        read(TailscalePhase::Running)
    );
    advance(CYCLE).await;

    // 연결이 끊긴 것을 이번에는 탐색이 먼저 본다.
    source.set_phase(TailscalePhase::Starting);
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    let runs_before = source.cli_runs();
    let status = gate.status_from(&source).await;

    // 기억에 남은 「연결됨」을 내주지 않고, CLI 를 또 실행하지도 않는다.
    assert!(offers_only_open_tailscale(&status), "{status:?}");
    assert_eq!(source.cli_runs(), runs_before, "{:?}", source.calls());
}

#[tokio::test(start_paused = true)]
async fn backend_that_stops_while_the_tray_is_open_is_shown_as_read() {
    let gate = windows();
    let source = FakeSource::new(Some(true), TailscalePhase::Running);
    gate.status_from(&source).await;
    advance(CYCLE).await;

    source.set_phase(TailscalePhase::Stopped);
    let status = gate.status_from(&source).await;

    assert_eq!(status, read(TailscalePhase::Stopped));
    assert!(status.can_connect);
}

#[tokio::test(start_paused = true)]
async fn tray_app_starting_lifts_the_limit_at_the_next_cycle() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Starting);
    gate.status_from(&source).await;
    assert_eq!(source.cli_runs(), 1);

    // 사용자가 시작 메뉴에서 트레이 앱을 켰다.
    source.set_tray(Some(true));
    advance(CYCLE).await;
    let status = gate.status_from(&source).await;

    // 본 그대로 돌려준다. 「Tailscale 열기」 안내로 바꾸지 않는다.
    assert_eq!(status, read(TailscalePhase::Starting));
    assert_eq!(source.count(STATUS_OPEN_TRAY), 1);
    assert_eq!(
        gate.snapshot_from(&source).await,
        Err(TailscaleError::NotRunning("Starting".to_string()))
    );
    assert_eq!(source.cli_runs(), 3);
}

#[tokio::test(start_paused = true)]
async fn open_or_unknown_tray_never_limits_and_changes_nothing() {
    for tray in [Some(true), None] {
        let gate = windows();
        let source = FakeSource::new(tray, TailscalePhase::Stopped);

        for _ in 0..3 {
            let status = gate.status_from(&source).await;
            assert_eq!(status, read(TailscalePhase::Stopped), "{tray:?}");
            assert!(status.can_connect);
            assert_eq!(
                gate.snapshot_from(&source).await,
                Err(TailscaleError::NotRunning("Stopped".to_string()))
            );
            advance(CYCLE).await;
        }
        assert_eq!(source.cli_runs(), 6, "{tray:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn one_tray_check_serves_the_reads_of_a_cycle() {
    let gate = windows();
    let source = FakeSource::new(Some(true), TailscalePhase::Stopped);

    assert!(says_not_running(&gate.snapshot_from(&source).await));
    gate.status_from(&source).await;
    advance(Duration::from_secs(2)).await;
    // 탐색이 끝날 때 경로를 다시 읽는 것까지 같은 확인을 쓴다.
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    assert_eq!(source.count(TRAY), 1);

    // 다음 주기에는 다시 확인한다.
    advance(CYCLE).await;
    gate.status_from(&source).await;
    assert_eq!(source.count(TRAY), 2);
}

#[tokio::test(start_paused = true)]
async fn reset_makes_the_next_read_fresh() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Stopped);
    gate.status_from(&source).await;
    gate.status_from(&source).await;
    assert_eq!(source.calls(), [TRAY, STATUS_CLOSED_TRAY]);

    // 사용자가 「Tailscale 열기」를 눌렀다. 트레이 앱이 떴다.
    source.set_tray(Some(true));
    gate.reset();
    let status = gate.status_from(&source).await;

    // 1분도, 트레이 앱 확인을 다시 쓰는 시간도 지나지 않았지만 둘 다 새로 한다.
    assert_eq!(status, read(TailscalePhase::Stopped));
    assert_eq!(
        source.calls(),
        [TRAY, STATUS_CLOSED_TRAY, TRAY, STATUS_OPEN_TRAY]
    );
}

#[tokio::test(start_paused = true)]
async fn reset_allows_one_fresh_read_even_if_the_tray_is_still_closed() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::Stopped);
    gate.status_from(&source).await;

    gate.reset();
    let status = gate.status_from(&source).await;
    assert!(offers_only_open_tailscale(&status));
    assert_eq!(source.cli_runs(), 2);

    // 그 뒤로는 다시 아낀다.
    gate.status_from(&source).await;
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    assert_eq!(source.cli_runs(), 2);
}

#[tokio::test(start_paused = true)]
async fn read_that_was_running_during_a_reset_does_not_count_as_the_fresh_one() {
    let gate = windows();
    let source = FakeSource {
        hold_status: Some(Notify::new()),
        ..FakeSource::closed_tray(TailscalePhase::Stopped)
    };
    let release = source.hold_status.as_ref().expect("신호");

    let in_flight = gate.status_from(&source);
    let user_action = async {
        // 읽기가 CLI 를 기다리는 동안 사용자가 시킨 일이 끝났다.
        while source.cli_runs() == 0 {
            tokio::task::yield_now().await;
        }
        gate.reset();
        release.notify_one();
    };
    tokio::join!(in_flight, user_action);
    assert_eq!(source.cli_runs(), 1);

    // 앞의 읽기는 그 일이 끝나기 전의 것이다. 다음 읽기는 새로 읽는다.
    release.notify_one();
    gate.status_from(&source).await;
    assert_eq!(source.cli_runs(), 2, "{:?}", source.calls());
}

#[tokio::test(start_paused = true)]
async fn more_specific_guidance_is_served_as_read_while_limited() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::InUseOtherUser);

    let first = gate.status_from(&source).await;
    let served = gate.status_from(&source).await;

    assert_eq!(first, read(TailscalePhase::InUseOtherUser));
    assert_eq!(served, first);
    assert_eq!(source.cli_runs(), 1);
}

#[tokio::test(start_paused = true)]
async fn served_status_follows_the_one_read_a_minute_even_when_discovery_makes_it() {
    let gate = windows();
    let source = FakeSource::closed_tray(TailscalePhase::InUseOtherUser);
    // 탐색이 매번 먼저 온다.
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    let before = gate.status_from(&source).await;
    assert_eq!(before, read(TailscalePhase::InUseOtherUser));

    // 다른 사용자가 Tailscale 을 놓았다. 1분 뒤의 읽기(이번에도 탐색)가 그것을 알아챈다.
    source.set_phase(TailscalePhase::Stopped);
    advance(TRAY_CLOSED_READ_INTERVAL).await;
    assert!(says_not_running(&gate.snapshot_from(&source).await));
    let after = gate.status_from(&source).await;

    assert!(offers_only_open_tailscale(&after), "{after:?}");
    assert_eq!(source.cli_runs(), 2, "{:?}", source.calls());
    assert_eq!(source.count(SNAPSHOT), 0);
}
