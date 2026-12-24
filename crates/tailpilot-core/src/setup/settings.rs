//! 앱 설정(`settings.json`). `hosts.json` 옆에 둔다.
//!
//! 쓰는 방식과 깨진 파일을 다루는 방식은 호스트 저장소와 같다.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

use super::{LanDiscovery, ONBOARDING_VERSION};
use crate::lenient::u32_field;
use crate::store::StoreError;
use crate::store::file::{move_to_backup, read_if_exists, write_atomically};

/// 파일 형식 버전. 필드 뜻이 바뀌면 올린다.
const FORMAT_VERSION: u32 = 1;
const VERSION_FIELD: &str = "version";
const ONBOARDING_FIELD: &str = "onboardingSeenVersion";
const LAN_DISCOVERY_FIELD: &str = "lanDiscovery";

/// 저장하는 설정값.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AppSettings {
    /// 사용자가 본 「시작하기 전에」 안내의 버전. 본 적이 없으면 0.
    pub onboarding_seen_version: u32,
    pub lan_discovery: LanDiscovery,
}

impl AppSettings {
    /// 지금 버전의 안내를 이미 보았는가.
    pub fn onboarding_seen(&self) -> bool {
        self.onboarding_seen_version >= ONBOARDING_VERSION
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredSettings {
    version: u32,
    onboarding_seen_version: u32,
    lan_discovery: LanDiscovery,
}

/// 설정과 그 파일.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    settings: AppSettings,
}

impl SettingsStore {
    /// 파일을 읽는다. 파일이 없으면 기본값이고, 깨진 파일은 `.bak` 으로 옮기고 기본값으로 시작한다.
    pub fn load(path: PathBuf) -> Result<Self, StoreError> {
        let settings = match read_if_exists(&path)? {
            None => AppSettings::default(),
            Some(bytes) => match decode(&bytes) {
                Ok(settings) => settings,
                Err(reason) => {
                    move_to_backup(&path, &reason)?;
                    AppSettings::default()
                }
            },
        };
        Ok(Self { path, settings })
    }

    /// 지금 설정값.
    pub fn settings(&self) -> AppSettings {
        self.settings
    }

    /// 같은 네트워크 검색 설정을 바꾼다.
    pub fn set_lan_discovery(&mut self, mode: LanDiscovery) -> Result<(), StoreError> {
        self.commit(AppSettings {
            lan_discovery: mode,
            ..self.settings
        })
    }

    /// 지금 버전의 안내를 본 것으로 적는다.
    pub fn mark_onboarding_seen(&mut self) -> Result<(), StoreError> {
        self.commit(AppSettings {
            onboarding_seen_version: ONBOARDING_VERSION,
            ..self.settings
        })
    }

    /// 파일에 먼저 쓰고, 성공했을 때만 메모리의 값을 바꾼다. 바뀐 것이 없으면 쓰지 않는다.
    fn commit(&mut self, next: AppSettings) -> Result<(), StoreError> {
        if next == self.settings {
            return Ok(());
        }
        write_atomically(&self.path, &encode(next)?)?;
        self.settings = next;
        Ok(())
    }
}

/// 파일 내용을 설정으로 바꾼다. 필드 하나가 없거나 모르는 값이면 그 필드만 기본값으로 둔다.
fn decode(bytes: &[u8]) -> Result<AppSettings, String> {
    let root: Value = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if !root.is_object() {
        return Err("최상위 값이 객체가 아닙니다".to_string());
    }
    let version = u32_field(&root, VERSION_FIELD).unwrap_or(FORMAT_VERSION);
    if version > FORMAT_VERSION {
        return Err(format!("알 수 없는 형식 버전 {version}"));
    }
    let defaults = AppSettings::default();
    Ok(AppSettings {
        onboarding_seen_version: u32_field(&root, ONBOARDING_FIELD)
            .unwrap_or(defaults.onboarding_seen_version),
        lan_discovery: root
            .get(LAN_DISCOVERY_FIELD)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or(defaults.lan_discovery),
    })
}

fn encode(settings: AppSettings) -> Result<Vec<u8>, StoreError> {
    let file = StoredSettings {
        version: FORMAT_VERSION,
        onboarding_seen_version: settings.onboarding_seen_version,
        lan_discovery: settings.lan_discovery,
    };
    serde_json::to_vec_pretty(&file).map_err(|error| StoreError::Serialize(error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::store::file::{BACKUP_SUFFIX, TEMP_SUFFIX, with_suffix};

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
        let store = SettingsStore::load(path.clone()).expect("불러오기");
        assert_eq!(
            store.settings(),
            AppSettings {
                onboarding_seen_version: 0,
                lan_discovery: LanDiscovery::Ask,
            }
        );
        assert!(!store.settings().onboarding_seen());
        assert!(!path.exists());
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = settings_path(&dir);
        let mut store = SettingsStore::load(path.clone()).expect("불러오기");
        store.set_lan_discovery(LanDiscovery::On).expect("저장");
        store.mark_onboarding_seen().expect("저장");

        let reloaded = SettingsStore::load(path).expect("다시 불러오기");
        assert_eq!(reloaded.settings().lan_discovery, LanDiscovery::On);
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

        let written: Value = serde_json::from_slice(&fs::read(&path).expect("읽기")).expect("JSON");
        assert_eq!(
            written,
            json!({ "version": 1, "onboardingSeenVersion": 0, "lanDiscovery": "off" })
        );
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
            json!({ "onboardingSeenVersion": 3, "lanDiscovery": "sometimes", "extra": true }),
        );
        let store = SettingsStore::load(path.clone()).expect("불러오기");
        assert_eq!(store.settings().onboarding_seen_version, 3);
        assert_eq!(store.settings().lan_discovery, LanDiscovery::Ask);
        assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());

        write_json(&path, json!({ "version": 1, "lanDiscovery": "on" }));
        let store = SettingsStore::load(path).expect("불러오기");
        assert_eq!(store.settings().onboarding_seen_version, 0);
        assert_eq!(store.settings().lan_discovery, LanDiscovery::On);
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
