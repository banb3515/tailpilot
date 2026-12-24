//! Android 쪽 다리 (`docs/ARCHITECTURE.md` 7절·10절·12절의 Android 부분).
//!
//! Kotlin 플러그인(`gen/android/app/src/main/java/app/tailpilot/TailscalePlugin.kt`)을 불러 Tailscale 앱과
//! OS 설정 화면을 다루고, Viewer 의 전체 화면에 맞춰 시스템 막대를 숨긴다.
//!
//! Android 에서는 다른 앱인 Tailscale 의 상태나 계정을 읽을 수 없다. 알 수 있는 것은
//! Tailscale 앱이 설치돼 있는지와, 켜져 있는 VPN 이 Tailscale 것으로 보이는지뿐이다. 그 사실로 상태를
//! 만드는 규칙은 core 의 `android_status` 가 가진다.
//!
//! 아무것도 자동으로 하지 않는다. 연결 요청과 화면 열기는 첫 화면에서 사용자가 눌렀을 때만,
//! 전체 화면은 Viewer 에서 눌렀을 때만 온다.
//!
//! 플러그인 호출은 화면(UI) 스레드에 일을 맡기고 답을 기다린다. 여기 함수들은 명령에서만 부른다.
//! 탐색·페이지 로드 핸들러처럼 UI 스레드에서 도는 곳에서 부르면 서로 기다리다 멈춘다.

use std::future::Future;
use std::time::Duration;

use serde::Deserialize;
use tailpilot_core::Platform;
use tailpilot_core::setup::SettingsTarget;
use tailpilot_core::tailscale::{
    AndroidVpnFacts, TailscaleControlError, TailscaleStatus, android_status,
};

/// 기록에 적는 Tailscale 앱 버전 자리. 플러그인이 버전을 알려 주지 않았을 때 쓴다.
const UNKNOWN_VERSION: &str = "알 수 없음";

/// 플러그인의 `tailscaleStatus` 답.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VpnReport {
    #[serde(flatten)]
    facts: AndroidVpnFacts,
    /// 설치된 Tailscale 앱의 버전. 설치돼 있지 않으면 없다. 기록에만 쓴다.
    version_name: Option<String>,
}

/// 플러그인의 `tailscaleConnect` 답: 연결 요청을 어느 길로 보냈는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ConnectRoute {
    /// 화면 없이 연결만 하는 액티비티. Tailscale 1.106.3 부터 있다.
    Activity,
    /// 그보다 오래된 버전에 보내는 브로드캐스트. Tailscale 앱이 깊이 잠들어 있으면 닿지 않을 수 있다.
    Broadcast,
    NotInstalled,
}

#[derive(Debug, Deserialize)]
struct ConnectReply {
    via: ConnectRoute,
}

/// 플러그인의 `tailscaleOpenApp` 답: 무엇이 열렸는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Opened {
    /// Tailscale 앱.
    App,
    /// Play 스토어 앱의 Tailscale 화면(설치돼 있지 않을 때).
    Store,
    /// 브라우저의 Play 스토어 화면(Play 스토어 앱도 없을 때).
    Web,
}

#[derive(Debug, Deserialize)]
struct OpenReply {
    opened: Opened,
}

/// 플러그인의 `setViewerFullscreen` 답: 시스템 막대가 실제로 숨겨졌는가.
/// 호스트의 페이지가 떠 있지 않으면 켜 달라고 해도 거짓이 온다.
#[derive(Debug, Deserialize)]
struct FullscreenReply {
    fullscreen: bool,
}

/// Kotlin 플러그인이 해 주는 일. 테스트에서는 가짜로 바꾼다.
trait Device: Sync {
    fn vpn_report(&self) -> impl Future<Output = Result<VpnReport, String>> + Send;
    fn request_connect(&self) -> impl Future<Output = Result<ConnectRoute, String>> + Send;
    fn open_tailscale(&self) -> impl Future<Output = Result<Opened, String>> + Send;
}

async fn read_report(device: &impl Device) -> Option<VpnReport> {
    match device.vpn_report().await {
        Ok(report) => Some(report),
        Err(reason) => {
            log::warn!("VPN 상태를 읽지 못함: {reason}");
            None
        }
    }
}

