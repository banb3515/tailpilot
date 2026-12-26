//! 데스크톱: Viewer 창의 페이지가 살아 있는지 지켜보는 기록 (`docs/ARCHITECTURE.md` 7절의 「페이지 감시」).
//!
//! shim 은 상태가 바뀔 때만 보고한다. 그래서 페이지를 그리던 프로세스가 죽거나(Windows 의 WebView2 는 그 자리에
//! 「이 페이지에 문제가 있습니다」 화면을 띄운다) 호스트의 문서가 끝내 뜨지 않으면, 첫 화면의 줄은 마지막 보고에
//! 멈춰 있다. 셸이 창마다 정해 둔 간격으로 「shim 이 든 문서가 떠 있는가」([`super::PROBE_SCRIPT`])를 묻는다.
//!
//! 창은 숨긴 채로 만들고, 그 페이지가 처음 보고했을 때 화면에 보인다([`hidden_window`]). 숨어 있는 동안에는
//! 기한([`REVEAL_DEADLINE_PROBES`])만 본다. 그때까지 보고가 없으면 그 열기를 포기하고, 창은 보이지 않은 채로
//! 없어진다. 물음에 답했는지는 보지 않는다. shim 이 든 문서가 떠서 답은 하지만 다 읽지 못해 보고하지 못하는
//! 페이지도 보일 것이 없기는 같다.
//!
//! 화면에 보인 창은 잇달아 답이 없으면 `failed` 로 보인다. macOS 에서는 창을 그대로 둔다. 답이나 보고가 다시 오면
//! 마지막으로 보고된 상태로 돌아간다. Windows 에서는 그 창에 WebView2 가 그린 화면이 떠 있으므로 창을 끝낸다
//! (`viewer/desktop/page_watch.rs`).
//!
//! 「shim 이 없는 문서가 떠 있다」(0)고 두 번 잇달아 답한 창은 숨어 있든 보였든 끝낸다
//! ([`ViewerRegistry::probe_found_no_shim`]). 한 번은 두 문서 사이에 떨어진 물음일 수 있다.
//!
//! 기계가 잠들었거나 앱이 멈춰 있던 시간은 창의 탓으로 세지 않는다. 한 차례를 통째로 놓치고 온 감시
//! ([`MISSED_TURN`])와, 앞선 물음이 아직 화면(UI) 스레드에 닿지 않은 차례([`ProbeVerdict::Wait`])가 그것이다.
//!
//! 전체 화면인 창의 페이지가 실패하면(페이지가 실패를 보고했거나 답이 없어졌다) 그 창을 전체 화면에서 꺼낸다.
//! Windows 의 전체 화면 창에는 제목 막대도 닫기 단추도 없어서, 페이지가 죽으면 화면에 누를 것이 남지 않는다.
//! 보고된 실패는 연결 한 번에 한 번만 꺼내고(사용자가 다시 들어간 전체 화면을 그대로 둔다), 답이 없어진 창은
//! 전체 화면이면 언제나 꺼낸다.
//!
//! 여기에는 판단과 기록만 둔다. 시간을 재고 창에 묻고 창을 바꾸는 일은 `viewer/desktop.rs` 가 한다.

use std::time::Duration;

use super::{PROBE_SCRIPT, ViewerEntry, ViewerPhase, ViewerRegistry, ViewerState};

/// 숨긴 채로 만든 창을 화면에 보이는 판단과, 창의 열기를 실패로 끝내는 판단.
mod hidden_window;

pub use hidden_window::{FailedWindow, WindowFault};

/// 창에 묻는 간격.
pub const PROBE_INTERVAL: Duration = Duration::from_secs(5);

