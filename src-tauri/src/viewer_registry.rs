//! 열린 Viewer 창과 그 상태의 기록. 창 조작은 하지 않는 순수 로직이다.
//!
//! 한 장치에 창이 여러 개(모니터마다) 열릴 수 있으므로, 첫 화면에는 장치별로
//! 가장 앞선 단계 하나만 알려 준다. 창이 없는 장치의 상태(확인 중인 열기, 실패 기록)도 같은 표에 든다
//! ([`records`]).

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};

/// 모바일에서 호스트로 보낸 `main` WebView 를 지켜보는 규칙. 모바일에서만 쓰지만 데스크톱에서 테스트로 확인한다.
#[cfg(any(mobile, test))]
mod open_watch;

#[cfg(mobile)]
pub use open_watch::{CloseVerdict, HOST_DOCUMENT_TIMEOUT, OpenStanding};

/// 데스크톱에서 Viewer 창의 페이지가 살아 있는지 지켜보는 규칙.
#[cfg(any(desktop, test))]
mod liveness;

#[cfg(desktop)]
pub use liveness::{FailedWindow, PROBE_INTERVAL, ProbeVerdict, WindowFault};

/// 창 없는 기록 둘: 확인 중인 열기와 실패 기록.
mod records;

pub use records::{PendingScope, PendingStart};

/// 창에 묻는 스크립트. 호스트의 문서에 shim 이 들어 있으면 1, 다른 문서(오류 화면 등)면 0 이다.
/// 페이지를 그리던 프로세스가 죽었거나 아직 문서가 없으면 답이 오지 않는다.
///
/// 데스크톱은 창마다 정해 둔 간격으로 묻는다([`liveness`]). 페이지 로드가 끝났을 때 그 문서가 호스트의
/// 것인지 묻는 데에도 쓴다(`viewer::page_finished`).
pub const PROBE_SCRIPT: &str = "window.__tailpilot ? 1 : 0";

/// [`PROBE_SCRIPT`] 가 「shim 이 든 문서가 떠 있다」고 할 때의 답(JSON).
#[cfg(any(desktop, test))]
const ALIVE_ANSWER: &str = "1";

/// [`PROBE_SCRIPT`] 가 「shim 이 없는 문서가 떠 있다」고 할 때의 답(JSON).
const SHIMLESS_ANSWER: &str = "0";

/// 물음의 답이 「살아 있다」인가. 빈 답, 0, 그 밖의 글은 모두 아니다.
#[cfg(any(desktop, test))]
pub fn is_alive_answer(answer: &str) -> bool {
    answer.trim() == ALIVE_ANSWER
}

/// 물음의 답이 「shim 이 없는 문서가 떠 있다」인가. 정확히 0 일 때만 그렇다.
///
/// 답이 없는 것(빈 글, 값 없는 답)과는 다르다. 그때는 문서가 아직 없거나 엔진이 답하지 못한 것이라
/// 아무것도 판단하지 않는다.
pub fn is_shimless_answer(answer: &str) -> bool {
    answer.trim() == SHIMLESS_ANSWER
}

/// 데스크톱의 Viewer 창 이름 앞머리. 모바일은 창이 `main` 하나뿐이다.
#[cfg(any(desktop, test))]
pub const VIEWER_LABEL_PREFIX: &str = "viewer-";

/// 창 제목으로 받아 두는 글의 상한(글자 수). 제목은 호스트가 내려준 페이지가 정하므로 길이에 끝을 둔다.
pub const MAX_TITLE_CHARS: usize = 200;

/// 데스크톱에서 한 장치에 열어 두는 Viewer 창의 상한. 모니터마다 하나씩 여는 용도라 이보다 많을 일이 없다.
/// 호스트가 내려준 페이지가 `window.open` 을 되풀이해 창을 끝없이 만드는 일을 막는다.
#[cfg(any(desktop, test))]
pub const MAX_WINDOWS_PER_DEVICE: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewerPhase {
    Opening,
    Connecting,
    Connected,
    Auth,
    Failed,
    Closed,
}

