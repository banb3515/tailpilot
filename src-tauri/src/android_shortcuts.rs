//! Android 의 앱 바로 가기 (`docs/ARCHITECTURE.md` 8절의 「앱 바로 가기」, 목록과 확인 규칙은 15절).
//!
//! 앱 아이콘을 길게 누르면 뜨는 목록에 바로 연결할 수 있는 장치를 올리고, 거기서 고른 장치를 연다.
//! 목록은 끝난 탐색이 보관될 때마다 `quick_connect` 가 넘겨준다. 고른 장치는 Kotlin 쪽 화면이 인텐트로 받아
//! `android_bridge` 를 거쳐 여기로 넘긴다.
//!
//! 인텐트에 실려 온 장치 id 는 믿지 않는 입력이다. 화면은 런처가 띄워야 해서 다른 앱에도 열려 있고, 어느
//! 앱이든 같은 인텐트를 보낼 수 있다. 그래서 `quick_connect` 가 아는 장치라고 확인한 것만 열고, 받지 않는
//! 요청은 지금 화면을 그대로 둔다.
//!
//! 다른 장치의 화면을 보는 중에 온 요청은 고른 장치가 답하는지부터 확인한다. 답하지 않는 장치 때문에 잘 보고
//! 있던 원격 화면을 끊지 않는다. 그때는 보던 화면을 그대로 두고 연결하지 못했다고 잠깐 알린다.
//!
//! 확인은 몇 초 걸릴 수 있어서 그 사이에 다른 장치를 또 고를 수 있다. 어느 확인이 먼저 끝나든 마지막으로 고른
//! 장치만 연다. 받아들인 요청마다 차례를 매기고, 기다린 뒤에는 아직 마지막 요청인지 다시 본다.
//!
//! 판단은 여기 순수 함수에 두고, 플러그인을 부르고 WebView 를 움직이는 일은 Android 로 빌드할 때만 들어간다.

use serde_json::{Value, json};
use tailpilot_core::probe::Preflight;

use crate::connect::Opened;
use crate::error::{CommandResult, ErrorCode};
use crate::quick_connect::{QuickEntry, Refusal};

/// 플러그인의 `setShortcuts` 에 넘기는 목록. 빈 목록도 보낸다(받는 쪽이 남아 있던 바로 가기를 지운다).
/// 항목의 모양은 위젯에 가는 것과 같다(`QuickEntry`: `id`, `label`, `os`).
fn shortcuts_payload(entries: &[QuickEntry]) -> Value {
    json!({ "entries": entries })
}

/// 런처에 다시 올려야 하는가. 마지막으로 올린 목록과 같으면 올리지 않는다.
/// 탐색은 10초마다 끝나는데 목록은 거의 그대로다.
fn needs_publish(published: Option<&[QuickEntry]>, wanted: &[QuickEntry]) -> bool {
    published != Some(wanted)
}

/// 미뤄 둔 연결 요청이 기다리는 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wait {
    /// 목록 화면이 뜨기를 기다린다.
    Launcher,
    /// 탐색이 한 번 끝나기를 기다린다.
    Discovery,
}

/// 받아들인 연결 요청.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    /// 요청에 실려 온 그대로의 장치 id. 열 때 다시 확인한다.
    id: String,
    /// 받아들인 차례. 나중 요청일수록 크다. 미뤄 뒀다가 다시 볼 때도 처음 받은 차례 그대로다.
    turn: u64,
}

/// 미뤄 둔 연결 요청. 하나만 둔다(마지막으로 고른 장치만 연다).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    request: Request,
    wait: Wait,
}

/// 요청을 받은 때의 화면.
#[derive(Debug, Clone, Copy)]
struct Screen<'a> {
    /// 목록 화면이 한 번이라도 다 떴는가. 그래야 셸이 돌아올 주소를 안다.
    launcher_loaded: bool,
    /// 끝까지 돈 탐색이 있는가. 없으면 저장되지 않은 장치는 아직 모르는 장치다.
    discovery_finished: bool,
    /// `main` WebView 가 가 있는(가는 중인) 호스트. 목록 화면이면 `None`.
    shown: Option<&'a str>,
    /// `main` 이 그 호스트를 떠나 목록 화면으로 돌아가는 중인가.
    returning: bool,
}

