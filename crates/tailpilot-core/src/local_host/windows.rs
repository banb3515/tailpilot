//! Windows 의 레지스트리와 서비스 상태를 `reg.exe`, `sc.exe` 로 읽는다.
//!
//! 명령을 만드는 부분과 출력을 해석하는 부분은 순수 함수라서 어느 플랫폼에서나 테스트한다.
//! 두 도구의 안내 문구는 Windows 언어에 따라 달라지므로, 언어와 상관없는 부분(값 이름, 숫자, 영문 상수)만 본다.

use std::path::Path;
use std::time::Duration;

use crate::contract::local_host as upstream;
use crate::lenient::non_empty;
use crate::platform::windows_tool;
use crate::process::{CommandSpec, ProcessRunner, RunLimits, StdoutMode};

const REG_EXE: &str = "reg.exe";
const SC_EXE: &str = "sc.exe";
/// 64비트 레지스트리를 본다. 설치 프로그램이 거기에 쓴다.
const REG_VIEW_64: &str = "/reg:64";
/// `reg query` 가 값 줄에서 이름·종류·내용을 나누는 공백.
const REG_COLUMN_GAP: &str = "    ";
/// 문자열로 읽는 레지스트리 값 종류.
const REG_STRING_TYPES: [&str; 2] = ["REG_SZ", "REG_EXPAND_SZ"];
/// `sc query` 가 알려 주는 서비스 상태 이름. 숫자 뒤에 영문 그대로 나온다.
const SERVICE_STATE_NAMES: [&str; 7] = [
    "STOPPED",
    "START_PENDING",
    "STOP_PENDING",
    "RUNNING",
    "CONTINUE_PENDING",
    "PAUSE_PENDING",
    "PAUSED",
];
/// `sc qc` 가 알려 주는 시작 유형 이름.
const SERVICE_START_TYPE_NAMES: [&str; 5] = [
    "BOOT_START",
    "SYSTEM_START",
    "AUTO_START",
    "DEMAND_START",
    "DISABLED",
];
/// 서비스 상태 번호: 실행 중.
const SERVICE_RUNNING: u32 = 4;
/// 시작 유형 번호: 사용 안 함.
const SERVICE_DISABLED: u32 = 4;
/// 두 도구는 바로 끝난다. 멈췄을 때만 걸리는 제한이다.
const TOOL_LIMIT: Duration = Duration::from_secs(5);
const TOOL_OUTPUT_BYTES: usize = 256 * 1024;
const TOOL_LIMITS: RunLimits = RunLimits {
    limit: TOOL_LIMIT,
    stdout: StdoutMode::Keep(TOOL_OUTPUT_BYTES),
    stop_on_stderr: &[],
};

/// 레지스트리의 뿌리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RegistryHive {
    LocalMachine,
    CurrentUser,
}

impl RegistryHive {
    const fn prefix(self) -> &'static str {
        match self {
            Self::LocalMachine => "HKLM",
            Self::CurrentUser => "HKCU",
        }
    }
}

/// 호스트의 레지스트리 키에 든 문자열 값을 읽는다. 키가 없거나 읽지 못하면 빈 목록.
pub(super) async fn registry_values(
    runner: &impl ProcessRunner,
    system_root: &Path,
    hive: RegistryHive,
) -> Vec<(String, String)> {
    match runner
        .run(&reg_query_command(system_root, hive), &TOOL_LIMITS)
        .await
    {
        Ok(output) if output.succeeded() => {
            parse_reg_values(&String::from_utf8_lossy(&output.stdout))
        }
        _ => Vec::new(),
    }
}

/// 서비스가 있고, 사용 안 함이 아니고, 돌고 있지 않은가.
///
/// 그러면 호스트의 `start` 가 서비스를 켜려고 관리자 승인 창을 띄울 수 있다.
/// 서비스가 없거나 상태를 읽지 못하면 `false` 다.
pub(super) async fn service_may_need_approval(
    runner: &impl ProcessRunner,
    system_root: &Path,
) -> bool {
    let query = sc_command(system_root, "query");
    let state = match runner.run(&query, &TOOL_LIMITS).await {
        Ok(output) if output.succeeded() => {
            parse_service_state(&String::from_utf8_lossy(&output.stdout))
        }
        _ => None,
    };
    if state.is_none_or(|state| state == SERVICE_RUNNING) {
        return false;
    }
    let config = sc_command(system_root, "qc");
    let start_type = match runner.run(&config, &TOOL_LIMITS).await {
        Ok(output) if output.succeeded() => {
            parse_service_start_type(&String::from_utf8_lossy(&output.stdout))
        }
        _ => None,
    };
    start_type != Some(SERVICE_DISABLED)
}

