//! Windows 의 트레이 메뉴와 점프 목록에 무엇을 넣을지 정한다(순수 함수).
//!
//! OS 를 부르는 코드(`tray.rs`, `jump_list.rs`)는 Windows 에서만 컴파일된다. 무엇을 보여 주고
//! 눌린 항목이 무슨 뜻인지는 여기 두어 다른 OS 에서도 테스트한다.

use super::launch_args::connect_arguments;
use super::locale::MenuTexts;
use crate::quick_connect::QuickEntry;

/// 「TailPilot 열기」 항목의 id.
pub const OPEN_ID: &str = "tailpilot-open";
/// 「종료」 항목의 id.
pub const QUIT_ID: &str = "tailpilot-quit";
/// 「전체 화면 끝내기」 항목의 id.
pub const LEAVE_FULLSCREEN_ID: &str = "tailpilot-leave-fullscreen";
/// 장치 항목의 id 앞에 붙는 글. 뒤는 장치 id 다.
const CONNECT_PREFIX: &str = "tailpilot-connect:";
/// 누를 수 없는 「연결할 수 있는 장치가 없습니다」 줄의 id.
const EMPTY_ID: &str = "tailpilot-no-devices";

/// 트레이 메뉴의 한 줄.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayLine {
    Item {
        id: String,
        text: String,
        enabled: bool,
    },
    Separator,
}

/// 트레이 메뉴에서 눌린 항목이 뜻하는 일.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    OpenLauncher,
    Quit,
    /// 전체 화면인 Viewer 창을 모두 평소 창으로 되돌린다(`docs/ARCHITECTURE.md` 7절의 「전체 화면에서 나오기」).
    LeaveFullscreen,
    /// 그 id 의 장치를 연다. id 는 `quick_connect::open_from_outside` 가 다시 확인한다.
    Connect(String),
}

/// 점프 목록의 작업 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTask {
    pub title: String,
    pub description: String,
    /// 앱 실행 파일에 넘길 인자.
    pub arguments: String,
}

/// Windows 메뉴는 `&` 뒤의 글자를 단축 글자로 읽는다. 이름에 든 `&` 가 그대로 보이게 겹쳐 적는다.
fn escape_mnemonic(text: &str) -> String {
    text.replace('&', "&&")
}

fn item(id: impl Into<String>, text: impl Into<String>, enabled: bool) -> TrayLine {
    TrayLine::Item {
        id: id.into(),
        text: text.into(),
        enabled,
    }
}

/// 트레이 메뉴의 줄: 「TailPilot 열기」, 「전체 화면 끝내기」, 바로 연결할 장치들, 「종료」.
///
/// 「전체 화면 끝내기」는 늘 둔다. 메뉴는 바로 연결 목록이 바뀔 때만 다시 만들어서 창의 상태를 따라가지 못하고,
/// 전체 화면인 창이 없을 때 누르면 아무 일도 일어나지 않는다.
pub fn tray_lines(entries: &[QuickEntry], texts: &MenuTexts) -> Vec<TrayLine> {
    let mut lines = vec![
        item(OPEN_ID, texts.open_launcher, true),
        item(LEAVE_FULLSCREEN_ID, texts.leave_fullscreen, true),
        TrayLine::Separator,
    ];
    if entries.is_empty() {
        lines.push(item(EMPTY_ID, texts.no_devices, false));
    }
    lines.extend(entries.iter().map(|entry| {
        item(
            format!("{CONNECT_PREFIX}{}", entry.id),
            escape_mnemonic(&entry.label),
            true,
        )
    }));
    lines.push(TrayLine::Separator);
    lines.push(item(QUIT_ID, texts.quit, true));
    lines
}

/// 눌린 메뉴 항목의 id 를 할 일로 읽는다. 우리 항목이 아니면 `None`.
pub fn tray_action(menu_id: &str) -> Option<TrayAction> {
    match menu_id {
        OPEN_ID => Some(TrayAction::OpenLauncher),
        QUIT_ID => Some(TrayAction::Quit),
        LEAVE_FULLSCREEN_ID => Some(TrayAction::LeaveFullscreen),
        other => other
            .strip_prefix(CONNECT_PREFIX)
            .filter(|id| !id.is_empty())
            .map(|id| TrayAction::Connect(id.to_string())),
    }
}

