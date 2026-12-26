//! `settings.rs` 의 테스트: 기본값, 파일 모양, 깨진 파일과 모르는 값.

use std::fs;
use std::path::Path;

use serde_json::json;

use super::*;
use crate::store::file::{BACKUP_SUFFIX, TEMP_SUFFIX, with_suffix};

const ALL_PLATFORMS: [Platform; 5] = [
    Platform::Macos,
    Platform::Windows,
    Platform::Linux,
    Platform::Android,
    Platform::Ios,
];

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("읽기")).expect("JSON")
}

/// 이 플랫폼의 기본값이 아닌 쪽. 고른 값이 기본값과 다를 때를 확인하는 데 쓴다.
fn other_than_default(platform: Platform) -> ViewerWindowMode {
    match ViewerWindowMode::default_for(platform) {
        ViewerWindowMode::Fullscreen => ViewerWindowMode::Window,
        ViewerWindowMode::Maximized | ViewerWindowMode::Window => ViewerWindowMode::Fullscreen,
    }
}

fn settings_path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("settings.json")
}

fn write_json(path: &Path, value: Value) {
    fs::write(path, value.to_string()).expect("쓰기");
}

/// 켜고 끄는 키 설정 하나: 파일의 키 이름, 값을 읽는 법, 값을 적는 법.
struct KeySwitch {
    field: &'static str,
    read: fn(&AppSettings) -> bool,
    write: fn(&mut SettingsStore, bool) -> Result<(), StoreError>,
}

fn reads_swap_ctrl_cmd(settings: &AppSettings) -> bool {
    settings.swap_ctrl_cmd
}

fn reads_input_source_key(settings: &AppSettings) -> bool {
    settings.input_source_key
}

/// Ctrl 과 Cmd 맞바꾸기, Mac 의 입력 소스 전환 키. 둘 다 끄기 전까지 켜져 있다.
const KEY_SWITCHES: [KeySwitch; 2] = [
    KeySwitch {
        field: "swapCtrlCmd",
        read: reads_swap_ctrl_cmd,
        write: SettingsStore::set_swap_ctrl_cmd,
    },
    KeySwitch {
        field: "inputSourceKey",
        read: reads_input_source_key,
        write: SettingsStore::set_input_source_key,
    },
];

#[test]
fn missing_file_loads_defaults_without_creating_it() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let store = SettingsStore::load_on(path.clone(), Platform::Macos).expect("불러오기");
    assert_eq!(
        store.settings(),
        AppSettings {
            onboarding_seen_version: 0,
            lan_discovery: LanDiscovery::Ask,
            viewer_window: ViewerWindowMode::Maximized,
            picture_in_picture: true,
            swap_ctrl_cmd: true,
            input_source_key: true,
        }
    );
    assert!(!store.settings().onboarding_seen());
    assert!(!path.exists());
    // 플랫폼을 따로 주지 않으면 이 빌드가 도는 플랫폼의 기본값이다.
    let here = SettingsStore::load(path).expect("불러오기");
    assert_eq!(here.settings(), AppSettings::default());
    assert_eq!(
        AppSettings::default(),
        AppSettings::defaults_for(Platform::current())
    );
}

#[test]
fn new_viewer_windows_open_maximized_on_every_desktop_platform() {
    // 최대화한 창은 어느 시스템에서나 제목 막대가 남아 누를 것이 늘 있다.
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        assert_eq!(
            ViewerWindowMode::default_for(platform),
            ViewerWindowMode::Maximized,
            "{platform:?}"
        );
    }
    // 모바일에서는 읽어 쓰는 곳이 없는 값이다.
    for platform in [Platform::Android, Platform::Ios] {
        assert_eq!(
            ViewerWindowMode::default_for(platform),
            ViewerWindowMode::Window,
            "{platform:?}"
        );
    }
    for platform in ALL_PLATFORMS {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let store = SettingsStore::load_on(settings_path(&dir), platform).expect("불러오기");
        assert_eq!(
            store.settings().viewer_window,
            ViewerWindowMode::default_for(platform),
            "{platform:?}"
        );
        assert_eq!(
            store.settings(),
            AppSettings::defaults_for(platform),
            "{platform:?}"
        );
    }
}

