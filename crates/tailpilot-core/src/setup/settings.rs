//! 앱 설정(`settings.json`). `hosts.json` 옆에 둔다.
//!
//! 쓰는 방식과 깨진 파일을 다루는 방식은 호스트 저장소와 같다.

use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{LanDiscovery, ONBOARDING_VERSION, ViewerWindowMode};
use crate::lenient::u32_field;
use crate::platform::Platform;
use crate::store::StoreError;
use crate::store::file::{move_to_backup, read_if_exists, write_atomically};

/// 파일 형식 버전. 필드 뜻이 바뀌면 올린다.
const FORMAT_VERSION: u32 = 1;
const VERSION_FIELD: &str = "version";
const ONBOARDING_FIELD: &str = "onboardingSeenVersion";
const LAN_DISCOVERY_FIELD: &str = "lanDiscovery";
const VIEWER_WINDOW_FIELD: &str = "viewerWindow";
const PICTURE_IN_PICTURE_FIELD: &str = "pictureInPicture";

/// 작은 창(PIP)으로 남기기는 끄기 전까지 켜져 있다.
const PICTURE_IN_PICTURE_DEFAULT: bool = true;

/// 앱이 쓰는 설정값. 사용자가 고르지 않은 칸은 기본값으로 채워져 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSettings {
    /// 사용자가 본 「시작하기 전에」 안내의 버전. 본 적이 없으면 0.
    pub onboarding_seen_version: u32,
    pub lan_discovery: LanDiscovery,
    /// 데스크톱에서 새 원격 화면 창을 여는 방식. 고른 적이 없으면 플랫폼의 기본값이다
    /// ([`ViewerWindowMode::default_for`]).
    pub viewer_window: ViewerWindowMode,
    /// Android 에서 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지. 끄기 전까지 켜져 있다.
    pub picture_in_picture: bool,
}

impl AppSettings {
    /// `platform` 에서 아무것도 고르지 않았을 때의 값.
    pub fn defaults_for(platform: Platform) -> Self {
        StoredSettings::default().resolve(platform)
    }

    /// 지금 버전의 안내를 이미 보았는가.
    pub fn onboarding_seen(&self) -> bool {
        self.onboarding_seen_version >= ONBOARDING_VERSION
    }
}

/// 이 빌드가 도는 플랫폼에서 아무것도 고르지 않았을 때의 값.
impl Default for AppSettings {
    fn default() -> Self {
        Self::defaults_for(Platform::current())
    }
}

/// 파일에 적는 값.
///
/// 원격 화면 창을 여는 방식은 사용자가 고른 적이 있을 때만 적는다. 기본값이 플랫폼마다 달라서,
/// 고르지 않은 값을 적어 두면 그것이 고른 값처럼 남는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredSettings {
    version: u32,
    onboarding_seen_version: u32,
    lan_discovery: LanDiscovery,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewer_window: Option<ViewerWindowMode>,
    picture_in_picture: bool,
}

/// 아무것도 고르지 않은 상태.
impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            onboarding_seen_version: 0,
            lan_discovery: LanDiscovery::default(),
            viewer_window: None,
            picture_in_picture: PICTURE_IN_PICTURE_DEFAULT,
        }
    }
}

impl StoredSettings {
    /// 고르지 않은 칸을 `platform` 의 기본값으로 채운다.
    fn resolve(self, platform: Platform) -> AppSettings {
        AppSettings {
            onboarding_seen_version: self.onboarding_seen_version,
            lan_discovery: self.lan_discovery,
            viewer_window: self
                .viewer_window
                .unwrap_or(ViewerWindowMode::default_for(platform)),
            picture_in_picture: self.picture_in_picture,
        }
    }
}

/// 설정과 그 파일.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    /// 고르지 않은 칸의 기본값을 정하는 플랫폼.
    platform: Platform,
    stored: StoredSettings,
}

impl SettingsStore {
    /// 파일을 읽는다. 파일이 없으면 기본값이고, 깨진 파일은 `.bak` 으로 옮기고 기본값으로 시작한다.
    pub fn load(path: PathBuf) -> Result<Self, StoreError> {
        Self::load_on(path, Platform::current())
    }

