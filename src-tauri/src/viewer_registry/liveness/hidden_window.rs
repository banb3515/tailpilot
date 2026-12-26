//! 데스크톱: 숨긴 채로 만든 Viewer 창을 화면에 보이는 판단과, 창의 열기를 실패로 끝내는 판단.
//!
//! 창은 숨긴 채로 만든다. 호스트의 문서가 떴다는 것은 그 페이지의 shim 이 보고해야 알 수 있고, 그 전에 창에
//! 떠 있는 것은 빈 화면이거나 웹 엔진이 스스로 그린 화면(오류 화면)일 수 있다. 그래서 첫 보고가 온 창만
//! 보인다([`ViewerRegistry::reveal`]).
//!
//! 호스트의 문서가 뜨지 못한 창은 없앤다([`ViewerRegistry::fail_window`]). 창이 사라지므로 첫 화면이 까닭을
//! 알릴 수 있게 그 장치에 창 없는 실패 기록을 남긴다. 그 장치에 화면에 보인 다른 창이 있으면 남기지 않는다.
//! 사용자는 그 창으로 그 장치를 쓰고 있고, 실패한 것은 호스트의 페이지가 스스로 연 추가 창이다.
//!
//! 닫기로 한 창(「연결 끊기」)은 그 뒤에 페이지가 보고해도 보이지 않는다([`ViewerRegistry::begin_close`]).
//! 보인 적 없이 닫힌 창의 열기는 호스트의 문서를 보지 못하고 끝난 것이다([`ViewerRegistry::forget_closed`]).
//!
//! 여기에는 판단과 기록만 둔다. 창을 보이고 닫고 없애는 일은 `viewer/desktop.rs` 가 한다.

use super::super::{FailureReason, ViewerPhase, ViewerRegistry, ViewerState};

/// 창의 열기를 실패로 끝내는 까닭.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFault {
    /// 숨긴 채로 기한이 지나도록 그 페이지가 한 번도 보고하지 않았다([`super::ProbeVerdict::GiveUp`]).
    /// 그사이 보고가 와서 화면에 보인 창은 끝내지 않는다.
    NeverReported,
    /// 호스트의 주소로 로드가 끝났는데 shim 이 없는 문서였거나, 정해 둔 간격의 물음에 두 번 잇달아 그런 문서가
    /// 떠 있다고 답했다(엔진의 오류 화면, HTML 이 아닌 답).
    /// 화면에 보인 창도 끝낸다. 사용자 앞에 호스트의 것이 아닌 화면이 떠 있기 때문이다.
    ShimlessDocument,
    /// 화면에 보인 창의 페이지가 답하지 않게 됐다([`super::ProbeVerdict::Unresponsive`]). 엔진이 그 자리에 자기
    /// 화면을 그리는 Windows 에서만 이 까닭으로 끝낸다. 그사이 다시 답한 창은 끝내지 않는다.
    Unresponsive,
}

/// 실패로 끝낼 창을 어떻게 다룰지([`ViewerRegistry::plan_window_failure`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailurePlan {
    /// 그 창의 장치.
    pub origin: String,
    /// 실패 기록을 남기는가. 그 장치에 화면에 보인 다른 창이 있으면 남기지 않고 이 창만 닫는다.
    pub records: bool,
    /// 이 창이 화면에 보인 적이 있는가. 사용자가 보던 창이 사라지는 것이면 목록 창이 앞으로 나온다.
    pub was_revealed: bool,
}

/// 실패로 끝낸 창([`ViewerRegistry::fail_window`]).
#[derive(Debug, Clone, PartialEq)]
pub struct FailedWindow {
    /// 끝내면서 내린 판단.
    pub plan: FailurePlan,
    /// 그 장치에 다른 창이 남았는가. 숨어 있는 창도 센다. 남았으면 꺼내 쓴 토큰은 그 창의 것일 수 있다.
    pub has_other_windows: bool,
    /// 그 창을 지운 뒤 장치의 상태. 부른 쪽이 첫 화면에 알린다.
    pub state: ViewerState,
}

/// 닫힌 창([`ViewerRegistry::forget_closed`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedWindow {
    /// 그 창의 장치.
    pub origin: String,
    /// 그 창이 화면에 보인 적이 있는가. 없으면 그 열기는 호스트의 문서를 보지 못하고 끝난 것이다.
    pub was_revealed: bool,
    /// 그 장치에 다른 창이 남았는가. 숨어 있는 창도 센다. 남았으면 꺼내 쓴 토큰은 그 창의 것일 수 있다.
    pub has_other_windows: bool,
    /// 그 창을 지운 뒤 장치의 상태. 부른 쪽이 첫 화면에 알린다.
    pub state: ViewerState,
}

impl ViewerRegistry {
    /// 이 창의 페이지가 처음 보고했다. 창을 화면에 보였다고 적고, 그 장치에 남아 있던 실패 기록을 지운다.
    ///
    /// 방금 보인 것이면 그 페이지가 알린 단계를 돌려준다. 모르는 창, 이미 보인 창, 닫기로 한 창이면 `None` 이고,
    /// 그때는 부른 쪽이 창을 건드리지 않는다.
    pub fn reveal(&mut self, label: &str) -> Option<ViewerPhase> {
        let entry = self
            .entries
            .get_mut(label)
            .filter(|entry| !entry.liveness.revealed && !entry.liveness.closing)?;
        entry.liveness.revealed = true;
        let phase = entry.state.phase;
        let origin = entry.origin.clone();
        // 그 장치의 페이지가 떴다. 앞서 같은 장치의 다른 창이 남긴 실패는 지난 일이다.
        self.dismiss_failure(&origin);
        Some(phase)
    }