/// 앞선 차례에서 이만큼 지나서 온 차례는 한 차례를 통째로 놓친 것이다. 기계가 잠들었거나 앱이 멈춰 있었다.
///
/// 그동안 페이지도 멈춰 있었으므로 그 시간을 「답이 없었다」로 세지 않는다. 바쁜 기계에서 조금 늦은 차례는 센다.
/// 그것까지 빼면 기한이 끝없이 밀릴 수 있다.
pub const MISSED_TURN: Duration = Duration::from_secs(PROBE_INTERVAL.as_secs() * 2);

/// 아직 숨어 있는 창에 묻는 스크립트. [`PROBE_SCRIPT`] 와 같고, 빈 문서에는 0 이 아니라 값 없는 답을 한다.
///
/// 새 창은 호스트의 문서가 올 때까지 빈 문서(`about:blank`)를 띄우고 있고, 그 문서에는 shim 이 없다. 그것을 0 으로
/// 세면 페이지를 늦게 주는 호스트의 창이 기한([`REVEAL_DEADLINE_PROBES`])보다 먼저 끝난다.
pub const HIDDEN_PROBE_SCRIPT: &str =
    "window.__tailpilot ? 1 : (location.href === 'about:blank' ? null : 0)";

/// 잇달아 이만큼 물었는데 답도 보고도 없으면 그 창의 페이지를 죽은 것으로 본다.
///
/// 간격과 곱하면 15초이고, 다음 물음 때 판정하므로 마지막 답에서 15~20초 뒤다. 창을 막 만들었을 때는
/// 첫 물음이 5초 뒤라서 20초가 된다. 모바일이 호스트의 문서를 기다리는 시간([`super::open_watch`])과 같고,
/// 페이지를 15초 늦게 주는 호스트도 실패로 보이지 않는다. 죽지 않은 페이지가 이만큼 답하지 못하는 것은
/// 스크립트가 15초 넘게 멈췄을 때뿐이고, 그때도 다음 답에 되돌아온다.
pub const MAX_UNANSWERED_PROBES: u32 = 3;

/// 숨긴 채로 만든 창이 이만큼 묻는 동안 한 번도 보고하지 않으면 그 열기를 포기한다.
///
/// 네 번째 물음, 곧 창을 만든 지 20초 뒤다. 답이 없는 창을 판정하는 때와 같고, 모바일이 호스트의 문서를
/// 기다리는 시간과도 같다. 물음에 답했는지와 상관없이 센다.
pub const REVEAL_DEADLINE_PROBES: u32 = MAX_UNANSWERED_PROBES + 1;

/// 창 하나를 지켜보는 기록.
#[derive(Debug, Default)]
pub(super) struct Liveness {
    /// 이 창을 맡은 감시의 번호. 창 이름은 닫힌 것을 다시 쓰므로, 앞선 창의 감시가 새 창을 건드리지 않게 한다.
    /// 창을 등록할 때 받는다. 그 창에 늦게 닿는 일(물음의 답, 닫혔다는 알림)도 이 번호로 그 창을 가린다.
    watch: u64,
    /// 이 창을 화면에 보였는가. 창은 숨긴 채로 만들고, 그 페이지가 처음 보고했을 때 보인다([`hidden_window`]).
    revealed: bool,
    /// 이 창을 닫기로 했는가(「연결 끊기」). 닫히는 중인 창은 그 페이지가 보고해도 화면에 보이지 않는다.
    /// 아직 만들고 있어서 닫을 창이 없을 때에도 적어 둔다. 만드는 쪽이 다 만든 뒤에 보고 닫는다([`hidden_window`]).
    closing: bool,
    /// 숨어 있는 동안 지나간 물음의 수. 답이 와도 0 으로 돌아가지 않는다.
    hidden_probes: u32,
    /// 마지막 답이나 보고 뒤로 답 없이 지나간 물음의 수.
    unanswered: u32,
    /// 답이 없어 `failed` 로 보이는 중인가.
    unresponsive: bool,
    /// 마지막으로 창에 물은 물음의 번호. 물음마다 하나씩 는다.
    asked: u64,
    /// 보낸 물음이 아직 화면(UI) 스레드에 닿지 않았는가.
    in_transit: bool,
    /// 「shim 이 없는 문서가 떠 있다」(0)는 답을 마지막으로 받은 물음의 번호.
    shimless: Option<u64>,
    /// 실패했을 때 전체 화면에서 이미 한 번 꺼냈는가. 다시 `connected` 가 될 때까지는 페이지가 실패를
    /// 보고해도 또 꺼내지 않는다. 꺼낸 뒤에 사용자가 스스로 다시 전체 화면으로 들어간 것을 되돌리지 않으려는
    /// 것이다. 페이지가 답하지 않게 됐을 때는 이 값과 상관없이 꺼낸다.
    left_fullscreen: bool,
}