fn reg_query_command(system_root: &Path, hive: RegistryHive) -> CommandSpec {
    let key = format!(r"{}\{}", hive.prefix(), upstream::WINDOWS_REGISTRY_KEY);
    CommandSpec::new(
        windows_tool(system_root, REG_EXE),
        &["query", &key, REG_VIEW_64],
    )
}

fn sc_command(system_root: &Path, verb: &str) -> CommandSpec {
    CommandSpec::new(
        windows_tool(system_root, SC_EXE),
        &[verb, upstream::WINDOWS_SERVICE_NAME],
    )
}

/// `reg query <키>` 의 출력에서 문자열 값을 `(이름, 내용)` 으로 꺼낸다.
///
/// 값 줄은 `    이름    REG_SZ    내용` 모양이다. 키 이름 줄과 하위 키 줄은 들여쓰기가 없다.
pub(super) fn parse_reg_values(output: &str) -> Vec<(String, String)> {
    output.lines().filter_map(parse_reg_line).collect()
}

fn parse_reg_line(line: &str) -> Option<(String, String)> {
    let body = line.strip_prefix(REG_COLUMN_GAP)?.trim_end();
    let mut columns = body.splitn(3, REG_COLUMN_GAP);
    let name = non_empty(columns.next()?)?;
    let kind = columns.next()?.trim();
    if !REG_STRING_TYPES.contains(&kind) {
        return None;
    }
    let data = non_empty(columns.next()?)?;
    Some((name, data))
}

/// 값 이름으로 찾는다. 레지스트리처럼 대소문자를 가리지 않는다.
pub(super) fn reg_value<'a>(values: &'a [(String, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, data)| data.as_str())
}

/// Windows 의 절대 경로인가: `C:\…` 또는 `\\서버\…`. 실행하는 플랫폼과 상관없이 글자만 본다.
pub(super) fn is_windows_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive || path.starts_with(r"\\")
}

/// `sc query` 출력에서 서비스 상태 번호를 찾는다(1 멈춤 … 4 실행 중).
pub(super) fn parse_service_state(output: &str) -> Option<u32> {
    numbered_value(output, &SERVICE_STATE_NAMES)
}

/// `sc qc` 출력에서 시작 유형 번호를 찾는다(2 자동, 3 수동, 4 사용 안 함).
pub(super) fn parse_service_start_type(output: &str) -> Option<u32> {
    numbered_value(output, &SERVICE_START_TYPE_NAMES)
}

