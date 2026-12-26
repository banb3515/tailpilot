//! `android_bridge` 의 테스트: 플러그인과 주고받는 JSON 의 모양, 연결 요청의 흐름, 작은 창에 쓰는 상태,
//! 가림 화면에 보내는 상태.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::Mutex;
use std::task::Poll;

use serde_json::json;
use tailpilot_core::tailscale::TailscalePhase;
use tokio::sync::Notify;

use super::*;
use crate::viewer_registry::ViewerPhase;

const NO_WAIT: Duration = Duration::ZERO;
const ATTEMPTS: u32 = 5;
/// 서로 얽힌 요청들이 끝나기를 기다리는 시간. 평소에는 곧바로 끝난다.
const LONG_WAIT: Duration = Duration::from_secs(5);
/// 가림 화면에 보일 장치 이름.
const DEVICE_NAME: &str = "책상 Mac";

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

/// 가림 화면에 보낸 요청 하나: 올리는가, 실린 이름.
type CoverCall = (bool, Option<String>);

/// 정해 둔 답을 차례로 돌려주고(마지막 답은 되풀이한다), 불린 일을 적어 두는 가짜 기기.
struct FakeDevice {
    reports: Mutex<VecDeque<Result<VpnReport, String>>>,
    connect: Result<ConnectRoute, String>,
    open: Result<Opened, String>,
    calls: Mutex<Vec<&'static str>>,
    /// 가림 화면에 보낸 요청들. 화면에 닿은 순서다.
    covers: Mutex<Vec<CoverCall>>,
    /// 올리는 요청과 내리는 요청에 돌려줄 답.
    raise_reply: Result<(), String>,
    lower_reply: Result<(), String>,
    /// 있으면 그 요청은 화면에 닿은 뒤 풀어 줄 때까지 답하지 않는다.
    raise_held: Option<Notify>,
    lower_held: Option<Notify>,
}

impl FakeDevice {
    fn new(reports: Vec<Result<VpnReport, String>>) -> Self {
        Self {
            reports: Mutex::new(reports.into()),
            connect: Ok(ConnectRoute::Activity),
            open: Ok(Opened::App),
            calls: Mutex::new(Vec::new()),
            covers: Mutex::new(Vec::new()),
            raise_reply: Ok(()),
            lower_reply: Ok(()),
            raise_held: None,
            lower_held: None,
        }
    }

    /// 가림 화면만 다루는 가짜 기기.
    fn screen() -> Self {
        Self::new(Vec::new())
    }

    fn covers(&self) -> Vec<CoverCall> {
        self.covers.lock().expect("기록").clone()
    }

    /// 붙잡아 둔 요청에 답한다.
    fn answer(held: &Option<Notify>) {
        held.as_ref().expect("붙잡아 둔 요청").notify_one();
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

    /// 진짜 플러그인 호출처럼, 처음 돌 때 요청이 화면에 닿고 그 뒤로는 답만 기다린다.
    async fn set_open_cover(&self, shown: bool, name: Option<&str>) -> Result<(), String> {
        let call = (shown, name.map(str::to_string));
        self.covers.lock().expect("기록").push(call);
        let (held, reply) = if shown {
            (&self.raise_held, &self.raise_reply)
        } else {
            (&self.lower_held, &self.lower_reply)
        };
        if let Some(held) = held {
            held.notified().await;
        }
        reply.clone()
    }
}

/// 기록이 가림 화면에 바라는 상태를 흉내 낸다. 테스트가 중간에 바꾼다.
struct Wish(Mutex<OpenCover>);

impl Wish {
    fn new(turn: u64, shown: bool) -> Self {
        Self(Mutex::new(Self::cover(turn, shown)))
    }

    fn cover(turn: u64, shown: bool) -> OpenCover {
        OpenCover {
            turn,
            shown,
            name: Some(DEVICE_NAME.to_string()),
        }
    }

    fn set(&self, turn: u64, shown: bool) {
        *self.0.lock().expect("바라는 상태") = Self::cover(turn, shown);
    }

