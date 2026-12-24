//! 열린 Viewer 창과 그 상태의 기록. 창 조작은 하지 않는 순수 로직이다.
//!
//! 한 장치에 창이 여러 개(모니터마다) 열릴 수 있으므로, 첫 화면에는 장치별로
//! 가장 앞선 단계 하나만 알려 준다.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};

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
}

#[derive(Debug)]
struct ViewerEntry {
    origin: String,
    state: ViewerState,
    /// 네이티브 쪽이 전체 화면이라고 우리가 알고 있는 값(데스크톱은 창, Android 는 시스템 막대 숨김).
    fullscreen: bool,
    #[cfg(any(desktop, test))]
    fullscreen_check_pending: bool,
}

#[derive(Debug, Default)]
pub struct ViewerRegistry {
    entries: HashMap<String, ViewerEntry>,
    capabilities: HashSet<String>,
    #[cfg(any(desktop, test))]
    next_serial: u64,
}

impl ViewerRegistry {
    pub fn insert(&mut self, label: &str, origin: &str, title: Option<String>) {
        let entry = ViewerEntry {
            origin: origin.to_string(),
            state: ViewerState::new(origin, ViewerPhase::Opening, title),
            fullscreen: false,
            #[cfg(any(desktop, test))]
            fullscreen_check_pending: false,
        };
        self.entries.insert(label.to_string(), entry);
    }

    /// 창을 지우고, 그 장치에 남은 창이 있으면 그 상태를, 없으면 `closed` 를 돌려준다.
    pub fn remove(&mut self, label: &str) -> Option<ViewerState> {
        let entry = self.entries.remove(label)?;
        Some(
            self.aggregate(&entry.origin)
                .unwrap_or_else(|| ViewerState::closed(&entry.origin)),
        )
    }

    pub fn origin_of(&self, label: &str) -> Option<&str> {
        self.entries.get(label).map(|entry| entry.origin.as_str())
    }

    /// shim 보고를 반영하고 장치의 대표 상태를 돌려준다. 모르는 창이면 `None`.
    pub fn apply_report(&mut self, label: &str, report: ViewerReport) -> Option<ReportOutcome> {
        let entry = self.entries.get_mut(label)?;
        let became_connected =
            report.phase == ViewerPhase::Connected && entry.state.phase != ViewerPhase::Connected;
        entry.state = ViewerState {
            id: entry.origin.clone(),
            phase: report.phase,
            title: report.title.or_else(|| entry.state.title.clone()),
            codec: report.codec,
            width: report.width,
            height: report.height,
            fps: report.fps,
        };
        let origin = entry.origin.clone();
        let state = self.aggregate(&origin)?;
        Some(ReportOutcome {
            state,
            became_connected,
        })
    }

    /// 장치별 대표 상태 하나씩.
    pub fn list(&self) -> Vec<ViewerState> {
        let origins: HashSet<&str> = self
            .entries
            .values()
            .map(|entry| entry.origin.as_str())
            .collect();
        let mut states: Vec<ViewerState> = origins
            .into_iter()
            .filter_map(|origin| self.aggregate(origin))
            .collect();
        states.sort_by(|a, b| a.id.cmp(&b.id));
        states
    }

    pub fn aggregate(&self, origin: &str) -> Option<ViewerState> {
        self.entries
            .values()
            .filter(|entry| entry.origin == origin)
            .max_by_key(|entry| entry.state.phase.rank())
            .map(|entry| entry.state.clone())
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
    pub fn mark_capability(&mut self, id: &str) -> bool {
        self.capabilities.insert(id.to_string())
    }
}

/// 데스크톱에서만 쓰는 부분. 장치마다 창이 여럿일 수 있고, 창의 전체 화면은 OS 가 바꾸기도 한다.
#[cfg(any(desktop, test))]
impl ViewerRegistry {
    /// 장치의 첫 창은 출처에서 정해지는 이름을, 추가 창은 일련번호를 붙인 이름을 받는다.
    pub fn allocate_label(&mut self, origin: &str) -> String {
        let base = format!("{VIEWER_LABEL_PREFIX}{:016x}", hash_origin(origin));
        if !self.entries.contains_key(&base) {
            return base;
        }
        self.next_serial += 1;
        format!("{base}-{}", self.next_serial)
    }

