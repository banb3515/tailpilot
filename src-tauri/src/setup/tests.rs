use serde_json::json;
use tailpilot_core::model::{DeviceSource, ProviderState};
use tailpilot_core::setup::{SettingsStore, SetupItemId, SetupState, ViewerWindowMode};
use tailpilot_core::tailscale::TailscalePhase;

use super::*;
use crate::test_support::{TestApp, device, report};

const LAN: &str = "http://192.168.0.10:7444";
const MODES: [LanDiscovery; 3] = [LanDiscovery::Ask, LanDiscovery::On, LanDiscovery::Off];

fn tailscale(phase: TailscalePhase) -> TailscaleStatus {
    TailscaleStatus {
        phase,
        installed: true,
        ..TailscaleStatus::unknown(Platform::Macos)
    }
}

/// macOS 에서 아무것도 고르지 않은 설정에 같은 네트워크 검색만 바꾼 것.
fn settings(lan_discovery: LanDiscovery) -> AppSettings {
    AppSettings {
        lan_discovery,
        ..AppSettings::defaults_for(Platform::Macos)
    }
}

/// 이 빌드가 도는 플랫폼의 기본값이 아닌 쪽.
fn other_than_default() -> ViewerWindowMode {
    match ViewerWindowMode::default_for(Platform::current()) {
        ViewerWindowMode::Fullscreen => ViewerWindowMode::Window,
        ViewerWindowMode::Maximized | ViewerWindowMode::Window => ViewerWindowMode::Fullscreen,
    }
}

fn state_of(status: &SetupStatus, id: SetupItemId) -> SetupState {
    status
        .items
        .iter()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("{id:?} 없음"))
        .state
}

#[test]
fn same_network_search_runs_only_on_desktop_and_only_when_turned_on() {
    assert!(mdns_enabled(true, LanDiscovery::On));
    assert!(!mdns_enabled(true, LanDiscovery::Ask));
    assert!(!mdns_enabled(true, LanDiscovery::Off));
    for mode in MODES {
        assert!(!mdns_enabled(false, mode), "{mode:?}");
    }
}

#[test]
fn adding_a_lan_address_turns_the_search_on_unless_the_user_turned_it_off() {
    let after = |mode| lan_discovery_after_add(mode, HostKind::Direct);
    assert_eq!(after(LanDiscovery::Ask), LanDiscovery::On);
    assert_eq!(after(LanDiscovery::On), LanDiscovery::On);
    // 사용자가 직접 끈 것은 주소를 추가해도 그대로 둔다.
    assert_eq!(after(LanDiscovery::Off), LanDiscovery::Off);
}

#[test]
fn adding_a_tailnet_address_changes_nothing() {
    for mode in MODES {
        assert_eq!(lan_discovery_after_add(mode, HostKind::Tailnet), mode);
    }
}

#[test]
fn added_lan_host_keeps_the_search_off_when_the_user_turned_it_off() {
    let app = TestApp::new();
    app.state
        .settings()
        .set_lan_discovery(LanDiscovery::Off)
        .expect("기록");

    note_host_added(&app.state, HostKind::Direct);

    assert_eq!(app.state.app_settings().lan_discovery, LanDiscovery::Off);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Off);
}

#[test]
fn added_lan_host_is_written_to_the_settings_file() {
    let app = TestApp::new();

    note_host_added(&app.state, HostKind::Tailnet);
    assert_eq!(app.state.app_settings().lan_discovery, LanDiscovery::Ask);
    assert!(!app.settings_path().exists());

    note_host_added(&app.state, HostKind::Direct);
    assert_eq!(app.state.app_settings().lan_discovery, LanDiscovery::On);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::On);
}

#[test]
fn first_run_on_macos_lists_every_item_without_guessing() {
    let status = assemble(
        Platform::Macos,
        AppSettings::defaults_for(Platform::Macos),
        &tailscale(TailscalePhase::Running),
        None,
    );
    assert_eq!(
        serde_json::to_value(&status).expect("직렬화"),
        json!({
            "platform": "macos",
            "onboardingSeen": false,
            "lanDiscovery": "ask",
            "viewerWindow": "maximized",
            "pictureInPicture": true,
            "swapCtrlCmd": true,
            "inputSourceKey": true,
            "items": [
                { "id": "tailscale", "state": "ok" },
                { "id": "lanDiscovery", "state": "optional" },
                { "id": "downloads", "state": "unknown" },
                { "id": "paste", "state": "unknown" },
            ],
        })
    );
}