/// 감시가 물을 때가 됐을 때 할 일.
#[derive(Debug, Clone, PartialEq)]
pub enum ProbeVerdict {
    /// 그 창은 닫혔거나 같은 이름의 새 창으로 바뀌었다. 감시를 끝낸다.
    Stop,
    /// 창에 묻는다.
    Probe,
    /// 앞선 물음이 아직 화면(UI) 스레드에 닿지 않았다. 그 스레드가 멈춰 있는 것이다. 페이지의 보고와 답도 그
    /// 스레드로 오므로 이번 차례는 세지 않고, 또 묻지도 않는다.
    Wait,
    /// 숨긴 채로 기한([`REVEAL_DEADLINE_PROBES`])이 됐는데 그 페이지가 한 번도 보고하지 않았다. 창을 보이지 않은
    /// 채로 그 열기를 실패로 끝낸다([`ViewerRegistry::fail_window`]). 여기서는 기록을 바꾸지 않는다.
    GiveUp,
    /// 방금 답이 없는 창으로 판정했다. 첫 화면에 알리고, 창에는 계속 묻는다.
    Unresponsive {
        /// 장치의 대표 상태.
        state: ViewerState,
        /// 이 창을 전체 화면에서 꺼내야 하는가.
        leave_fullscreen: bool,
    },
}

/// 창에 할 물음 하나([`ViewerRegistry::probe_delivered`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    /// 그 창에 한 물음의 번호. 답이 어느 물음의 것인지 가린다.
    pub number: u64,
    /// 창에서 돌릴 스크립트.
    pub script: &'static str,
}

impl ViewerEntry {
    /// 답이 없어 `failed` 로 보이는 중인가.
    pub(super) fn is_unresponsive(&self) -> bool {
        self.liveness.unresponsive
    }

    /// shim 의 보고를 반영한 뒤에 부른다. 보고는 페이지가 살아 있다는 뜻이다.
    /// `was_failed` 는 보고 전에 이 창이 `failed` 로 보였는가이다. 전체 화면에서 꺼내야 하면 `true`.
    pub(super) fn settle_report(&mut self, was_failed: bool) -> bool {
        self.note_alive();
        match self.state.phase {
            ViewerPhase::Connected => {
                // 원격 화면이 다시 나왔다. 다음에 실패하면 다시 꺼낸다.
                self.liveness.left_fullscreen = false;
                false
            }
            ViewerPhase::Failed if !was_failed => self.take_fullscreen_exit(),
            _ => false,
        }
    }

    /// 물을 때가 됐다. 아직 숨어 있는 창이면 그 물음을 세고, 기한에 닿았으면 `true`.
    fn reaches_reveal_deadline(&mut self) -> bool {
        if self.liveness.revealed {
            return false;
        }
        self.liveness.hidden_probes = self.liveness.hidden_probes.saturating_add(1);
        self.liveness.hidden_probes >= REVEAL_DEADLINE_PROBES
    }

    fn note_alive(&mut self) {
        self.restart_count();
        self.liveness.unresponsive = false;
    }

