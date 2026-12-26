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
const SWAP_CTRL_CMD_FIELD: &str = "swapCtrlCmd";
const INPUT_SOURCE_KEY_FIELD: &str = "inputSourceKey";

/// 작은 창(PIP)으로 남기기는 끄기 전까지 켜져 있다.
const PICTURE_IN_PICTURE_DEFAULT: bool = true;
/// Ctrl 과 Cmd 맞바꾸기는 끄기 전까지 켜져 있다.
const SWAP_CTRL_CMD_DEFAULT: bool = true;
/// Caps Lock 으로 Mac 의 입력 소스 바꾸기는 끄기 전까지 켜져 있다.
const INPUT_SOURCE_KEY_DEFAULT: bool = true;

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
    /// 데스크톱에서 Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지. 끄기 전까지 켜져 있다.
    /// 다음에 만드는 원격 화면 창부터 쓰인다.
    pub swap_ctrl_cmd: bool,
    /// Mac 의 입력 소스 전환 키를 쓸지. Windows 는 Caps Lock 과 한/영 키를 Control+Space 로 바꿔 보낼지, macOS 는
    /// 조종받는 동안 그 키로 입력 소스를 바꿀지다. 끄기 전까지 켜져 있다.
    /// 다음에 만드는 원격 화면 창부터 쓰인다.
    pub input_source_key: bool,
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
/// 원격 화면 창을 여는 방식은 사용자가 고른 적이 있을 때만 적는다. 고르지 않은 값을 적어 두면
/// 그것이 고른 값처럼 남아, 뒤에 기본값이 달라져도 따라오지 못한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredSettings {
    version: u32,
    onboarding_seen_version: u32,
    lan_discovery: LanDiscovery,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewer_window: Option<ViewerWindowMode>,
    picture_in_picture: bool,
    swap_ctrl_cmd: bool,
    input_source_key: bool,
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
            swap_ctrl_cmd: SWAP_CTRL_CMD_DEFAULT,
            input_source_key: INPUT_SOURCE_KEY_DEFAULT,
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
            swap_ctrl_cmd: self.swap_ctrl_cmd,
            input_source_key: self.input_source_key,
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
    /// 원격 화면 창을 여는 방식, 작은 창으로 남길지, 키를 바꿔 보낼지뿐이라, 그것 때문에 앱이 뜨지 않는 것보다
    /// 기본값으로 뜨는 편이 낫다. 읽지 못한 파일은 건드리지 않는다.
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

    /// Mac 과 Windows·Linux 사이를 조종할 때 Ctrl 과 Cmd 를 맞바꿔 보낼지 정한다. 다음에 만드는 창부터 쓰인다.
    pub fn set_swap_ctrl_cmd(&mut self, enabled: bool) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            swap_ctrl_cmd: enabled,
            ..self.stored
        })
    }

    /// Mac 을 조종할 때 Caps Lock 과 한/영 키로 Mac 의 입력 소스를 바꿀지 정한다. 다음에 만드는 창부터 쓰인다.
    pub fn set_input_source_key(&mut self, enabled: bool) -> Result<(), StoreError> {
        self.commit(StoredSettings {
            input_source_key: enabled,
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
        swap_ctrl_cmd: known_value(&root, SWAP_CTRL_CMD_FIELD).unwrap_or(unset.swap_ctrl_cmd),
        input_source_key: known_value(&root, INPUT_SOURCE_KEY_FIELD)
            .unwrap_or(unset.input_source_key),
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
mod tests;