#[test]
fn search_counts_as_allowed_only_after_a_finished_discovery_found_a_device() {
    let ts = tailscale(TailscalePhase::Running);
    let on = settings(LanDiscovery::On);
    let lan_state = |finished: Option<&DiscoveryReport>| {
        state_of(
            &assemble(Platform::Macos, on, &ts, finished),
            SetupItemId::LanDiscovery,
        )
    };

    let found = report(
        vec![device(LAN, vec![DeviceSource::Mdns])],
        ProviderState::Ok,
        true,
    );
    let nothing = report(Vec::new(), ProviderState::Ok, true);
    let saved_only = report(
        vec![device(LAN, vec![DeviceSource::Saved])],
        ProviderState::Ok,
        true,
    );

    assert_eq!(lan_state(Some(&found)), SetupState::Ok);
    assert_eq!(lan_state(Some(&nothing)), SetupState::Unknown);
    assert_eq!(lan_state(Some(&saved_only)), SetupState::Unknown);
    assert_eq!(lan_state(None), SetupState::Unknown);
}

#[test]
fn tailscale_item_follows_the_tailscale_status() {
    let item = |phase: TailscalePhase| {
        state_of(
            &assemble(
                Platform::Windows,
                AppSettings::defaults_for(Platform::Windows),
                &tailscale(phase),
                None,
            ),
            SetupItemId::Tailscale,
        )
    };
    assert_eq!(item(TailscalePhase::Running), SetupState::Ok);
    assert_eq!(item(TailscalePhase::Stopped), SetupState::Needed);
    assert_eq!(item(TailscalePhase::NotInstalled), SetupState::Needed);
}

#[test]
fn each_platform_gets_only_its_own_items() {
    let ts = tailscale(TailscalePhase::Running);
    let ids = |platform: Platform| -> Vec<SetupItemId> {
        assemble(platform, AppSettings::defaults_for(platform), &ts, None)
            .items
            .iter()
            .map(|item| item.id)
            .collect()
    };
    assert_eq!(
        ids(Platform::Windows),
        vec![SetupItemId::Tailscale, SetupItemId::LanDiscovery]
    );
    assert_eq!(ids(Platform::Android), vec![SetupItemId::Tailscale]);
}

#[test]
fn stored_settings_show_up_in_the_status() {
    let app = TestApp::new();
    {
        let mut stored = app.state.settings();
        stored.mark_onboarding_seen().expect("기록");
        stored.set_lan_discovery(LanDiscovery::Off).expect("기록");
    }
    let status = assemble(
        Platform::Macos,
        app.state.app_settings(),
        &tailscale(TailscalePhase::Running),
        None,
    );
    assert!(status.onboarding_seen);
    assert_eq!(status.lan_discovery, LanDiscovery::Off);
    assert_eq!(
        state_of(&status, SetupItemId::LanDiscovery),
        SetupState::Optional
    );
}

/// 이 빌드가 도는 플랫폼에서 본 안내 화면의 상태.
fn status_here(app: &TestApp) -> SetupStatus {
    assemble(
        Platform::current(),
        app.state.app_settings(),
        &tailscale(TailscalePhase::Running),
        None,
    )
}

#[test]
fn viewer_window_choice_is_written_and_shows_up_in_the_status() {
    let app = TestApp::new();
    // 고른 적이 없으면 이 플랫폼의 기본값이다(데스크톱은 최대화한 창).
    assert_eq!(
        status_here(&app).viewer_window,
        ViewerWindowMode::default_for(Platform::current())
    );
    let chosen = other_than_default();

    store_viewer_window(&app.state, chosen).expect("기록");

    assert_eq!(status_here(&app).viewer_window, chosen);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert_eq!(reloaded.settings().viewer_window, chosen);
    // 다른 설정은 건드리지 않는다.
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Ask);
    assert!(reloaded.settings().picture_in_picture);
}

#[test]
fn picture_in_picture_choice_is_written_and_shows_up_in_the_status() {
    let app = TestApp::new();
    // 끄기 전까지 켜져 있다.
    assert!(status_here(&app).picture_in_picture);

    store_picture_in_picture(&app.state, false).expect("기록");

    assert!(!status_here(&app).picture_in_picture);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert!(!reloaded.settings().picture_in_picture);
    // 다른 설정은 건드리지 않는다.
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Ask);
    assert_eq!(
        reloaded.settings().viewer_window,
        ViewerWindowMode::default_for(Platform::current())
    );

    store_picture_in_picture(&app.state, true).expect("기록");
    assert!(status_here(&app).picture_in_picture);
}