    /// [`Self::load`] 와 같되, 고르지 않은 칸의 기본값을 `platform` 의 것으로 채운다.
    fn load_on(path: PathBuf, platform: Platform) -> Result<Self, StoreError> {
        let stored = match read_if_exists(&path)? {
            None => StoredSettings::default(),
            Some(bytes) => match decode(&bytes) {
                Ok(stored) => stored,
                Err(reason) => {
                    move_to_backup(&path, &reason)?;
                    StoredSettings::default()
                }
            },
        };
        Ok(Self {
            path,
            platform,
            stored,
        })
    }

    /// 파일을 읽되, 읽지 못해도 기본값으로 시작한다. 앱을 켤 때 쓴다.
    ///
    /// 파일이 없거나 깨진 경우는 [`Self::load`] 가 이미 다룬다. 여기서 더 다루는 것은 그 밖의 실패
    /// (권한이 없다, `.bak` 으로 옮기지 못했다)다. 설정은 안내를 봤는지, 같은 네트워크 검색 여부,
    /// 원격 화면 창을 여는 방식, 작은 창으로 남길지뿐이라, 그것 때문에 앱이 뜨지 않는 것보다 기본값으로
    /// 뜨는 편이 낫다. 읽지 못한 파일은 건드리지 않는다.
    /// 나중에 설정을 바꾸면 같은 경로에 쓰기를 시도하고, 그것도 실패하면 그때 오류로 알린다.
    pub fn load_or_default(path: PathBuf) -> Self {
        Self::load(path.clone()).unwrap_or_else(|error| {
            log::error!("설정 파일을 읽지 못해 기본값으로 시작합니다: {error}");
            Self {
                path,
                platform: Platform::current(),
                stored: StoredSettings::default(),
            }
        })
    }

    /// 지금 설정값. 고르지 않은 칸은 기본값으로 채워져 있다.
    pub fn settings(&self) -> AppSettings {
        self.stored.resolve(self.platform)
    }

    /// 같은 네트워크 검색 설정을 바꾼다.
    pub fn set_lan_discovery(&mut self, mode: LanDiscovery) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            lan_discovery: mode,
            ..self.stored
        })
    }

    /// 새 원격 화면 창을 여는 방식을 고른다. 다음에 만드는 창부터 쓰인다.
    /// 기본값과 같은 값이어도 고른 것으로 적어, 뒤에 기본값이 달라져도 고른 값이 남게 한다.
    pub fn set_viewer_window(&mut self, mode: ViewerWindowMode) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            viewer_window: Some(mode),
            ..self.stored
        })
    }

    /// 원격 화면을 보다가 앱을 벗어나면 작은 창(PIP)으로 남길지 정한다.
    pub fn set_picture_in_picture(&mut self, enabled: bool) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            picture_in_picture: enabled,
            ..self.stored
        })
    }

    /// 지금 버전의 안내를 본 것으로 적는다.
    pub fn mark_onboarding_seen(&mut self) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            onboarding_seen_version: ONBOARDING_VERSION,
            ..self.stored
        })
    }

    /// 파일에 먼저 쓰고, 성공했을 때만 메모리의 값을 바꾼다. 바뀐 것이 없으면 쓰지 않는다.
    fn commit(&mut self, next: StoredSettings) -> Result<(), StoreError> {
        if next == self.stored {
            return Ok(());
        }
        write_atomically(&self.path, &encode(next)?)?;
        self.stored = next;
        Ok(())
    }
}

