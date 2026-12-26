//! 조종받는 Mac 에서 Control+Space 로 입력 소스(한/영) 바꾸기 (`docs/ARCHITECTURE.md` 7절의 「키 설정」).
//!
//! Windows 의 TailPilot 은 Caps Lock 과 한/영 키를 Control+Space 로 바꿔 보낸다(`shim/key-remap.js`). macOS 는 자기
//! 단축키(「이전 입력 소스 선택」)가 켜져 있을 때만 그것으로 입력 소스를 바꾼다. 꺼진 Mac 에서는 그 Mac 에 떠 있는
//! TailPilot 이 대신 바꾼다. 원격으로 조종받는 동안에만 Control+Space 를 쥐므로, 그 밖의 때에는 편집기 같은 앱이
//! 쓰던 Control+Space 가 그대로 남는다.
//!
//! 이 파일은 무엇을 할지 정하는 규칙이고, macOS 를 부르는 것은 `input_source/macos.rs` 와 그 아래에 있다.

use std::time::Duration;

use tailpilot_core::contract::local_host::MACOS_SESSION_ASSERTION;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::{setting_changed, start};

/// TailRemote 가 떠 있는 동안 조종받는 중인지 보는 간격. 원격 연결이 시작되거나 끝난 뒤 이만큼 안에 안다.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);
/// TailRemote 가 떠 있지 않은 동안 떴는지만 보는 간격.
const WAIT_FOR_HOST_INTERVAL: Duration = Duration::from_secs(5);
/// 조종받는 동안 macOS 의 단축키와 입력 소스가 바뀌었는지 다시 보는 간격. 단축키를 읽는 데 3ms 쯤 걸려 매번 하지 않는다.
const RECHECK_INTERVAL: Duration = Duration::from_secs(5);

/// 바꿀 곳이 있으려면 고를 수 있는 입력 소스가 이만큼은 있어야 한다.
const MIN_SOURCES: usize = 2;

/// Space 의 키 코드(`kVK_Space`).
const KEY_SPACE: u32 = 0x31;
/// Carbon 의 수식 비트. 단축키를 등록할 때와 macOS 의 단축키를 읽을 때 같은 값을 쓴다.
const MOD_COMMAND: u32 = 1 << 8;
const MOD_SHIFT: u32 = 1 << 9;
const MOD_OPTION: u32 = 1 << 11;
const MOD_CONTROL: u32 = 1 << 12;
const MOD_FN: u32 = 1 << 17;
/// 단축키를 가르는 수식 키. Caps Lock 은 켜져 있어도 같은 단축키라 여기 없다.
const SHORTCUT_MODIFIERS: u32 = MOD_COMMAND | MOD_SHIFT | MOD_OPTION | MOD_CONTROL | MOD_FN;

/// 어떤 프로세스가 쥔 전원 확인(power assertion) 하나. macOS 는 누가 무엇을 쥐었는지를 아무에게나 보여 준다.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PowerAssertion {
    name: String,
    /// 0 이면 놓은 것이다.
    level: i64,
}

impl PowerAssertion {
    /// 이 Mac 이 지금 TailRemote 로 조종받는다는 뜻인가. 호스트는 보는 사람이 하나라도 있는 동안 이것을 쥔다.
    fn means_controlled(&self) -> bool {
        self.level != 0 && self.name == MACOS_SESSION_ASSERTION
    }
}

/// macOS 가 스스로 처리하는 단축키 하나(시스템 설정 > 키보드 > 키보드 단축키).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemShortcut {
    key_code: i64,
    modifiers: i64,
    is_enabled: bool,
}

impl SystemShortcut {
    /// 켜져 있는 단축키가 Control+Space 인가.
    fn takes_control_space(&self) -> bool {
        self.is_enabled
            && self.key_code == i64::from(KEY_SPACE)
            && self.modifiers & i64::from(SHORTCUT_MODIFIERS) == i64::from(MOD_CONTROL)
    }
}

/// 사용자가 고를 수 있는 키보드 입력 소스 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InputSource {
    id: String,
    /// 영문을 칠 수 있는가. 한국어·일본어·중국어 입력기는 거짓이다.
    is_ascii: bool,
}

/// Control+Space 를 지금 쥘 것인가. 하나라도 어긋나면 쥐지 않아 그 키는 원래 가던 곳으로 간다.
///
/// 입력 소스와 단축키는 앞의 두 조건이 맞을 때만 읽는다. 단축키를 읽지 못하면 macOS 가 이미 바꾸고 있을 수 있어 쥐지
/// 않는다. 같이 바꾸면 한 번 눌러 두 번 바뀐다.
fn should_hold_key(
    is_setting_on: bool,
    is_controlled: bool,
    read_sources: impl FnOnce() -> Vec<InputSource>,
    read_shortcuts: impl FnOnce() -> Option<Vec<SystemShortcut>>,
) -> bool {
    is_setting_on
        && is_controlled
        && read_sources().len() >= MIN_SOURCES
        && read_shortcuts()
            .is_some_and(|shortcuts| !shortcuts.iter().any(SystemShortcut::takes_control_space))
}

/// 다음에 고를 입력 소스. macOS 의 「이전 입력 소스 선택」처럼 바로 앞에 쓰던 것으로 간다.
///
/// 앞에 쓰던 것을 모르거나 그것이 지워졌으면 영문과 다른 것 사이를 오간다. 영문에서는 영문이 아닌 첫째로, 그 밖에서는
/// 첫 영문으로 간다. 그런 것이 없으면 지금 것이 아닌 첫째다.
fn next_source<'a>(
    current: &str,
    previous: Option<&str>,
    sources: &'a [InputSource],
) -> Option<&'a InputSource> {
    let is_ascii_now = sources
        .iter()
        .any(|source| source.id == current && source.is_ascii);
    let mut others = sources.iter().filter(|source| source.id != current);
    others
        .clone()
        .find(|source| previous == Some(source.id.as_str()))
        .or_else(|| {
            others
                .clone()
                .find(|source| source.is_ascii != is_ascii_now)
        })
        .or_else(|| others.next())
}

/// 마지막으로 쓴 입력 소스 둘.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SourceHistory {
    current: Option<String>,
    previous: Option<String>,
}

impl SourceHistory {
    /// `id` 를 고른 뒤의 기억. 같은 것을 다시 고른 것은 바뀐 것이 아니다.
    fn selected(&self, id: &str) -> Self {
        if self.current.as_deref() == Some(id) {
            return self.clone();
        }
        Self {
            current: Some(id.to_string()),
            previous: self.current.clone(),
        }
    }

    fn previous(&self) -> Option<&str> {
        self.previous.as_deref()
    }
}

/// 다음에 다시 살필 때까지 쉬는 시간.
fn watch_interval(is_host_running: bool) -> Duration {
    if is_host_running {
        WATCH_INTERVAL
    } else {
        WAIT_FOR_HOST_INTERVAL
    }
}

/// 키를 쥘지 다시 정할 때인가. 조종이 시작되거나 끝났을 때와, 조종받는 동안 [`RECHECK_INTERVAL`] 마다다.
fn needs_update(was_controlled: bool, is_controlled: bool, since_last: Duration) -> bool {
    was_controlled != is_controlled || (is_controlled && since_last >= RECHECK_INTERVAL)
}

#[cfg(test)]
mod tests;
