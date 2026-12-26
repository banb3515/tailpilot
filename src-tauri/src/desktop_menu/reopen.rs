//! 앱으로 돌아올 때 보일 창을 고른다(순수 함수, `docs/ARCHITECTURE.md` 15절의 「앱으로 돌아올 때 보이는 창」).
//!
//! macOS 에서 Dock 아이콘을 누르거나 Finder, Spotlight, Launchpad 에서 앱을 다시 열었을 때 쓴다. 창을 움직이는
//! 쪽은 `dock.rs` 다. 규칙은 macOS 만 쓰지만 다른 OS 에서도 테스트한다.

/// 창 이름을 마지막에 쓴 것부터 적어 둔 차례. 창이 포커스를 받을 때마다 맨 앞으로 옮긴다.
#[derive(Debug, Default)]
pub struct UseOrder(Vec<String>);

impl UseOrder {
    /// 그 창이 방금 포커스를 받았다.
    pub fn note_used(&mut self, label: &str) {
        self.forget(label);
        self.0.insert(0, label.to_string());
    }

    /// 그 창이 없어졌다. 닫힌 창의 이름은 새 창이 다시 쓰므로 차례를 물려주지 않게 지운다.
    pub fn forget(&mut self, label: &str) {
        self.0.retain(|known| known != label);
    }

    /// 맨 앞이 0 이다. 포커스를 받은 적 없는 창은 모두 맨 뒤다.
    fn rank(&self, label: &str) -> usize {
        self.0
            .iter()
            .position(|known| known == label)
            .unwrap_or(self.0.len())
    }
}

/// 지금 있는 창 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindow {
    pub label: String,
    pub is_list: bool,
    /// 화면에 보인 적이 있는가. Viewer 창은 그 페이지가 보고할 때까지 숨어 있다(7절).
    pub is_revealed: bool,
    pub is_minimized: bool,
}

/// 앱으로 돌아온 사람에게 보일 창.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReturnTo {
    /// 화면에 나와 있는 창이 있다. 그 가운데 마지막에 쓴 창이다.
    OnScreen(String),
    /// 화면에 나와 있는 창은 없고 최소화한 Viewer 창이 있다. 그 가운데 마지막에 쓴 창이다.
    MinimizedViewer(String),
    /// 목록 창. 최소화돼 있으면 되돌리고, 닫혀 있으면 다시 만든다.
    List,
}

