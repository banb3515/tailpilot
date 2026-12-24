//! 저장 파일을 안전하게 읽고 쓰는 도우미. `hosts.json` 과 `settings.json` 이 같이 쓴다.
//!
//! 쓰기는 임시 파일에 쓴 뒤 이름을 바꾸는 방식이다. 읽을 수 없는 파일은 지우지 않고 `.bak` 으로 옮긴다.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::StoreError;

/// 깨진 파일을 옮겨 둘 때 파일 이름 뒤에 붙이는 말.
pub(crate) const BACKUP_SUFFIX: &str = ".bak";
/// 쓰는 도중의 임시 파일 이름 뒤에 붙이는 말.
pub(crate) const TEMP_SUFFIX: &str = ".tmp";

pub(crate) fn io_error(path: &Path, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// 파일 이름 뒤에 말을 붙인 경로(`hosts.json` → `hosts.json.bak`).
pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// 파일을 읽는다. 파일이 없으면 `None`.
pub(crate) fn read_if_exists(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(path, error)),
    }
}

/// 읽을 수 없는 파일을 `.bak` 으로 옮긴다. 다음 저장이 그 내용을 덮어쓰지 않게 하려는 것이다.
pub(crate) fn move_to_backup(path: &Path, reason: &str) -> Result<(), StoreError> {
    let backup = with_suffix(path, BACKUP_SUFFIX);
    log::warn!(
        "저장 파일을 읽을 수 없어 {} 으로 옮기고 처음 상태로 시작합니다: {reason}",
        backup.display()
    );
    fs::rename(path, &backup).map_err(|error| io_error(path, error))
}

/// 임시 파일에 쓰고 이름을 바꾼다. 쓰는 도중에 꺼져도 원래 파일은 온전하다.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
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