    fn read(&self) -> OpenCover {
        self.0.lock().expect("바라는 상태").clone()
    }
}

fn raised() -> CoverCall {
    (true, Some(DEVICE_NAME.to_string()))
}

fn lowered() -> CoverCall {
    (false, None)
}

/// 한 번만 돌려 본다. 그 사이에 끝났으면 그 값이 온다.
async fn poll_once<F: Future + Unpin>(work: &mut F) -> Poll<F::Output> {
    poll_fn(|cx| Poll::Ready(Pin::new(&mut *work).poll(cx))).await
}

/// 얽힌 요청들이 끝나기를 기다린다. 기다리면 안 되는 것을 기다리는 잘못이 있으면 멈춰 서지 않고 실패한다.
async fn settled<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(LONG_WAIT, work)
        .await
        .expect("요청이 제때 끝나야 한다")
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
fn giving_up_on_the_open_cover_arrives_as_a_screen_event_of_its_own() {
    // 가림 화면에서 뒤로 가기나 「취소」를 눌렀을 때, 그리고 가림 화면이 너무 오래 올라와 있을 때 온다.
    assert_eq!(
        parse_screen_event(r#"{"type":"openCancelled"}"#),
        Some(ScreenEvent::OpenCancelled)
    );
    // 더 실린 것이 있어도 같은 알림이다.
    assert_eq!(
        parse_screen_event(&json!({ "type": "openCancelled", "serial": 3 }).to_string()),
        Some(ScreenEvent::OpenCancelled)
    );
    // 이름의 대소문자가 다르면 모르는 알림이다.
    assert_eq!(parse_screen_event(r#"{"type":"OpenCancelled"}"#), None);
    assert_eq!(parse_screen_event(r#"{"type":"open_cancelled"}"#), None);
}

#[test]
fn open_cover_goes_to_the_plugin_as_the_agreed_json() {
    assert_eq!(
        open_cover_args(true, Some("책상 Mac")),
        json!({ "shown": true, "name": "책상 Mac" })
    );
    // 이름을 모르면 비워 보낸다. 화면 쪽은 그때 글 없이 가린다.
    assert_eq!(
        open_cover_args(true, None),
        json!({ "shown": true, "name": null })
    );
    // 내릴 때는 이름을 싣지 않는다. 마지막으로 연 장치의 이름을 알고 있어도 그렇다.
    assert_eq!(
        open_cover_args(false, Some("책상 Mac")),
        json!({ "shown": false, "name": null })
    );
}

#[test]
fn open_cover_state_is_sent_once_and_again_only_after_a_send_that_failed() {
    let cover = OpenCover {
        turn: 4,
        shown: true,
        name: Some("책상".into()),
    };

    // 보낸 적이 없거나 마지막에 보내지 못했으면 보낸다.
    assert!(cover.is_unsent(None));
    // 앞선 상태를 보낸 뒤로 바뀌었다.
    assert!(cover.is_unsent(Some(3)));
    // 이미 보낸 상태다. 다시 보내면 화면 쪽이 새 열기로 보고 올린 때부터 재는 시간을 다시 잰다.
    assert!(!cover.is_unsent(Some(4)));
}

#[test]
fn failed_open_notice_carries_the_name_of_the_device_that_was_not_reached() {
    assert_eq!(open_failed_args("책상 Mac"), json!({ "name": "책상 Mac" }));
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

#[tokio::test]
async fn cover_is_brought_to_the_wanted_state_once() {
    let device = FakeDevice::screen();
    let sync = CoverSync::default();
    let wish = Wish::new(1, true);

    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));
    // 같은 상태를 다시 맞추라고 해도 보내지 않는다. 화면 쪽은 올리라는 요청을 새 열기로 본다.
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));
    assert_eq!(device.covers(), [raised()]);

    wish.set(2, false);
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));

    assert_eq!(device.covers(), [raised(), lowered()]);
}

#[tokio::test]
async fn request_waiting_for_its_turn_sends_the_state_wanted_when_the_turn_comes() {
    let device = FakeDevice {
        raise_held: Some(Notify::new()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, true);
    // 열기가 가림 화면을 올리는 중이다.
    let mut raising = pin!(sync_cover(&device, &sync, || wish.read()));
    assert!(poll_once(&mut raising).await.is_pending());
    // 그 답을 기다리는 사이에 다른 쪽이 맞추려고 줄을 섰고, 그 뒤에 기록이 내려 두라고 바뀌었다.
    let mut queued = pin!(sync_cover(&device, &sync, || wish.read()));
    assert!(poll_once(&mut queued).await.is_pending());
    wish.set(2, false);

    FakeDevice::answer(&device.raise_held);
    assert_eq!(settled(raising).await, Ok(()));
    assert_eq!(settled(queued).await, Ok(()));

    // 줄을 설 때가 아니라 차례가 왔을 때의 상태를 보낸다. 옛 상태를 들고 있으면 「이미 보냈다」고 넘어가서
    // 내리라는 것이 화면에 닿지 않는다.
    assert_eq!(device.covers(), [raised(), lowered()]);
}

#[tokio::test]
async fn request_that_runs_after_the_state_changed_back_sends_nothing_stale() {
    let device = FakeDevice::screen();
    let sync = CoverSync::default();
    let wish = Wish::new(1, true);
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));
    // 목록 화면이 다 떠서 내려 두라고 했는데, 그것을 전하는 일이 돌기 전에 새 열기가 다시 올려 두라고 했다.
    wish.set(2, false);
    let late = sync_cover(&device, &sync, || wish.read());
    wish.set(3, true);

