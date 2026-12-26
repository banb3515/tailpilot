//! Android 쪽 다리 (`docs/ARCHITECTURE.md` 7절·10절·12절의 Android 부분).
//!
//! Kotlin 플러그인(`gen/android/app/src/main/java/app/tailpilot/TailscalePlugin.kt`)을 불러 Tailscale 앱과
//! OS 설정 화면을 다루고, Viewer 의 전체 화면에 맞춰 시스템 막대를 숨긴다. 원격 화면을 작은 창(PIP)으로
//! 남기는 데 쓰는 상태(8절)와 앱 바로 가기·홈 화면 위젯의 목록(15절)도 여기를 거쳐 Android 쪽으로 간다.
//! 연결하는 동안 `main` 을 가리는 화면(6절의 「Android 의 가림 화면」)도 여기서 올리고 내린다([`OpenCover`]).
//! 거꾸로 화면에서 생긴 일(바로 가기·위젯의 연결 요청, 작은 창 닫힘, 가림 화면에서 그만두기)은 플러그인에
//! 넘겨 둔 통로로 온다([`ScreenEvent`]).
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

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tailpilot_core::Platform;
use tailpilot_core::setup::SettingsTarget;
use tailpilot_core::tailscale::{
    AndroidVpnFacts, TailscaleControlError, TailscaleStatus, android_status,
};

use crate::viewer_registry::ViewerState;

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

/// 플러그인의 `setShortcuts` 답: 런처에 올린 앱 바로 가기의 수.
#[derive(Debug, Deserialize)]
struct ShortcutsReply {
    published: u32,
}

/// 플러그인의 `widgetPinSupport` 답: 홈 화면이 앱의 요청으로 위젯을 놓아 주는가.
#[derive(Debug, Deserialize)]
struct PinSupportReply {
    supported: bool,
}

/// 플러그인의 `requestPinWidget` 답: 홈 화면이 요청을 받았는가. 받았으면 홈 화면이 확인 창을 띄운다.
#[derive(Debug, Deserialize)]
struct PinRequestReply {
    requested: bool,
}

/// 원격 화면을 작은 창(PIP)으로 남길지 Android 쪽이 정하는 데 쓰는 지금 상태. 플러그인의
/// `setPictureInPicture` 인자다. 남길지를 정하는 규칙은 Kotlin 쪽(`PipPolicy`)에 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PipState {
    /// `main` WebView 에 호스트의 문서가 떠 있는가(그 문서의 shim 이 보고했다).
    pub host_shown: bool,
    /// 설정(12절 `pictureInPicture`)이 켜져 있는가.
    pub enabled: bool,
    /// 원격 화면의 크기. 작은 창의 모양을 여기에 맞춘다. 모르면 둘 다 0 이다.
    pub width: u32,
    pub height: u32,
}

impl PipState {
    /// `viewer` 는 `main` WebView 가 맡은 장치의 상태다. 호스트의 문서가 떠 있지 않으면 크기를 싣지 않는다.
    pub fn of(host_shown: bool, enabled: bool, viewer: Option<&ViewerState>) -> Self {
        let size = viewer
            .filter(|_| host_shown)
            .and_then(|viewer| viewer.width.zip(viewer.height));
        let (width, height) = size.unwrap_or_default();
        Self {
            host_shown,
            enabled,
            width,
            height,
        }
    }
}

/// 연결하는 동안 `main` WebView 를 가리는 화면을 어떻게 해 두어야 하는가(6절의 「Android 의 가림 화면」).
/// 언제 올리고 내릴지는 Viewer 의 기록(`viewer_registry/open_watch.rs`)이 정하고, 여기서는 그 상태를 화면에
/// 그대로 맞춘다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCover {
    /// 이 상태의 번호. 화면이 할 일이 생길 때마다(올린다, 내린다) 는다.
    pub turn: u64,
    /// 올려 두는가.
    pub shown: bool,
    /// 가림 화면에 보일 장치 이름.
    pub name: Option<String>,
}

impl OpenCover {
    /// 화면에 보내야 하는 상태인가. `sent` 는 마지막으로 보낸 상태의 번호이고, 보낸 적이 없거나 마지막에
    /// 보내지 못했으면 `None` 이다.
    ///
    /// 이미 보낸 상태는 다시 보내지 않는다. 올리라는 요청을 또 받으면 화면 쪽은 새 열기로 보고, 올린 때부터 재는
    /// 시간을 처음부터 다시 잰다.
    fn is_unsent(&self, sent: Option<u64>) -> bool {
        sent != Some(self.turn)
    }
}