#[test]
fn viewer_window_the_user_chose_wins_over_the_platform_default() {
    for platform in ALL_PLATFORMS {
        for chosen in [
            ViewerWindowMode::Fullscreen,
            ViewerWindowMode::Maximized,
            ViewerWindowMode::Window,
        ] {
            let dir = tempfile::tempdir().expect("임시 폴더");
            let path = settings_path(&dir);
            let mut store = SettingsStore::load_on(path.clone(), platform).expect("불러오기");
            store.set_viewer_window(chosen).expect("저장");
            assert_eq!(store.settings().viewer_window, chosen, "{platform:?}");

            // 같은 파일을 어느 플랫폼에서 읽어도 고른 값이다.
            for reader in ALL_PLATFORMS {
                let reloaded = SettingsStore::load_on(path.clone(), reader).expect("다시");
                assert_eq!(
                    reloaded.settings().viewer_window,
                    chosen,
                    "{platform:?} → {reader:?}"
                );
            }
        }
    }
}

#[test]
fn viewer_window_is_written_only_once_the_user_chose_it() {
    // 고르지 않은 값을 적어 두면 그 값이 「고른 값」이 되어 기본값이 따라오지 못한다.
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load_on(path.clone(), Platform::Windows).expect("불러오기");
    store.mark_onboarding_seen().expect("저장");
    assert!(read_json(&path).get("viewerWindow").is_none());

    // 기본값과 같은 값을 골라도 고른 것이므로 적는다.
    let default = ViewerWindowMode::default_for(Platform::Windows);
    store.set_viewer_window(default).expect("저장");
    assert_eq!(read_json(&path)["viewerWindow"], json!("maximized"));
    // 그 뒤에 다른 설정을 바꿔도 남는다.
    store.set_lan_discovery(LanDiscovery::On).expect("저장");
    assert_eq!(read_json(&path)["viewerWindow"], json!("maximized"));
    // 기본값이 다른 플랫폼에서 읽어도 고른 값이다.
    let on_android = SettingsStore::load_on(path, Platform::Android).expect("다시");
    assert_ne!(ViewerWindowMode::default_for(Platform::Android), default);
    assert_eq!(on_android.settings().viewer_window, default);
}

#[test]
fn picture_in_picture_is_on_until_the_user_turns_it_off() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    for platform in ALL_PLATFORMS {
        assert!(
            AppSettings::defaults_for(platform).picture_in_picture,
            "{platform:?}"
        );
    }
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    assert!(store.settings().picture_in_picture);

    store.set_picture_in_picture(false).expect("저장");

    assert!(!store.settings().picture_in_picture);
    assert_eq!(read_json(&path)["pictureInPicture"], json!(false));
    let mut reloaded = SettingsStore::load(path.clone()).expect("다시 불러오기");
    assert!(!reloaded.settings().picture_in_picture);
    // 다시 켜도 파일에 남고, 다른 설정은 건드리지 않는다.
    reloaded.set_picture_in_picture(true).expect("저장");
    assert_eq!(read_json(&path)["pictureInPicture"], json!(true));
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Ask);
    assert!(!reloaded.settings().onboarding_seen());
}

#[test]
fn file_written_before_the_picture_in_picture_setting_keeps_it_on() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    write_json(
        &path,
        json!({ "version": 1, "onboardingSeenVersion": 1, "lanDiscovery": "on" }),
    );

    let store = SettingsStore::load(path.clone()).expect("불러오기");

    assert!(store.settings().picture_in_picture);
    assert_eq!(store.settings().lan_discovery, LanDiscovery::On);
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());
}

#[test]
fn picture_in_picture_value_that_is_not_a_boolean_falls_back_to_on() {
    let unknown = [
        json!("false"),
        json!("off"),
        json!(0),
        json!(null),
        json!([false]),
        json!({ "enabled": false }),
    ];
    for value in unknown {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        write_json(
            &path,
            json!({ "version": 1, "lanDiscovery": "off", "pictureInPicture": value.clone() }),
        );

        let store = SettingsStore::load(path.clone()).expect("불러오기");

        assert!(store.settings().picture_in_picture, "{value}");
        assert_eq!(store.settings().lan_discovery, LanDiscovery::Off, "{value}");
        assert!(!with_suffix(&path, BACKUP_SUFFIX).exists(), "{value}");
    }
}

