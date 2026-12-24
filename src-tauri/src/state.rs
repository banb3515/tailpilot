//! 앱 전체가 공유하는 상태. 디스크에 남는 것은 `Store`(hosts.json)와 `SettingsStore`(settings.json)뿐이다.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Duration;

use tailpilot_core::discovery::{known_device, known_suffix};
use tailpilot_core::local_host::LocalHost;
use tailpilot_core::model::{Device, DiscoveryReport};
use tailpilot_core::probe::Prober;
use tailpilot_core::setup::{AppSettings, SettingsStore};
use tailpilot_core::store::{SavedHost, Store};
#[cfg(mobile)]
use tauri::Url;
use tokio::sync::watch;

use crate::tailscale::TailscaleState;
use crate::viewer_registry::ViewerRegistry;

/// 이 기기의 tailnet 이름(MagicDNS 전체 이름). Tailscale 이 꺼져 있으면 이름이 없다.
pub type SelfName = Option<String>;

pub struct AppState {
    store: Mutex<Store>,
    settings: Mutex<SettingsStore>,
    pub prober: Prober,
    /// 이 기기의 TailRemote 호스트 창구. 진행 중인 「시작」을 기억하므로 하나를 계속 쓴다.
    pub local_host: LocalHost,
    pub tailscale: TailscaleState,
    last_report: RwLock<Option<DiscoveryReport>>,
    /// 마지막으로 끝까지 돈 탐색의 결과. 진행 중인 보고서에는 아직 mDNS 결과가 없어서,
    /// 권한 안내처럼 「탐색이 무엇을 찾았는가」를 봐야 하는 곳은 이쪽을 쓴다.
    last_complete_report: RwLock<Option<DiscoveryReport>>,
    /// 탐색이 Tailscale 에게서 들은 이 기기의 이름. 아직 들은 적이 없으면 바깥이 `None` 이다.
    self_name: watch::Sender<Option<SelfName>>,
    /// 이보다 먼저 시작한 탐색(`started_at`)이 알려 주는 이름은 받지 않는다.
    /// Tailscale 계정을 바꾸기 전에 시작한 탐색이 예전 tailnet 의 이름을 다시 써 넣지 못하게 한다.
    self_name_not_before: AtomicU64,
    /// 탐색은 한 번에 하나만 돈다. 진행 중에 들어온 요청은 끝나기를 기다렸다가 같은 결과를 받는다.
    pub refresh_gate: tokio::sync::Mutex<()>,
    /// 주소와 함께 입력된 LAN 모드 토큰. 다음 연결 한 번에만 쓰고 디스크에 쓰지 않는다.
    pending_tokens: Mutex<HashMap<String, String>>,
    viewers: Mutex<ViewerRegistry>,
    /// 모바일에서 Viewer 를 닫을 때 돌아갈 목록 화면 주소.
    #[cfg(mobile)]
    home_url: Mutex<Option<Url>>,
}