impl ViewerPhase {
    /// 장치에 창이 여럿일 때 어느 단계를 대표로 보여 줄지 정하는 순위.
    fn rank(self) -> u8 {
        match self {
            Self::Connected => 5,
            Self::Connecting => 4,
            Self::Auth => 3,
            Self::Opening => 2,
            Self::Failed => 1,
            Self::Closed => 0,
        }
    }
}

/// `docs/ARCHITECTURE.md` 6절의 `FailureReason`. 연결하지 못한 까닭이고, 첫 화면이 이 값으로 안내를 고른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureReason {
    /// tailnet 장치인데 Tailscale 이 연결돼 있지 않다.
    TailscaleOff,
    /// tailnet 장치의 이름으로 주소를 찾지 못했다.
    NameNotFound,
    /// 장치가 응답하지 않는다.
    NoAnswer,
    /// 응답은 왔지만 TailRemote 가 아니다.
    NotTailRemote,
    /// 그 밖의 까닭으로 호스트의 페이지를 불러오지 못했다.
    PageFailed,
}

/// `docs/ARCHITECTURE.md` 6절의 `ViewerState`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerState {
    pub id: String,
    pub phase: ViewerPhase,
    pub title: Option<String>,
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<u32>,
    /// 창 없는 실패 기록에만 실린다. 그 밖의 상태에서는 `None` 이고 `null` 로 나간다.
    pub reason: Option<FailureReason>,
}

impl ViewerState {
    pub fn new(origin: &str, phase: ViewerPhase, title: Option<String>) -> Self {
        Self {
            id: origin.to_string(),
            phase,
            title,
            codec: None,
            width: None,
            height: None,
            fps: None,
            reason: None,
        }
    }

    pub fn closed(origin: &str) -> Self {
        Self::new(origin, ViewerPhase::Closed, None)
    }
}

/// shim 이 보고한 내용. 창 하나의 상태를 통째로 바꾼다.
#[derive(Debug, Clone)]
pub struct ViewerReport {
    pub phase: ViewerPhase,
    pub title: Option<String>,
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<u32>,
}

/// 보고를 반영한 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportOutcome {
    /// 장치의 대표 상태.
    pub state: ViewerState,
    /// 이 창이 이번 보고로 `connected` 에 들어섰는가.
    pub became_connected: bool,
    /// 이 창의 페이지가 등록된 뒤로 처음 보고했는가. 그 열기에서 호스트의 문서가 처음 떴다는 뜻이다.
    /// 모바일은 열 때마다 `main` 을 새로 등록하므로 열기마다 새로 센다.
    ///
    /// 문서가 시작될 때의 이른 보고([`ViewerRegistry::apply_early_report`])가 처음이었으면, 그 문서를 다 읽은 뒤의
    /// 첫 보고도 참이다. 두 때에 할 일이 달라서다. 그 뒤로는 문서가 다시 불려 와도 거짓이다.
    pub first_report: bool,
    /// 이 창이 이번 보고로 실패 상태가 돼서 전체 화면에서 꺼내야 하는가([`liveness`]).
    #[cfg(any(desktop, test))]
    pub leave_fullscreen: bool,
}

#[derive(Debug)]
struct ViewerEntry {
    origin: String,
    state: ViewerState,
    /// 네이티브 쪽이 전체 화면이라고 우리가 알고 있는 값(데스크톱은 창, Android 는 시스템 막대 숨김).
    fullscreen: bool,
    /// 이 창의 페이지(shim)가 등록된 뒤로 한 번이라도 보고했는가. 이른 보고는 치지 않는다.
    reported: bool,
    /// 이 창의 페이지가 등록된 뒤로 이른 보고를 보냈는가.
    reported_early: bool,
    /// 확인 중인 열기의 번호([`records`]). 창과 실패 기록에는 없다.
    ticket: Option<u64>,
    /// 실패 기록을 남긴 차례([`records`]). 나중에 남긴 것일수록 크다. 창과 확인 중인 열기에는 없다.
    failure_turn: Option<u64>,
    #[cfg(any(desktop, test))]
    fullscreen_check_pending: bool,
    /// 데스크톱에서 이 창의 페이지가 살아 있는지 지켜보는 기록.
    #[cfg(any(desktop, test))]
    liveness: liveness::Liveness,
}