/// 플러그인이 답하지 못했으면 아무것도 모르는 상태다. 그때는 버튼을 하나도 내지 않는다.
fn status_of(report: Option<&VpnReport>) -> TailscaleStatus {
    report.map_or_else(
        || TailscaleStatus::unknown(Platform::Android),
        |report| android_status(report.facts),
    )
}

async fn read_status(device: &impl Device) -> TailscaleStatus {
    status_of(read_report(device).await.as_ref())
}

/// Tailscale VPN 이 켜진 것으로 보이는가.
fn is_connected(status: &TailscaleStatus) -> bool {
    status.vpn_active == Some(true) && status.vpn_looks_like_tailscale == Some(true)
}

/// Tailscale 앱에 연결을 요청하고, VPN 이 켜지거나 기다릴 만큼 기다린 뒤의 상태를 돌려준다.
///
/// 요청은 Tailscale 이 설치돼 있고 Tailscale VPN 이 꺼져 있을 때만 보낸다(`can_connect`).
/// Tailscale 이 로그인돼 있지 않거나 VPN 허용을 받은 적이 없으면 연결되지 않는다. 그때는 Tailscale 앱이
/// 대신 열리거나 알림을 띄우고, 여기서는 꺼져 있는 상태가 그대로 돌아간다.
async fn connect_and_wait(
    device: &impl Device,
    attempts: u32,
    interval: Duration,
) -> TailscaleStatus {
    let report = read_report(device).await;
    let before = status_of(report.as_ref());
    if !before.can_connect {
        return before;
    }
    let version = report.and_then(|report| report.version_name);
    let version = version.as_deref().unwrap_or(UNKNOWN_VERSION);
    match device.request_connect().await {
        // 상태를 읽은 뒤에 앱이 지워졌다. 다시 읽어 그대로 알린다.
        Ok(ConnectRoute::NotInstalled) => return read_status(device).await,
        Ok(route) => log::info!("Tailscale 앱(버전 {version})에 연결을 요청함: {route:?}"),
        Err(reason) => {
            log::warn!("Tailscale 앱에 연결을 요청하지 못함: {reason}");
            return TailscaleStatus {
                detail: Some(reason),
                ..before
            };
        }
    }
    wait_for_vpn(device, before, attempts, interval).await
}

/// `interval` 마다 상태를 다시 읽는다. Tailscale VPN 이 켜지면 바로, 아니면 `attempts` 번 본 뒤의 상태를 돌려준다.
async fn wait_for_vpn(
    device: &impl Device,
    before: TailscaleStatus,
    attempts: u32,
    interval: Duration,
) -> TailscaleStatus {
    let mut latest = before;
    for _ in 0..attempts {
        tokio::time::sleep(interval).await;
        latest = read_status(device).await;
        if is_connected(&latest) {
            break;
        }
    }
    latest
}

/// Tailscale 앱을 연다. 설치돼 있지 않으면 플러그인이 Play 스토어의 Tailscale 화면을 대신 연다.
async fn open_tailscale(device: &impl Device) -> Result<(), TailscaleControlError> {
    match device.open_tailscale().await {
        Ok(opened) => {
            log::info!("Tailscale 을 열었음: {opened:?}");
            Ok(())
        }
        Err(reason) => Err(TailscaleControlError::OpenFailed(reason)),
    }
}

/// Android 에서 여는 설정 화면인가. 나머지는 다른 OS 의 화면이다.
pub fn opens(target: SettingsTarget) -> bool {
    matches!(target, SettingsTarget::AppDetails | SettingsTarget::Vpn)
}

/// 실제 기기에서 Kotlin 플러그인을 부르는 쪽.
#[cfg(target_os = "android")]
mod plugin {
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    use super::*;

    const PLUGIN_NAME: &str = "tailscale-android";
    /// Kotlin 플러그인 클래스가 있는 패키지와 클래스 이름.
    const PLUGIN_PACKAGE: &str = "app.tailpilot";
    const PLUGIN_CLASS: &str = "TailscalePlugin";

    // 플러그인의 명령 이름. Kotlin 쪽 메서드 이름과 같아야 한다.
    const STATUS: &str = "tailscaleStatus";
    const CONNECT: &str = "tailscaleConnect";
    const OPEN_APP: &str = "tailscaleOpenApp";
    const OPEN_SETTINGS: &str = "openSettingsTarget";
    const SET_FULLSCREEN: &str = "setViewerFullscreen";