#[test]
fn failed_picture_in_picture_write_keeps_the_previous_value_in_memory() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    // 파일 자리에 폴더를 두면 이름 바꾸기가 실패한다.
    fs::create_dir(&path).expect("폴더 만들기");

    let result = store.set_picture_in_picture(false);

    assert!(matches!(result, Err(StoreError::Io { .. })));
    assert!(store.settings().picture_in_picture);
}

#[test]
fn key_settings_are_on_until_the_user_turns_them_off() {
    for switch in &KEY_SWITCHES {
        let field = switch.field;
        for platform in ALL_PLATFORMS {
            assert!(
                (switch.read)(&AppSettings::defaults_for(platform)),
                "{field} {platform:?}"
            );
        }
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        let mut store = SettingsStore::load(path.clone()).expect("불러오기");
        assert!((switch.read)(&store.settings()), "{field}");

        (switch.write)(&mut store, false).expect("저장");

        assert!(!(switch.read)(&store.settings()), "{field}");
        assert_eq!(read_json(&path)[field], json!(false), "{field}");
        let mut reloaded = SettingsStore::load(path.clone()).expect("다시 불러오기");
        assert!(!(switch.read)(&reloaded.settings()), "{field}");
        // 다시 켜도 파일에 남고, 다른 설정은 건드리지 않는다.
        (switch.write)(&mut reloaded, true).expect("저장");
        assert_eq!(read_json(&path)[field], json!(true), "{field}");
        assert_eq!(reloaded.settings(), AppSettings::default(), "{field}");
    }
}

#[test]
fn turning_one_key_setting_off_leaves_the_other_on() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");

    store.set_input_source_key(false).expect("저장");

    assert!(store.settings().swap_ctrl_cmd);
    assert!(!store.settings().input_source_key);
    store.set_swap_ctrl_cmd(false).expect("저장");
    store.set_input_source_key(true).expect("저장");
    let reloaded = SettingsStore::load(path).expect("다시 불러오기");
    assert!(!reloaded.settings().swap_ctrl_cmd);
    assert!(reloaded.settings().input_source_key);
}

#[test]
fn file_written_before_the_key_settings_keeps_them_on() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    // v0.1.0 이 쓴 파일에는 두 키가 없다. 그 사용자도 켜짐을 받는다.
    write_json(
        &path,
        json!({
            "version": 1,
            "onboardingSeenVersion": 1,
            "lanDiscovery": "on",
            "pictureInPicture": false
        }),
    );

    let store = SettingsStore::load(path.clone()).expect("불러오기");

    assert!(store.settings().swap_ctrl_cmd);
    assert!(store.settings().input_source_key);
    // 나머지 값은 그대로 읽고, 멀쩡한 파일을 백업으로 옮기지 않는다.
    assert!(!store.settings().picture_in_picture);
    assert_eq!(store.settings().lan_discovery, LanDiscovery::On);
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());
}

#[test]
fn key_setting_value_that_is_not_a_boolean_falls_back_to_on() {
    let unknown = [
        json!("false"),
        json!("off"),
        json!(0),
        json!(null),
        json!([false]),
        json!({ "enabled": false }),
    ];
    for switch in &KEY_SWITCHES {
        let field = switch.field;
        for value in &unknown {
            let dir = tempfile::tempdir().expect("임시 폴더");
            let path = settings_path(&dir);
            write_json(
                &path,
                json!({ "version": 1, "lanDiscovery": "off", field: value.clone() }),
            );

            let store = SettingsStore::load(path.clone()).expect("불러오기");

            assert!((switch.read)(&store.settings()), "{field} {value}");
            // 그 필드만 기본값으로 두고 나머지는 읽는다. 파일을 백업으로 옮기지 않는다.
            assert_eq!(store.settings().lan_discovery, LanDiscovery::Off);
            assert!(!with_suffix(&path, BACKUP_SUFFIX).exists(), "{field}");
        }
    }
}