/// 연결 요청을 지금 어떻게 할지.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// 지금 연다. 값은 확인을 거친 장치 id(origin)다.
    Open(String),
    /// 다른 장치의 페이지가 떠 있다. 값(확인을 거친 장치 id)의 장치가 답하면 목록 화면으로 돌아간 다음에 연다.
    ReturnHome(String),
    /// 미뤄 둔다.
    Hold(Wait),
    /// 받지 않는다. 지금 화면은 그대로 둔다.
    Refuse(Refusal),
    /// 그 장치의 페이지가 이미 떠 있다(가는 중 포함).
    Nothing,
}

/// `admission` 은 `quick_connect::admitted_origin` 의 답이다.
///
/// 다른 호스트의 페이지에서 곧바로 가지 않는 까닭: WebView 기록에 앞선 호스트가 남아, 뒤로 가기가 등록이
/// 풀린 그 호스트를 다시 열려고 한다. 목록 화면을 거치면 기록이 비워진다(8절의 뒤로 가기).
fn next_step(admission: Result<String, Refusal>, screen: Screen<'_>) -> Step {
    let origin = match admission {
        Ok(origin) => origin,
        // 앱을 막 켠 참이다. 저장된 적 없는 장치는 첫 탐색이 끝나야 아는 장치가 된다.
        Err(Refusal::Unknown) if !screen.discovery_finished => return Step::Hold(Wait::Discovery),
        Err(refusal) => return Step::Refuse(refusal),
    };
    match screen.shown {
        // 떠나는 중인 화면이다. 그 화면의 장치를 골랐어도 이미 떠 있는 것이 아니고, 지키려고 확인할 화면도 없다.
        Some(_) if screen.returning => Step::Hold(Wait::Launcher),
        Some(shown) if shown == origin => Step::Nothing,
        Some(_) => Step::ReturnHome(origin),
        None if screen.launcher_loaded => Step::Open(origin),
        None => Step::Hold(Wait::Launcher),
    }
}

/// `turn` 번째 요청 뒤에 다른 요청을 받아들였는가. `latest` 는 마지막으로 받아들인 요청의 차례다.
fn is_superseded(turn: u64, latest: u64) -> bool {
    turn != latest
}

/// 다른 장치의 화면을 보는 중에 고른 장치를 확인한 뒤에 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterCheck {
    /// 보던 화면을 떠나 그 장치를 연다.
    Leave,
    /// 보던 화면을 그대로 두고, 연결하지 못했다고 잠깐 알린다.
    StayAndTell,
    /// 아무것도 하지 않는다. 확인하는 사이에 다른 장치를 또 골랐고, 뒷일은 그 요청이 정한다.
    Drop,
}

/// `turn` 번째 요청으로 고른 장치의 확인이 `outcome` 으로 끝났다. `latest` 는 이제 읽은 마지막 요청의 차례다.
///
/// 고른 장치가 답할 때만 떠난다. 닿지 못하는 장치를 열겠다고 떠나면, 사용자는 실패 안내를 읽으려고 잘 되던
/// 원격 화면을 잃는다. 확인하는 사이에 다른 장치를 또 골랐으면 답했든 아니든 나서지 않는다. 확인이 늦게 끝난
/// 앞의 요청이 나중에 고른 장치를 밀어내면 안 된다.
fn after_check(outcome: Preflight, turn: u64, latest: u64) -> AfterCheck {
    if is_superseded(turn, latest) {
        return AfterCheck::Drop;
    }
    match outcome {
        Preflight::Ready => AfterCheck::Leave,
        Preflight::NotTailRemote | Preflight::Unreachable(_) => AfterCheck::StayAndTell,
    }
}

/// 방금 한 열기를 목록 화면이 뜬 뒤에 다시 해야 하는가.
///
/// 셸이 목록 화면을 다시 부른 참에 온 요청만 그렇다(`withheld`). 호스트에 닿지 못한 것은 다시 열지 않는다.
/// 그 까닭은 실패 기록에 남아 목록 화면이 알리고, 다시 열지는 사용자가 정한다.
fn waits_for_launcher(outcome: &CommandResult<Opened>) -> bool {
    matches!(outcome, Err(err) if err.code == ErrorCode::Withheld)
}

/// 미뤄 둔 요청이 `event` 를 기다리던 것이면 꺼내 돌려준다. 다른 일을 기다리는 것은 그대로 둔다.
fn take_waiting(pending: &mut Option<Pending>, event: Wait) -> Option<Request> {
    if pending.as_ref()?.wait != event {
        return None;
    }
    pending.take().map(|held| held.request)
}

