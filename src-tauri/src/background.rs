//! 창을 모두 닫은 뒤에도 앱을 띄워 두는 규칙과, 그동안 바로 연결 목록을 새로 고치는 일
//! (`docs/ARCHITECTURE.md` 15절).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

use crate::commands;
use crate::state::AppState;

/// 첫 화면이 탐색을 돌리지 않는 동안 셸이 스스로 탐색을 돌리는 간격.
pub const BACKGROUND_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

/// Dock 메뉴를 열었을 때, 마지막 탐색이 이보다 오래됐으면 새로 돌린다. 메뉴에는 그때까지 알던 목록이 바로 나온다.
#[cfg(target_os = "macos")]
pub const DOCK_MENU_REFRESH_AGE: Duration = Duration::from_secs(15);

/// 나가기 요청을 받았을 때 앱을 계속 띄워 둘 것인가.
///
/// `code` 는 Tauri 가 알려 주는 나가기의 까닭이다(tauri-runtime-wry 2.14 의 `handle_event_loop`).
/// - `None`: 마지막 창이 닫혔다. 이때만 막는다.
/// - `Some(_)`: 코드가 `AppHandle::exit` 로 끝내라고 했다(트레이 메뉴의 「종료」). 막지 않는다.
///
/// macOS 의 ⌘Q, 앱 메뉴와 Dock 메뉴의 「종료」는 AppKit 의 `terminate:` 로 바로 끝나고 이 요청을 거치지 않는다.
///
/// `reachable_without_windows` 는 창이 없어도 앱으로 돌아올 길(Dock 아이콘, 트레이 아이콘)이 있는가다.
/// 없으면 막지 않는다. 막으면 보이지 않는 채로 남아 끝낼 방법이 없다.
pub fn keeps_running(code: Option<i32>, reachable_without_windows: bool) -> bool {
    code.is_none() && reachable_without_windows
}

/// 마지막으로 끝난 탐색이 시작된 뒤로 흐른 시간. 끝난 탐색이 없으면 `None`.
///
/// 시계가 뒤로 가서 시작이 지금보다 뒤로 읽히면 방금 끝난 것으로 본다.
fn report_age(started_at_ms: Option<u64>, now_ms: u64) -> Option<Duration> {
    started_at_ms.map(|started_at| Duration::from_millis(now_ms.saturating_sub(started_at)))
}

/// 다음 탐색까지 기다릴 시간. 0 이면 지금 돌린다.
///
/// 끝난 탐색이 아직 없으면 바로 돌린다. 있으면 그 탐색이 `interval` 만큼 낡을 때까지 기다린다.
fn wait_before_refresh(age: Option<Duration>, interval: Duration) -> Duration {
    age.map_or(Duration::ZERO, |age| interval.saturating_sub(age))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// 마지막으로 끝난 탐색의 나이.
fn finished_report_age(app: &AppHandle) -> Option<Duration> {
    let started_at = app
        .state::<AppState>()
        .complete_report()
        .map(|report| report.started_at);
    report_age(started_at, now_ms())
}

/// 탐색을 한 번 돌린다. 이미 도는 탐색이 있으면 그것이 끝나기를 기다린다(`commands::run_discovery`).
async fn refresh_now(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Err(err) = commands::run_discovery(app, &state).await {
        log::debug!("뒤에서 돌린 탐색이 끝나지 못함: {:?}", err.code);
    }
}

/// 앱이 떠 있는 동안, 마지막 탐색이 [`BACKGROUND_REFRESH_INTERVAL`] 보다 오래되면 탐색을 돌린다.
///
/// 첫 화면은 보이는 동안 10초마다 탐색을 돌리므로 그동안에는 여기서 돌 일이 없다. 목록 창을 닫았거나
/// 최소화해 첫 화면이 쉬는 동안에만 돈다. 그래야 Dock 메뉴, 트레이 메뉴, 점프 목록이 낡지 않는다.
pub fn spawn_refresh_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let wait = wait_before_refresh(finished_report_age(&app), BACKGROUND_REFRESH_INTERVAL);
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
                continue;
            }
            refresh_now(&app).await;
            // 탐색이 끝나지 못해 결과가 낡은 채로 남아도 곧바로 다시 돌지 않게 한 번은 쉰다.
            tokio::time::sleep(BACKGROUND_REFRESH_INTERVAL).await;
        }
    });
}

/// 마지막으로 끝난 탐색이 `limit` 보다 오래됐으면 탐색을 하나 돌린다. 기다리지 않고 바로 돌아온다.
#[cfg(target_os = "macos")]
pub fn refresh_if_older_than(app: &AppHandle, limit: Duration) {
    if finished_report_age(app).is_some_and(|age| age < limit) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { refresh_now(&app).await });
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_secs(60);

    #[test]
    fn closing_the_last_window_keeps_the_app_running() {
        // 마지막 창이 닫히면 Tauri 는 코드 없이 나가기를 묻는다.
        assert!(keeps_running(None, true));
    }

    #[test]
    fn explicit_quit_is_never_held_back() {
        // 트레이 메뉴의 「종료」는 `AppHandle::exit(0)` 이고, 다시 시작은 다른 코드를 준다.
        assert!(!keeps_running(Some(0), true));
        assert!(!keeps_running(Some(1), true));
        assert!(!keeps_running(Some(i32::MAX), true));
    }

    #[test]
    fn app_with_no_way_back_quits_with_its_last_window() {
        // 트레이 아이콘을 만들지 못한 Windows 나 Linux 에서는 남아 있어도 다시 열 길이 없다.
        assert!(!keeps_running(None, false));
        assert!(!keeps_running(Some(0), false));
    }

    #[test]
    fn age_is_counted_from_the_start_of_the_last_finished_discovery() {
        assert_eq!(
            report_age(Some(10_000), 25_000),
            Some(Duration::from_secs(15))
        );
        assert_eq!(report_age(None, 25_000), None);
    }

    #[test]
    fn clock_set_back_reads_as_a_fresh_report() {
        // 시계가 뒤로 갔다고 해서 탐색을 몰아서 돌리지 않는다.
        assert_eq!(report_age(Some(30_000), 25_000), Some(Duration::ZERO));
    }

    #[test]
    fn refresh_runs_at_once_when_no_discovery_has_finished() {
        assert_eq!(wait_before_refresh(None, INTERVAL), Duration::ZERO);
    }

    #[test]
    fn refresh_waits_out_the_rest_of_the_interval() {
        // 첫 화면이 방금 탐색을 돌렸다. 그동안은 쉰다.
        assert_eq!(
            wait_before_refresh(Some(Duration::from_secs(4)), INTERVAL),
            Duration::from_secs(56)
        );
        assert_eq!(
            wait_before_refresh(Some(Duration::ZERO), INTERVAL),
            INTERVAL
        );
    }

    #[test]
    fn refresh_runs_once_the_report_is_as_old_as_the_interval() {
        assert_eq!(
            wait_before_refresh(Some(INTERVAL), INTERVAL),
            Duration::ZERO
        );
        assert_eq!(
            wait_before_refresh(Some(Duration::from_secs(600)), INTERVAL),
            Duration::ZERO
        );
    }
}
