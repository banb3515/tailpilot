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
}