/// 플러그인의 `setOpenCover` 인자: `{ shown, name }`. 내릴 때는 이름을 싣지 않는다.
fn open_cover_args(shown: bool, name: Option<&str>) -> Value {
    json!({ "shown": shown, "name": name.filter(|_| shown) })
}

/// 플러그인의 `notifyOpenFailed` 인자: `{ name }`. 닿지 못한 장치의 이름이다.
fn open_failed_args(name: &str) -> Value {
    json!({ "name": name })
}

/// 화면(액티비티)에서 생겨 이쪽으로 온 일. 플러그인이 `setEventHandler` 로 받은 통로에 JSON 으로 보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ScreenEvent {
    /// 앱 바로 가기나 홈 화면 위젯으로 온 연결 요청. 장치 id 는 다른 앱도 보낼 수 있는 인텐트에 실려 온,
    /// 믿지 않는 입력이다.
    #[serde(rename_all = "camelCase")]
    Connect { device_id: String },
    /// 원격 화면을 담은 작은 창(PIP)을 사용자가 치웠다.
    PipClosed,
    /// 연결하는 동안의 가림 화면에서 사용자가 그만뒀다(뒤로 가기, 「취소」). 가림 화면이 너무 오래 올라와
    /// 있으면 화면이 스스로 보내기도 한다. 한 열기에 두 번 올 수 있고, 호스트의 문서가 이미 뜬 뒤나 `main` 이
    /// 목록 화면일 때도 올 수 있다.
    OpenCancelled,
}

/// 통로로 온 글을 읽는다. 이 빌드가 모르는 모양이면 `None` 이고, 부르는 쪽은 버린다.
fn parse_screen_event(payload: &str) -> Option<ScreenEvent> {
    serde_json::from_str(payload).ok()
}

/// Kotlin 플러그인이 해 주는 일. 테스트에서는 가짜로 바꾼다.
trait Device: Sync {
    fn vpn_report(&self) -> impl Future<Output = Result<VpnReport, String>> + Send;
    fn request_connect(&self) -> impl Future<Output = Result<ConnectRoute, String>> + Send;
    fn open_tailscale(&self) -> impl Future<Output = Result<Opened, String>> + Send;

    /// 가림 화면을 올리거나(`shown`) 내린다. `name` 은 가림 화면에 보일 장치 이름이다.
    ///
    /// 올리는 요청의 답은 가림 화면이 화면에 붙은 뒤에, 내리는 요청의 답은 밑의 페이지가 그려져 가림 화면이
    /// 실제로 사라진 뒤에(길면 1초) 온다. 화면이 없으면 거절이 온다.
    fn set_open_cover(
        &self,
        shown: bool,
        name: Option<&str>,
    ) -> impl Future<Output = Result<(), String>> + Send;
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

/// 가림 화면을 Android 쪽과 맞춰 두는 기록.
#[derive(Default)]
struct CoverSync {
    /// 마지막으로 보낸 상태의 번호. 보낸 적이 없거나 마지막에 보내지 못했으면 `None` 이다.
    /// 보내는 일은 이 잠금을 쥔 채로 하나씩 시작한다([`sync_cover`]).
    sent: tokio::sync::Mutex<Option<u64>>,
}

/// 가림 화면에 바라는 지금 상태를 읽어, 마지막으로 보낸 것과 다르면 Android 쪽에 맞춘다.
///
/// `read` 는 잠금을 쥔 뒤에 부른다. 그래서 여러 곳에서 잇달아 불러도 요청이 화면에 닿는 순서가 상태가 바뀐
/// 순서와 같다. 늦게 돈 쪽이 옛 상태를 보내, 새 열기의 가림 화면을 내려 버리는 일이 없다.
///
/// 올리는 요청은 답을 받을 때까지 차례를 쥔다. 뒤따라 부른 쪽이 가림 화면이 붙기 전에 지나가 WebView 를
/// 호스트로 보내지 못한다. 내리는 요청은 보내 놓기만 하고 차례를 넘긴다([`send_lower`]).
async fn sync_cover(
    device: &impl Device,
    sync: &CoverSync,
    read: impl Fn() -> OpenCover,
) -> Result<(), String> {
    let mut sent = sync.sent.lock().await;
    let wanted = read();
    if !wanted.is_unsent(*sent) {
        return Ok(());
    }
    if !wanted.shown {
        return send_lower(device, sync, sent, wanted.turn).await;
    }
    let raised = device.set_open_cover(true, wanted.name.as_deref()).await;
    *sent = raised.is_ok().then_some(wanted.turn);
    raised
}

/// `turn` 번 상태(내려 둔다)를 보낸다. 요청이 화면에 닿으면 차례(`sent`)를 놓고, 답은 그 뒤에 기다린다.
///
/// 내리는 요청의 답은 가림 화면이 실제로 사라진 뒤에 온다. 그동안 차례를 쥐고 있으면, 그 사이에 시작한 열기가
/// 가림 화면을 올리지 못하고 기다린다. 화면 쪽은 내려가는 중에 온 올리기를 받아 그대로 가려 둔다.
async fn send_lower(
    device: &impl Device,
    sync: &CoverSync,
    mut sent: tokio::sync::MutexGuard<'_, Option<u64>>,
    turn: u64,
) -> Result<(), String> {
    let mut lowering = pin!(device.set_open_cover(false, None));
    // 한 번만 돌린다. 플러그인 호출은 처음 돌 때 요청을 화면(UI) 스레드에 맡기고, 그 뒤로는 답만 기다린다.
    let first = poll_fn(|cx| Poll::Ready(lowering.as_mut().poll(cx))).await;
    *sent = Some(turn);
    drop(sent);
    let lowered = match first {
        Poll::Ready(lowered) => lowered,
        Poll::Pending => lowering.await,
    };
    if lowered.is_err() {
        // 보내지 못했다. 그 뒤로 보낸 것이 없으면 보낸 적 없는 것으로 적어, 다음에 같은 상태여도 다시 보내게 한다.
        let mut sent = sync.sent.lock().await;
        if *sent == Some(turn) {
            *sent = None;
        }
    }
    lowered
}

/// Android 에서 여는 설정 화면인가. 나머지는 다른 OS 의 화면이다.
pub fn opens(target: SettingsTarget) -> bool {
    matches!(target, SettingsTarget::AppDetails | SettingsTarget::Vpn)
}

/// 실제 기기에서 Kotlin 플러그인을 부르는 쪽.
#[cfg(target_os = "android")]
mod plugin {
    use std::sync::atomic::{AtomicBool, Ordering};