/// 앱으로 돌아올 때 보일 창을 고른다.
///
/// - 화면에 나와 있는 창이 있으면 여느 Mac 앱처럼 마지막에 쓴 창으로 돌아간다. 최소화한 창은 그대로 둔다.
/// - 모두 최소화돼 있으면 원격 화면이 목록 창보다 먼저다. 보던 화면으로 돌아오려고 누른 것으로 본다.
/// - 숨어 있는 Viewer 창은 없는 것으로 친다. 아직 보일 것이 없고, 그 페이지가 보고하면 스스로 앞에 나온다.
///   그것밖에 없으면 목록 창이 떠서 그 장치의 줄이 여는 중이라고 알린다.
pub fn return_to(windows: &[OpenWindow], order: &UseOrder) -> ReturnTo {
    let last_used = |is_wanted: fn(&OpenWindow) -> bool| {
        windows
            .iter()
            .filter(|window| window.is_revealed && is_wanted(window))
            .min_by_key(|window| order.rank(&window.label))
            .map(|window| window.label.clone())
    };
    if let Some(label) = last_used(|window| !window.is_minimized) {
        return ReturnTo::OnScreen(label);
    }
    last_used(|window| !window.is_list).map_or(ReturnTo::List, ReturnTo::MinimizedViewer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "main";
    const DESK: &str = "viewer-a";
    const LAPTOP: &str = "viewer-b";

    fn list() -> OpenWindow {
        OpenWindow {
            label: LIST.to_string(),
            is_list: true,
            is_revealed: true,
            is_minimized: false,
        }
    }

    fn viewer(label: &str) -> OpenWindow {
        OpenWindow {
            label: label.to_string(),
            is_list: false,
            ..list()
        }
    }

    fn minimized(window: OpenWindow) -> OpenWindow {
        OpenWindow {
            is_minimized: true,
            ..window
        }
    }

    /// 페이지가 아직 보고하지 않아 숨어 있는 창.
    fn hidden(window: OpenWindow) -> OpenWindow {
        OpenWindow {
            is_revealed: false,
            ..window
        }
    }

    /// 적은 차례대로 쓴 뒤의 기록. 마지막에 적은 것이 마지막에 쓴 창이다.
    fn used(labels: &[&str]) -> UseOrder {
        let mut order = UseOrder::default();
        for label in labels {
            order.note_used(label);
        }
        order
    }

    fn on_screen(label: &str) -> ReturnTo {
        ReturnTo::OnScreen(label.to_string())
    }

    fn minimized_viewer(label: &str) -> ReturnTo {
        ReturnTo::MinimizedViewer(label.to_string())
    }

    #[test]
    fn remote_window_comes_back_instead_of_the_closed_list() {
        // 장치에 연결하고 목록 창을 닫은 뒤 다른 앱을 쓰다가 Dock 아이콘을 누른 경우다.
        assert_eq!(
            return_to(&[viewer(DESK)], &used(&[LIST, DESK])),
            on_screen(DESK)
        );
    }

    #[test]
    fn list_opens_when_no_window_is_left() {
        assert_eq!(return_to(&[], &used(&[])), ReturnTo::List);
        // 닫힌 창의 이름이 차례에 남아 있어도 없는 창을 고르지 않는다.
        assert_eq!(return_to(&[], &used(&[LIST, DESK])), ReturnTo::List);
    }

    #[test]
    fn minimized_remote_window_comes_back_instead_of_the_list() {
        let order = used(&[DESK, LIST]);
        assert_eq!(
            return_to(&[minimized(viewer(DESK))], &order),
            minimized_viewer(DESK)
        );
        // 목록 창도 최소화돼 있으면, 그것을 나중에 썼어도 원격 화면을 되돌린다.
        assert_eq!(
            return_to(&[minimized(list()), minimized(viewer(DESK))], &order),
            minimized_viewer(DESK)
        );
    }

    #[test]
    fn minimized_list_comes_back_when_there_is_no_remote_window() {
        assert_eq!(
            return_to(&[minimized(list())], &used(&[LIST])),
            ReturnTo::List
        );
    }

    #[test]
    fn window_used_last_wins_among_the_ones_on_screen() {
        let windows = [list(), viewer(DESK), viewer(LAPTOP)];
        assert_eq!(
            return_to(&windows, &used(&[LAPTOP, LIST, DESK])),
            on_screen(DESK)
        );
        assert_eq!(
            return_to(&windows, &used(&[LIST, DESK, LAPTOP])),
            on_screen(LAPTOP)
        );
        assert_eq!(
            return_to(&windows, &used(&[DESK, LAPTOP, LIST])),
            on_screen(LIST)
        );
    }

    #[test]
    fn minimized_window_stays_down_while_another_is_on_screen() {
        // 여느 Mac 앱과 같다. 나와 있는 창이 있으면 최소화한 창은 그대로 둔다.
        assert_eq!(
            return_to(&[list(), minimized(viewer(DESK))], &used(&[LIST, DESK])),
            on_screen(LIST)
        );
        assert_eq!(
            return_to(
                &[viewer(LAPTOP), minimized(viewer(DESK))],
                &used(&[LAPTOP, DESK])
            ),
            on_screen(LAPTOP)
        );
    }

    #[test]
    fn remote_window_used_last_wins_among_the_minimized_ones() {
        let windows = [minimized(viewer(DESK)), minimized(viewer(LAPTOP))];
        assert_eq!(
            return_to(&windows, &used(&[LAPTOP, DESK])),
            minimized_viewer(DESK)
        );
        assert_eq!(
            return_to(&windows, &used(&[DESK, LAPTOP])),
            minimized_viewer(LAPTOP)
        );
    }

    #[test]
    fn window_whose_page_has_not_reported_does_not_count() {
        // 아직 보일 것이 없는 창이다. 목록 창이 떠서 그 줄이 여는 중이라고 알린다.
        assert_eq!(
            return_to(&[hidden(viewer(DESK))], &used(&[LIST])),
            ReturnTo::List
        );
        assert_eq!(
            return_to(&[hidden(viewer(DESK)), viewer(LAPTOP)], &used(&[LAPTOP])),
            on_screen(LAPTOP)
        );
    }

    #[test]
    fn window_that_never_had_the_focus_comes_after_the_used_ones() {
        let windows = [viewer(DESK), viewer(LAPTOP)];
        assert_eq!(return_to(&windows, &used(&[LAPTOP])), on_screen(LAPTOP));
        // 어느 것도 쓴 적이 없으면 받은 차례의 앞의 것이다. 창이 있는데 목록을 열지는 않는다.
        assert_eq!(return_to(&windows, &used(&[])), on_screen(DESK));
    }

    #[test]
    fn name_reused_by_a_new_window_does_not_inherit_the_old_turn() {
        let mut order = used(&[LAPTOP, DESK]);
        order.forget(DESK);
        assert_eq!(
            return_to(&[viewer(DESK), viewer(LAPTOP)], &order),
            on_screen(LAPTOP)
        );
    }
}