/// 다른 스레드가 잠금을 쥔 채 패닉했어도 데이터는 그대로 쓴다.
/// 여기 상태는 모두 덮어쓰기 가능한 값이라 중간 상태가 남아도 다음 갱신에서 바로잡힌다.
pub(crate) fn recover<T>(result: Result<T, PoisonError<T>>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

/// 보고서가 Tailscale 의 답을 담고 있으면 거기서 이 기기의 이름을 꺼낸다.
///
/// 탐색은 Tailscale 결과를 받기 전에도 보고서를 내보내고, 그때의 이름 칸은 비어 있다.
/// 그 빈칸을 「이름이 없다」로 읽지 않도록, 답을 들은 보고서가 아니면 `None` 을 돌려준다.
fn settled_self_name(report: &DiscoveryReport) -> Option<SelfName> {
    report
        .heard_from_tailscale()
        .then(|| report.tailnet.self_name.clone())
}

impl AppState {
    pub fn new(
        store: Store,
        settings: SettingsStore,
        prober: Prober,
        local_host: LocalHost,
    ) -> Self {
        Self {
            store: Mutex::new(store),
            settings: Mutex::new(settings),
            prober,
            local_host,
            tailscale: TailscaleState::default(),
            last_report: RwLock::new(None),
            last_complete_report: RwLock::new(None),
            self_name: watch::Sender::new(None),
            self_name_not_before: AtomicU64::new(0),
            refresh_gate: tokio::sync::Mutex::new(()),
            pending_tokens: Mutex::new(HashMap::new()),
            viewers: Mutex::new(ViewerRegistry::default()),
            #[cfg(mobile)]
            home_url: Mutex::new(None),
        }
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        recover(self.store.lock())
    }

    pub fn saved_hosts(&self) -> Vec<SavedHost> {
        self.store().hosts().to_vec()
    }

    pub fn settings(&self) -> MutexGuard<'_, SettingsStore> {
        recover(self.settings.lock())
    }

    pub fn app_settings(&self) -> AppSettings {
        self.settings().settings()
    }

    pub fn viewers(&self) -> MutexGuard<'_, ViewerRegistry> {
        recover(self.viewers.lock())
    }

    pub fn report(&self) -> Option<DiscoveryReport> {
        recover(self.last_report.read()).clone()
    }

    /// 마지막으로 끝까지 돈 탐색의 결과. 아직 없으면 `None`.
    pub fn complete_report(&self) -> Option<DiscoveryReport> {
        recover(self.last_complete_report.read()).clone()
    }

    pub fn set_report(&self, report: DiscoveryReport) {
        let is_current = report.started_at >= self.self_name_not_before.load(Ordering::SeqCst);
        if let Some(name) = settled_self_name(&report).filter(|_| is_current) {
            self.self_name.send_replace(Some(name));
        }
        if report.complete {
            *recover(self.last_complete_report.write()) = Some(report.clone());
        }
        *recover(self.last_report.write()) = Some(report);
    }

    /// 첫 화면이 아는 장치를 id(origin)로 찾는다.
    ///
    /// 탐색이 막 시작돼 진행 중인 보고서에 아직 없으면 마지막으로 끝까지 돈 탐색에서 찾는다.
    /// 끝까지 돈 탐색에도 없으면 사라진 장치다.
    pub fn known_device(&self, origin: &str) -> Option<Device> {
        // 두 잠금은 늘 이 순서(최근 보고서 → 끝난 보고서)로 잡는다.
        let latest = recover(self.last_report.read());
        let finished = recover(self.last_complete_report.read());
        known_device(latest.as_ref(), finished.as_ref(), origin).cloned()
    }

    /// 지금 tailnet 의 MagicDNS 접미사. 진행 중인 탐색이 Tailscale 의 답을 아직 듣지 못한 동안은
    /// 마지막으로 끝까지 돈 탐색의 값을 쓴다.
    pub fn known_suffix(&self) -> Option<String> {
        let latest = recover(self.last_report.read());
        let finished = recover(self.last_complete_report.read());
        known_suffix(latest.as_ref(), finished.as_ref()).map(str::to_string)
    }

    /// 마지막 탐색 결과를 고치고 고친 사본을 돌려준다. 결과가 아직 없으면 `None`.
    ///
    /// 탐색이 도는 중이면 끝난 탐색의 보고서도 같이 고친다. `known_device` 가 진행 중인 보고서에
    /// 없는 장치를 그쪽에서 찾기 때문에, 고치지 않으면 방금 지운 장치가 다시 「아는 장치」가 된다.
    /// 끝난 보고서를 고친 경우에는 부른 쪽이 `set_report` 로 다시 넣는다.
    pub fn update_report(&self, change: impl Fn(&mut DiscoveryReport)) -> Option<DiscoveryReport> {
        let mut latest = recover(self.last_report.write());
        let report = latest.as_mut()?;
        change(report);
        if !report.complete
            && let Some(finished) = recover(self.last_complete_report.write()).as_mut()
        {
            change(finished);
        }
        Some(report.clone())
    }

    /// 이 기기의 tailnet 이름. 앱을 막 켜서 탐색이 아직 Tailscale 의 답을 듣지 못했으면
    /// `wait` 까지 기다린다. 그래도 모르면 이름이 없는 것으로 본다.
    pub async fn self_name(&self, wait: Duration) -> SelfName {
        let mut updates = self.self_name.subscribe();
        match tokio::time::timeout(wait, updates.wait_for(Option::is_some)).await {
            Ok(Ok(known)) => known.clone().flatten(),
            // 보내는 쪽(`self`)이 살아 있으므로 채널이 닫히는 일은 없다. 남는 경우는 시간 초과다.
            Ok(Err(_)) | Err(_) => None,
        }
    }

    /// 이 기기의 tailnet 이름을 「아직 모름」으로 되돌린다. Tailscale 을 연결하거나 계정을 바꾼 뒤에 부른다.
    ///
    /// 그때 이름이 생기거나 달라진다. 예전 이름으로 이 기기의 호스트를 살피면 닿지 않아서
    /// 멀쩡한 호스트에 문제가 있다고 나온다. 그래서 지금까지 시작한 탐색이 알려 주는 이름은 버리고,
    /// 다음에 시작하는 탐색의 답을 기다린다.
    pub fn forget_self_name(&self) {
        let newest = recover(self.last_report.read())
            .as_ref()
            .map(|report| report.started_at);
        if let Some(started_at) = newest {
            self.self_name_not_before
                .store(started_at.saturating_add(1), Ordering::SeqCst);
        }
        self.self_name.send_replace(None);
    }

    pub fn remember_token(&self, origin: &str, token: String) {
        recover(self.pending_tokens.lock()).insert(origin.to_string(), token);
    }

    pub fn take_token(&self, origin: &str) -> Option<String> {
        recover(self.pending_tokens.lock()).remove(origin)
    }

    pub fn forget_token(&self, origin: &str) {
        recover(self.pending_tokens.lock()).remove(origin);
    }

    #[cfg(mobile)]
    pub fn home_url(&self) -> Option<Url> {
        recover(self.home_url.lock()).clone()
    }

    #[cfg(mobile)]
    pub fn set_home_url(&self, url: Url) {
        *recover(self.home_url.lock()) = Some(url);
    }
}

