//! `tailscale switch --list` 의 출력을 계정 목록으로 바꾼다. 순수 함수만 둔다.
//!
//! v1.96 이상은 `--json` 을 알고, 그 전 버전(v1.56 이상)은 표만 낸다.
//! 표는 열 시작 위치(글자 수)로 잘라 읽는다.

use serde_json::Value;

use super::backend::{clean_detail, failure_phase};
use super::types::{TailscaleAccount, TailscalePhase};
use crate::lenient::{bool_field, non_empty, string_field};
use crate::process::{ProcessError, ProcessOutput};

/// 계정 id 의 최대 길이. Tailscale 은 4자를 쓴다.
const MAX_ID_LENGTH: usize = 16;
/// `--json` 을 모르는 버전이 내는 종료 코드.
const UNKNOWN_FLAG_EXIT_CODE: i32 = 2;
/// `--json` 을 모르는 버전이 내는 문구(소문자).
const UNKNOWN_FLAG_HINT: &str = "flag provided but not defined";
/// 표의 머리글.
const HEADER_ID: &str = "ID";
const HEADER_TAILNET: &str = "Tailnet";
const HEADER_ACCOUNT: &str = "Account";
/// 표에서 현재 계정 뒤에 붙는 표시.
const CURRENT_MARK: char = '*';

/// 계정 목록을 읽은 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AccountsReading {
    Listed(Vec<TailscaleAccount>),
    /// 이 사용자는 계정 목록을 볼 수 없다(상태만 읽을 수 있다).
    AccessDenied(Option<String>),
    /// 그 밖의 이유로 읽지 못했다.
    Unavailable,
}