#[test]
fn picture_in_picture_choice_that_could_not_be_written_is_refused_and_keeps_the_old_value() {
    let app = TestApp::new();
    // 파일 자리에 폴더를 두면 쓰기가 실패한다.
    std::fs::create_dir(app.settings_path()).expect("폴더 만들기");

    let error = store_picture_in_picture(&app.state, false).expect_err("실패");

    assert_eq!(
        serde_json::to_value(&error).expect("직렬화")["code"],
        "internal"
    );
    assert!(app.state.app_settings().picture_in_picture);
}

#[test]
fn viewer_window_choice_that_could_not_be_written_is_refused_and_keeps_the_old_value() {
    let app = TestApp::new();
    // 파일 자리에 폴더를 두면 쓰기가 실패한다.
    std::fs::create_dir(app.settings_path()).expect("폴더 만들기");

    let error = store_viewer_window(&app.state, other_than_default()).expect_err("실패");

    assert_eq!(
        serde_json::to_value(&error).expect("직렬화")["code"],
        "internal"
    );
    assert_eq!(
        app.state.app_settings().viewer_window,
        ViewerWindowMode::default_for(Platform::current())
    );
}

#[test]
fn swap_ctrl_cmd_choice_is_written_and_shows_up_in_the_status() {
    let app = TestApp::new();
    // 끄기 전까지 켜져 있다.
    assert!(status_here(&app).swap_ctrl_cmd);

    store_swap_ctrl_cmd(&app.state, false).expect("기록");

    assert!(!status_here(&app).swap_ctrl_cmd);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert!(!reloaded.settings().swap_ctrl_cmd);
    // 다른 설정은 건드리지 않는다.
    assert!(reloaded.settings().input_source_key);
    assert!(reloaded.settings().picture_in_picture);
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Ask);

    store_swap_ctrl_cmd(&app.state, true).expect("기록");
    assert!(status_here(&app).swap_ctrl_cmd);
}

#[test]
fn input_source_key_choice_is_written_and_shows_up_in_the_status() {
    let app = TestApp::new();
    assert!(status_here(&app).input_source_key);

    store_input_source_key(&app.state, false).expect("기록");

    assert!(!status_here(&app).input_source_key);
    let reloaded = SettingsStore::load(app.settings_path()).expect("다시 읽기");
    assert!(!reloaded.settings().input_source_key);
    assert!(reloaded.settings().swap_ctrl_cmd);
    assert_eq!(
        reloaded.settings().viewer_window,
        ViewerWindowMode::default_for(Platform::current())
    );

    store_input_source_key(&app.state, true).expect("기록");
    assert!(status_here(&app).input_source_key);
}

#[test]
fn key_setting_that_could_not_be_written_is_refused_and_keeps_the_old_value() {
    let app = TestApp::new();
    // 파일 자리에 폴더를 두면 쓰기가 실패한다.
    std::fs::create_dir(app.settings_path()).expect("폴더 만들기");

    let swap = store_swap_ctrl_cmd(&app.state, false).expect_err("실패");
    let input_source = store_input_source_key(&app.state, false).expect_err("실패");

    for error in [swap, input_source] {
        assert_eq!(
            serde_json::to_value(&error).expect("직렬화")["code"],
            "internal"
        );
    }
    assert!(app.state.app_settings().swap_ctrl_cmd);
    assert!(app.state.app_settings().input_source_key);
}

#[test]
fn viewer_windows_get_the_key_settings_stored_at_the_time_they_are_built() {
    use crate::shim::KeySettings;

    let app = TestApp::new();
    let keys = |app: &TestApp| KeySettings::from(app.state.app_settings());
    assert_eq!(
        keys(&app),
        KeySettings {
            swap_ctrl_cmd: true,
            input_source_key: true,
        }
    );

    store_swap_ctrl_cmd(&app.state, false).expect("기록");
    store_input_source_key(&app.state, false).expect("기록");

    // 다음에 만드는 창부터 이 값을 받는다. 이미 만든 창의 스크립트는 바뀌지 않는다.
    assert_eq!(
        keys(&app),
        KeySettings {
            swap_ctrl_cmd: false,
            input_source_key: false,
        }
    );
}