    /// 그 장치에 창을 하나 더 열어도 되는가([`MAX_WINDOWS_PER_DEVICE`]).
    pub fn has_room(&self, origin: &str) -> bool {
        let open = self
            .entries
            .values()
            .filter(|entry| entry.origin == origin)
            .count();
        open < MAX_WINDOWS_PER_DEVICE
    }

    pub fn labels_for(&self, origin: &str) -> Vec<String> {
        let mut labels: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.origin == origin)
            .map(|(label, _)| label.clone())
            .collect();
        labels.sort();
        labels
    }

    /// 문서 제목을 창의 제목으로 적는다. 길이는 [`MAX_TITLE_CHARS`] 까지만 남긴다.
    pub fn set_title(&mut self, label: &str, title: &str) -> Option<ViewerState> {
        let entry = self.entries.get_mut(label)?;
        entry.state.title = Some(limit_title(title));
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

/// 문서 제목을 상한까지만 남긴다. 데스크톱에서 창 제목과 첫 화면으로 가는 알림에 쓰기 전에 거친다.
#[cfg(any(desktop, test))]
pub fn limit_title(title: &str) -> String {
    title.chars().take(MAX_TITLE_CHARS).collect()
}

/// 프로세스 안에서만 일정하면 되는 값이다. 창 이름에 쓸 수 없는 문자를 피하려고 해시를 쓴다.
pub fn hash_origin(origin: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    origin.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "https://desk.tail1234.ts.net:7443";
    const B: &str = "http://192.168.0.10:7444";

    fn report(phase: ViewerPhase) -> ViewerReport {
        ViewerReport {
            phase,
            title: None,
            codec: Some("H265".into()),
            width: Some(2560),
            height: Some(1440),
            fps: Some(60),
        }
    }

    #[test]
    fn first_window_gets_stable_label_and_extra_windows_get_serials() {
        let mut registry = ViewerRegistry::default();
        let first = registry.allocate_label(A);
        assert!(first.starts_with(VIEWER_LABEL_PREFIX));
        assert_eq!(first, registry.allocate_label(A), "등록 전에는 같은 이름");
        registry.insert(&first, A, None);
        let second = registry.allocate_label(A);
        assert_ne!(first, second);
        assert!(second.starts_with(&first));
        assert!(
            first.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "창 이름에 허용되는 문자만 쓴다"
        );
    }

    #[test]
    fn title_from_the_host_page_is_limited_before_it_is_kept_or_sent_on() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, None);
        // 문서 제목은 호스트가 내려준 페이지가 정한다. 길이에 끝이 없으면 첫 화면으로 가는 알림이 그만큼 커진다.
        let huge = "가".repeat(MAX_TITLE_CHARS * 50);

        let state = registry.set_title("viewer-a", &huge).expect("등록된 창");

        let kept = state.title.expect("제목");
        assert_eq!(kept.chars().count(), MAX_TITLE_CHARS);
        assert_eq!(limit_title("DESK · TailRemote"), "DESK · TailRemote");
    }

    #[test]
    fn device_has_room_for_a_limited_number_of_windows() {
        let mut registry = ViewerRegistry::default();
        for serial in 0..MAX_WINDOWS_PER_DEVICE {
            assert!(registry.has_room(A), "{serial}번째 창");
            registry.insert(&format!("viewer-a-{serial}"), A, None);
        }
        // 호스트가 내려준 페이지가 창을 끝없이 열지 못한다.
        assert!(!registry.has_room(A));
        // 다른 장치의 창은 따로 센다.
        assert!(registry.has_room(B));

        registry.remove("viewer-a-0");
        assert!(registry.has_room(A));
    }