    assert_eq!(late.await, Ok(()));
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));

    // 늦게 돈 쪽이 옛 상태(내린다)를 보내 새 열기의 가림 화면을 내리면 안 된다. 올리는 요청만 한 번 더 간다.
    assert_eq!(device.covers(), [raised(), raised()]);
}

#[tokio::test]
async fn lower_still_on_its_way_down_does_not_hold_back_the_next_raise() {
    let device = FakeDevice {
        lower_held: Some(Notify::new()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, false);
    let mut lowering = pin!(sync_cover(&device, &sync, || wish.read()));
    // 내리는 요청이 화면에 닿았다. 가림 화면이 실제로 사라질 때까지 답은 오지 않는다.
    assert!(poll_once(&mut lowering).await.is_pending());
    assert_eq!(device.covers(), [lowered()]);

    // 그 사이에 다음 열기가 시작됐다. 가림 화면이 다 내려가기를 기다리지 않고 올린다.
    wish.set(2, true);
    let raise = settled(sync_cover(&device, &sync, || wish.read())).await;

    assert_eq!(raise, Ok(()));
    assert_eq!(device.covers(), [lowered(), raised()]);
    FakeDevice::answer(&device.lower_held);
    assert_eq!(settled(lowering).await, Ok(()));
    // 내리는 요청의 답이 늦게 왔다고 올린 것을 다시 보내지 않는다.
    assert_eq!(sync_cover(&device, &sync, || wish.read()).await, Ok(()));
    assert_eq!(device.covers(), [lowered(), raised()]);
}

#[tokio::test]
async fn raise_keeps_its_turn_until_the_cover_is_on_the_screen() {
    let device = FakeDevice {
        raise_held: Some(Notify::new()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, true);
    let mut first = pin!(sync_cover(&device, &sync, || wish.read()));
    assert!(poll_once(&mut first).await.is_pending());
    // 같은 상태를 맞추려는 쪽이 하나 더 있다(WebView 를 호스트로 보내려는 열기).
    let mut second = pin!(sync_cover(&device, &sync, || wish.read()));

    // 가림 화면이 붙었다는 답이 오기 전에는 지나가지 못한다. 지나가면 가려지기 전에 호스트로 간다.
    assert!(poll_once(&mut second).await.is_pending());
    assert_eq!(device.covers(), [raised()]);

    FakeDevice::answer(&device.raise_held);
    assert_eq!(settled(first).await, Ok(()));
    assert_eq!(settled(second).await, Ok(()));
    assert_eq!(device.covers(), [raised()], "두 번 올리지 않는다");
}

#[tokio::test]
async fn cover_that_could_not_be_raised_is_reported_and_tried_again_next_time() {
    let device = FakeDevice {
        raise_reply: Err("화면을 찾을 수 없습니다".into()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, true);

    let refused = sync_cover(&device, &sync, || wish.read()).await;

    // 부른 쪽이 알아야 한다. 가리지 못했으면 호스트로 보내지 않는다.
    assert_eq!(refused, Err("화면을 찾을 수 없습니다".to_string()));
    // 보낸 것으로 치지 않는다. 같은 상태여도 다음에 다시 보낸다.
    assert!(sync_cover(&device, &sync, || wish.read()).await.is_err());
    assert_eq!(device.covers(), [raised(), raised()]);
}

#[tokio::test]
async fn lower_that_failed_is_sent_again_unless_a_newer_state_went_out_meanwhile() {
    let failing = FakeDevice {
        lower_reply: Err("가림 화면을 바꾸지 못했습니다".into()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, false);

    assert!(sync_cover(&failing, &sync, || wish.read()).await.is_err());
    assert!(sync_cover(&failing, &sync, || wish.read()).await.is_err());
    // 내리지 못한 채로 두면 가림 화면 밑에 갇힌다. 맞출 때마다 다시 보낸다.
    assert_eq!(failing.covers(), [lowered(), lowered()]);

    // 내리는 요청의 답을 기다리는 사이에 새 열기가 올렸고, 그 뒤에 내리지 못했다는 답이 왔다.
    let slow = FakeDevice {
        lower_held: Some(Notify::new()),
        lower_reply: Err("가림 화면을 바꾸지 못했습니다".into()),
        ..FakeDevice::screen()
    };
    let sync = CoverSync::default();
    let wish = Wish::new(1, false);
    let mut lowering = pin!(sync_cover(&slow, &sync, || wish.read()));
    assert!(poll_once(&mut lowering).await.is_pending());
    wish.set(2, true);
    let raise = settled(sync_cover(&slow, &sync, || wish.read())).await;
    assert_eq!(raise, Ok(()));
    FakeDevice::answer(&slow.lower_held);
    assert!(settled(lowering).await.is_err());

    // 올린 것은 화면에 닿았다. 앞선 요청이 실패했다고 다시 보내지 않는다.
    assert_eq!(sync_cover(&slow, &sync, || wish.read()).await, Ok(()));
    assert_eq!(slow.covers(), [lowered(), raised()]);
}