#[cfg(test)]
mod tests {
    use tailpilot_core::model::{DeviceSource, ProviderState, TailnetInfo};

    use super::*;
    use crate::test_support::{TestApp, device, report as shared_report};

    const SELF: &str = "desk.tail1234.ts.net";
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const NO_WAIT: Duration = Duration::ZERO;
    const SHORT_WAIT: Duration = Duration::from_millis(20);
    const LONG_WAIT: Duration = Duration::from_secs(5);

    fn report(provider: ProviderState, self_name: Option<&str>, complete: bool) -> DiscoveryReport {
        DiscoveryReport {
            devices: Vec::new(),
            tailnet: TailnetInfo {
                self_name: self_name.map(str::to_string),
                ..TailnetInfo::without_snapshot(provider)
            },
            mdns: ProviderState::Ok,
            complete,
            started_at: 0,
        }
    }

    /// `started_at` 에 시작한 탐색이 이름을 알려 준 보고서.
    fn named_report(started_at: u64, self_name: &str, complete: bool) -> DiscoveryReport {
        DiscoveryReport {
            started_at,
            ..report(ProviderState::Ok, Some(self_name), complete)
        }
    }

    #[tokio::test]
    async fn starting_discovery_does_not_erase_the_known_name() {
        let app = TestApp::new();
        app.state
            .set_report(report(ProviderState::Ok, Some(SELF), true));
        // 다음 탐색이 막 시작돼, 이름 칸이 빈 보고서가 먼저 온다.
        app.state.set_report(report(ProviderState::Ok, None, false));
        assert_eq!(app.state.self_name(NO_WAIT).await.as_deref(), Some(SELF));
    }

    #[tokio::test]
    async fn name_is_dropped_once_tailscale_says_it_is_not_running() {
        let app = TestApp::new();
        app.state
            .set_report(report(ProviderState::Ok, Some(SELF), true));
        let stopped = ProviderState::NotRunning {
            detail: "Stopped".into(),
        };
        app.state.set_report(report(stopped, None, false));
        assert_eq!(app.state.self_name(NO_WAIT).await, None);
    }