/// 점프 목록에 넣을 작업. 인자로 안전하게 넘길 수 없는 id 의 장치는 뺀다.
pub fn jump_tasks(entries: &[QuickEntry], texts: &MenuTexts) -> Vec<JumpTask> {
    entries
        .iter()
        .filter_map(|entry| {
            Some(JumpTask {
                title: entry.label.clone(),
                description: texts.connect_to(&entry.label),
                arguments: connect_arguments(&entry.id)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::locale::MenuLocale;
    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";
    const LAN: &str = "http://192.168.0.10:7444";

    fn entry(id: &str, label: &str) -> QuickEntry {
        QuickEntry {
            id: id.to_string(),
            label: label.to_string(),
            os: None,
        }
    }

    fn item(id: &str, text: &str, enabled: bool) -> TrayLine {
        TrayLine::Item {
            id: id.to_string(),
            text: text.to_string(),
            enabled,
        }
    }

    #[test]
    fn tray_menu_lists_open_then_devices_then_quit() {
        let entries = [entry(DESK, "Desk"), entry(LAN, "Den")];

        let lines = tray_lines(&entries, MenuLocale::Ko.texts());

        assert_eq!(
            lines,
            vec![
                item(OPEN_ID, "TailPilot 열기", true),
                item(LEAVE_FULLSCREEN_ID, "전체 화면 끝내기", true),
                TrayLine::Separator,
                item(&format!("{CONNECT_PREFIX}{DESK}"), "Desk", true),
                item(&format!("{CONNECT_PREFIX}{LAN}"), "Den", true),
                TrayLine::Separator,
                item(QUIT_ID, "종료", true),
            ]
        );
    }

    #[test]
    fn tray_menu_without_devices_says_so_on_a_line_that_cannot_be_chosen() {
        let lines = tray_lines(&[], MenuLocale::En.texts());

        assert_eq!(
            lines,
            vec![
                item(OPEN_ID, "Open TailPilot", true),
                item(LEAVE_FULLSCREEN_ID, "Exit full screen", true),
                TrayLine::Separator,
                item(EMPTY_ID, "No devices to connect to", false),
                TrayLine::Separator,
                item(QUIT_ID, "Quit", true),
            ]
        );
    }

    #[test]
    fn ampersand_in_a_device_name_is_shown_as_it_is() {
        let lines = tray_lines(&[entry(DESK, "R&D && Lab")], MenuLocale::En.texts());

        assert_eq!(
            lines[3],
            item(&format!("{CONNECT_PREFIX}{DESK}"), "R&&D &&&& Lab", true)
        );
    }

    #[test]
    fn chosen_item_is_read_back_as_its_action() {
        assert_eq!(tray_action(OPEN_ID), Some(TrayAction::OpenLauncher));
        assert_eq!(tray_action(QUIT_ID), Some(TrayAction::Quit));
        let lines = tray_lines(&[entry(DESK, "Desk")], MenuLocale::Ko.texts());
        let TrayLine::Item { id, .. } = &lines[3] else {
            panic!("장치 줄이 아님: {:?}", lines[3]);
        };
        assert_eq!(tray_action(id), Some(TrayAction::Connect(DESK.to_string())));
    }

    #[test]
    fn leaving_fullscreen_is_offered_whether_or_not_there_are_devices() {
        // 전체 화면인 창의 페이지가 죽으면 화면에 누를 것이 없다. Windows 키로 닿는 이 메뉴가 나오는 길이다.
        for entries in [vec![], vec![entry(DESK, "Desk")]] {
            let lines = tray_lines(&entries, MenuLocale::En.texts());
            let TrayLine::Item { id, enabled, .. } = &lines[1] else {
                panic!("항목이 아님: {:?}", lines[1]);
            };
            assert!(enabled);
            assert_eq!(tray_action(id), Some(TrayAction::LeaveFullscreen));
        }
    }

    #[test]
    fn item_of_another_menu_or_the_empty_line_is_no_action() {
        assert_eq!(tray_action(EMPTY_ID), None);
        assert_eq!(tray_action("quit"), None);
        assert_eq!(tray_action(""), None);
        // 장치 id 가 빠진 항목은 열 것이 없다.
        assert_eq!(tray_action(CONNECT_PREFIX), None);
    }

    #[test]
    fn jump_list_task_starts_the_app_with_the_connect_argument() {
        let tasks = jump_tasks(&[entry(DESK, "Desk")], MenuLocale::Ko.texts());

        assert_eq!(
            tasks,
            vec![JumpTask {
                title: "Desk".to_string(),
                description: "Desk에 연결".to_string(),
                arguments: format!("--connect {DESK}"),
            }]
        );
    }

    #[test]
    fn jump_list_skips_a_device_whose_id_cannot_be_passed_as_an_argument() {
        let entries = [entry("http://desk local:7444", "Odd"), entry(LAN, "Den")];

        let tasks = jump_tasks(&entries, MenuLocale::En.texts());

        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Den");
        assert_eq!(tasks[0].description, "Connect to Den");
    }

    #[test]
    fn jump_list_is_empty_when_nothing_can_be_connected() {
        assert!(jump_tasks(&[], MenuLocale::En.texts()).is_empty());
    }
}