/// 실제 기기에서 플러그인을 부르고 WebView 를 움직이는 쪽.
#[cfg(target_os = "android")]
mod device {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use tailpilot_core::address::HostAddress;
    use tauri::{AppHandle, Manager};

    use super::*;
    use crate::state::{AppState, recover};
    use crate::viewer::MAIN_LABEL;
    use crate::viewer_registry::OpenStanding;
    use crate::{android_bridge, hosts, quick_connect};

    /// 앱 바로 가기의 기록. `android_bridge` 가 플러그인을 등록할 때 앱 상태로 올린다.
    #[derive(Default)]
    pub struct ShortcutState {
        /// 런처에 올리고 싶은 목록(가장 최근에 끝난 탐색의 것).
        wanted: Mutex<Vec<QuickEntry>>,
        /// 마지막으로 런처에 올린 목록. 올리는 일은 이 잠금을 쥔 채로 하나씩 한다.
        published: tokio::sync::Mutex<Option<Vec<QuickEntry>>>,
        launcher_loaded: AtomicBool,
        /// 마지막으로 받아들인 연결 요청의 차례. 받아들일 때마다 하나씩 는다.
        latest: AtomicU64,
        pending: Mutex<Option<Pending>>,
    }

    impl ShortcutState {
        /// 연결 요청을 받아들여 다음 차례를 매긴다. 앞서 받아들인 요청은 이때부터 밀려난 것이다.
        fn accept(&self, id: &str) -> Request {
            let before = self.latest.fetch_add(1, Ordering::SeqCst);
            Request {
                id: id.to_string(),
                turn: before.wrapping_add(1),
            }
        }

        fn latest(&self) -> u64 {
            self.latest.load(Ordering::SeqCst)
        }

        fn hold(&self, request: &Request, wait: Wait) {
            *recover(self.pending.lock()) = Some(Pending {
                request: request.clone(),
                wait,
            });
        }
    }

