//! 저장된 호스트 목록(`hosts.json`).
//!
//! 토큰은 저장하지 않는다. LAN 모드 인증은 호스트가 WebView 에 심는 1년짜리 쿠키가 기억한다.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::address::{AddressError, HostAddress};
use crate::lenient::non_empty;

/// 파일 형식 버전. 필드 뜻이 바뀌면 올린다.
const FORMAT_VERSION: u32 = 1;
/// 깨진 파일을 옮겨 둘 때 파일 이름 뒤에 붙이는 말.
const BACKUP_SUFFIX: &str = ".bak";
/// 쓰는 도중의 임시 파일 이름 뒤에 붙이는 말.
const TEMP_SUFFIX: &str = ".tmp";

/// 저장된 호스트 한 대.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHost {
    /// 장치 id. `HostAddress::origin()` 모양이다.
    pub origin: String,
    /// 사용자가 붙인 이름.
    #[serde(default)]
    pub alias: Option<String>,
    /// 호스트가 마지막으로 알려준 이름.
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub os: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
    /// 사용자가 주소를 직접 넣어 추가했는가.
    #[serde(default)]
    pub added_manually: bool,
    /// 마지막으로 Viewer 를 연 시각(unix 초).
    #[serde(default)]
    pub last_connected_at: Option<u64>,
}

/// 저장소 오류.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("저장 파일을 읽거나 쓰지 못했습니다({}): {source}", .path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("저장할 내용을 만들지 못했습니다: {0}")]
    Serialize(String),
    #[error("저장할 주소가 올바르지 않습니다: {0}")]
    InvalidOrigin(#[from] AddressError),
}

#[derive(Deserialize)]
struct StoredFile {
    #[serde(default = "default_version")]
    version: u32,
    /// 항목을 하나씩 따로 해석한다. 한 항목이 잘못되어도 나머지 호스트는 살린다.
    #[serde(default)]
    hosts: Vec<serde_json::Value>,
}

/// 파일을 해석한 결과.
struct Decoded {
    hosts: Vec<SavedHost>,
    /// 읽지 못해 버린 항목 수(형식 오류, 잘못된 주소, 겹치는 주소).
    skipped: usize,
}

#[derive(Serialize)]
struct StoredFileRef<'a> {
    version: u32,
    hosts: &'a [SavedHost],
}

fn default_version() -> u32 {
    FORMAT_VERSION
}

/// 호스트 목록과 그 파일.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    hosts: Vec<SavedHost>,
}

impl Store {
    /// 파일을 읽는다. 파일이 없으면 빈 목록이고, 깨진 파일은 `.bak` 으로 옮기고 빈 목록으로 시작한다.
    ///
    /// 일부 항목만 읽지 못하면 나머지는 살리고, 원본을 `.bak` 으로 복사해 둔다.
    /// 다음에 저장할 때 읽지 못한 항목이 파일에서 사라지기 때문이다.
    pub fn load(path: PathBuf) -> Result<Self, StoreError> {
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    path,
                    hosts: Vec::new(),
                });
            }
            Err(error) => return Err(io_error(&path, error)),
        };
        let hosts = match decode(&bytes) {
            Ok(decoded) => {
                if decoded.skipped > 0 {
                    keep_copy_of_original(&path, decoded.skipped);
                }
                decoded.hosts
            }
            Err(reason) => {
                let backup = with_suffix(&path, BACKUP_SUFFIX);
                log::warn!(
                    "저장 파일을 읽을 수 없어 {} 으로 옮기고 빈 목록으로 시작합니다: {reason}",
                    backup.display()
                );
                fs::rename(&path, &backup).map_err(|error| io_error(&path, error))?;
                Vec::new()
            }
        };
        Ok(Self { path, hosts })
    }

    /// 저장된 호스트 전체. 추가한 순서다.
    pub fn hosts(&self) -> &[SavedHost] {
        &self.hosts
    }

    /// origin 으로 찾는다. 대소문자와 끝의 `/` 는 가리지 않는다.
    pub fn get(&self, origin: &str) -> Option<&SavedHost> {
        let key = lookup_key(origin);
        self.hosts.iter().find(|host| host.origin == key)
    }

    /// 추가하거나, 같은 origin 이 있으면 바꾼다.
    pub fn upsert(&mut self, host: SavedHost) -> Result<(), StoreError> {
        let host = sanitize(host)?;
        let mut next = self.hosts.clone();
        match next.iter_mut().find(|saved| saved.origin == host.origin) {
            Some(slot) => *slot = host,
            None => next.push(host),
        }
        self.commit(next)
    }

    /// 지운다. 없던 주소면 `false`.
    pub fn remove(&mut self, origin: &str) -> Result<bool, StoreError> {
        let key = lookup_key(origin);
        let next: Vec<SavedHost> = self
            .hosts
            .iter()
            .filter(|host| host.origin != key)
            .cloned()
            .collect();
        if next.len() == self.hosts.len() {
            return Ok(false);
        }
        self.commit(next).map(|()| true)
    }

    /// 별칭을 바꾼다. `None` 이나 빈 문자열이면 지운다. 없던 주소면 `false`.
    pub fn set_alias(&mut self, origin: &str, alias: Option<String>) -> Result<bool, StoreError> {
        let alias = alias.as_deref().and_then(non_empty);
        self.update(origin, |host| SavedHost {
            alias: alias.clone(),
            ..host.clone()
        })
    }

    /// 마지막 접속 시각을 적는다. 없던 주소면 `false`.
    pub fn touch_connected(&mut self, origin: &str, now_unix: u64) -> Result<bool, StoreError> {
        self.update(origin, |host| SavedHost {
            last_connected_at: Some(now_unix),
            ..host.clone()
        })
    }

    fn update(
        &mut self,
        origin: &str,
        change: impl Fn(&SavedHost) -> SavedHost,
    ) -> Result<bool, StoreError> {
        let key = lookup_key(origin);
        if !self.hosts.iter().any(|host| host.origin == key) {
            return Ok(false);
        }
        let next = self
            .hosts
            .iter()
            .map(|host| {
                if host.origin == key {
                    change(host)
                } else {
                    host.clone()
                }
            })
            .collect();
        self.commit(next).map(|()| true)
    }

    /// 파일에 먼저 쓰고, 성공했을 때만 메모리의 목록을 바꾼다.
    fn commit(&mut self, next: Vec<SavedHost>) -> Result<(), StoreError> {
        write_atomically(&self.path, &encode(&next)?)?;
        self.hosts = next;
        Ok(())
    }
}

