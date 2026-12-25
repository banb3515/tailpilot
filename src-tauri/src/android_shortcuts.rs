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
//! 판단은 여기 순수 함수에 두고, 플러그인을 부르고 WebView 를 움직이는 일은 Android 로 빌드할 때만 들어간다.

use serde_json::{Value, json};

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

/// 미뤄 둔 연결 요청. 하나만 둔다(마지막으로 고른 장치만 연다).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    /// 요청에 실려 온 그대로의 장치 id. 열 때 다시 확인한다.
    id: String,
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
}

/// 연결 요청을 지금 어떻게 할지.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// 지금 연다. 값은 확인을 거친 장치 id(origin)다.
    Open(String),
    /// 다른 장치의 페이지가 떠 있다. 목록 화면으로 돌아간 다음에 연다.
    ReturnHome,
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
        Some(shown) if shown == origin => Step::Nothing,
        Some(_) => Step::ReturnHome,
        None if screen.launcher_loaded => Step::Open(origin),
        None => Step::Hold(Wait::Launcher),
    }
}

/// 미뤄 둔 요청이 `event` 를 기다리던 것이면 꺼내 그 장치 id 를 돌려준다. 다른 일을 기다리는 것은 그대로 둔다.
fn take_waiting(pending: &mut Option<Pending>, event: Wait) -> Option<String> {
    if pending.as_ref()?.wait != event {
        return None;
    }
    pending.take().map(|held| held.id)
}

/// 실제 기기에서 플러그인을 부르고 WebView 를 움직이는 쪽.
#[cfg(target_os = "android")]
mod device {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use tauri::{AppHandle, Manager};

    use super::*;
    use crate::error::ErrorCode;
    use crate::state::{AppState, recover};
    use crate::viewer::MAIN_LABEL;
    use crate::{android_bridge, quick_connect};

    /// 앱 바로 가기의 기록. `android_bridge` 가 플러그인을 등록할 때 앱 상태로 올린다.
    #[derive(Default)]
    pub struct ShortcutState {
        /// 런처에 올리고 싶은 목록(가장 최근에 끝난 탐색의 것).
        wanted: Mutex<Vec<QuickEntry>>,
        /// 마지막으로 런처에 올린 목록. 올리는 일은 이 잠금을 쥔 채로 하나씩 한다.
        published: tokio::sync::Mutex<Option<Vec<QuickEntry>>>,
        launcher_loaded: AtomicBool,
        pending: Mutex<Option<Pending>>,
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
            retry(&app, Wait::Discovery);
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
    pub fn open_requested(app: &AppHandle, id: &str) {
        attempt(app, id);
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
        tauri::async_runtime::spawn(async move { retry(&app, Wait::Launcher) });
    }

    fn retry(app: &AppHandle, event: Wait) {
        let Some(state) = app.try_state::<ShortcutState>() else {
            return;
        };
        let waiting = {
            let mut pending = recover(state.pending.lock());
            take_waiting(&mut pending, event)
        };
        if let Some(id) = waiting {
            attempt(app, &id);
        }
    }

    fn hold(state: &ShortcutState, id: &str, wait: Wait) {
        *recover(state.pending.lock()) = Some(Pending {
            id: id.to_string(),
            wait,
        });
    }

    fn attempt(app: &AppHandle, id: &str) {
        let Some(shortcuts) = app.try_state::<ShortcutState>() else {
            return;
        };
        let state = app.state::<AppState>();
        let shown = state.viewers().origin_of(MAIN_LABEL).map(str::to_string);
        let screen = Screen {
            launcher_loaded: shortcuts.launcher_loaded.load(Ordering::SeqCst),
            discovery_finished: state.complete_report().is_some(),
            shown: shown.as_deref(),
        };
        match next_step(quick_connect::admitted_origin(app, id), screen) {
            Step::Open(origin) => open(app, &shortcuts, &origin),
            Step::ReturnHome => {
                hold(&shortcuts, id, Wait::Launcher);
                if let Err(err) = android_bridge::leave_host(app) {
                    log::warn!("목록 화면으로 돌아가지 못해 열지 않음: {:?}", err.code);
                    recover(shortcuts.pending.lock()).take();
                }
            }
            Step::Hold(wait) => hold(&shortcuts, id, wait),
            Step::Refuse(refusal) => {
                log::warn!("앱 바로 가기의 연결 요청을 받지 않음: {refusal:?}")
            }
            Step::Nothing => {}
        }
    }

    /// 주소는 기록에 남기지 않는다.
    fn open(app: &AppHandle, shortcuts: &ShortcutState, origin: &str) {
        match quick_connect::open_from_outside(app, origin) {
            Ok(()) => log::info!("앱 바로 가기로 장치를 엶"),
            // 셸이 목록 화면을 다시 부른 참이다. 그 화면이 뜨면 다시 연다.
            Err(err) if err.code == ErrorCode::Withheld => hold(shortcuts, origin, Wait::Launcher),
            Err(err) => log::warn!("앱 바로 가기로 장치를 열지 못함: {:?}", err.code),
        }
    }
}

#[cfg(target_os = "android")]
pub use device::{ShortcutState, launcher_loaded, open_requested, refresh};

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::quick_connect::Refusal;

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
            shown: None,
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
        assert_eq!(next_step(admitted(DESK), viewing), Step::ReturnHome);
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
    fn held_request_is_retried_only_by_the_event_it_waits_for() {
        let for_launcher = Pending {
            id: DESK.to_string(),
            wait: Wait::Launcher,
        };
        let for_discovery = Pending {
            id: DESK.to_string(),
            wait: Wait::Discovery,
        };

        let mut slot = Some(for_launcher.clone());
        assert_eq!(take_waiting(&mut slot, Wait::Discovery), None);
        assert_eq!(slot, Some(for_launcher));
        assert_eq!(
            take_waiting(&mut slot, Wait::Launcher),
            Some(DESK.to_string())
        );
        assert_eq!(slot, None);

        let mut slot = Some(for_discovery);
        assert_eq!(take_waiting(&mut slot, Wait::Launcher), None);
        assert_eq!(
            take_waiting(&mut slot, Wait::Discovery),
            Some(DESK.to_string())
        );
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