    /// 연결을 요청한 뒤 VPN 이 켜졌는지 다시 보는 간격과 횟수. 합쳐서 15초까지 기다린다.
    const CONNECT_POLL_INTERVAL: Duration = Duration::from_millis(500);
    const CONNECT_POLL_ATTEMPTS: u32 = 30;

    /// 등록된 Kotlin 플러그인을 부르는 손잡이. 앱 상태로 들고 있다.
    struct Bridge(PluginHandle<Wry>);

    /// Kotlin 플러그인을 등록하는 Tauri 플러그인. 앱을 만들 때 한 번 붙인다.
    pub fn init() -> TauriPlugin<Wry> {
        Builder::new(PLUGIN_NAME)
            .setup(|app, api| {
                let handle = api.register_android_plugin(PLUGIN_PACKAGE, PLUGIN_CLASS)?;
                app.manage(Bridge(handle));
                Ok(())
            })
            .build()
    }

    struct AppDevice<'a>(&'a AppHandle);

    impl AppDevice<'_> {
        async fn call<T: DeserializeOwned>(
            &self,
            command: &str,
            payload: Value,
        ) -> Result<T, String> {
            let Some(bridge) = self.0.try_state::<Bridge>() else {
                return Err("Android 플러그인이 등록되지 않았습니다".to_string());
            };
            bridge
                .0
                .run_mobile_plugin_async(command, payload)
                .await
                .map_err(|err| err.to_string())
        }
    }

    impl Device for AppDevice<'_> {
        async fn vpn_report(&self) -> Result<VpnReport, String> {
            self.call(STATUS, Value::Null).await
        }

        async fn request_connect(&self) -> Result<ConnectRoute, String> {
            let reply: ConnectReply = self.call(CONNECT, Value::Null).await?;
            Ok(reply.via)
        }

        async fn open_tailscale(&self) -> Result<Opened, String> {
            let reply: OpenReply = self.call(OPEN_APP, Value::Null).await?;
            Ok(reply.opened)
        }
    }

    /// 지금의 Tailscale 상태. 단계는 늘 `unknown` 이고 VPN 여부가 실린다.
    pub async fn status(app: &AppHandle) -> TailscaleStatus {
        read_status(&AppDevice(app)).await
    }

    /// Tailscale 앱에 연결을 요청하고 15초까지 기다린 뒤의 상태를 돌려준다.
    pub async fn connect(app: &AppHandle) -> TailscaleStatus {
        connect_and_wait(
            &AppDevice(app),
            CONNECT_POLL_ATTEMPTS,
            CONNECT_POLL_INTERVAL,
        )
        .await
    }

    pub async fn open_app(app: &AppHandle) -> Result<(), TailscaleControlError> {
        open_tailscale(&AppDevice(app)).await
    }

    /// OS 설정 화면을 연다. [`opens`] 가 참인 화면만 넘긴다. 실패하면 이유를 돌려준다.
    pub async fn open_settings(app: &AppHandle, target: SettingsTarget) -> Result<(), String> {
        AppDevice(app)
            .call(OPEN_SETTINGS, json!({ "target": target }))
            .await
    }

    /// Viewer 의 전체 화면에 맞춰 시스템 막대를 숨기거나(`on`) 되돌린다. 실제로 숨겨졌는지를 돌려준다.
    pub async fn set_viewer_fullscreen(app: &AppHandle, on: bool) -> Result<bool, String> {
        let reply: FullscreenReply = AppDevice(app)
            .call(SET_FULLSCREEN, json!({ "on": on }))
            .await?;
        Ok(reply.fullscreen)
    }
}

