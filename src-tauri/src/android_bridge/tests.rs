//! `android_bridge` 의 테스트: 플러그인과 주고받는 JSON 의 모양, 연결 요청의 흐름, 작은 창에 쓰는 상태.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::json;
use tailpilot_core::tailscale::TailscalePhase;

use super::*;
use crate::viewer_registry::ViewerPhase;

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
fn picture_in_picture_state_goes_to_the_plugin_as_the_agreed_json() {
    let state = PipState {
        host_shown: true,
        enabled: false,
        width: 2560,
        height: 1440,
    };
    assert_eq!(
        json!(state),
        json!({ "hostShown": true, "enabled": false, "width": 2560, "height": 1440 })
    );
}

#[test]
fn picture_in_picture_state_carries_the_stream_size_while_the_host_document_is_shown() {
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    let streaming = ViewerState {
        width: Some(2560),
        height: Some(1440),
        ..ViewerState::new(DESK, ViewerPhase::Connected, None)
    };

    assert_eq!(
        PipState::of(true, true, Some(&streaming)),
        PipState {
            host_shown: true,
            enabled: true,
            width: 2560,
            height: 1440,
        }
    );
    // 설정이 꺼져 있어도 상태는 그대로 알린다. 남길지는 Android 쪽이 정한다.
    assert!(!PipState::of(true, false, Some(&streaming)).enabled);
    // 호스트의 문서가 떠 있지 않으면 앞선 연결의 크기를 싣지 않는다.
    let gone = PipState::of(false, true, Some(&streaming));
    assert_eq!((gone.host_shown, gone.width, gone.height), (false, 0, 0));
}

#[test]
fn picture_in_picture_state_has_no_size_until_the_stream_reports_both_sides() {
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    let connecting = ViewerState::new(DESK, ViewerPhase::Connecting, None);
    let half = ViewerState {
        width: Some(2560),
        ..connecting.clone()
    };
    for viewer in [None, Some(&connecting), Some(&half)] {
        let state = PipState::of(true, true, viewer);
        assert_eq!((state.width, state.height), (0, 0), "{viewer:?}");
        assert!(state.host_shown && state.enabled);
    }
}

#[test]
fn screen_events_parse_from_the_agreed_json() {
    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    assert_eq!(
        parse_screen_event(&json!({ "type": "connect", "deviceId": DESK }).to_string()),
        Some(ScreenEvent::Connect {
            device_id: DESK.to_string()
        })
    );
    assert_eq!(
        parse_screen_event(r#"{"type":"pipClosed"}"#),
        Some(ScreenEvent::PipClosed)
    );
}

#[test]
fn screen_events_this_build_does_not_know_are_dropped() {
    for payload in [
        r#"{"type":"connect"}"#,
        r#"{"type":"connect","deviceId":7}"#,
        r#"{"type":"connect","device_id":"https://desk.tail1234.ts.net:7443"}"#,
        r#"{"type":"reboot"}"#,
        r#"{"deviceId":"https://desk.tail1234.ts.net:7443"}"#,
        r#""pipClosed""#,
        "null",
        "",
        "not json",
    ] {
        assert_eq!(parse_screen_event(payload), None, "{payload}");
    }
}

#[test]
fn shortcut_reply_carries_the_number_of_published_shortcuts() {
    let reply: ShortcutsReply = serde_json::from_value(json!({ "published": 3 })).expect("답");
    assert_eq!(reply.published, 3);
    assert!(serde_json::from_value::<ShortcutsReply>(json!({})).is_err());
    assert!(serde_json::from_value::<ShortcutsReply>(json!({ "published": -1 })).is_err());
}

#[test]
fn widget_pin_replies_say_whether_the_home_screen_takes_the_request() {
    let support =
        |value: bool| serde_json::from_value::<PinSupportReply>(json!({ "supported": value }));
    assert!(support(true).expect("답").supported);
    assert!(!support(false).expect("답").supported);
    assert!(serde_json::from_value::<PinSupportReply>(json!({})).is_err());

    let request =
        |value: bool| serde_json::from_value::<PinRequestReply>(json!({ "requested": value }));
    assert!(request(true).expect("답").requested);
    assert!(!request(false).expect("답").requested);
    assert!(serde_json::from_value::<PinRequestReply>(json!({ "supported": true })).is_err());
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