    /// 그 창을 화면에 보였는가. 모르는 창이면 거짓이다.
    pub fn is_revealed(&self, label: &str) -> bool {
        self.entries
            .get(label)
            .is_some_and(|entry| entry.liveness.revealed)
    }

    /// 그 장치의 창을 닫기로 했다(`close_viewer`). 닫을 창마다 표시해 두고 그 이름들을 돌려준다.
    ///
    /// 표시한 창은 그 뒤에 페이지가 보고해도 화면에 보이지 않는다([`Self::reveal`]). 아직 만들고 있어서 닫을
    /// 창이 없는 것도 표시한다. 만드는 쪽이 다 만든 뒤에 표시를 보고 닫는다([`Self::is_closing`]).
    pub fn begin_close(&mut self, origin: &str) -> Vec<String> {
        let labels = self.labels_for(origin);
        for label in &labels {
            if let Some(entry) = self.entries.get_mut(label) {
                entry.liveness.closing = true;
            }
        }
        labels
    }

    /// `watch` 번 감시가 맡은 창을 닫기로 했는가. 이미 지워졌거나 그 이름을 새 창이 쓰고 있으면 거짓이다.
    pub fn is_closing(&self, label: &str, watch: u64) -> bool {
        self.watched(label, watch)
            .is_some_and(|entry| entry.liveness.closing)
    }

    /// `watch` 번 감시가 맡은 창이 닫혔다. 그 창을 지우고, 보인 적이 있었는지와 장치에 남은 상태를 돌려준다.
    ///
    /// 이미 지워졌거나(실패로 끝내면서 지웠다) 그 이름을 새 창이 다시 쓰고 있으면 아무것도 하지 않는다.
    pub fn forget_closed(&mut self, label: &str, watch: u64) -> Option<ClosedWindow> {
        let entry = self.watched(label, watch)?;
        let origin = entry.origin.clone();
        let was_revealed = entry.liveness.revealed;
        let state = self.remove(label)?;
        Some(ClosedWindow {
            has_other_windows: self.has_windows(&origin),
            origin,
            was_revealed,
            state,
        })
    }

    /// 그 장치의 창 이름들. 화면에 보인 창이 앞에 온다. 그 안에서는 이름 순서다.
    ///
    /// 「창 보기」처럼 그 장치의 창 하나를 고르는 쪽이 쓴다. 아직 숨어 있는 창보다 보이는 창을 먼저 고르게 한다.
    pub fn labels_shown_first(&self, origin: &str) -> Vec<String> {
        let mut labels = self.labels_for(origin);
        labels.sort_by_key(|label| !self.is_revealed(label));
        labels
    }

    /// `watch` 번 감시가 맡은 창의 열기를 `fault` 로 끝내려 할 때 어떻게 다룰지. 기록은 바꾸지 않는다.
    ///
    /// 끝낼 것이 없으면 `None` 이다: 그 창이 이미 없다, 그 이름을 새 창이 쓰고 있다, 보고가 없어 끝내려던
    /// 창이 그사이 보고해서 화면에 보였다, 답이 없어 끝내려던 창이 그사이 다시 답했다.
    pub fn plan_window_failure(
        &self,
        label: &str,
        watch: u64,
        fault: WindowFault,
    ) -> Option<FailurePlan> {
        let entry = self.watched(label, watch)?;
        let was_revealed = entry.liveness.revealed;
        let is_over = match fault {
            WindowFault::NeverReported => was_revealed,
            WindowFault::Unresponsive => !entry.liveness.unresponsive,
            WindowFault::ShimlessDocument => false,
        };
        if is_over {
            return None;
        }
        Some(FailurePlan {
            origin: entry.origin.clone(),
            records: !self.has_other_shown_window(&entry.origin, label),
            was_revealed,
        })
    }

    /// `watch` 번 감시가 맡은 창의 열기를 실패로 끝낸다. 끝낼 것이 없으면 `None`([`Self::plan_window_failure`]).
    ///
    /// 그 창의 기록을 여기서 지운다. 창이 닫혔다는 알림을 기다리지 않는다. 알림을 들을 준비가 되기 전에
    /// 없어지는 창도 있고, 지운 뒤에 오는 그 창의 보고는 받지 않아야 하기 때문이다. 실패 기록을 남기는
    /// 판단이면 `reason` 과 장치의 이름(`title`)으로 남긴다.
    pub fn fail_window(
        &mut self,
        label: &str,
        watch: u64,
        fault: WindowFault,
        reason: FailureReason,
        title: Option<String>,
    ) -> Option<FailedWindow> {
        let plan = self.plan_window_failure(label, watch, fault)?;
        self.entries.remove(label);
        let state = if plan.records {
            self.record_failure(&plan.origin, reason, title)
        } else {
            self.device_state(&plan.origin)
        };
        Some(FailedWindow {
            has_other_windows: self.has_windows(&plan.origin),
            plan,
            state,
        })
    }

    /// 그 장치에 창이 하나라도 있는가. 숨어 있는 창도 세고, 창 없는 기록은 세지 않는다.
    fn has_windows(&self, origin: &str) -> bool {
        !self.labels_for(origin).is_empty()
    }

    /// `label` 말고 그 장치에 화면에 보인 창이 있는가. 창 없는 기록은 보인 적이 없으므로 세지 않는다.
    fn has_other_shown_window(&self, origin: &str, label: &str) -> bool {
        self.entries.iter().any(|(other, entry)| {
            other != label && entry.origin == origin && entry.liveness.revealed
        })
    }
}
