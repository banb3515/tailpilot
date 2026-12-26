use super::*;

const ABC: &str = "com.apple.keylayout.ABC";
const US: &str = "com.apple.keylayout.US";
const KOREAN: &str = "com.apple.inputmethod.Korean.2SetKorean";
const JAPANESE: &str = "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese";

/// 원본이 세션 동안 쥐는 확인(원본 v2.4.0, v2.5.0 의 `PlatformPower.swift`).
const SESSION: &str = "Active TailRemote remote desktop session";
const ON: i64 = 255;

fn source(id: &str, is_ascii: bool) -> InputSource {
    InputSource {
        id: id.to_string(),
        is_ascii,
    }
}

fn abc_and_korean() -> Vec<InputSource> {
    // macOS 가 주는 순서다. 한국어가 앞에 온다.
    vec![source(KOREAN, false), source(ABC, true)]
}

fn assertion(name: &str, level: i64) -> PowerAssertion {
    PowerAssertion {
        name: name.to_string(),
        level,
    }
}

fn shortcut(key_code: i64, modifiers: i64, is_enabled: bool) -> SystemShortcut {
    SystemShortcut {
        key_code,
        modifiers,
        is_enabled,
    }
}

const COMMAND: i64 = 0x100;
const SHIFT: i64 = 0x200;
const CAPS_LOCK: i64 = 0x400;
const OPTION: i64 = 0x800;
const CONTROL: i64 = 0x1000;
const FN: i64 = 0x2_0000;
const SPACE: i64 = 49;
const KEY_A: i64 = 0;

// ---------------------------------------------------------------- 조종받는 중인가

#[test]
fn session_assertion_of_the_host_means_the_mac_is_controlled() {
    assert!(assertion(SESSION, ON).means_controlled());
}

#[test]
fn released_session_assertion_does_not_count() {
    assert!(!assertion(SESSION, 0).means_controlled());
}

#[test]
fn other_assertions_do_not_mean_controlled() {
    // 원본이 연결 요청에 화면만 깨울 때 쥐는 것. 세션이 없어도 30초 남는다.
    assert!(!assertion("TailRemote remote desktop session", ON).means_controlled());
    // 입력을 넣을 때마다 macOS 가 남기는 것. 세션이 끝난 뒤에도 한동안 남는다.
    assert!(
        !assertion(
            "com.apple.iohideventsystem.queue.tickle.nxevent service:IOHIDSystem process:TailRemote",
            ON
        )
        .means_controlled()
    );
    assert!(!assertion("WebKit Media Playback", ON).means_controlled());
    assert!(!assertion("", ON).means_controlled());
}

// ---------------------------------------------------------------- macOS 의 단축키

#[test]
fn enabled_control_space_belongs_to_the_system() {
    assert!(shortcut(SPACE, CONTROL, true).takes_control_space());
    // Caps Lock 이 켜져 있어도 같은 단축키다.
    assert!(shortcut(SPACE, CONTROL | CAPS_LOCK, true).takes_control_space());
}

#[test]
fn disabled_control_space_is_free() {
    assert!(!shortcut(SPACE, CONTROL, false).takes_control_space());
}

#[test]
fn shortcuts_with_another_key_or_more_modifiers_are_not_control_space() {
    // 기본으로 켜져 있는 이모티콘 및 기호(⌃⌘Space)와 다음 입력 소스(⌃⌥Space)
    assert!(!shortcut(SPACE, CONTROL | COMMAND, true).takes_control_space());
    assert!(!shortcut(SPACE, CONTROL | OPTION, true).takes_control_space());
    assert!(!shortcut(SPACE, CONTROL | SHIFT, true).takes_control_space());
    assert!(!shortcut(SPACE, CONTROL | FN, true).takes_control_space());
    assert!(!shortcut(SPACE, COMMAND, true).takes_control_space());
    assert!(!shortcut(KEY_A, CONTROL, true).takes_control_space());
}

// ---------------------------------------------------------------- 키를 쥘 때

fn free_shortcuts() -> Option<Vec<SystemShortcut>> {
    Some(vec![
        shortcut(SPACE, CONTROL, false),
        shortcut(SPACE, CONTROL | COMMAND, true),
    ])
}

#[test]
fn key_is_held_while_every_condition_is_met() {
    assert!(should_hold_key(true, true, abc_and_korean, free_shortcuts));
}

#[test]
fn nothing_is_read_from_the_system_unless_the_setting_is_on_and_the_mac_is_controlled() {
    for (is_setting_on, is_controlled) in [(false, true), (true, false), (false, false)] {
        let held = should_hold_key(
            is_setting_on,
            is_controlled,
            || unreachable!("입력 소스를 읽었다"),
            || unreachable!("단축키를 읽었다"),
        );
        assert!(!held);
    }
}

#[test]
fn key_is_left_alone_when_macos_switches_by_itself() {
    // 둘 다 바꾸면 한 번 눌러 두 번 바뀐다.
    let taken = || Some(vec![shortcut(SPACE, CONTROL, true)]);
    assert!(!should_hold_key(true, true, abc_and_korean, taken));
}

#[test]
fn key_is_left_alone_when_the_shortcuts_cannot_be_read() {
    assert!(!should_hold_key(true, true, abc_and_korean, || None));
}

