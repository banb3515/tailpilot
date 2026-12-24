//! 앱 전체가 공유하는 상태. 모두 메모리에만 있고, 디스크에 남는 것은 `Store` 뿐이다.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};

use tailpilot_core::model::DiscoveryReport;
use tailpilot_core::probe::Prober;
use tailpilot_core::store::{SavedHost, Store};
#[cfg(mobile)]
use tauri::Url;

use crate::viewer_registry::ViewerRegistry;

pub struct AppState {
    store: Mutex<Store>,
    pub prober: Prober,
    last_report: RwLock<Option<DiscoveryReport>>,
    /// 탐색은 한 번에 하나만 돈다. 진행 중에 들어온 요청은 끝나기를 기다렸다가 같은 결과를 받는다.
    pub refresh_gate: tokio::sync::Mutex<()>,
    /// 주소와 함께 입력된 LAN 모드 토큰. 다음 연결 한 번에만 쓰고 디스크에 쓰지 않는다.
    pending_tokens: Mutex<HashMap<String, String>>,
    viewers: Mutex<ViewerRegistry>,
    /// 모바일에서 Viewer 를 닫을 때 돌아갈 목록 화면 주소.
    #[cfg(mobile)]
    home_url: Mutex<Option<Url>>,
}

/// 다른 스레드가 잠금을 쥔 채 패닉했어도 데이터는 그대로 쓴다.
/// 여기 상태는 모두 덮어쓰기 가능한 값이라 중간 상태가 남아도 다음 갱신에서 바로잡힌다.
fn recover<T>(result: Result<T, PoisonError<T>>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub fn new(store: Store, prober: Prober) -> Self {
        Self {
            store: Mutex::new(store),
            prober,
            last_report: RwLock::new(None),
            refresh_gate: tokio::sync::Mutex::new(()),
            pending_tokens: Mutex::new(HashMap::new()),
            viewers: Mutex::new(ViewerRegistry::default()),
            #[cfg(mobile)]
            home_url: Mutex::new(None),
        }
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        recover(self.store.lock())
    }

    pub fn saved_hosts(&self) -> Vec<SavedHost> {
        self.store().hosts().to_vec()
    }

    pub fn viewers(&self) -> MutexGuard<'_, ViewerRegistry> {
        recover(self.viewers.lock())
    }

    pub fn report(&self) -> Option<DiscoveryReport> {
        recover(self.last_report.read()).clone()
    }

    pub fn set_report(&self, report: DiscoveryReport) {
        *recover(self.last_report.write()) = Some(report);
    }

    /// 마지막 탐색 결과를 고치고 고친 사본을 돌려준다. 결과가 아직 없으면 `None`.
    pub fn update_report(
        &self,
        change: impl FnOnce(&mut DiscoveryReport),
    ) -> Option<DiscoveryReport> {
        let mut guard = recover(self.last_report.write());
        let report = guard.as_mut()?;
        change(report);
        Some(report.clone())
    }

    pub fn remember_token(&self, origin: &str, token: String) {
        recover(self.pending_tokens.lock()).insert(origin.to_string(), token);
    }

    pub fn take_token(&self, origin: &str) -> Option<String> {
        recover(self.pending_tokens.lock()).remove(origin)
    }

    pub fn forget_token(&self, origin: &str) {
        recover(self.pending_tokens.lock()).remove(origin);
    }

    #[cfg(mobile)]
    pub fn home_url(&self) -> Option<Url> {
        recover(self.home_url.lock()).clone()
    }

    #[cfg(mobile)]
    pub fn set_home_url(&self, url: Url) {
        *recover(self.home_url.lock()) = Some(url);
    }
}