    #[tokio::test]
    async fn forgotten_name_is_not_restored_by_a_discovery_that_started_earlier() {
        const OLD: &str = "desk.old1234.ts.net";
        const EARLIER: u64 = 1_000;
        const LATER: u64 = 2_000;
        let app = TestApp::new();
        app.state.set_report(named_report(EARLIER, OLD, false));
        assert_eq!(app.state.self_name(NO_WAIT).await.as_deref(), Some(OLD));

        // 계정을 바꿨다. 그 전에 시작한 탐색은 예전 tailnet 의 이름을 계속 알려 온다.
        app.state.forget_self_name();
        assert_eq!(app.state.self_name(NO_WAIT).await, None);
        app.state.set_report(named_report(EARLIER, OLD, true));
        assert_eq!(app.state.self_name(NO_WAIT).await, None);
        // 보고서 자체는 평소대로 보관한다.
        assert_eq!(app.state.report(), Some(named_report(EARLIER, OLD, true)));

        app.state.set_report(named_report(LATER, SELF, false));
        assert_eq!(app.state.self_name(NO_WAIT).await.as_deref(), Some(SELF));
    }

    #[tokio::test]
    async fn reader_waits_for_the_next_discovery_after_the_name_is_forgotten() {
        let app = TestApp::new();
        app.state
            .set_report(named_report(1, "desk.old1234.ts.net", true));
        app.state.forget_self_name();
        let reader = app.state.self_name(LONG_WAIT);
        let discovery = async {
            tokio::task::yield_now().await;
            app.state.set_report(named_report(2, SELF, false));
        };
        let (name, ()) = tokio::join!(reader, discovery);
        assert_eq!(name.as_deref(), Some(SELF));
    }

    #[tokio::test]
    async fn forgetting_before_any_discovery_keeps_accepting_the_first_one() {
        let app = TestApp::new();
        app.state.forget_self_name();
        app.state
            .set_report(report(ProviderState::Ok, Some(SELF), false));
        assert_eq!(app.state.self_name(NO_WAIT).await.as_deref(), Some(SELF));
    }

    #[tokio::test]
    async fn first_reader_waits_for_the_first_tailscale_answer() {
        let app = TestApp::new();
        let reader = app.state.self_name(LONG_WAIT);
        let discovery = async {
            tokio::task::yield_now().await;
            app.state.set_report(report(ProviderState::Ok, None, false));
            tokio::task::yield_now().await;
            app.state
                .set_report(report(ProviderState::Ok, Some(SELF), false));
        };
        let (name, ()) = tokio::join!(reader, discovery);
        assert_eq!(name.as_deref(), Some(SELF));
    }

    #[tokio::test]
    async fn reader_gives_up_when_no_discovery_answers_in_time() {
        let app = TestApp::new();
        assert_eq!(app.state.self_name(SHORT_WAIT).await, None);
    }

    #[test]
    fn finished_discovery_is_kept_while_the_next_one_runs() {
        let app = TestApp::new();
        assert_eq!(app.state.complete_report(), None);
        let finished = report(ProviderState::Ok, Some(SELF), true);
        let running = report(ProviderState::Ok, None, false);
        app.state.set_report(finished.clone());
        app.state.set_report(running.clone());
        assert_eq!(app.state.complete_report(), Some(finished));
        assert_eq!(app.state.report(), Some(running));
    }

    #[test]
    fn device_from_the_last_discovery_stays_known_while_the_next_one_starts() {
        let app = TestApp::new();
        let seen = device(DESK, vec![DeviceSource::Tailscale]);
        app.state
            .set_report(shared_report(vec![seen.clone()], ProviderState::Ok, true));
        // 다음 탐색이 막 시작됐다. 저장되지 않은 장치는 아직 보고서에 없다.
        app.state
            .set_report(shared_report(Vec::new(), ProviderState::Ok, false));

        assert_eq!(app.state.known_device(DESK), Some(seen));
    }