#[cfg(target_os = "android")]
pub use plugin::{connect, init, open_app, open_settings, set_viewer_fullscreen, status};

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use serde_json::json;
    use tailpilot_core::tailscale::TailscalePhase;

    use super::*;

    const NO_WAIT: Duration = Duration::ZERO;
    const ATTEMPTS: u32 = 5;

    fn report(installed: bool, vpn_active: bool, looks_like_tailscale: bool) -> VpnReport {
        VpnReport {
            facts: AndroidVpnFacts {
                installed,
                vpn_active,
                vpn_looks_like_tailscale: looks_like_tailscale,
            },
            version_name: installed.then(|| "1.106.3".to_string()),
        }
    }

    const fn vpn_off() -> (bool, bool, bool) {
        (true, false, false)
    }

    /// 정해 둔 답을 차례로 돌려주고(마지막 답은 되풀이한다), 불린 일을 적어 두는 가짜 기기.
    struct FakeDevice {
        reports: Mutex<VecDeque<Result<VpnReport, String>>>,
        connect: Result<ConnectRoute, String>,
        open: Result<Opened, String>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl FakeDevice {
        fn new(reports: Vec<Result<VpnReport, String>>) -> Self {
            Self {
                reports: Mutex::new(reports.into()),
                connect: Ok(ConnectRoute::Activity),
                open: Ok(Opened::App),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn count(&self, call: &str) -> usize {
            let calls = self.calls.lock().expect("기록");
            calls.iter().filter(|&&made| made == call).count()
        }

        fn note(&self, call: &'static str) {
            self.calls.lock().expect("기록").push(call);
        }
    }

    impl Device for FakeDevice {
        async fn vpn_report(&self) -> Result<VpnReport, String> {
            self.note("report");
            let mut reports = self.reports.lock().expect("답");
            if reports.len() > 1 {
                reports.pop_front().expect("답")
            } else {
                reports.front().cloned().expect("답이 하나는 있어야 한다")
            }
        }

        async fn request_connect(&self) -> Result<ConnectRoute, String> {
            self.note("connect");
            self.connect.clone()
        }

        async fn open_tailscale(&self) -> Result<Opened, String> {
            self.note("open");
            self.open.clone()
        }
    }

    fn device(reports: &[(bool, bool, bool)]) -> FakeDevice {
        let reports = reports.iter().map(|&(i, v, t)| Ok(report(i, v, t)));
        FakeDevice::new(reports.collect())
    }

    #[test]
    fn plugin_replies_parse_from_the_agreed_json() {
        let full: VpnReport = serde_json::from_value(json!({
            "installed": true, "versionName": "1.106.3", "vpnActive": true, "vpnLooksLikeTailscale": false
        }))
        .expect("상태");
        assert_eq!(full, report(true, true, false));
        let absent: VpnReport = serde_json::from_value(json!({
            "installed": false, "versionName": null, "vpnActive": false, "vpnLooksLikeTailscale": false
        }))
        .expect("설치 안 됨");
        assert_eq!(absent, report(false, false, false));

        let via = |name: &str| serde_json::from_value::<ConnectReply>(json!({ "via": name }));
        assert_eq!(via("activity").expect("via").via, ConnectRoute::Activity);
        assert_eq!(via("broadcast").expect("via").via, ConnectRoute::Broadcast);
        assert_eq!(
            via("notInstalled").expect("via").via,
            ConnectRoute::NotInstalled
        );
        assert!(via("other").is_err());

        let opened = |name: &str| serde_json::from_value::<OpenReply>(json!({ "opened": name }));
        assert_eq!(opened("app").expect("opened").opened, Opened::App);
        assert_eq!(opened("store").expect("opened").opened, Opened::Store);
        assert_eq!(opened("web").expect("opened").opened, Opened::Web);

        let fullscreen =
            |value: bool| serde_json::from_value::<FullscreenReply>(json!({ "fullscreen": value }));
        assert!(fullscreen(true).expect("fullscreen").fullscreen);
        assert!(!fullscreen(false).expect("fullscreen").fullscreen);
        assert!(serde_json::from_value::<FullscreenReply>(json!({})).is_err());
    }

    #[test]
    fn only_the_android_settings_screens_go_to_the_plugin_by_their_spec_names() {
        assert!(opens(SettingsTarget::AppDetails) && opens(SettingsTarget::Vpn));
        assert!(!opens(SettingsTarget::LocalNetwork) && !opens(SettingsTarget::FirewallApps));
        assert!(!opens(SettingsTarget::FilesAndFolders) && !opens(SettingsTarget::Paste));
        // Kotlin 쪽이 이 글자로 화면을 고른다.
        assert_eq!(json!(SettingsTarget::AppDetails), json!("appDetails"));
        assert_eq!(json!(SettingsTarget::Vpn), json!("vpn"));
    }

    #[tokio::test]
    async fn status_carries_the_vpn_facts_in_the_unknown_phase() {
        let status = read_status(&device(&[vpn_off()])).await;

        assert_eq!(status.phase, TailscalePhase::Unknown);
        assert!(status.installed && status.can_connect && status.can_open_app);
        assert!(!status.can_switch && status.accounts.is_empty());
        assert_eq!(status.vpn_active, Some(false));
        assert_eq!(status.vpn_looks_like_tailscale, Some(false));
        assert_eq!(
            status.download_url,
            "https://play.google.com/store/apps/details?id=com.tailscale.ipn"
        );
    }

    #[tokio::test]
    async fn status_is_blank_when_the_plugin_cannot_answer() {
        let silent = FakeDevice::new(vec![Err("권한 없음".into())]);

        let status = read_status(&silent).await;

        assert_eq!(status, TailscaleStatus::unknown(Platform::Android));
        assert!(!status.can_connect && !status.can_open_app);
    }

    #[tokio::test]
    async fn connect_returns_as_soon_as_the_tailscale_vpn_appears() {
        let other_vpn = (true, true, false);
        let device = device(&[vpn_off(), vpn_off(), other_vpn, (true, true, true)]);

        let status = connect_and_wait(&device, ATTEMPTS, NO_WAIT).await;

        assert!(is_connected(&status) && !status.can_connect);
        assert_eq!(device.count("connect"), 1);
        // 요청 전에 한 번, 그 뒤로 켜질 때까지 세 번 읽는다.
        assert_eq!(device.count("report"), 4);
    }

    #[tokio::test]
    async fn connect_gives_up_after_the_last_attempt_and_stays_connectable() {
        let device = device(&[vpn_off()]);

        let status = connect_and_wait(&device, ATTEMPTS, NO_WAIT).await;

        assert!(!is_connected(&status) && status.can_connect && status.can_open_app);
        assert_eq!(device.count("connect"), 1);
        assert_eq!(device.count("report"), 1 + ATTEMPTS as usize);
    }

    #[tokio::test]
    async fn connect_sends_nothing_when_there_is_nothing_to_connect() {
        let not_installed = (false, false, false);
        let already_on = (true, true, true);
        for facts in [not_installed, already_on] {
            let device = device(&[facts]);

            let status = connect_and_wait(&device, ATTEMPTS, NO_WAIT).await;

            assert!(!status.can_connect, "{facts:?}");
            assert_eq!(device.count("connect"), 0, "{facts:?}");
            assert_eq!(device.count("report"), 1, "{facts:?}");
        }
        let silent = FakeDevice::new(vec![Err("답 없음".into())]);
        connect_and_wait(&silent, ATTEMPTS, NO_WAIT).await;
        assert_eq!(silent.count("connect"), 0);
    }

    #[tokio::test]
    async fn connect_does_not_wait_when_the_request_could_not_be_sent() {
        let failing = FakeDevice {
            connect: Err("보낼 수 없음".into()),
            ..device(&[vpn_off()])
        };

        let status = connect_and_wait(&failing, ATTEMPTS, NO_WAIT).await;

        assert_eq!(status.detail.as_deref(), Some("보낼 수 없음"));
        assert!(status.can_connect && status.can_open_app);
        assert_eq!(failing.count("report"), 1);
    }

    #[tokio::test]
    async fn connect_rereads_once_when_tailscale_was_removed_meanwhile() {
        let removed = FakeDevice {
            connect: Ok(ConnectRoute::NotInstalled),
            ..device(&[vpn_off(), (false, false, false)])
        };

        let status = connect_and_wait(&removed, ATTEMPTS, NO_WAIT).await;

        assert!(!status.installed && !status.can_connect && !status.can_open_app);
        assert_eq!(removed.count("report"), 2);
    }

    #[tokio::test]
    async fn opening_tailscale_reports_a_failure_as_open_failed() {
        let store = FakeDevice {
            open: Ok(Opened::Store),
            ..device(&[vpn_off()])
        };
        let broken = FakeDevice {
            open: Err("열 수 없음".into()),
            ..device(&[vpn_off()])
        };

        assert_eq!(open_tailscale(&store).await, Ok(()));
        assert_eq!(
            open_tailscale(&broken).await,
            Err(TailscaleControlError::OpenFailed("열 수 없음".into()))
        );
        assert_eq!(store.count("open") + broken.count("open"), 2);
    }
}