/// `머리글 : <숫자>  <이름>` 모양의 줄에서 숫자를 꺼낸다. 머리글은 언어마다 달라서 보지 않는다.
fn numbered_value(output: &str, names: &[&str]) -> Option<u32> {
    output.lines().find_map(|line| {
        let (_, value) = line.split_once(':')?;
        let mut words = value.split_whitespace();
        let number: u32 = words.next()?.parse().ok()?;
        names.contains(&words.next()?).then_some(number)
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const REG_OUTPUT: &str = "\r\n\
HKEY_LOCAL_MACHINE\\Software\\TailRemote\r\n\
\x20   InstallLocation    REG_SZ    C:\\Program Files\\TailRemote\r\n\
\x20   Version    REG_SZ    2.4.0\r\n\
\x20   Flags    REG_DWORD    0x1\r\n\
\x20   Empty    REG_SZ    \r\n\
\r\n\
HKEY_LOCAL_MACHINE\\Software\\TailRemote\\Sub\r\n";

    const SC_QUERY_STOPPED: &str = "\r\n\
SERVICE_NAME: TailRemote \r\n\
\x20       TYPE               : 10  WIN32_OWN_PROCESS  \r\n\
\x20       STATE              : 1  STOPPED \r\n\
\x20       WIN32_EXIT_CODE    : 0  (0x0)\r\n\
\x20       SERVICE_EXIT_CODE  : 0  (0x0)\r\n\
\x20       CHECKPOINT         : 0x0\r\n\
\x20       WAIT_HINT          : 0x0\r\n";

    const SC_QC_AUTO: &str = "[SC] QueryServiceConfig SUCCESS\r\n\r\n\
SERVICE_NAME: TailRemote\r\n\
\x20       TYPE               : 10  WIN32_OWN_PROCESS \r\n\
\x20       START_TYPE         : 2   AUTO_START\r\n\
\x20       ERROR_CONTROL      : 1   NORMAL\r\n\
\x20       BINARY_PATH_NAME   : \"C:\\Program Files\\TailRemote\\TailRemote.exe\" --service\r\n\
\x20       DEPENDENCIES       : Tcpip\r\n";

    fn root() -> PathBuf {
        PathBuf::from("/fake/Windows")
    }

    #[test]
    fn reg_command_queries_the_host_key_in_the_64_bit_view() {
        let spec = reg_query_command(&root(), RegistryHive::LocalMachine);
        assert_eq!(spec.program, root().join("System32").join("reg.exe"));
        assert_eq!(spec.args, ["query", r"HKLM\Software\TailRemote", "/reg:64"]);
        let user = reg_query_command(&root(), RegistryHive::CurrentUser);
        assert_eq!(user.args[1], r"HKCU\Software\TailRemote");
    }

    #[test]
    fn sc_commands_name_the_service() {
        let query = sc_command(&root(), "query");
        assert_eq!(query.program, root().join("System32").join("sc.exe"));
        assert_eq!(query.args, ["query", "TailRemote"]);
        assert_eq!(sc_command(&root(), "qc").args, ["qc", "TailRemote"]);
    }

    #[test]
    fn reg_output_yields_only_string_values() {
        let values = parse_reg_values(REG_OUTPUT);
        assert_eq!(
            values,
            vec![
                (
                    "InstallLocation".to_string(),
                    r"C:\Program Files\TailRemote".to_string()
                ),
                ("Version".to_string(), "2.4.0".to_string()),
            ]
        );
        assert_eq!(
            reg_value(&values, "installlocation"),
            Some(r"C:\Program Files\TailRemote")
        );
        assert_eq!(reg_value(&values, "Missing"), None);
    }

    #[test]
    fn reg_output_without_values_is_empty() {
        assert!(parse_reg_values("").is_empty());
        let error = "ERROR: The system was unable to find the specified registry key or value.\r\n";
        assert!(parse_reg_values(error).is_empty());
        assert!(parse_reg_values("HKEY_LOCAL_MACHINE\\Software\\TailRemote\r\n").is_empty());
    }

    #[test]
    fn reg_data_keeps_inner_spaces() {
        let output = "    InstallLocation    REG_SZ    D:\\My Apps\\Tail  Remote\r\n";
        assert_eq!(
            reg_value(&parse_reg_values(output), "InstallLocation"),
            Some(r"D:\My Apps\Tail  Remote")
        );
    }

    #[test]
    fn windows_absolute_paths_are_recognized_on_any_platform() {
        for path in [
            r"C:\Program Files\TailRemote",
            "d:/apps",
            r"\\server\share\TailRemote",
        ] {
            assert!(is_windows_absolute(path), "{path}");
        }
        for path in [
            "",
            "TailRemote",
            r"..\TailRemote",
            "C:",
            r"C:TailRemote",
            "/usr/bin",
        ] {
            assert!(!is_windows_absolute(path), "{path}");
        }
    }

    #[test]
    fn service_state_is_read_by_number() {
        assert_eq!(parse_service_state(SC_QUERY_STOPPED), Some(1));
        let running = SC_QUERY_STOPPED.replace("1  STOPPED", "4  RUNNING");
        assert_eq!(parse_service_state(&running), Some(4));
        assert_eq!(parse_service_state(SC_QC_AUTO), None);
        assert_eq!(parse_service_state(""), None);
    }

    #[test]
    fn service_state_does_not_depend_on_the_label_language() {
        let localized = "서비스 이름: TailRemote\r\n        종류   : 10  WIN32_OWN_PROCESS\r\n        상태   : 3  STOP_PENDING\r\n";
        assert_eq!(parse_service_state(localized), Some(3));
    }

    #[test]
    fn service_start_type_is_read_by_number() {
        assert_eq!(parse_service_start_type(SC_QC_AUTO), Some(2));
        let delayed = SC_QC_AUTO.replace("2   AUTO_START", "2   AUTO_START  (DELAYED)");
        assert_eq!(parse_service_start_type(&delayed), Some(2));
        let disabled = SC_QC_AUTO.replace("2   AUTO_START", "4   DISABLED");
        assert_eq!(parse_service_start_type(&disabled), Some(4));
        assert_eq!(parse_service_start_type(SC_QUERY_STOPPED), None);
    }
}