    #[test]
    fn device_missing_from_a_finished_discovery_is_no_longer_known() {
        let app = TestApp::new();
        let seen = device(DESK, vec![DeviceSource::Tailscale]);
        app.state
            .set_report(shared_report(vec![seen], ProviderState::Ok, true));
        app.state
            .set_report(shared_report(Vec::new(), ProviderState::Ok, false));
        // 그 탐색이 끝까지 돌았는데 장치가 없다. 이제는 모르는 장치다.
        app.state
            .set_report(shared_report(Vec::new(), ProviderState::Ok, true));

        assert_eq!(app.state.known_device(DESK), None);
    }

    #[test]
    fn suffix_stays_known_while_the_next_discovery_starts() {
        const SUFFIX: &str = "tail1234.ts.net";
        let app = TestApp::new();
        assert_eq!(app.state.known_suffix(), None);
        let finished = DiscoveryReport {
            tailnet: TailnetInfo {
                suffix: Some(SUFFIX.to_string()),
                ..TailnetInfo::without_snapshot(ProviderState::Ok)
            },
            ..report(ProviderState::Ok, Some(SELF), true)
        };
        app.state.set_report(finished);
        app.state.set_report(report(ProviderState::Ok, None, false));
        assert_eq!(app.state.known_suffix().as_deref(), Some(SUFFIX));

        // Tailscale 이 꺼져 있다고 답하면 예전 접미사를 쓰지 않는다.
        let stopped = ProviderState::NotRunning {
            detail: "Stopped".into(),
        };
        app.state.set_report(report(stopped, None, false));
        assert_eq!(app.state.known_suffix(), None);
    }

    #[test]
    fn change_made_while_a_discovery_runs_also_reaches_the_finished_report() {
        let app = TestApp::new();
        let seen = device(DESK, vec![DeviceSource::Saved]);
        app.state
            .set_report(shared_report(vec![seen.clone()], ProviderState::Ok, true));
        app.state
            .set_report(shared_report(vec![seen], ProviderState::Ok, false));

        // 탐색이 도는 동안 그 장치를 목록에서 지웠다.
        let patched = app
            .state
            .update_report(|report| report.devices.retain(|device| device.id != DESK))
            .expect("보고서");

        assert!(patched.devices.is_empty());
        // 끝난 탐색의 보고서에 남아 있으면 지운 장치를 다시 「아는 장치」로 찾게 된다.
        assert_eq!(app.state.known_device(DESK), None);
    }

    #[test]
    fn change_to_a_finished_report_leaves_the_stored_copy_to_the_caller() {
        let app = TestApp::new();
        let seen = device(DESK, vec![DeviceSource::Saved]);
        let finished = shared_report(vec![seen], ProviderState::Ok, true);
        app.state.set_report(finished.clone());

        let patched = app
            .state
            .update_report(|report| report.devices.clear())
            .expect("보고서");

        assert!(patched.devices.is_empty());
        assert_eq!(app.state.report(), Some(patched));
        // 끝난 보고서는 부른 쪽이 `set_report` 로 다시 넣을 때 바뀐다.
        assert_eq!(app.state.complete_report(), Some(finished));
    }

    #[test]
    fn report_before_the_tailscale_answer_says_nothing_about_the_name() {
        // 탐색이 막 시작됐을 때의 보고서: 상태는 `ok` 자리표시이고 이름은 비어 있다.
        assert_eq!(
            settled_self_name(&report(ProviderState::Ok, None, false)),
            None
        );
    }

    #[test]
    fn report_with_a_name_settles_it_even_while_discovery_runs() {
        assert_eq!(
            settled_self_name(&report(ProviderState::Ok, Some(SELF), false)),
            Some(Some(SELF.to_string()))
        );
    }

    #[test]
    fn unavailable_tailscale_or_a_finished_discovery_settles_no_name() {
        let stopped = ProviderState::NotRunning {
            detail: "Stopped".into(),
        };
        assert_eq!(settled_self_name(&report(stopped, None, false)), Some(None));
        assert_eq!(
            settled_self_name(&report(ProviderState::NotInstalled, None, false)),
            Some(None)
        );
        assert_eq!(
            settled_self_name(&report(ProviderState::Ok, None, true)),
            Some(None)
        );
    }
}