impl ViewerEntry {
    fn new(origin: &str, phase: ViewerPhase, title: Option<String>) -> Self {
        Self {
            origin: origin.to_string(),
            state: ViewerState::new(origin, phase, title),
            fullscreen: false,
            reported: false,
            reported_early: false,
            ticket: None,
            failure_turn: None,
            #[cfg(any(desktop, test))]
            fullscreen_check_pending: false,
            #[cfg(any(desktop, test))]
            liveness: liveness::Liveness::default(),
        }
    }

    /// 보고가 왔다고 적고, 그것이 처음 온 보고인지 돌려준다([`ReportOutcome::first_report`]).
    fn note_report(&mut self, early: bool) -> bool {
        if early {
            let is_first = !self.reported && !self.reported_early;
            self.reported_early = true;
            return is_first;
        }
        !std::mem::replace(&mut self.reported, true)
    }

    /// 첫 화면에 보일 상태. 페이지가 답하지 않는 창([`liveness`])은 마지막 보고가 무엇이든 `failed` 이고,
    /// 죽은 페이지의 스트림 정보는 싣지 않는다. 제목은 남긴다.
    fn shown_state(&self) -> ViewerState {
        #[cfg(any(desktop, test))]
        if self.is_unresponsive() {
            return ViewerState::new(&self.origin, ViewerPhase::Failed, self.state.title.clone());
        }
        self.state.clone()
    }
}

#[derive(Debug, Default)]
pub struct ViewerRegistry {
    /// 창(모바일은 `main`)과 창 없는 기록([`records`]). 기록의 이름은 `#` 으로 시작한다.
    entries: HashMap<String, ViewerEntry>,
    capabilities: HashSet<String>,
    /// 지금까지 시작한 확인 중인 열기의 수. 확인마다 하나씩 늘어 그 확인의 번호가 된다([`records`]).
    last_ticket: u64,
    /// 지금까지 남긴 실패 기록의 수. 기록마다 하나씩 늘어 그 기록을 남긴 차례가 된다([`records`]).
    last_failure_turn: u64,
    /// 모바일에서 호스트로 보낸 `main` WebView 를 지켜보는 기록([`open_watch`]).
    #[cfg(any(mobile, test))]
    open_watch: open_watch::OpenWatch,
    /// 데스크톱에서 지금까지 시작한 페이지 감시의 수. 감시마다 하나씩 늘어 그 감시의 번호가 된다([`liveness`]).
    #[cfg(any(desktop, test))]
    last_watch: u64,
}

impl ViewerRegistry {
    pub fn insert(&mut self, label: &str, origin: &str, title: Option<String>) {
        let entry = ViewerEntry::new(origin, ViewerPhase::Opening, title);
        self.entries.insert(label.to_string(), entry);
    }

    /// 창을 지우고, 그 장치에 남은 것(다른 창, 창 없는 기록)이 있으면 그 상태를, 없으면 `closed` 를 돌려준다.
    pub fn remove(&mut self, label: &str) -> Option<ViewerState> {
        let entry = self.entries.remove(label)?;
        Some(self.device_state(&entry.origin))
    }

    /// 장치의 대표 상태. 그 장치에 남은 것이 없으면 `closed` 다.
    fn device_state(&self, origin: &str) -> ViewerState {
        self.aggregate(origin)
            .unwrap_or_else(|| ViewerState::closed(origin))
    }

    pub fn origin_of(&self, label: &str) -> Option<&str> {
        self.entries.get(label).map(|entry| entry.origin.as_str())
    }

    /// shim 보고를 반영하고 장치의 대표 상태를 돌려준다. 모르는 창이면 `None`.
    pub fn apply_report(&mut self, label: &str, report: ViewerReport) -> Option<ReportOutcome> {
        self.apply(label, report, false)
    }

    /// 이른 보고를 반영한다. shim 이 호스트의 문서가 시작될 때 자리를 잡으며 한 번만 보내는 것이다. 문서는 아직
    /// 읽히는 중이다. 장치의 상태를 바꾸는 일은 여느 보고와 같고, 처음 온 보고인지를 따로 센다.
    pub fn apply_early_report(
        &mut self,
        label: &str,
        report: ViewerReport,
    ) -> Option<ReportOutcome> {
        self.apply(label, report, true)
    }