    /// 끝난 탐색의 결과로 앱 바로 가기를 다시 맞춘다. `quick_connect::on_report_stored` 가 부른다.
    ///
    /// 장치의 이름과 주소가 시스템(런처)의 저장소에 남는다. 목록이 비면 올려 둔 것을 모두 지운다.
    pub fn refresh(app: &AppHandle, entries: &[QuickEntry]) {
        let Some(state) = app.try_state::<ShortcutState>() else {
            return;
        };
        *recover(state.wanted.lock()) = entries.to_vec();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            publish_wanted(&app).await;
            // 탐색이 끝나기를 기다리던 연결 요청이 있으면 이제 다시 본다.
            retry(&app, Wait::Discovery).await;
        });
    }

    async fn publish_wanted(app: &AppHandle) {
        let Some(state) = app.try_state::<ShortcutState>() else {
            return;
        };
        let mut published = state.published.lock().await;
        let wanted = recover(state.wanted.lock()).clone();
        if !needs_publish(published.as_deref(), &wanted) {
            return;
        }
        match android_bridge::set_shortcuts(app, shortcuts_payload(&wanted)).await {
            Ok(count) => {
                log::debug!("앱 바로 가기 {count}개를 올림");
                *published = Some(wanted);
            }
            Err(reason) => {
                // 올리지 못한 것으로 적어 두어, 다음 탐색이 같은 목록이어도 다시 올리게 한다.
                log::warn!("앱 바로 가기를 올리지 못함: {reason}");
                *published = None;
            }
        }
    }

    /// 화면이 알려 온 연결 요청(앱 바로 가기). `id` 는 믿지 않는 입력이다.
    ///
    /// 여는 일은 호스트가 답하는지 확인하느라 몇 초 걸릴 수 있다. 부른 쪽을 붙잡지 않게 따로 돌린다.
    pub fn open_requested(app: &AppHandle, id: &str) {
        let app = app.clone();
        let id = id.to_string();
        tauri::async_runtime::spawn(async move { receive(&app, &id).await });
    }

    /// 새 연결 요청. 받지 않을 요청에는 차례를 매기지 않는다. 다른 앱이 보낸 엉뚱한 요청이 사용자가 고른 장치를
    /// 밀어내지 못한다.
    async fn receive(app: &AppHandle, id: &str) {
        let Some(shortcuts) = app.try_state::<ShortcutState>() else {
            return;
        };
        if let Step::Refuse(refusal) = step_now(app, &shortcuts, id) {
            return log_refusal(refusal);
        }
        let request = shortcuts.accept(id);
        attempt(app, &request).await;
    }

    fn log_refusal(refusal: Refusal) {
        log::warn!("앱 바로 가기의 연결 요청을 받지 않음: {refusal:?}");
    }

    /// 목록 화면이 다 떴다. 그 화면을 기다리던 연결 요청이 있으면 연다.
    ///
    /// 페이지 로드 알림은 화면(UI) 스레드에서 온다. WebView 를 움직이는 일은 그 스레드 밖에서 한다.
    pub fn launcher_loaded(app: &AppHandle) {
        let Some(state) = app.try_state::<ShortcutState>() else {
            return;
        };
        state.launcher_loaded.store(true, Ordering::SeqCst);
        let app = app.clone();
        tauri::async_runtime::spawn(async move { retry(&app, Wait::Launcher).await });
    }

    async fn retry(app: &AppHandle, event: Wait) {
        let Some(state) = app.try_state::<ShortcutState>() else {
            return;
        };
        let waiting = {
            let mut pending = recover(state.pending.lock());
            take_waiting(&mut pending, event)
        };
        if let Some(request) = waiting {
            attempt(app, &request).await;
        }
    }

    async fn attempt(app: &AppHandle, request: &Request) {
        let Some(shortcuts) = app.try_state::<ShortcutState>() else {
            return;
        };
        // 미뤄 둔 사이에 다른 장치를 또 골랐으면 그 장치만 연다.
        if is_superseded(request.turn, shortcuts.latest()) {
            return;
        }
        let mut step = step_now(app, &shortcuts, &request.id);
        if let Step::ReturnHome(origin) = &step {
            if !answers_before_leaving(app, &shortcuts, request, origin).await {
                return;
            }
            // 확인하는 몇 초 사이에 화면이 달라졌을 수 있다(사용자가 목록 화면으로 돌아왔다). 지금 화면으로 다시 정한다.
            step = step_now(app, &shortcuts, &request.id);
        }
        match step {
            Step::Open(origin) => open(app, &shortcuts, request, &origin).await,
            Step::ReturnHome(_) => {
                shortcuts.hold(request, Wait::Launcher);
                if let Err(err) = android_bridge::leave_host(app) {
                    log::warn!("목록 화면으로 돌아가지 못해 열지 않음: {:?}", err.code);
                    recover(shortcuts.pending.lock()).take();
                }
            }
            Step::Hold(wait) => shortcuts.hold(request, wait),
            Step::Refuse(refusal) => log_refusal(refusal),
            Step::Nothing => {}
        }
    }

    /// 지금 화면에서 그 요청을 어떻게 할지 정한다.
    fn step_now(app: &AppHandle, shortcuts: &ShortcutState, id: &str) -> Step {
        let state = app.state::<AppState>();
        let (shown, returning) = {
            let viewers = state.viewers();
            let shown = viewers.origin_of(MAIN_LABEL).map(str::to_string);
            let returning = shown.as_deref().is_some_and(|origin| {
                viewers.open_standing(MAIN_LABEL, origin) == OpenStanding::Returning
            });
            (shown, returning)
        };
        let screen = Screen {
            launcher_loaded: shortcuts.launcher_loaded.load(Ordering::SeqCst),
            discovery_finished: state.complete_report().is_some(),
            shown: shown.as_deref(),
            returning,
        };
        next_step(quick_connect::admitted_origin(app, id), screen)
    }

    /// 다른 장치의 화면을 보는 중이다. 떠나기 전에 고른 장치(`origin`)가 답하는지 확인한다(core 의 연결 전
    /// 확인). 떠나도 되면 `true`.
    ///
    /// 답하지 않으면 보던 화면을 그대로 둔 채 연결하지 못했다고 잠깐 알린다. 실패 기록은 남기지 않는다.
    /// 목록 화면이 떠 있지 않아 그 기록을 알릴 자리가 없고, 나중에 돌아왔을 때 지난 일의 안내가 보이면 안 된다.
    /// 확인하는 사이에 다른 장치를 또 골랐으면 알리지도 않는다([`after_check`]).
    async fn answers_before_leaving(
        app: &AppHandle,
        shortcuts: &ShortcutState,
        request: &Request,
        origin: &str,
    ) -> bool {
        let Ok(addr) = HostAddress::parse_origin(origin) else {
            return false;
        };
        let state = app.state::<AppState>();
        let outcome = state.prober.preflight(&addr).await;
        match after_check(outcome, request.turn, shortcuts.latest()) {
            AfterCheck::Leave => return true,
            AfterCheck::Drop => return false,
            AfterCheck::StayAndTell => {}
        }
        // 장치의 이름과 주소는 기록에 남기지 않는다.
        log::warn!("앱 바로 가기로 고른 장치가 답하지 않아 보던 화면을 떠나지 않음: {outcome:?}");
        let name = device_name(&state, &addr);
        if let Err(reason) = android_bridge::notify_open_failed(app, &name).await {
            log::warn!("연결하지 못했다고 알리지 못함: {reason}");
        }
        false
    }

    /// 알림에 쓸 장치의 이름. 목록 화면이 그 장치에 보이는 이름과 같다: 탐색이 본 이름, 없으면 저장된 이름.
    fn device_name(state: &AppState, addr: &HostAddress) -> String {
        let origin = addr.origin();
        if let Some(device) = state.known_device(&origin) {
            return device.name;
        }
        let store = state.store();
        store.get(&origin).map_or_else(
            || addr.host_label(),
            |saved| hosts::display_name(saved, addr),
        )
    }

    /// 호스트가 답하는지 확인한 뒤에 연다(`connect::open`). 주소는 기록에 남기지 않는다.
    async fn open(app: &AppHandle, shortcuts: &ShortcutState, request: &Request, origin: &str) {
        let outcome = quick_connect::open_from_outside(app, origin).await;
        if waits_for_launcher(&outcome) {
            // 셸이 목록 화면을 다시 부른 참이다. 그 화면이 뜨면 다시 연다. 그 사이에 다른 장치를 또 골랐으면
            // 그 요청이 이미 기다리고 있을 수 있으므로 자리를 빼앗지 않는다.
            if !is_superseded(request.turn, shortcuts.latest()) {
                shortcuts.hold(request, Wait::Launcher);
            }
            return;
        }
        match outcome {
            Ok(Opened::Started) => log::info!("앱 바로 가기로 장치를 엶"),
            // 닿지 못했거나, 답했는데도 그 페이지로 가지 못했다. 목록 화면이 실패 기록을 읽어 까닭을 알린다.
            Ok(Opened::Failed(reason)) => {
                log::warn!("앱 바로 가기로 고른 장치가 열리지 않음: {reason:?}")
            }
            Err(err) => log::warn!("앱 바로 가기로 장치를 열지 못함: {:?}", err.code),
        }
    }
}