/// 파일 내용을 읽는다. 필드 하나가 없거나 모르는 값이면 그 필드만 고르지 않은 것으로 둔다.
fn decode(bytes: &[u8]) -> Result<StoredSettings, String> {
    let root: Value = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if !root.is_object() {
        return Err("최상위 값이 객체가 아닙니다".to_string());
    }
    let version = u32_field(&root, VERSION_FIELD).unwrap_or(FORMAT_VERSION);
    if version > FORMAT_VERSION {
        return Err(format!("알 수 없는 형식 버전 {version}"));
    }
    let unset = StoredSettings::default();
    Ok(StoredSettings {
        version: FORMAT_VERSION,
        onboarding_seen_version: u32_field(&root, ONBOARDING_FIELD)
            .unwrap_or(unset.onboarding_seen_version),
        lan_discovery: known_value(&root, LAN_DISCOVERY_FIELD).unwrap_or(unset.lan_discovery),
        viewer_window: known_value(&root, VIEWER_WINDOW_FIELD),
        picture_in_picture: known_value(&root, PICTURE_IN_PICTURE_FIELD)
            .unwrap_or(unset.picture_in_picture),
    })
}

/// 정해진 값 가운데 하나를 고르는 필드. 키가 없거나 이 빌드가 모르는 값이면 `None` 이다.
fn known_value<T: DeserializeOwned>(root: &Value, key: &str) -> Option<T> {
    root.get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

fn encode(stored: StoredSettings) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec_pretty(&stored).map_err(|error| StoreError::Serialize(error.to_string()))
}

#[cfg(test)]
mod tests {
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
            ViewerWindowMode::Window => ViewerWindowMode::Fullscreen,
        }
    }

    fn settings_path(dir: &tempfile::TempDir) -> PathBuf {
        dir.path().join("settings.json")
    }

    fn write_json(path: &Path, value: Value) {
        fs::write(path, value.to_string()).expect("쓰기");
    }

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
                viewer_window: ViewerWindowMode::Fullscreen,
                picture_in_picture: true,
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
    fn new_viewer_windows_open_in_fullscreen_on_macos_and_in_a_window_elsewhere() {
        // Windows 의 전체 화면은 제목 막대가 없는 창이라, 고르지 않은 사용자에게는 창으로 연다.
        assert_eq!(
            ViewerWindowMode::default_for(Platform::Macos),
            ViewerWindowMode::Fullscreen
        );
        for platform in [
            Platform::Windows,
            Platform::Linux,
            Platform::Android,
            Platform::Ios,
        ] {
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
            for chosen in [ViewerWindowMode::Fullscreen, ViewerWindowMode::Window] {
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
        assert_eq!(read_json(&path)["viewerWindow"], json!("window"));
        // 그 뒤에 다른 설정을 바꿔도 남는다.
        store.set_lan_discovery(LanDiscovery::On).expect("저장");
        assert_eq!(read_json(&path)["viewerWindow"], json!("window"));
        let on_macos = SettingsStore::load_on(path, Platform::Macos).expect("다시");
        assert_eq!(on_macos.settings().viewer_window, ViewerWindowMode::Window);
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
    fn settings_survive_a_round_trip() {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        let mut store = SettingsStore::load(path.clone()).expect("불러오기");
        let chosen = other_than_default(Platform::current());
        store.set_lan_discovery(LanDiscovery::On).expect("저장");
        store.mark_onboarding_seen().expect("저장");
        store.set_viewer_window(chosen).expect("저장");
        store.set_picture_in_picture(false).expect("저장");

        let reloaded = SettingsStore::load(path).expect("다시 불러오기");
        assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::On);
        assert_eq!(reloaded.settings().viewer_window, chosen);
        assert!(!reloaded.settings().picture_in_picture);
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
                "pictureInPicture": true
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
                "pictureInPicture": true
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

        assert_eq!(store.settings().viewer_window, ViewerWindowMode::Fullscreen);
        assert_eq!(
            on_windows.settings().viewer_window,
            ViewerWindowMode::Window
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
                "pictureInPicture": true
            })
        );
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
        assert_eq!(store.settings().viewer_window, ViewerWindowMode::Fullscreen);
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
        // 두 값 말고는 모르는 값이다. 대소문자가 다른 것, 글자가 아닌 것도 마찬가지다.
        let unknown = [
            json!("maximized"),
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
            let on_windows =
                SettingsStore::load_on(path.clone(), Platform::Windows).expect("불러오기");

            assert_eq!(
                store.settings().viewer_window,
                ViewerWindowMode::Fullscreen,
                "{value}"
            );
            assert_eq!(
                on_windows.settings().viewer_window,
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
}