    use serde::de::DeserializeOwned;
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    use super::*;
    use crate::error::CommandResult;
    use crate::state::AppState;
    use crate::viewer::{self, MAIN_LABEL};
    use crate::{android_shortcuts, android_widget};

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
    const SET_PICTURE_IN_PICTURE: &str = "setPictureInPicture";
    const SET_OPEN_COVER: &str = "setOpenCover";
    const NOTIFY_OPEN_FAILED: &str = "notifyOpenFailed";
    const SET_SHORTCUTS: &str = "setShortcuts";
    const SET_WIDGET_ENTRIES: &str = "setWidgetEntries";
    const WIDGET_PIN_SUPPORT: &str = "widgetPinSupport";
    const REQUEST_PIN_WIDGET: &str = "requestPinWidget";
    const SET_EVENT_HANDLER: &str = "setEventHandler";

    /// 연결을 요청한 뒤 VPN 이 켜졌는지 다시 보는 간격과 횟수. 합쳐서 15초까지 기다린다.
    const CONNECT_POLL_INTERVAL: Duration = Duration::from_millis(500);
    const CONNECT_POLL_ATTEMPTS: u32 = 30;

    /// 등록된 Kotlin 플러그인을 부르는 손잡이. 앱 상태로 들고 있다.
    struct Bridge(PluginHandle<Wry>);

    /// 작은 창(PIP)에 쓰는 상태를 Android 쪽과 맞춰 두는 기록.
    #[derive(Default)]
    struct PipSync {
        /// `main` WebView 에 호스트의 문서가 떠 있는가.
        host_shown: AtomicBool,
        /// 마지막으로 알린 상태. 알리는 일은 이 잠금을 쥔 채로 하나씩 한다. 그래야 나중에 읽은 상태가
        /// 먼저 읽은 상태보다 먼저 닿는 일이 없다.
        sent: tokio::sync::Mutex<Option<PipState>>,
    }

    /// 플러그인의 `setEventHandler` 인자. `handler` 는 화면에서 생긴 일이 오는 통로다.
    #[derive(Serialize)]
    struct EventHandler {
        handler: Channel,
    }