#[cfg(target_os = "android")]
pub use device::{ShortcutState, launcher_loaded, open_requested, refresh};

#[cfg(test)]
mod tests {
    use serde_json::json;

    use tailpilot_core::probe::UnreachableCause;

    use super::*;
    use crate::error::CommandError;
    use crate::quick_connect::Refusal;
    use crate::viewer_registry::FailureReason;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const LAPTOP: &str = "https://laptop.tail1234.ts.net:7443";

    fn entry(id: &str, label: &str) -> QuickEntry {
        QuickEntry {
            id: id.to_string(),
            label: label.to_string(),
            os: None,
        }
    }

    fn admitted(origin: &str) -> Result<String, Refusal> {
        Ok(origin.to_string())
    }

    /// 목록 화면이 떠 있고 탐색도 한 번 끝난 평소의 상태.
    fn settled() -> Screen<'static> {
        Screen {
            launcher_loaded: true,
            discovery_finished: true,
            shown: None,
            returning: false,
        }
    }

    #[test]
    fn plugin_gets_the_entries_in_order_with_the_agreed_field_names() {
        let mac = QuickEntry {
            os: Some("macos".to_string()),
            ..entry(DESK, "책상 Mac")
        };
        let entries = [mac, entry(LAPTOP, "Laptop")];

        // OS 는 바로 가기의 그림을 고르는 데 쓴다. 모르면 비어 간다.
        assert_eq!(
            shortcuts_payload(&entries),
            json!({ "entries": [
                { "id": DESK, "label": "책상 Mac", "os": "macos" },
                { "id": LAPTOP, "label": "Laptop", "os": null },
            ] })
        );
        // 빈 목록도 보낸다. 받는 쪽이 남아 있던 바로 가기를 지운다.
        assert_eq!(shortcuts_payload(&[]), json!({ "entries": [] }));
    }

    #[test]
    fn known_device_opens_at_once_while_the_launcher_is_shown() {
        assert_eq!(
            next_step(admitted(DESK), settled()),
            Step::Open(DESK.to_string())
        );
    }

    #[test]
    fn request_made_before_the_launcher_loaded_waits_for_it() {
        // 바로 가기로 앱을 켰다. 목록 화면이 한 번 떠야 돌아올 주소를 안다.
        let starting = Screen {
            launcher_loaded: false,
            ..settled()
        };
        assert_eq!(
            next_step(admitted(DESK), starting),
            Step::Hold(Wait::Launcher)
        );
    }

    #[test]
    fn device_not_known_yet_waits_for_the_first_finished_discovery() {
        // 저장된 적 없는 장치는 탐색이 끝나야 아는 장치가 된다. 앱을 막 켠 참이면 그때까지 기다린다.
        let fresh = Screen {
            discovery_finished: false,
            ..settled()
        };
        assert_eq!(
            next_step(Err(Refusal::Unknown), fresh),
            Step::Hold(Wait::Discovery)
        );
        // 탐색이 끝났는데도 모르는 장치면 열지 않는다.
        assert_eq!(
            next_step(Err(Refusal::Unknown), settled()),
            Step::Refuse(Refusal::Unknown)
        );
    }

    #[test]
    fn malformed_or_unconfirmed_requests_are_refused_without_waiting() {
        let fresh = Screen {
            launcher_loaded: false,
            discovery_finished: false,
            ..settled()
        };
        for refusal in [Refusal::Malformed, Refusal::NeedsConfirmation] {
            assert_eq!(next_step(Err(refusal), fresh), Step::Refuse(refusal));
            assert_eq!(next_step(Err(refusal), settled()), Step::Refuse(refusal));
        }
    }

    #[test]
    fn device_already_on_screen_needs_nothing() {
        let viewing = Screen {
            shown: Some(DESK),
            ..settled()
        };
        assert_eq!(next_step(admitted(DESK), viewing), Step::Nothing);
    }

    #[test]
    fn another_device_on_screen_is_left_through_the_launcher_first() {
        // 호스트의 페이지에서 다른 호스트로 바로 가면 뒤로 가기가 앞선 호스트를 다시 연다.
        let viewing = Screen {
            shown: Some(LAPTOP),
            ..settled()
        };
        // 떠나기 전에 확인할 장치가 실려 온다.
        assert_eq!(
            next_step(admitted(DESK), viewing),
            Step::ReturnHome(DESK.to_string())
        );
    }

    #[test]
    fn request_made_while_the_shown_device_is_being_left_waits_for_the_launcher() {
        let leaving = Screen {
            shown: Some(LAPTOP),
            returning: true,
            ..settled()
        };
        // 그 화면은 곧 없어진다. 어느 장치를 골랐든 목록 화면이 뜬 뒤에 연다. 떠나는 중인 그 장치도 「이미 떠
        // 있다」로 치면, 앞의 요청은 밀려나고 이 요청은 하는 일이 없어 아무것도 열리지 않는다.
        for picked in [DESK, LAPTOP] {
            assert_eq!(
                next_step(admitted(picked), leaving),
                Step::Hold(Wait::Launcher),
                "{picked}"
            );
        }
    }

    /// 확인이 통과하지 못하는 모든 경우.
    const NOT_READY: [Preflight; 4] = [
        Preflight::NotTailRemote,
        Preflight::Unreachable(UnreachableCause::NameNotFound),
        Preflight::Unreachable(UnreachableCause::NoAnswer),
        Preflight::Unreachable(UnreachableCause::Other),
    ];

    #[test]
    fn device_on_screen_is_left_only_for_a_device_that_answers() {
        const ONLY: u64 = 1;
        // 고른 장치가 답한다. 보던 화면을 떠나 그 장치를 연다.
        assert_eq!(after_check(Preflight::Ready, ONLY, ONLY), AfterCheck::Leave);
        // 답하지 않는 장치 때문에 잘 보고 있던 원격 화면을 끊으면 안 된다. 까닭이 무엇이든 그대로 둔다.
        for outcome in NOT_READY {
            assert_eq!(
                after_check(outcome, ONLY, ONLY),
                AfterCheck::StayAndTell,
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn latest_of_two_quick_requests_wins_whichever_check_ends_last() {
        const EARLIER: u64 = 1;
        const LATER: u64 = 2;
        // 앞의 장치를 확인하는 사이에 다른 장치를 또 골랐다. 앞의 확인이 어떻게, 언제 끝나든 나서지 않는다.
        // 나중에 고른 장치가 답하는지는 그 요청이 알린다.
        assert_eq!(
            after_check(Preflight::Ready, EARLIER, LATER),
            AfterCheck::Drop
        );
        for outcome in NOT_READY {
            assert_eq!(
                after_check(outcome, EARLIER, LATER),
                AfterCheck::Drop,
                "{outcome:?}"
            );
        }
        assert_eq!(
            after_check(Preflight::Ready, LATER, LATER),
            AfterCheck::Leave
        );
        // 미뤄 뒀던 요청을 다시 볼 때도 같은 기준이다.
        assert!(is_superseded(EARLIER, LATER));
        assert!(!is_superseded(LATER, LATER));
    }

    #[test]
    fn refused_request_never_disturbs_the_device_on_screen() {
        let viewing = Screen {
            shown: Some(LAPTOP),
            ..settled()
        };
        for refusal in [
            Refusal::Malformed,
            Refusal::Unknown,
            Refusal::NeedsConfirmation,
        ] {
            assert_eq!(next_step(Err(refusal), viewing), Step::Refuse(refusal));
        }
    }

    #[test]
    fn open_refused_while_the_launcher_is_coming_back_is_tried_again_once_it_loads() {
        // 셸이 목록 화면을 다시 부른 참에 온 요청이다. 그 화면이 뜨면 다시 연다.
        let withheld: CommandResult<Opened> =
            Err(CommandError::new(ErrorCode::Withheld, "돌아가는 중"));
        assert!(waits_for_launcher(&withheld));
    }

    #[test]
    fn open_that_started_failed_or_was_refused_for_good_is_not_tried_again() {
        assert!(!waits_for_launcher(&Ok(Opened::Started)));
        // 호스트에 닿지 못했다. 목록 화면이 까닭을 알린다. 스스로 다시 열지 않는다.
        assert!(!waits_for_launcher(&Ok(Opened::Failed(
            FailureReason::TailscaleOff
        ))));
        assert!(!waits_for_launcher(&Ok(Opened::Failed(
            FailureReason::NoAnswer
        ))));
        let unknown: CommandResult<Opened> = Err(Refusal::Unknown.into());
        assert!(!waits_for_launcher(&unknown));
        let broken: CommandResult<Opened> =
            Err(CommandError::new(ErrorCode::Internal, "이동하지 못함"));
        assert!(!waits_for_launcher(&broken));
    }

    #[test]
    fn held_request_is_retried_only_by_the_event_it_waits_for() {
        // 처음 받은 차례를 그대로 지닌 채 나온다. 그래야 그 사이에 밀려났는지 다시 볼 수 있다.
        let request = Request {
            id: DESK.to_string(),
            turn: 3,
        };
        let for_launcher = Pending {
            request: request.clone(),
            wait: Wait::Launcher,
        };
        let for_discovery = Pending {
            request: request.clone(),
            wait: Wait::Discovery,
        };

        let mut slot = Some(for_launcher.clone());
        assert_eq!(take_waiting(&mut slot, Wait::Discovery), None);
        assert_eq!(slot, Some(for_launcher));
        assert_eq!(
            take_waiting(&mut slot, Wait::Launcher),
            Some(request.clone())
        );
        assert_eq!(slot, None);

        let mut slot = Some(for_discovery);
        assert_eq!(take_waiting(&mut slot, Wait::Launcher), None);
        assert_eq!(take_waiting(&mut slot, Wait::Discovery), Some(request));
        assert_eq!(take_waiting(&mut slot, Wait::Discovery), None);
    }

    #[test]
    fn list_is_published_only_when_it_differs_from_the_last_one() {
        let desk = vec![entry(DESK, "Desk")];
        assert!(needs_publish(None, &desk));
        assert!(needs_publish(None, &[]));
        assert!(!needs_publish(Some(&desk), &desk));
        assert!(needs_publish(Some(&desk), &[]));
        // 이름만 바뀌어도 다시 올린다.
        assert!(needs_publish(Some(&desk), &[entry(DESK, "책상")]));
    }
}