#[test]
fn failed_key_setting_write_keeps_the_previous_value_in_memory() {
    for switch in &KEY_SWITCHES {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        let mut store = SettingsStore::load(path.clone()).expect("불러오기");
        // 파일 자리에 폴더를 두면 이름 바꾸기가 실패한다.
        fs::create_dir(&path).expect("폴더 만들기");

        let result = (switch.write)(&mut store, false);

        assert!(matches!(result, Err(StoreError::Io { .. })));
        assert!((switch.read)(&store.settings()), "{}", switch.field);
    }
}

#[test]
fn settings_survive_a_round_trip() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    let chosen = other_than_default(Platform::current());
    store.set_lan_discovery(LanDiscovery::On).expect("저장");
    store.mark_onboarding_seen().expect("저장");
    store.set_viewer_window(chosen).expect("저장");
    store.set_picture_in_picture(false).expect("저장");
    store.set_swap_ctrl_cmd(false).expect("저장");
    store.set_input_source_key(false).expect("저장");

    let reloaded = SettingsStore::load(path).expect("다시 불러오기");
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::On);
    assert_eq!(reloaded.settings().viewer_window, chosen);
    assert!(!reloaded.settings().picture_in_picture);
    assert!(!reloaded.settings().swap_ctrl_cmd);
    assert!(!reloaded.settings().input_source_key);
    assert_eq!(
        reloaded.settings().onboarding_seen_version,
        ONBOARDING_VERSION
    );
    assert!(reloaded.settings().onboarding_seen());
}

#[test]
fn file_has_a_version_and_camel_case_fields() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    store.set_lan_discovery(LanDiscovery::Off).expect("저장");

    // 창을 여는 방식은 고른 적이 없어서 적지 않는다.
    assert_eq!(
        read_json(&path),
        json!({
            "version": 1,
            "onboardingSeenVersion": 0,
            "lanDiscovery": "off",
            "pictureInPicture": true,
            "swapCtrlCmd": true,
            "inputSourceKey": true
        })
    );
    store
        .set_viewer_window(ViewerWindowMode::Fullscreen)
        .expect("저장");
    assert_eq!(
        read_json(&path),
        json!({
            "version": 1,
            "onboardingSeenVersion": 0,
            "lanDiscovery": "off",
            "viewerWindow": "fullscreen",
            "pictureInPicture": true,
            "swapCtrlCmd": true,
            "inputSourceKey": true
        })
    );
}

#[test]
fn file_written_before_the_viewer_window_setting_gets_the_platform_default() {
    // 이 설정이 생기기 전에 쓰인 파일에는 키가 없다. 그 사용자도 플랫폼의 기본값을 받는다.
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    write_json(
        &path,
        json!({ "version": 1, "onboardingSeenVersion": 1, "lanDiscovery": "on" }),
    );

    let store = SettingsStore::load_on(path.clone(), Platform::Macos).expect("불러오기");
    let on_windows = SettingsStore::load_on(path.clone(), Platform::Windows).expect("불러오기");

    assert_eq!(store.settings().viewer_window, ViewerWindowMode::Maximized);
    assert_eq!(
        on_windows.settings().viewer_window,
        ViewerWindowMode::Maximized
    );
    // 나머지 값은 그대로 읽고, 멀쩡한 파일을 백업으로 옮기지 않는다.
    assert_eq!(store.settings().lan_discovery, LanDiscovery::On);
    assert!(store.settings().onboarding_seen());
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());
}