    #[test]
    fn report_updates_state_and_keeps_known_title() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, Some("책상".into()));
        let outcome = registry
            .apply_report("viewer-a", report(ViewerPhase::Connected))
            .expect("등록된 창");
        assert!(outcome.became_connected);
        let state = outcome.state;
        assert_eq!(state.id, A);
        assert_eq!(state.phase, ViewerPhase::Connected);
        assert_eq!(state.title.as_deref(), Some("책상"));
        assert_eq!(state.codec.as_deref(), Some("H265"));
        assert_eq!(state.fps, Some(60));
    }

    #[test]
    fn unknown_window_reports_are_ignored() {
        let mut registry = ViewerRegistry::default();
        assert!(
            registry
                .apply_report("viewer-x", report(ViewerPhase::Connected))
                .is_none()
        );
    }

    #[test]
    fn device_state_is_the_most_advanced_window() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, None);
        registry.insert("viewer-a-1", A, None);
        registry.apply_report("viewer-a", report(ViewerPhase::Failed));
        let state = registry
            .apply_report("viewer-a-1", report(ViewerPhase::Connected))
            .expect("등록된 창")
            .state;
        assert_eq!(state.phase, ViewerPhase::Connected);
        assert_eq!(registry.list().len(), 1);
    }

    #[test]
    fn became_connected_is_reported_once_per_connection() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, None);
        let first = registry.apply_report("viewer-a", report(ViewerPhase::Connected));
        assert!(first.expect("등록된 창").became_connected);
        let again = registry.apply_report("viewer-a", report(ViewerPhase::Connected));
        assert!(!again.expect("등록된 창").became_connected);
        registry.apply_report("viewer-a", report(ViewerPhase::Connecting));
        let reconnected = registry.apply_report("viewer-a", report(ViewerPhase::Connected));
        assert!(reconnected.expect("등록된 창").became_connected);
    }

    #[test]
    fn removing_last_window_reports_closed() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, None);
        registry.insert("viewer-a-1", A, None);
        let remaining = registry.remove("viewer-a").expect("등록된 창");
        assert_eq!(remaining.phase, ViewerPhase::Opening);
        let closed = registry.remove("viewer-a-1").expect("등록된 창");
        assert_eq!(closed.phase, ViewerPhase::Closed);
        assert!(registry.labels_for(A).is_empty());
        assert!(registry.remove("viewer-a").is_none());
    }

    #[test]
    fn list_has_one_state_per_device_in_stable_order() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-b", B, None);
        registry.insert("viewer-a", A, None);
        let ids: Vec<String> = registry.list().into_iter().map(|state| state.id).collect();
        assert_eq!(ids, vec![B.to_string(), A.to_string()]);
        assert_eq!(registry.labels_for(A), vec!["viewer-a".to_string()]);
        assert_eq!(registry.origin_of("viewer-b"), Some(B));
    }

    #[test]
    fn fullscreen_flags_report_changes_once() {
        let mut registry = ViewerRegistry::default();
        registry.insert("viewer-a", A, None);
        assert_eq!(registry.fullscreen("viewer-a"), Some(false));
        assert!(registry.set_fullscreen("viewer-a", true));
        assert!(!registry.set_fullscreen("viewer-a", true));
        assert!(registry.begin_fullscreen_check("viewer-a"));
        assert!(!registry.begin_fullscreen_check("viewer-a"));
        registry.end_fullscreen_check("viewer-a");
        assert!(registry.begin_fullscreen_check("viewer-a"));
        assert!(!registry.set_fullscreen("viewer-x", true));
    }

    #[test]
    fn reopened_window_starts_out_of_fullscreen() {
        // 모바일은 `main` 하나를 지웠다가 다시 넣는다. 앞선 Viewer 의 전체 화면이 따라오면 안 된다.
        let mut registry = ViewerRegistry::default();
        registry.insert("main", A, None);
        registry.set_fullscreen("main", true);
        assert_eq!(registry.fullscreen("main"), Some(true));

        registry.remove("main");
        assert_eq!(registry.fullscreen("main"), None);
        registry.insert("main", B, None);

        assert_eq!(registry.fullscreen("main"), Some(false));
    }

    #[test]
    fn capability_is_registered_once() {
        let mut registry = ViewerRegistry::default();
        assert!(registry.mark_capability("cap-viewer-a"));
        assert!(!registry.mark_capability("cap-viewer-a"));
    }

    #[test]
    fn phase_serializes_as_camel_case() {
        let state = ViewerState::new(A, ViewerPhase::Connecting, None);
        let json = serde_json::to_value(&state).expect("직렬화");
        assert_eq!(json["phase"], "connecting");
        assert_eq!(json["id"], A);
        assert!(json["codec"].is_null());
    }
}