/// `switch` 에 넘겨도 되는 id 인가: `^[0-9a-f]{1,16}$`.
pub(super) fn is_valid_id(id: &str) -> bool {
    (1..=MAX_ID_LENGTH).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// `switch --list --json` 이 그 플래그를 모른다고 답했는가. 그러면 표로 다시 읽는다.
pub(super) fn needs_table_fallback(result: &Result<ProcessOutput, ProcessError>) -> bool {
    result.as_ref().is_ok_and(|output| {
        output.exit_code() == Some(UNKNOWN_FLAG_EXIT_CODE)
            || output.lowered_text().contains(UNKNOWN_FLAG_HINT)
    })
}

/// `switch --list --json` 의 결과를 해석한다.
pub(super) fn read_json(result: Result<ProcessOutput, ProcessError>) -> AccountsReading {
    read_with(result, parse_json)
}

/// `switch --list` (표)의 결과를 해석한다.
pub(super) fn read_table(result: Result<ProcessOutput, ProcessError>) -> AccountsReading {
    read_with(result, |stdout| {
        parse_table(&String::from_utf8_lossy(stdout))
    })
}

fn read_with(
    result: Result<ProcessOutput, ProcessError>,
    parse: impl Fn(&[u8]) -> Option<Vec<TailscaleAccount>>,
) -> AccountsReading {
    let Ok(output) = result else {
        return AccountsReading::Unavailable;
    };
    if output.succeeded() {
        return parse(&output.stdout).map_or(AccountsReading::Unavailable, AccountsReading::Listed);
    }
    if failure_phase(&output.lowered_text()) == Some(TailscalePhase::AccessDenied) {
        let detail = output.message().as_deref().and_then(clean_detail);
        return AccountsReading::AccessDenied(detail);
    }
    AccountsReading::Unavailable
}

/// `[{id, nickname, tailnet, account, selected}]` 을 읽는다. 배열이 아니면 `None`.
pub(super) fn parse_json(stdout: &[u8]) -> Option<Vec<TailscaleAccount>> {
    let root: Value = serde_json::from_slice(stdout).ok()?;
    let rows = root.as_array()?;
    Some(rows.iter().filter_map(account_from_json).collect())
}

/// id 를 `switch` 에 넘길 수 없는 줄은 버린다.
fn account_from_json(row: &Value) -> Option<TailscaleAccount> {
    let id = string_field(row, "id").filter(|id| is_valid_id(id))?;
    let label = display_label(
        string_field(row, "nickname"),
        string_field(row, "account"),
        &id,
    );
    Some(TailscaleAccount {
        label,
        detail: string_field(row, "tailnet"),
        current: bool_field(row, "selected").unwrap_or(false),
        id,
    })
}

/// 표시 이름: 별명이 계정과 다르면 별명, 아니면 계정. 둘 다 없으면 id.
fn display_label(nickname: Option<String>, account: Option<String>, id: &str) -> String {
    match (nickname, account) {
        (Some(nickname), Some(account)) if nickname != account => nickname,
        (_, Some(account)) => account,
        (Some(nickname), None) => nickname,
        (None, None) => id.to_string(),
    }
}

/// 표를 읽는다. `ID  Tailnet  Account` 머리글이 없으면(v1.56 이전) `None`.
pub(super) fn parse_table(text: &str) -> Option<Vec<TailscaleAccount>> {
    let mut lines = text.lines();
    let header = lines.find(|line| line.starts_with(HEADER_ID))?;
    let columns = Columns::from_header(header)?;
    Some(lines.filter_map(|line| columns.account(line)).collect())
}

/// 열이 시작하는 위치. 바이트가 아니라 글자 수로 센다(Go 의 tabwriter 가 그렇게 맞춘다).
struct Columns {
    tailnet: usize,
    account: usize,
}

impl Columns {
    fn from_header(header: &str) -> Option<Self> {
        let tailnet = char_offset(header, HEADER_TAILNET)?;
        let account = char_offset(header, HEADER_ACCOUNT)?;
        (0 < tailnet && tailnet < account).then_some(Self { tailnet, account })
    }

    /// 표의 한 줄. id 를 `switch` 에 넘길 수 없는 줄은 버린다.
    fn account(&self, line: &str) -> Option<TailscaleAccount> {
        let chars: Vec<char> = line.chars().collect();
        let cell = |from: usize, to: usize| -> String {
            let end = to.min(chars.len());
            let start = from.min(end);
            chars[start..end].iter().collect::<String>()
        };
        let id = non_empty(&cell(0, self.tailnet)).filter(|id| is_valid_id(id))?;
        let raw_account = cell(self.account, chars.len());
        let trimmed = raw_account.trim();
        let current = trimmed.ends_with(CURRENT_MARK);
        let account = non_empty(trimmed.trim_end_matches(CURRENT_MARK));
        Some(TailscaleAccount {
            label: display_label(None, account, &id),
            detail: non_empty(&cell(self.tailnet, self.account)),
            current,
            id,
        })
    }
}

/// `needle` 이 시작하는 위치를 글자 수로 돌려준다.
fn char_offset(text: &str, needle: &str) -> Option<usize> {
    let byte_offset = text.find(needle)?;
    Some(text[..byte_offset].chars().count())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::process::RunEnd;

    const TABLE: &str = "\
ID    Tailnet          Account
1a2b  example.com      user@example.com
3c4d  example-tailnet  user1234@github*
";

    fn exited(code: i32, stdout: &str, stderr: &str) -> Result<ProcessOutput, ProcessError> {
        Ok(ProcessOutput {
            end: RunEnd::Exited(Some(code)),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        })
    }

    fn account(id: &str, label: &str, detail: Option<&str>, current: bool) -> TailscaleAccount {
        TailscaleAccount {
            id: id.to_string(),
            label: label.to_string(),
            detail: detail.map(str::to_string),
            current,
        }
    }

    #[test]
    fn ids_are_short_lowercase_hex_only() {
        for id in ["1a2b", "0", "0123456789abcdef"] {
            assert!(is_valid_id(id), "{id}");
        }
        for id in [
            "",
            "1A2B",
            "1a2g",
            "--list",
            "-1",
            "1a 2b",
            "0123456789abcdef0",
            "user@example.com",
            "１２",
        ] {
            assert!(!is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn json_list_follows_the_display_rule() {
        let stdout = json!([
            { "id": "1a2b", "nickname": "user@example.com", "tailnet": "example.com",
              "account": "user@example.com", "selected": false },
            { "id": "3c4d", "nickname": "work", "tailnet": "example-tailnet",
              "account": "user1234@github", "selected": true }
        ])
        .to_string();
        assert_eq!(
            read_json(exited(0, &stdout, "")),
            AccountsReading::Listed(vec![
                account("1a2b", "user@example.com", Some("example.com"), false),
                account("3c4d", "work", Some("example-tailnet"), true),
            ])
        );
    }

    #[test]
    fn json_rows_tolerate_missing_fields_and_drop_unusable_ids() {
        let stdout = json!([
            { "id": "1a2b" },
            { "id": "5e6f", "nickname": "only nickname", "tailnet": "" },
            { "id": "NOT-HEX", "account": "user@example.com" },
            { "account": "no id" },
            "not an object"
        ])
        .to_string();
        assert_eq!(
            parse_json(stdout.as_bytes()),
            Some(vec![
                account("1a2b", "1a2b", None, false),
                account("5e6f", "only nickname", None, false),
            ])
        );
    }

    #[test]
    fn empty_json_list_is_an_empty_account_list() {
        assert_eq!(
            read_json(exited(0, "[]", "")),
            AccountsReading::Listed(Vec::new())
        );
    }

    #[test]
    fn json_that_is_not_an_array_is_unavailable() {
        for stdout in ["", "{}", "not json"] {
            assert_eq!(
                read_json(exited(0, stdout, "")),
                AccountsReading::Unavailable,
                "{stdout}"
            );
        }
    }

    #[test]
    fn unknown_flag_asks_for_the_table_fallback() {
        let old_client = exited(2, "", "flag provided but not defined: -json\nUSAGE\n");
        assert!(needs_table_fallback(&old_client));
        assert!(needs_table_fallback(&exited(
            1,
            "",
            "flag provided but not defined: -json"
        )));
        assert!(!needs_table_fallback(&exited(0, "[]", "")));
        assert!(!needs_table_fallback(&exited(1, "", "Access denied")));
        assert!(!needs_table_fallback(&Err(ProcessError::NotFound)));
    }

    #[test]
    fn table_is_cut_at_the_header_column_offsets() {
        assert_eq!(
            read_table(exited(0, TABLE, "")),
            AccountsReading::Listed(vec![
                account("1a2b", "user@example.com", Some("example.com"), false),
                account("3c4d", "user1234@github", Some("example-tailnet"), true),
            ])
        );
    }

    #[test]
    fn table_offsets_are_counted_in_characters_not_bytes() {
        // 한글은 글자마다 3바이트다. 바이트로 자르면 열이 어긋난다.
        // Go 의 tabwriter 처럼 글자 수로 열을 맞춘다(`{:<9}` 도 글자 수로 채운다).
        let row =
            |id: &str, tailnet: &str, account: &str| format!("{id:<6}{tailnet:<9}{account}\n");
        let table = [
            row("ID", "Tailnet", "Account"),
            row("1a2b", "우리집", "집 계정*"),
            row("3c4d", "회사", "user@example.com"),
        ]
        .concat();
        assert_eq!(
            parse_table(&table),
            Some(vec![
                account("1a2b", "집 계정", Some("우리집"), true),
                account("3c4d", "user@example.com", Some("회사"), false),
            ])
        );
    }

    #[test]
    fn table_keeps_spaces_inside_a_cell_and_skips_broken_rows() {
        let table = "\
ID    Tailnet       Account
1a2b  my home net   first last
zzzz  bad id        user@example.com
3c4d

5e6f                nameless-tailnet@example.com*
";
        assert_eq!(
            parse_table(table),
            Some(vec![
                account("1a2b", "first last", Some("my home net"), false),
                account("3c4d", "3c4d", None, false),
                account("5e6f", "nameless-tailnet@example.com", None, true),
            ])
        );
    }

    #[test]
    fn header_only_table_is_an_empty_list() {
        assert_eq!(parse_table("ID    Tailnet  Account\n"), Some(Vec::new()));
    }

    #[test]
    fn output_without_the_header_is_not_a_table() {
        // v1.56 이전: 이름만 한 줄씩 나온다. id 가 없어 전환에 쓸 수 없다.
        assert_eq!(parse_table("user@example.com *\nother@example.com\n"), None);
        assert_eq!(parse_table(""), None);
        assert_eq!(parse_table("ID only\n"), None);
        assert_eq!(
            read_table(exited(0, "user@example.com *\n", "")),
            AccountsReading::Unavailable
        );
    }

    #[test]
    fn access_denied_is_told_apart_from_other_failures() {
        let denied = exited(
            1,
            "",
            "Access denied: profiles access denied\n\nUse 'sudo tailscale switch --list' to not require root.\n",
        );
        assert_eq!(
            read_json(denied),
            AccountsReading::AccessDenied(Some(
                "Access denied: profiles access denied".to_string()
            ))
        );
        let unreachable = exited(1, "", "Failed to connect to local Tailscale daemon");
        assert_eq!(read_json(unreachable), AccountsReading::Unavailable);
        assert_eq!(
            read_json(Err(ProcessError::NotFound)),
            AccountsReading::Unavailable
        );
    }
}