    fn apply(&mut self, label: &str, report: ViewerReport, early: bool) -> Option<ReportOutcome> {
        let entry = self.entries.get_mut(label)?;
        let became_connected =
            report.phase == ViewerPhase::Connected && entry.state.phase != ViewerPhase::Connected;
        let first_report = entry.note_report(early);
        #[cfg(any(desktop, test))]
        let was_failed = entry.shown_state().phase == ViewerPhase::Failed;
        entry.state = ViewerState {
            id: entry.origin.clone(),
            phase: report.phase,
            title: report.title.or_else(|| entry.state.title.clone()),
            codec: report.codec,
            width: report.width,
            height: report.height,
            fps: report.fps,
            reason: None,
        };
        #[cfg(any(desktop, test))]
        let leave_fullscreen = entry.settle_report(was_failed);
        let origin = entry.origin.clone();
        let state = self.aggregate(&origin)?;
        Some(ReportOutcome {
            state,
            became_connected,
            first_report,
            #[cfg(any(desktop, test))]
            leave_fullscreen,
        })
    }

    /// 장치별 대표 상태 하나씩. 창이 없고 기록만 있는 장치도 나온다.
    ///
    /// 실패 기록은 남긴 차례대로 맨 뒤에 온다. 가장 나중에 남긴 것이 마지막이다. 첫 화면은 뒤에 온 것을 나중에
    /// 알려 온 것으로 보고, 실패 기록이 여럿이면 마지막 것의 안내를 띄운다(`src/lib/connectFailure.ts`).
    /// 그 앞에는 나머지 장치가 id 순서로 온다.
    pub fn list(&self) -> Vec<ViewerState> {
        let origins: HashSet<&str> = self
            .entries
            .values()
            .map(|entry| entry.origin.as_str())
            .collect();
        let mut states: Vec<(Option<u64>, ViewerState)> = origins
            .into_iter()
            .filter_map(|origin| self.aggregate(origin))
            .map(|state| (self.failure_turn(&state), state))
            .collect();
        // 차례가 없는 것(`None`)이 차례가 있는 것보다 앞이다.
        states.sort_by(|(turn, state), (other_turn, other)| {
            turn.cmp(other_turn).then_with(|| state.id.cmp(&other.id))
        });
        states.into_iter().map(|(_, state)| state).collect()
    }

    /// 장치의 대표 상태: 그 장치의 창과 기록 가운데 가장 앞선 단계. 단계가 같으면 기록보다 창을 보인다.
    /// 실패한 창이 아직 떠 있으면 첫 화면은 그 창을 앞으로 가져오게 해야 하기 때문이다.
    pub fn aggregate(&self, origin: &str) -> Option<ViewerState> {
        self.entries
            .iter()
            .filter(|(_, entry)| entry.origin == origin)
            .map(|(label, entry)| (!records::is_record(label), entry.shown_state()))
            .max_by_key(|(is_window, state)| (state.phase.rank(), *is_window))
            .map(|(_, state)| state)
    }

    /// 창이 전체 화면이라고 우리가 알고 있는 값. 모르는 창이면 `None`.
    #[cfg(any(mobile, test))]
    pub fn fullscreen(&self, label: &str) -> Option<bool> {
        self.entries.get(label).map(|entry| entry.fullscreen)
    }

    /// 값이 바뀌었으면 `true`.
    pub fn set_fullscreen(&mut self, label: &str, on: bool) -> bool {
        match self.entries.get_mut(label) {
            Some(entry) if entry.fullscreen != on => {
                entry.fullscreen = on;
                true
            }
            _ => false,
        }
    }

    /// 실행 중 권한은 한 번만 등록한다. 처음 보는 이름이면 `true`.
    /// 권한 이름은 창 이름에서 나오고, 데스크톱의 창 이름은 닫힌 것을 다시 쓰므로 장치마다 끝이 있다.
    pub fn mark_capability(&mut self, id: &str) -> bool {
        self.capabilities.insert(id.to_string())
    }
}