    /// 지금까지 답이 없던 것과 0 이라던 답을 잊고 다시 센다. 숨어 있는 창의 기한은 건드리지 않는다.
    fn restart_count(&mut self) {
        self.liveness.unanswered = 0;
        self.liveness.shimless = None;
    }

    /// 이 창의 페이지가 방금 실패를 보고했다. 전체 화면이고 아직 꺼낸 적이 없으면 꺼내라고 답하고, 꺼냈다고 적는다.
    fn take_fullscreen_exit(&mut self) -> bool {
        if !self.fullscreen || self.liveness.left_fullscreen {
            return false;
        }
        self.liveness.left_fullscreen = true;
        true
    }

    /// 이 창의 페이지가 방금 답하지 않게 됐다. 전체 화면이면 언제나 꺼내라고 답하고, 꺼냈다고 적는다.
    ///
    /// 살아 있는 페이지에는 전체 화면 단추와 단축키가 있어서 사용자가 스스로 고른 전체 화면을 그대로 둘 수 있다.
    /// 죽은 페이지에는 둘 다 없다. 그래서 앞서 꺼낸 적이 있어도, 이미 실패로 보이던 창이어도 꺼낸다.
    /// 판정은 답이 끊길 때마다 한 번뿐이라 같은 죽음에 되풀이해 꺼내지 않는다.
    fn take_fullscreen_exit_of_dead_page(&mut self) -> bool {
        if !self.fullscreen {
            return false;
        }
        self.liveness.left_fullscreen = true;
        true
    }
}

impl ViewerRegistry {
    /// 숨긴 채로 만들 창을 등록하고, 그 창을 맡을 감시의 번호를 돌려준다.
    ///
    /// 창을 만들기 전에 부른다. 페이지는 창을 만드는 일이 다 끝나기 전에도 보고할 수 있고 실패할 수도 있어서,
    /// 그때 이미 기록과 번호가 있어야 한다.
    pub fn insert_watched(&mut self, label: &str, origin: &str, title: Option<String>) -> u64 {
        self.insert(label, origin, title);
        let watch = self.last_watch.wrapping_add(1);
        self.last_watch = watch;
        if let Some(entry) = self.entries.get_mut(label) {
            entry.liveness.watch = watch;
        }
        watch
    }

    /// 그 창을 맡은 감시의 번호. 모르는 창이면 `None`.
    pub fn watch_of(&self, label: &str) -> Option<u64> {
        self.entries.get(label).map(|entry| entry.liveness.watch)
    }

    /// `watch` 번 감시가 맡은 창이 닫혔다. 그 창을 지우고 장치에 남은 상태를 돌려준다.
    ///
    /// 이미 지워졌거나(실패로 끝내면서 지웠다) 그 이름을 새 창이 다시 쓰고 있으면 아무것도 하지 않는다.
    pub fn remove_watched(&mut self, label: &str, watch: u64) -> Option<ViewerState> {
        self.forget_closed(label, watch).map(|closed| closed.state)
    }

    /// `watch` 번 감시가 물을 때가 됐다. 숨긴 채로 기한이 된 창은 포기하고, 보인 창은 지난 물음들에 답이
    /// 없었으면 답이 없는 창으로 판정한다.
    ///
    /// `waited` 는 앞선 차례에서 지난 시간이고, 기계가 잠들어 있던 시간도 든다. 놓친 시간은 세지 않는다
    /// ([`MISSED_TURN`]). 묻기로 했으면 그 물음이 화면(UI) 스레드에 닿았을 때 [`Self::probe_delivered`] 를 부른다.
    pub fn probe_tick(&mut self, label: &str, watch: u64, waited: Duration) -> ProbeVerdict {
        let Some(entry) = self.watched_entry(label, watch) else {
            return ProbeVerdict::Stop;
        };
        if entry.liveness.in_transit {
            entry.restart_count();
            return ProbeVerdict::Wait;
        }
        entry.liveness.in_transit = true;
        if waited >= MISSED_TURN {
            entry.restart_count();
            entry.liveness.unanswered = 1;
            return ProbeVerdict::Probe;
        }
        if entry.reaches_reveal_deadline() {
            return ProbeVerdict::GiveUp;
        }
        let silent = entry.liveness.unanswered >= MAX_UNANSWERED_PROBES;
        // 이제 보낼 물음을 센다. 답이나 보고가 오면 0 으로 돌아간다.
        entry.liveness.unanswered = entry.liveness.unanswered.saturating_add(1);
        if !silent || entry.liveness.unresponsive {
            return ProbeVerdict::Probe;
        }
        entry.liveness.unresponsive = true;
        let leave_fullscreen = entry.take_fullscreen_exit_of_dead_page();
        let origin = entry.origin.clone();
        match self.aggregate(&origin) {
            Some(state) => ProbeVerdict::Unresponsive {
                state,
                leave_fullscreen,
            },
            None => ProbeVerdict::Stop,
        }
    }

