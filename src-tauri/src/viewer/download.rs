//! 받은 파일을 둘 자리를 정하는 규칙. 파일 시스템만 보는 함수라 창 없이 테스트한다.
//!
//! 데스크톱에서만 쓴다. Android 는 시스템의 다운로드 관리자가 이름이 겹치지 않게 저장한다
//! (`gen/android/app/src/main/java/app/tailpilot/ViewerDownloads.kt`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

const FALLBACK_DOWNLOAD_NAME: &str = "download";

/// `dir` 안에서 받은 파일을 둘 경로. 호스트가 준 이름에 든 폴더는 버리고,
/// 같은 이름이 있으면 `이름 (1).확장자` 처럼 번호를 붙인다.
pub fn unique_destination(dir: &Path, suggested: &OsStr) -> PathBuf {
    let name = Path::new(suggested)
        .file_name()
        .unwrap_or(OsStr::new(FALLBACK_DOWNLOAD_NAME));
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let stem = first
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(FALLBACK_DOWNLOAD_NAME)
        .to_string();
    let extension = first
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_string);
    (1u32..)
        .map(|n| match &extension {
            Some(ext) => dir.join(format!("{stem} ({n}).{ext}")),
            None => dir.join(format!("{stem} ({n})")),
        })
        .find(|candidate| !candidate.exists())
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_destination_keeps_name_when_free_and_numbers_when_taken() {
        let dir = std::env::temp_dir().join(format!("tailpilot-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("임시 폴더");
        let first = unique_destination(&dir, OsStr::new("report.pdf"));
        assert_eq!(first, dir.join("report.pdf"));
        std::fs::write(&first, b"x").expect("파일 쓰기");
        let second = unique_destination(&dir, OsStr::new("report.pdf"));
        assert_eq!(second, dir.join("report (1).pdf"));
        std::fs::remove_dir_all(&dir).expect("임시 폴더 삭제");
    }

    #[test]
    fn unique_destination_ignores_directories_in_suggested_name() {
        let dir = std::env::temp_dir();
        let path = unique_destination(&dir, OsStr::new("../../etc/tailpilot-x-not-there"));
        assert_eq!(path, dir.join("tailpilot-x-not-there"));
    }
}