#[test]
fn key_is_left_alone_when_there_is_nothing_to_switch_to() {
    let only_abc = || vec![source(ABC, true)];
    assert!(!should_hold_key(true, true, only_abc, free_shortcuts));
    assert!(!should_hold_key(true, true, Vec::new, free_shortcuts));
}

// ---------------------------------------------------------------- 다음 입력 소스

fn next(current: &str, previous: Option<&str>, sources: &[InputSource]) -> Option<String> {
    next_source(current, previous, sources).map(|source| source.id.clone())
}

#[test]
fn goes_back_to_the_previous_source() {
    let sources = [
        source(KOREAN, false),
        source(JAPANESE, false),
        source(ABC, true),
    ];
    assert_eq!(
        next(ABC, Some(JAPANESE), &sources).as_deref(),
        Some(JAPANESE)
    );
    assert_eq!(
        next(JAPANESE, Some(KOREAN), &sources).as_deref(),
        Some(KOREAN)
    );
}

#[test]
fn without_a_history_goes_between_the_ascii_source_and_the_first_other_one() {
    let sources = [source(US, true), source(KOREAN, false), source(ABC, true)];
    assert_eq!(next(ABC, None, &sources).as_deref(), Some(KOREAN));
    assert_eq!(next(US, None, &sources).as_deref(), Some(KOREAN));
    assert_eq!(next(KOREAN, None, &sources).as_deref(), Some(US));
}

#[test]
fn two_sources_of_the_same_kind_still_switch() {
    let layouts = [source(US, true), source(ABC, true)];
    assert_eq!(next(US, None, &layouts).as_deref(), Some(ABC));
    let methods = [source(KOREAN, false), source(JAPANESE, false)];
    assert_eq!(next(JAPANESE, None, &methods).as_deref(), Some(KOREAN));
}

#[test]
fn removed_previous_source_is_not_chosen() {
    assert_eq!(
        next(ABC, Some(JAPANESE), &abc_and_korean()).as_deref(),
        Some(KOREAN)
    );
    // 앞선 것이 지금 것과 같으면 바꿀 곳이 아니다.
    assert_eq!(
        next(ABC, Some(ABC), &abc_and_korean()).as_deref(),
        Some(KOREAN)
    );
}

#[test]
fn unknown_current_source_goes_to_the_ascii_one() {
    // 목록에 없는 입력 소스(사용자가 막 지웠다)에서는 영문으로 간다.
    assert_eq!(
        next(JAPANESE, None, &abc_and_korean()).as_deref(),
        Some(ABC)
    );
}

#[test]
fn has_no_next_source_when_there_is_no_other_one() {
    assert_eq!(next(ABC, None, &[source(ABC, true)]), None);
    assert_eq!(next(ABC, Some(KOREAN), &[]), None);
}

// ---------------------------------------------------------------- 기억

#[test]
fn history_remembers_the_last_two_sources() {
    let history = SourceHistory::default().selected(ABC).selected(KOREAN);
    assert_eq!(history.previous(), Some(ABC));
    assert_eq!(history.selected(JAPANESE).previous(), Some(KOREAN));
}

#[test]
fn history_ignores_the_same_source_told_twice() {
    // 한 번 바꿀 때 같은 입력 소스를 두 번 고르므로 알림도 두 번 온다.
    let history = SourceHistory::default()
        .selected(ABC)
        .selected(KOREAN)
        .selected(KOREAN);
    assert_eq!(history.previous(), Some(ABC));
}

#[test]
fn history_has_no_previous_source_at_first() {
    assert_eq!(SourceHistory::default().previous(), None);
    assert_eq!(SourceHistory::default().selected(ABC).previous(), None);
}

#[test]
fn pressing_again_and_again_goes_back_and_forth() {
    let sources = abc_and_korean();
    let mut history = SourceHistory::default().selected(ABC);
    let mut current = ABC.to_string();
    let mut visited = Vec::new();
    for _ in 0..4 {
        current = next(&current, history.previous(), &sources).expect("다음 입력 소스");
        history = history.selected(&current);
        visited.push(current.clone());
    }
    assert_eq!(visited, [KOREAN, ABC, KOREAN, ABC]);
}

// ---------------------------------------------------------------- 살피는 간격

#[test]
fn session_is_noticed_within_two_seconds_and_less_is_done_without_the_host() {
    assert!(watch_interval(true) < Duration::from_secs(2));
    assert!(watch_interval(false) > watch_interval(true));
}

#[test]
fn key_is_settled_again_when_control_starts_or_ends() {
    assert!(needs_update(false, true, Duration::ZERO));
    assert!(needs_update(true, false, Duration::ZERO));
}

#[test]
fn while_controlled_the_conditions_are_read_again_now_and_then() {
    // 조종받는 동안 사용자가 macOS 의 단축키나 입력 소스를 바꿀 수 있다.
    assert!(!needs_update(true, true, Duration::from_secs(1)));
    assert!(needs_update(true, true, RECHECK_INTERVAL));
}

#[test]
fn nothing_is_done_while_nobody_controls_the_mac() {
    assert!(!needs_update(false, false, Duration::from_secs(3600)));
}