    /// `watch` 번 감시가 보낸 물음이 화면(UI) 스레드에 닿았다. 이제 창에 할 물음을 돌려준다.
    /// 그사이 창이 닫혔거나 같은 이름의 새 창으로 바뀌었으면 `None` 이고, 묻지 않는다.
    pub fn probe_delivered(&mut self, label: &str, watch: u64) -> Option<Question> {
        let liveness = &mut self.watched_entry(label, watch)?.liveness;
        liveness.in_transit = false;
        liveness.asked = liveness.asked.wrapping_add(1);
        Some(Question {
            number: liveness.asked,
            script: if liveness.revealed {
                PROBE_SCRIPT
            } else {
                HIDDEN_PROBE_SCRIPT
            },
        })
    }

    /// `number` 번 물음에 창이 「shim 이 없는 문서가 떠 있다」(0)고 답했다. 바로 앞 물음에도 그렇게 답했으면
    /// `true` 이고, 부른 쪽이 그 창을 끝낸다.
    ///
    /// 한 번으로는 끝내지 않는다. 물음이 두 문서 사이에 떨어졌을 수 있다. 다음 물음이 나간 뒤에 온 답은 세지
    /// 않는다. 밀렸던 답들이 한꺼번에 오면 모두 같은 순간의 문서를 본 것이다.
    pub fn probe_found_no_shim(&mut self, label: &str, watch: u64, number: u64) -> bool {
        let Some(entry) = self.watched_entry(label, watch) else {
            return false;
        };
        if entry.liveness.asked != number {
            return false;
        }
        let previous = entry.liveness.shimless.replace(number);
        previous == Some(number.wrapping_sub(1))
    }

    /// `watch` 번 감시의 물음에 창이 「살아 있다」고 답했다.
    /// 답이 없는 창으로 보이던 중이었으면 되돌리고 장치의 대표 상태를 돌려준다.
    pub fn probe_answered(&mut self, label: &str, watch: u64) -> Option<ViewerState> {
        let entry = self.watched_entry(label, watch)?;
        let was_unresponsive = entry.liveness.unresponsive;
        entry.note_alive();
        if !was_unresponsive {
            return None;
        }
        let origin = entry.origin.clone();
        self.aggregate(&origin)
    }

    /// `watch` 번 감시가 맡은 창. 닫혔거나 같은 이름의 새 창으로 바뀌었으면 `None`.
    fn watched(&self, label: &str, watch: u64) -> Option<&ViewerEntry> {
        self.entries
            .get(label)
            .filter(|entry| entry.liveness.watch == watch)
    }

    /// [`ViewerRegistry::watched`] 와 같고, 기록을 고칠 때 쓴다.
    fn watched_entry(&mut self, label: &str, watch: u64) -> Option<&mut ViewerEntry> {
        self.entries
            .get_mut(label)
            .filter(|entry| entry.liveness.watch == watch)
    }
}

#[cfg(test)]
mod tests;