    /// Kotlin 플러그인을 등록하는 Tauri 플러그인. 앱을 만들 때 한 번 붙인다.
    pub fn init() -> TauriPlugin<Wry> {
        Builder::new(PLUGIN_NAME)
            .setup(|app, api| {
                let handle = api.register_android_plugin(PLUGIN_PACKAGE, PLUGIN_CLASS)?;
                app.manage(Bridge(handle));
                app.manage(PipSync::default());
                app.manage(CoverSync::default());
                app.manage(android_shortcuts::ShortcutState::default());
                app.manage(android_widget::WidgetState::default());
                Ok(())
            })
            .build()
    }

    /// 화면에서 생긴 일을 듣기 시작한다. 앱 상태가 마련된 뒤에(`setup` 의 끝) 한 번 부른다.
    ///
    /// 그 전에 온 일(앱 바로 가기로 앱을 켠 경우의 연결 요청)은 Kotlin 쪽이 들고 있다가 통로가 붙을 때 넘긴다.
    /// 통로를 플러그인을 등록하는 자리에서 붙이지 않는 까닭이 이것이다. 그때는 저장된 장치도 읽기 전이다.
    pub fn listen_to_screen(app: &AppHandle) {
        let heard = app.clone();
        let handler = Channel::new(move |body| {
            on_screen_message(&heard, &body);
            Ok(())
        });
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let payload = match serde_json::to_value(EventHandler { handler }) {
                Ok(payload) => payload,
                Err(err) => return log::error!("화면의 알림 통로를 만들지 못함: {err}"),
            };
            if let Err(reason) = AppDevice(&app).call::<()>(SET_EVENT_HANDLER, payload).await {
                log::error!("화면의 알림 통로를 붙이지 못함: {reason}");
            }
        });
    }

    /// 통로로 온 글 하나. 화면(UI) 스레드에서 불리므로 읽기만 하고, 할 일은 다른 스레드에 맡긴다.
    /// 여기서 바로 WebView 를 움직이거나 플러그인을 부르면 서로를 기다리다 멈춘다.
    fn on_screen_message(app: &AppHandle, body: &InvokeResponseBody) {
        let event = match body {
            InvokeResponseBody::Json(payload) => parse_screen_event(payload),
            InvokeResponseBody::Raw(_) => None,
        };
        let Some(event) = event else {
            return log::warn!("화면이 보낸 알림을 읽을 수 없어 버림");
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move { handle_screen_event(&app, event) });
    }

    fn handle_screen_event(app: &AppHandle, event: ScreenEvent) {
        match event {
            ScreenEvent::Connect { device_id } => {
                android_shortcuts::open_requested(app, &device_id)
            }
            ScreenEvent::PipClosed => {
                log::info!("작은 창이 닫혀 원격 화면을 끝냄");
                if let Err(err) = leave_host(app) {
                    log::warn!("목록 화면으로 돌아가지 못함: {:?}", err.code);
                }
            }
            ScreenEvent::OpenCancelled => {
                // 가려 둔 열기를 닫고 목록 화면으로 되돌린다. 사용자가 그만둔 것이라 실패 기록은 남기지 않는다.
                log::info!("가림 화면에서 연결을 그만둠");
                if let Err(err) = viewer::cancel_open(app) {
                    log::warn!("목록 화면으로 돌아가지 못함: {:?}", err.code);
                }
            }
        }
    }

    /// `main` WebView 가 호스트로 가 있으면(가는 중 포함) 목록 화면으로 되돌린다. 호스트의 페이지가
    /// 사라지므로 원격 화면도 끝난다. 이미 목록 화면이면 할 일이 없다.
    ///
    /// 첫 화면의 「연결 끊기」(`close_viewer`)와 같은 길이다. 작은 창(PIP)을 치웠을 때와, 앱 바로 가기로 다른
    /// 장치를 골라 지금 장치를 떠날 때 쓴다.
    pub fn leave_host(app: &AppHandle) -> CommandResult<()> {
        let state = app.state::<AppState>();
        let shown = state.viewers().origin_of(MAIN_LABEL).map(str::to_string);
        match shown {
            Some(origin) => viewer::close(app, &origin),
            None => Ok(()),
        }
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

        async fn set_open_cover(&self, shown: bool, name: Option<&str>) -> Result<(), String> {
            self.call(SET_OPEN_COVER, open_cover_args(shown, name))
                .await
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

    /// `main` WebView 에 호스트의 문서가 떠 있는지를 적는다. 값이 바뀌었으면 `true`.
    pub fn set_host_shown(app: &AppHandle, shown: bool) -> bool {
        app.try_state::<PipSync>()
            .is_some_and(|sync| sync.host_shown.swap(shown, Ordering::SeqCst) != shown)
    }

    /// 작은 창(PIP)에 쓰는 지금 상태를 읽어, 마지막으로 알린 것과 다르면 Android 쪽에 알린다.
    ///
    /// `read` 는 호스트의 문서가 떠 있는지를 받아 나머지(설정, 원격 화면의 크기)를 채운다. 잠금을 쥔 뒤에
    /// 읽으므로, 여러 곳에서 잇달아 불러도 마지막에 닿는 것은 가장 늦게 읽은 상태다.
    pub async fn sync_picture_in_picture(app: &AppHandle, read: impl Fn(bool) -> PipState) {
        let Some(sync) = app.try_state::<PipSync>() else {
            return;
        };
        let mut sent = sync.sent.lock().await;
        let next = read(sync.host_shown.load(Ordering::SeqCst));
        if *sent == Some(next) {
            return;
        }
        let told: Result<(), String> = AppDevice(app)
            .call(SET_PICTURE_IN_PICTURE, json!(next))
            .await;
        match told {
            Ok(()) => *sent = Some(next),
            Err(reason) => {
                // 알리지 못한 것으로 적어 두어, 다음에 같은 상태여도 다시 알리게 한다.
                log::warn!("작은 창에 쓰는 상태를 알리지 못함: {reason}");
                *sent = None;
            }
        }
    }

    /// 가림 화면을 기록이 바라는 지금 상태로 맞춘다([`sync_cover`]). `read` 는 그 상태를 읽어 준다.
    ///
    /// 올려야 하면 가림 화면이 화면에 붙은 뒤에 돌아온다. 올리지 못했으면 그 까닭을 돌려준다.
    /// 부른 쪽은 그때 WebView 를 호스트로 보내지 않는다.
    pub async fn sync_open_cover(
        app: &AppHandle,
        read: impl Fn() -> OpenCover,
    ) -> Result<(), String> {
        let Some(sync) = app.try_state::<CoverSync>() else {
            return Err("Android 플러그인이 등록되지 않았습니다".to_string());
        };
        sync_cover(&AppDevice(app), &sync, read).await
    }

    /// 보던 화면을 그대로 둔 채, `name` 장치에 연결하지 못했다고 잠깐 알린다(토스트 하나).
    /// 다른 장치의 화면을 보는 중에 위젯이나 앱 바로 가기로 고른 장치에 닿지 못했을 때 쓴다.
    pub async fn notify_open_failed(app: &AppHandle, name: &str) -> Result<(), String> {
        AppDevice(app)
            .call(NOTIFY_OPEN_FAILED, open_failed_args(name))
            .await
    }

    /// 런처의 앱 바로 가기를 `payload` 의 장치들로 바꾸고, 올린 수를 돌려준다.
    pub async fn set_shortcuts(app: &AppHandle, payload: Value) -> Result<u32, String> {
        let reply: ShortcutsReply = AppDevice(app).call(SET_SHORTCUTS, payload).await?;
        Ok(reply.published)
    }

    /// 홈 화면 위젯이 보일 장치 목록과 그 목록을 확인한 시각을 넘긴다. Android 쪽이 적어 두고 위젯을 다시 그린다.
    pub async fn set_widget_entries(app: &AppHandle, payload: Value) -> Result<(), String> {
        AppDevice(app).call(SET_WIDGET_ENTRIES, payload).await
    }

    /// 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. Android 8.0 미만이거나 홈 화면이 지원하지 않으면 거짓이다.
    pub async fn widget_pin_supported(app: &AppHandle) -> Result<bool, String> {
        let reply: PinSupportReply = AppDevice(app).call(WIDGET_PIN_SUPPORT, Value::Null).await?;
        Ok(reply.supported)
    }

    /// 홈 화면에 위젯을 놓아 달라고 요청한다. 받았으면 `true` 이고, 놓을지는 홈 화면의 확인 창에서 사용자가 정한다.
    pub async fn request_pin_widget(app: &AppHandle) -> Result<bool, String> {
        let reply: PinRequestReply = AppDevice(app).call(REQUEST_PIN_WIDGET, Value::Null).await?;
        Ok(reply.requested)
    }
}

#[cfg(target_os = "android")]
pub use plugin::{
    connect, init, leave_host, listen_to_screen, notify_open_failed, open_app, open_settings,
    request_pin_widget, set_host_shown, set_shortcuts, set_viewer_fullscreen, set_widget_entries,
    status, sync_open_cover, sync_picture_in_picture, widget_pin_supported,
};

#[cfg(test)]
mod tests;