fn io_error(path: &Path, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// 파일 이름 뒤에 말을 붙인 경로(`hosts.json` → `hosts.json.bak`).
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn canonical_origin(origin: &str) -> Result<String, AddressError> {
    HostAddress::parse_origin(origin).map(|address| address.origin())
}

/// 찾을 때 쓰는 키. 해석할 수 없는 문자열은 그대로 비교한다(어차피 맞는 것이 없다).
fn lookup_key(origin: &str) -> String {
    canonical_origin(origin).unwrap_or_else(|_| origin.trim().to_string())
}

/// origin 을 표준 모양으로 맞추고 빈 문자열을 `None` 으로 바꾼다.
fn sanitize(host: SavedHost) -> Result<SavedHost, AddressError> {
    Ok(SavedHost {
        origin: canonical_origin(&host.origin)?,
        alias: host.alias.as_deref().and_then(non_empty),
        last_name: host.last_name.as_deref().and_then(non_empty),
        os: host.os.as_deref().and_then(non_empty),
        device_type: host.device_type.as_deref().and_then(non_empty),
        ..host
    })
}

/// 파일 내용을 목록으로 바꾼다. 형식이 틀린 항목, 주소가 잘못된 항목, 겹치는 항목만 버린다.
fn decode(bytes: &[u8]) -> Result<Decoded, String> {
    let root: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    // serde 는 구조체를 배열에서도 읽어 준다. 그런 파일은 우리가 쓴 것이 아니다.
    if !root.is_object() {
        return Err("최상위 값이 객체가 아닙니다".to_string());
    }
    let file: StoredFile = serde_json::from_value(root).map_err(|error| error.to_string())?;
    if file.version > FORMAT_VERSION {
        return Err(format!("알 수 없는 형식 버전 {}", file.version));
    }
    let total = file.hosts.len();
    let mut hosts: Vec<SavedHost> = Vec::with_capacity(total);
    for entry in file.hosts {
        match decode_entry(entry) {
            Ok(host) if hosts.iter().all(|kept| kept.origin != host.origin) => hosts.push(host),
            Ok(host) => log::warn!("저장 파일에 겹치는 주소가 있어 건너뜁니다: {}", host.origin),
            Err(reason) => log::warn!("저장 파일의 항목을 건너뜁니다: {reason}"),
        }
    }
    let skipped = total - hosts.len();
    Ok(Decoded { hosts, skipped })
}

fn decode_entry(entry: serde_json::Value) -> Result<SavedHost, String> {
    let host: SavedHost = serde_json::from_value(entry).map_err(|error| error.to_string())?;
    sanitize(host).map_err(|error| error.to_string())
}

/// 읽지 못한 항목이 있는 원본을 `.bak` 으로 복사해 둔다. 실패해도 불러오기는 계속한다.
fn keep_copy_of_original(path: &Path, skipped: usize) {
    let backup = with_suffix(path, BACKUP_SUFFIX);
    match fs::copy(path, &backup) {
        Ok(_) => log::warn!(
            "저장 파일에서 항목 {skipped}개를 읽지 못했습니다. 원본을 {} 에 남겨 둡니다",
            backup.display()
        ),
        Err(error) => log::warn!(
            "저장 파일에서 항목 {skipped}개를 읽지 못했고, 원본을 {} 에 남기지도 못했습니다: {error}",
            backup.display()
        ),
    }
}

fn encode(hosts: &[SavedHost]) -> Result<Vec<u8>, StoreError> {
    let file = StoredFileRef {
        version: FORMAT_VERSION,
        hosts,
    };
    serde_json::to_vec_pretty(&file).map_err(|error| StoreError::Serialize(error.to_string()))
}

/// 임시 파일에 쓰고 이름을 바꾼다. 쓰는 도중에 꺼져도 원래 파일은 온전하다.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
    }
    let temp = with_suffix(path, TEMP_SUFFIX);
    let written = write_and_sync(&temp, bytes).and_then(|()| fs::rename(&temp, path));
    if let Err(error) = written {
        remove_leftover(&temp);
        return Err(io_error(path, error));
    }
    Ok(())
}

fn write_and_sync(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn remove_leftover(temp: &Path) {
    match fs::remove_file(temp) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => log::warn!("임시 파일 {} 을 지우지 못했습니다: {error}", temp.display()),
    }
}

#[cfg(test)]
mod tests;