#[test]
fn viewer_window_change_is_written_and_keeps_the_other_settings() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    write_json(
        &path,
        json!({ "version": 1, "onboardingSeenVersion": 1, "lanDiscovery": "off" }),
    );
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");

    store
        .set_viewer_window(ViewerWindowMode::Window)
        .expect("저장");

    assert_eq!(
        read_json(&path),
        json!({
            "version": 1,
            "onboardingSeenVersion": 1,
            "lanDiscovery": "off",
            "viewerWindow": "window",
            "pictureInPicture": true,
            "swapCtrlCmd": true,
            "inputSourceKey": true
        })
    );
    store
        .set_viewer_window(ViewerWindowMode::Maximized)
        .expect("저장");
    assert_eq!(read_json(&path)["viewerWindow"], json!("maximized"));
    // 다시 전체 화면으로 돌려도 파일에 남는다.
    store
        .set_viewer_window(ViewerWindowMode::Fullscreen)
        .expect("저장");
    let reloaded = SettingsStore::load(path).expect("다시 불러오기");
    assert_eq!(
        reloaded.settings().viewer_window,
        ViewerWindowMode::Fullscreen
    );
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Off);
}

#[test]
fn failed_viewer_window_write_keeps_the_previous_value_in_memory() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load_on(path.clone(), Platform::Macos).expect("불러오기");
    // 파일 자리에 폴더를 두면 이름 바꾸기가 실패한다.
    fs::create_dir(&path).expect("폴더 만들기");

    let result = store.set_viewer_window(ViewerWindowMode::Window);

    assert!(matches!(result, Err(StoreError::Io { .. })));
    assert_eq!(store.settings().viewer_window, ViewerWindowMode::Maximized);
}

#[test]
fn write_leaves_no_temporary_file_and_creates_missing_folders() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = dir.path().join("nested").join("settings.json");
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    store.mark_onboarding_seen().expect("저장");
    assert!(path.is_file());
    assert!(!with_suffix(&path, TEMP_SUFFIX).exists());
}

#[test]
fn unchanged_value_is_not_written() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    store.set_lan_discovery(LanDiscovery::Ask).expect("저장");
    store.set_picture_in_picture(true).expect("저장");
    store.set_swap_ctrl_cmd(true).expect("저장");
    store.set_input_source_key(true).expect("저장");
    assert!(!path.exists());

    // 이미 고른 값을 다시 골라도 쓰지 않는다. 파일을 치워 두고 다시 생기는지로 확인한다.
    store
        .set_viewer_window(ViewerWindowMode::Window)
        .expect("저장");
    fs::remove_file(&path).expect("지우기");
    store
        .set_viewer_window(ViewerWindowMode::Window)
        .expect("저장");
    assert!(!path.exists());
}

#[test]
fn failed_write_keeps_the_previous_value_in_memory() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    let mut store = SettingsStore::load(path.clone()).expect("불러오기");
    // 파일 자리에 폴더를 두면 이름 바꾸기가 실패한다.
    fs::create_dir(&path).expect("폴더 만들기");

    let result = store.set_lan_discovery(LanDiscovery::On);
    assert!(matches!(result, Err(StoreError::Io { .. })));
    assert_eq!(store.settings().lan_discovery, LanDiscovery::Ask);
    assert!(!with_suffix(&path, TEMP_SUFFIX).exists());
}

#[test]
fn corrupt_file_is_moved_to_bak_and_defaults_are_used() {
    for content in ["not json", "[]", "\"on\"", ""] {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        fs::write(&path, content).expect("쓰기");

        let store = SettingsStore::load(path.clone()).expect("불러오기");
        assert_eq!(store.settings(), AppSettings::default(), "{content}");
        assert!(!path.exists(), "{content}");
        let backup = with_suffix(&path, BACKUP_SUFFIX);
        assert_eq!(fs::read_to_string(backup).expect("백업"), content);
    }
}

#[test]
fn unreadable_file_does_not_stop_the_start_and_defaults_are_used() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    // 파일 자리에 폴더가 있으면 읽기가 「없음」도 「깨짐」도 아닌 오류로 끝난다(권한 오류와 같은 갈래).
    fs::create_dir(&path).expect("폴더 만들기");
    assert!(matches!(
        SettingsStore::load(path.clone()),
        Err(StoreError::Io { .. })
    ));

    let store = SettingsStore::load_or_default(path.clone());

    assert_eq!(store.settings(), AppSettings::default());
    // 읽지 못한 것은 건드리지 않는다.
    assert!(path.is_dir());
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());
}