/// 데스크톱에서만 쓰는 부분. 장치마다 창이 여럿일 수 있고, 창의 전체 화면은 OS 가 바꾸기도 한다.
#[cfg(any(desktop, test))]
impl ViewerRegistry {
    /// 장치의 첫 창은 출처에서 정해지는 이름을, 추가 창은 번호를 붙인 이름을 받는다.
    ///
    /// 번호는 지금 열려 있지 않은 것 가운데 가장 작은 것이다. 닫힌 창의 이름을 다시 쓰므로 한 장치의
    /// 이름은 [`MAX_WINDOWS_PER_DEVICE`] 개를 넘지 않는다. 이름마다 실행 중 권한을 하나 만들고 그 권한은
    /// 지울 방법이 없어서, 호스트의 페이지가 창을 열고 닫기를 되풀이해도 권한이 쌓이지 않게 하려는 것이다.
    ///
    /// 창 없는 기록의 이름은 `#` 으로 시작하므로 여기서 만드는 이름과 겹치지 않는다.
    pub fn allocate_label(&self, origin: &str) -> String {
        let base = format!("{VIEWER_LABEL_PREFIX}{:016x}", hash_origin(origin));
        if !self.entries.contains_key(&base) {
            return base;
        }
        let mut serial: usize = 1;
        loop {
            let label = format!("{base}-{serial}");
            // 열린 창은 유한하므로 빈 번호가 반드시 나온다.
            if !self.entries.contains_key(&label) {
                return label;
            }
            serial += 1;
        }
    }

    /// 그 장치에 창을 하나 더 열어도 되는가([`MAX_WINDOWS_PER_DEVICE`]). 창 없는 기록은 세지 않는다.
    pub fn has_room(&self, origin: &str) -> bool {
        self.labels_for(origin).len() < MAX_WINDOWS_PER_DEVICE
    }

    /// 그 장치의 창 이름들. 창 없는 기록은 넣지 않는다.
    pub fn labels_for(&self, origin: &str) -> Vec<String> {
        let mut labels: Vec<String> = self
            .entries
            .iter()
            .filter(|(label, entry)| entry.origin == origin && !records::is_record(label))
            .map(|(label, _)| label.clone())
            .collect();
        labels.sort();
        labels
    }

    /// 문서 제목을 창의 제목으로 적는다. 적기 전에 [`limit_title`] 로 다듬는다.
    /// 다듬고 남는 글자가 없으면 지금까지 알던 제목을 그대로 둔다.
    pub fn set_title(&mut self, label: &str, title: &str) -> Option<ViewerState> {
        let entry = self.entries.get_mut(label)?;
        if let Some(title) = limit_title(title) {
            entry.state.title = Some(title);
        }
        let origin = entry.origin.clone();
        self.aggregate(&origin)
    }

    /// 전체 화면 확인을 예약한다. 이미 예약돼 있으면 `false`.
    pub fn begin_fullscreen_check(&mut self, label: &str) -> bool {
        match self.entries.get_mut(label) {
            Some(entry) if !entry.fullscreen_check_pending => {
                entry.fullscreen_check_pending = true;
                true
            }
            _ => false,
        }
    }

    pub fn end_fullscreen_check(&mut self, label: &str) {
        if let Some(entry) = self.entries.get_mut(label) {
            entry.fullscreen_check_pending = false;
        }
    }
}

/// 문서 제목을 다듬고 상한([`MAX_TITLE_CHARS`])까지만 남긴다. 호스트가 알려 준 이름과 같은 규칙이다.
/// 데스크톱에서 창 제목과 첫 화면으로 가는 알림에 쓰기 전에 거친다. 남는 글자가 없으면 `None` 이다.
/// 그때는 창 제목과 기록을 바꾸지 않는다(빈 제목의 창을 만들지 않는다).
#[cfg(any(desktop, test))]
pub fn limit_title(title: &str) -> Option<String> {
    tailpilot_core::text::clean_display_text(title, MAX_TITLE_CHARS)
}

/// 프로세스 안에서만 일정하면 되는 값이다. 창 이름에 쓸 수 없는 문자를 피하려고 해시를 쓴다.
pub fn hash_origin(origin: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    origin.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests;
