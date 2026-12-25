//! 첫 화면으로 돌려주는 오류 형식 (`docs/ARCHITECTURE.md` 6절의 `CommandError`).

use std::fmt::Display;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    InvalidAddress,
    InvalidToken,
    Unreachable,
    NotTailRemote,
    NotFound,
    Internal,
    /// 답을 싣지 않았다. 모바일에서 `main` WebView 가 호스트의 페이지로 넘어갔거나 넘어가는 중이라,
    /// 목록 화면에 줄 답이 그 페이지로 들어가지 않게 막은 것이다(`commands::launcher_reply`).
    /// 무엇이 잘못된 것이 아니므로 첫 화면은 이 코드를 사용자에게 오류로 보이지 않는다.
    /// 모바일에서 목록 화면을 다시 부르는 짧은 동안에 온 `open_viewer` 도 이 코드로 거절한다
    /// (`viewer::mobile::open`). 그 화면이 뜬 뒤에 다시 누르면 된다.
    Withheld,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: ErrorCode,
    pub message: String,
}

pub type CommandResult<T> = Result<T, CommandError>;

impl CommandError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// 사용자가 고칠 수 없는 내부 오류. 원인은 로그에 남긴다.
    pub fn internal(err: impl Display) -> Self {
        log::error!("내부 오류: {err}");
        Self::new(ErrorCode::Internal, err.to_string())
    }

    pub fn not_found(what: impl Display) -> Self {
        Self::new(ErrorCode::NotFound, format!("찾을 수 없습니다: {what}"))
    }
}

impl Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for CommandError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_code_as_camel_case() {
        let error = CommandError::new(ErrorCode::NotTailRemote, "x");
        let json = serde_json::to_value(&error).expect("직렬화");
        assert_eq!(json["code"], "notTailRemote");
        assert_eq!(json["message"], "x");
    }

    #[test]
    fn withheld_reply_has_a_code_of_its_own() {
        // 첫 화면은 이 코드를 보고 답을 조용히 버린다. 원인을 모르는 오류(`internal`)와 섞이면 안 된다.
        let error = CommandError::new(ErrorCode::Withheld, "x");
        let json = serde_json::to_value(&error).expect("직렬화");
        assert_eq!(json["code"], "withheld");
        assert_ne!(ErrorCode::Withheld, ErrorCode::Internal);
    }
}