#[test]
fn load_or_default_reads_a_healthy_or_missing_file_like_load() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    assert_eq!(
        SettingsStore::load_or_default(path.clone()).settings(),
        AppSettings::default()
    );
    assert!(!path.exists());

    write_json(&path, json!({ "version": 1, "lanDiscovery": "off" }));
    let mut store = SettingsStore::load_or_default(path.clone());
    assert_eq!(store.settings().lan_discovery, LanDiscovery::Off);
    // 같은 파일에 이어서 쓴다.
    store.mark_onboarding_seen().expect("저장");
    let reloaded = SettingsStore::load(path).expect("다시 불러오기");
    assert!(reloaded.settings().onboarding_seen());
    assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::Off);
}

#[test]
fn file_from_a_newer_version_is_backed_up_instead_of_overwritten() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    write_json(&path, json!({ "version": 99, "lanDiscovery": "on" }));

    let store = SettingsStore::load(path.clone()).expect("불러오기");
    assert_eq!(store.settings(), AppSettings::default());
    assert!(with_suffix(&path, BACKUP_SUFFIX).is_file());
}

#[test]
fn unknown_or_missing_fields_fall_back_one_by_one() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = settings_path(&dir);
    write_json(
        &path,
        json!({
            "onboardingSeenVersion": 3,
            "lanDiscovery": "sometimes",
            "viewerWindow": "window",
            "extra": true
        }),
    );
    let store = SettingsStore::load(path.clone()).expect("불러오기");
    assert_eq!(store.settings().onboarding_seen_version, 3);
    assert_eq!(store.settings().lan_discovery, LanDiscovery::Ask);
    assert_eq!(store.settings().viewer_window, ViewerWindowMode::Window);
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());

    write_json(&path, json!({ "version": 1, "lanDiscovery": "on" }));
    let store = SettingsStore::load(path).expect("불러오기");
    assert_eq!(store.settings().onboarding_seen_version, 0);
    assert_eq!(store.settings().lan_discovery, LanDiscovery::On);
}

#[test]
fn viewer_window_value_this_build_does_not_know_falls_back_to_the_platform_default() {
    // 세 값 말고는 모르는 값이다. 대소문자가 다른 것, 글자가 아닌 것도 마찬가지다. `maximized` 를 모르던 앞선
    // 빌드도 그 값을 이렇게 읽는다.
    let unknown = [
        json!("minimized"),
        json!("Maximized"),
        json!("Window"),
        json!("FULLSCREEN"),
        json!(""),
        json!(1),
        json!(true),
        json!(null),
        json!({ "mode": "window" }),
    ];
    for value in unknown {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        write_json(
            &path,
            json!({ "version": 1, "lanDiscovery": "off", "viewerWindow": value.clone() }),
        );

        let store = SettingsStore::load_on(path.clone(), Platform::Macos).expect("불러오기");
        // 기본값이 다른 플랫폼에서도 읽는다. 한쪽만 보면 「Maximized」를 `maximized` 로 읽어도 알아채지 못한다.
        let on_android = SettingsStore::load_on(path.clone(), Platform::Android).expect("불러오기");

        assert_eq!(
            store.settings().viewer_window,
            ViewerWindowMode::Maximized,
            "{value}"
        );
        assert_eq!(
            on_android.settings().viewer_window,
            ViewerWindowMode::Window,
            "{value}"
        );
        // 그 필드만 기본값으로 두고 나머지는 읽는다. 파일을 백업으로 옮기지 않는다.
        assert_eq!(store.settings().lan_discovery, LanDiscovery::Off, "{value}");
        assert!(!with_suffix(&path, BACKUP_SUFFIX).exists(), "{value}");
    }
}

#[test]
fn older_onboarding_version_counts_as_not_seen() {
    let seen = |version: u32| {
        AppSettings {
            onboarding_seen_version: version,
            ..AppSettings::default()
        }
        .onboarding_seen()
    };
    assert!(!seen(0));
    assert!(seen(ONBOARDING_VERSION));
    assert!(seen(ONBOARDING_VERSION + 1));
}
