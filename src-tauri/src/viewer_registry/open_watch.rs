//! 모바일: `main` WebView 를 호스트로 보낸 뒤 호스트의 문서가 뜨는지 지켜보는 기록.
//!
//! 모바일은 WebView 하나가 목록 화면과 호스트의 페이지를 오간다. 호스트로 보내는 순간부터 목록 화면에 줄
//! 답과 이벤트를 막는다(`docs/ARCHITECTURE.md` 6절). 그런데 호스트가 문서를 주지 않으면(내용 없는 답,
//! 파일을 내려받게 하는 답, 다른 출처로 넘기는 답, 답 없음) 목록 화면이 그대로 떠 있는 채로 막힌 상태가
//! 끝나지 않는다. 그래서 열기마다 번호를 매기고, 정해 둔 시간 안에 호스트의 문서가 스스로 알려 오지 않으면
//! 그 열기를 포기한다.
//!
//! 호스트로 보낸 WebView 는 호스트의 문서가 스스로 알려 올 때까지 가려 둔다(6절의 「Android 의 가림 화면」).
//! 그 사이에 뜨는 것이 엔진이 스스로 그린 오류 화면일 수 있기 때문이다. 가림 화면을 언제 올려 두고 언제 내려
//! 두는지도 여기서 정한다([`CoverWish`]). 열기가 어느 길로 끝나든 가림 화면은 내려간다.
//!
//! - 호스트의 문서가 다 읽힌 뒤에 보고했다([`ViewerRegistry::host_document_reported`]): 그때 내린다. 문서가
//!   시작될 때의 이른 보고에는 내리지 않는다. 아직 그려진 것이 없고, 그 문서가 끝내 다 읽히지 않을 수도 있다.
//! - 실패했거나([`ViewerRegistry::fail_open`], [`ViewerRegistry::expire_open`]) 사용자가 그만뒀다
//!   ([`ViewerRegistry::cancel_open`], [`ViewerRegistry::close_open`]): 목록 화면이 다 뜬 뒤에 내린다
//!   ([`ViewerRegistry::uncover_launcher`]).
//!   그 전에 내리면 떠나는 중인 문서가 드러난다. 목록 화면이 뜨는 중에 가림 화면에서 그만둔다는 알림이 또 와도
//!   그때 내리지 않는다.
//! - 호스트로 보내지 못했거나([`ViewerRegistry::abort_open`]) 목록 화면을 다시 부르지 못했다
//!   ([`ViewerRegistry::abandon_return`]): 그 자리에서 내린다. 기다릴 화면이 없다.
//!
//! 여기에는 판단과 기록만 둔다. 시간을 재고 WebView 와 가림 화면을 움직이는 일은 `viewer/mobile.rs` 가 한다.
//! 사용자가 스스로 그만둔 열기가 꺼내 쓴 토큰을 되돌리는 일도 기록의 몫이라 여기에 둔다
//! ([`AppState::user_cancels_open`], [`AppState::user_closes_open`], [`AppState::user_begins_open`]).

use std::time::Duration;

use super::{FailureReason, ViewerRegistry, ViewerState};
use crate::state::AppState;

/// 호스트로 보낸 뒤 호스트의 문서가 스스로 알려 오기를 기다리는 시간.
///
/// 에뮬레이터(API 36, WebView 133)에서 가짜 호스트로 재면 페이지는 1초 안에 뜨고, shim 의 첫 보고는 문서가
/// 뜬 뒤 0.3초쯤에 온다. 실제 호스트는 더 느릴 수 있어 넉넉히 잡는다. 페이지를 7초, 15초 늦게 주는 호스트도
/// 열려야 하고, 처음에 답이 없던 호스트가 깨어나는 경우를 위해 TCP 가 연결 요청을 다시 보내는 때
/// (1·3·7·15초)의 마지막까지는 기다린다. 이보다 길게 잡으면 문서를 주지 않는 답 뒤에 가림 화면이 그만큼
/// 오래 떠 있다.
pub const HOST_DOCUMENT_TIMEOUT: Duration = Duration::from_secs(20);

/// 목록 화면이 장치를 닫으라고 했을 때(`close_viewer`)와 가림 화면에서 그만뒀을 때 할 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseVerdict {
    /// WebView 가 그 장치로 가 있거나 가는 중이다. 목록 화면으로 되돌린다.
    GoHome,
    /// 닫을 페이지가 없다. 화면은 그대로 둔다.
    AlreadyHome,
}

/// 새 열기를 받았을 때 WebView 가 서 있는 자리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenStanding {
    /// 목록 화면으로 돌아가는 중이다. 그 화면이 뜰 때까지는 새 열기를 받지 않는다.
    Returning,
    /// 이미 그 장치로 가 있다(가는 중 포함). 더 할 일이 없다.
    AlreadyThere,
    /// 목록 화면이거나 다른 장치다. 호스트가 답하는지 확인한 뒤에 연다.
    Elsewhere,
}

/// 연결하는 동안 `main` 을 가리는 화면을 어떻게 해 두어야 하는가.
///
/// 기록이 바라는 상태다. 화면에 전하는 쪽은 전할 때마다 지금의 값을 다시 읽어 그대로 맞춘다. 그래서 여러 곳에서
/// 잇달아 바꿔도 화면에 마지막으로 닿는 것은 가장 나중의 값이다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverWish {
    /// 화면이 할 일이 생길 때마다(올린다, 내린다) 느는 번호. 번호가 같으면 이미 전한 것이다.
    pub turn: u64,
    /// 올려 두는가.
    pub shown: bool,
    /// 가림 화면에 보일 장치 이름. 마지막으로 `main` 을 보낸 장치의 것이고, 내려 둔 뒤에도 남는다.
    pub name: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct OpenWatch {
    /// 지금까지 시작한 열기의 수. 열기마다 하나씩 늘어 그 열기의 번호가 된다.
    last_serial: u64,
    /// 호스트의 문서를 아직 보지 못한 열기의 번호. 지켜볼 열기가 없으면 `None`.
    waiting: Option<u64>,
    /// 목록 화면이 떠 있는 채로 그 주소를 다시 불러 놓고(실패, 닫기) 뜨기를 기다리는 중인가.
    /// 그동안에는 새 열기를 받지 않는다([`ViewerRegistry::begin_open`]).
    returning: bool,
    /// 목록 화면이 뜨기 시작했고 아직 다 뜨지 않았는가. 그동안 WebView 에는 떠나는 중인 문서(엔진이 그린 오류
    /// 화면일 수 있다)나 아직 그려지지 않은 목록 화면이 보인다. 가림 화면은 다 뜬 뒤에만 내린다.
    launcher_loading: bool,
    /// `main` 을 가리는 화면에 바라는 상태.
    cover: CoverWish,
}

impl OpenWatch {
    /// 새 열기의 가림 화면을 올려 둔다. 이미 올라와 있어도 새로 올린 것으로 친다. 보일 이름이 바뀌고,
    /// 화면 쪽이 올린 때부터 재는 시간도 처음부터 다시 재야 한다.
    fn raise_cover(&mut self, name: Option<String>) {
        self.cover = CoverWish {
            turn: self.cover.turn.wrapping_add(1),
            shown: true,
            name,
        };
    }

    /// 내려가 있으면 같은 이름으로 다시 올려 둔다. 올라와 있으면 그대로 둔다.
    fn cover_again(&mut self) {
        if !self.cover.shown {
            self.raise_cover(self.cover.name.clone());
        }
    }

    /// 올라와 있으면 내려 둔다.
    fn lower_cover(&mut self) {
        if self.cover.shown {
            self.lower_cover_again();
        }
    }

    /// 내려 두라고 새로 전하게 한다. 이미 내려 둔 것으로 적혀 있어도 번호를 새로 매긴다.
    /// 화면에는 아직 올라와 있다는 것을 알았을 때 쓴다.
    fn lower_cover_again(&mut self) {
        self.cover.turn = self.cover.turn.wrapping_add(1);
        self.cover.shown = false;
    }
}

impl ViewerRegistry {
    /// `label` 의 WebView 를 `origin` 으로 보내기 직전에 부른다. 그 WebView 의 앞선 기록을 지우고 새로
    /// 등록한 뒤, 이 열기의 번호를 돌려준다. 앞선 열기의 감시는 이때부터 아무것도 하지 않는다.
    /// 가림 화면도 이때 올려 둔다. `title` 은 장치의 이름이고 가림 화면과 실패 기록에 쓴다.
    ///
    /// 목록 화면으로 돌아가는 중이면 등록하지 않고 `None` 을 돌려준다. 그 사이에 등록하면 곧 뜨는 목록 화면이
    /// 그 등록을 지운다([`ViewerRegistry::end_open`]). 뒤따라 호스트의 페이지가 뜨면 등록 없이 떠서, 목록 화면에
    /// 줄 답과 이벤트가 그 페이지로 들어간다. 목록 화면이 다시 뜬 뒤에는 평소대로 열린다.
    pub fn begin_open(&mut self, label: &str, origin: &str, title: Option<String>) -> Option<u64> {
        if self.open_watch.returning {
            return None;
        }
        // 호스트의 페이지가 뜨려는 참이다. 앞서 연결하지 못한 장치들의 기록이 남아 있으면 안 된다.
        // 남기면 그 페이지를 보고 돌아왔을 때 지난 실패의 안내가 다시 보인다.
        self.clear_failures();
        self.insert(label, origin, title.clone());
        let serial = self.open_watch.last_serial.wrapping_add(1);
        self.open_watch.last_serial = serial;
        self.open_watch.waiting = Some(serial);
        self.open_watch.raise_cover(title);
        Some(serial)
    }

    /// 가림 화면에 지금 바라는 상태.
    pub fn cover(&self) -> CoverWish {
        self.open_watch.cover.clone()
    }

    /// `serial` 번 열기가 아직 호스트의 문서를 기다리는 중인가. 그 사이에 문서가 보고했거나, 실패로 끝났거나,
    /// 사용자가 닫았거나, 다른 열기로 바뀌었으면 거짓이다.
    pub fn is_waiting(&self, serial: u64) -> bool {
        self.open_watch.waiting == Some(serial)
    }

    /// `label` 의 WebView 가 호스트로 가 있으면(가는 중 포함) 그 열기의 번호. 호스트의 문서가 뜬 뒤에도 같다.
    pub fn open_serial(&self, label: &str) -> Option<u64> {
        self.origin_of(label).map(|_| self.open_watch.last_serial)
    }

    /// 목록 화면을 다시 부르지 못했다. 돌아가는 중이라는 기록을 거둔다.
    /// 남겨 두면 그 화면이 뜰 일이 없으므로 새 열기가 끝내 막힌다. 같은 까닭으로 가림 화면도 내려 둔다.
    /// 내려 줄 목록 화면이 오지 않는다.
    pub fn abandon_return(&mut self) {
        self.open_watch.returning = false;
        self.open_watch.lower_cover();
    }

    /// 호스트의 문서가 보고했다. 이제 그 문서가 떠 있다고 쳐도 되면 `true`.
    ///
    /// 이른 보고(`early`)는 문서가 시작됐다는 것까지만 알린다. 감시도 가림 화면도 그대로 두고, 작은 창(PIP)으로
    /// 남길 화면이 있다고도 치지 않는다. 문서를 다 읽은 뒤의 첫 보고가 그 셋을 한꺼번에 끝낸다
    /// ([`ViewerRegistry::host_document_seen`]).
    pub fn host_document_reported(&mut self, early: bool) -> bool {
        !early && self.host_document_seen()
    }

    /// 호스트의 문서가 떴다고 스스로 알려 왔다(shim 의 보고). 감시를 끝내고 가림 화면을 내려 둔다.
    /// 받아들였으면 `true`.
    ///
    /// 목록 화면으로 돌아가는 중이면 받아들이지 않는다. 실패로 끝냈거나 사용자가 닫은 뒤에 늦게 온 보고다.
    /// 그 문서는 곧 사라지고, 가림 화면 밑에는 엔진이 그린 오류 화면이 있을 수도 있다.
    fn host_document_seen(&mut self) -> bool {
        if self.open_watch.returning {
            return false;
        }
        self.open_watch.waiting = None;
        self.open_watch.lower_cover();
        true
    }

    /// 열기가 끝났다: 목록 화면이 다시 뜨기 시작했다.
    /// 등록을 지우고 [`ViewerRegistry::remove`] 처럼 그 장치의 남은 상태를 돌려준다.
    ///
    /// 실패한 열기였으면 그 상태는 까닭이 실린 `failed` 이고, 다음 열기나 [`ViewerRegistry::end_records`] 까지
    /// [`ViewerRegistry::list`] 에 남는다. 목록 화면은 다시 뜬 뒤에 그것을 읽어 실패를 알린다.
    /// 가림 화면은 그대로 둔다. 목록 화면이 다 뜬 뒤에 내린다([`ViewerRegistry::uncover_launcher`]).
    pub fn end_open(&mut self, label: &str) -> Option<ViewerState> {
        self.open_watch.waiting = None;
        self.open_watch.returning = false;
        self.open_watch.launcher_loading = true;
        self.remove(label)
    }

    /// `serial` 번 열기를 호스트로 보내지 못했다(이동을 시작하지 못했다, 가림 화면을 올리지 못했다).
    /// 목록 화면이 그대로 떠 있으므로 등록을 지우고 가림 화면을 내려 둔다. 그렇게 했으면 `true`.
    ///
    /// 그 열기가 더는 기다리는 중이 아니면 아무것도 하지 않는다. 가림 화면을 기다리는 사이에 사용자가 닫았으면
    /// 목록 화면을 이미 다시 불렀고, 다른 열기로 바뀌었으면 `main` 은 그 열기의 것이다.
    pub fn abort_open(&mut self, label: &str, serial: u64) -> bool {
        if !self.is_waiting(serial) {
            return false;
        }
        self.end_open(label);
        // 목록 화면은 다시 불리지 않았다. 다 뜨기를 기다릴 것이 없다.
        self.open_watch.launcher_loading = false;
        self.open_watch.lower_cover();
        true
    }

    /// `serial` 번 열기가 실패했다: `label` 의 WebView 에 호스트의 문서가 아닌 것이 떴다(`reason`).
    /// 실패로 끝냈으면 그 장치(origin)를 돌려준다. 부른 쪽이 목록 화면으로 되돌린다.
    ///
    /// `label` 의 등록은 지우지 않는다. 목록 화면이 실제로 다시 뜰 때([`ViewerRegistry::end_open`])까지는
    /// 호스트의 문서가 늦게 뜰 수 있기 때문이다. 그 장치에는 실패 기록을 남기고
    /// ([`ViewerRegistry::record_failure`]), 그때부터 목록 화면이 다시 뜰 때까지는 새 열기를 받지 않는다.
    /// 가림 화면은 올려 둔다. 호스트의 문서가 뜬 뒤의 실패면 내려가 있던 것을 다시 올린다.
    ///
    /// 이미 돌아가는 중이거나(먼저 실패로 끝났다, 사용자가 닫았다), 그 열기가 끝났거나 다른 열기로 바뀌었으면
    /// 아무것도 하지 않는다.
    pub fn fail_open(&mut self, label: &str, serial: u64, reason: FailureReason) -> Option<String> {
        if self.open_watch.returning || self.open_watch.last_serial != serial {
            return None;
        }
        let origin = self.origin_of(label)?.to_string();
        self.open_watch.waiting = None;
        // 장치의 이름을 싣는다. 창의 제목은 호스트의 페이지가 보고한 문서 제목으로 바뀌어 있을 수 있다.
        let name = self.open_watch.cover.name.clone();
        self.record_failure(&origin, reason, name);
        self.open_watch.returning = true;
        self.open_watch.cover_again();
        Some(origin)
    }

    /// `serial` 번 열기의 감시 시간이 다 됐다. 그 열기가 아직 호스트의 문서를 기다리는 중이면 실패로 끝내고
    /// ([`ViewerRegistry::fail_open`]) 그 장치를 돌려준다. 호스트는 연결 전 확인에 답했으므로 까닭은
    /// 「페이지를 불러오지 못했다」다.
    pub fn expire_open(&mut self, label: &str, serial: u64) -> Option<String> {
        if !self.is_waiting(serial) {
            return None;
        }
        self.fail_open(label, serial, FailureReason::PageFailed)
    }

    /// 목록 화면이 `origin` 장치를 닫으라고 했다. `label` 의 WebView 를 어떻게 할지 돌려준다.
    ///
    /// 그 WebView 가 그 장치로 가 있을 때만 목록 화면으로 되돌린다. 기록만 남은 장치를 닫는 것은 기록을 지우는
    /// 일이라(부른 쪽이 [`ViewerRegistry::end_records`] 로 지운다) 화면을 다시 부를 까닭이 없고, 다른 장치를
    /// 여는 중이면 그 열기를 취소해서도 안 된다.
    ///
    /// 되돌릴 때는 그 열기의 감시를 끝낸다(사용자가 스스로 닫은 것을 「연결 실패」로 남기지 않는다).
    /// 그때부터 목록 화면이 다시 뜰 때까지는 새 열기를 받지 않는다. 가림 화면은 그대로 둔다. 올라와 있었으면
    /// 목록 화면이 다 뜬 뒤에 내린다.
    pub fn close_open(&mut self, label: &str, origin: &str) -> CloseVerdict {
        if self.origin_of(label) != Some(origin) {
            return CloseVerdict::AlreadyHome;
        }
        self.open_watch.waiting = None;
        self.open_watch.returning = true;
        CloseVerdict::GoHome
    }

    /// 가림 화면에서 그만둔다는 알림이 왔다(뒤로 가기, 「취소」, 화면이 너무 오래 가려져 있을 때 스스로 보내는 것).
    /// `label` 의 WebView 를 어떻게 할지 돌려준다.
    ///
    /// 그 WebView 가 호스트로 가 있고 가림 화면을 올려 둔 때면 그 열기를 닫는다([`ViewerRegistry::close_open`]).
    /// 호스트의 문서를 기다리는 중이거나, 실패로 끝내고 목록 화면을 부른 뒤다(그때는 한 번 더 부르게 된다).
    /// 사용자가 그만둔 것이라 실패 기록은 남기지 않는다.
    ///
    /// 그 밖에는 닫을 것이 없다. 호스트의 문서가 이미 떠서 가림 화면을 내려 두라고 한 뒤면, 사라지기 전에
    /// 눌린 것이다. 방금 연결된 화면을 닫지 않는다. 목록 화면이면 가림 화면만 남은 것이다. 어느 쪽이든 알림이
    /// 왔다는 것은 가림 화면이 아직 보인다는 뜻이므로, 내리라고 한 번 더 전하게 한다.
    ///
    /// 목록 화면이 뜨는 중이면 그것도 하지 않는다. 그 화면이 다 뜨면 내려간다
    /// ([`ViewerRegistry::uncover_launcher`]). 지금 내리면 떠나는 중인 문서나 빈 화면이 드러난다. 다 떴다는
    /// 알림이 끝내 오지 않으면 화면 쪽이 올린 지 28초 뒤에 스스로 내려간다.
    pub fn cancel_open(&mut self, label: &str) -> CloseVerdict {
        let is_covered = self.open_watch.cover.shown;
        let covered = self
            .origin_of(label)
            .filter(|_| is_covered)
            .map(str::to_string);
        match covered {
            Some(origin) => self.close_open(label, &origin),
            None => {
                if !self.open_watch.launcher_loading {
                    self.open_watch.lower_cover_again();
                }
                CloseVerdict::AlreadyHome
            }
        }
    }

    /// `label` 의 WebView 가 호스트로 가 있지 않으면 가림 화면을 내려 둔다. 목록 화면이 다 떴을 때 부른다.
    ///
    /// 그 사이에 새 열기가 등록됐으면 내리지 않는다. 지금 올라와 있는 것은 그 열기의 가림 화면이다.
    pub fn uncover_launcher(&mut self, label: &str) {
        self.open_watch.launcher_loading = false;
        if self.origin_of(label).is_none() {
            self.open_watch.lower_cover();
        }
    }

    /// `origin` 장치를 열라는 요청이 왔다. `label` 의 WebView 가 지금 어디에 서 있는지 돌려준다.
    ///
    /// 호스트가 답하는지 확인하기 전에 묻는다. 돌아가는 중이면 확인해 봐야 열 수 없고
    /// ([`ViewerRegistry::begin_open`]), 이미 그 장치로 가 있으면 다시 보낼 까닭이 없다.
    pub fn open_standing(&self, label: &str, origin: &str) -> OpenStanding {
        if self.open_watch.returning {
            return OpenStanding::Returning;
        }
        if self.origin_of(label) == Some(origin) {
            return OpenStanding::AlreadyThere;
        }
        OpenStanding::Elsewhere
    }
}

/// 사용자가 스스로 그만둔 열기: 기록을 바꾸고, 그 열기가 꺼내 쓴 토큰을 다음 연결에 쓰게 되돌린다.
///
/// 연결의 길목은 호스트가 답한 뒤에 토큰을 꺼내 `main` 을 보낸다(`AppState::take_token`). 그 장치의 페이지가
/// 보고하기 전에 그만뒀으면 쓰이지 않은 토큰이다. 되돌려 두지 않으면 다시 누를 때 접속 코드를 또 묻는다.
/// 페이지가 이미 보고했으면 다 쓴 토큰이라 되돌릴 것이 없다(`AppState::restore_token` 이 가린다).
/// 그만두는 길은 셋이다: 닫는다, 가림 화면에서 그만둔다, 다른 장치를 연다.
impl AppState {
    /// `label` 의 WebView 를 `origin` 으로 보내려고 등록한다([`ViewerRegistry::begin_open`]). 그 WebView 가 다른
    /// 장치로 가는 중이었으면 그 열기는 여기서 밀려난다. 받지 않은 열기(`None`)는 아무것도 밀어내지 않는다.
    pub fn user_begins_open(
        &self,
        label: &str,
        origin: &str,
        title: Option<String>,
    ) -> Option<u64> {
        let (serial, replaced) = {
            let mut viewers = self.viewers();
            let replaced = viewers
                .origin_of(label)
                .filter(|shown| *shown != origin)
                .map(str::to_string);
            (viewers.begin_open(label, origin, title), replaced)
        };
        if let (Some(_), Some(replaced)) = (serial, replaced) {
            self.restore_token(&replaced);
        }
        serial
    }

    /// `origin` 장치를 닫으라는 요청이 왔다(목록 화면의 닫기, 작은 창 닫힘, 앱 바로 가기로 다른 장치를 고름).
    /// 기록에 반영하고([`ViewerRegistry::close_open`]) `label` 의 WebView 를 어떻게 할지 돌려준다.
    pub fn user_closes_open(&self, label: &str, origin: &str) -> CloseVerdict {
        let verdict = self.viewers().close_open(label, origin);
        if verdict == CloseVerdict::GoHome {
            self.restore_token(origin);
        }
        verdict
    }

    /// 가림 화면에서 그만둔다는 알림이 왔다. 기록에 반영하고([`ViewerRegistry::cancel_open`]) `label` 의
    /// WebView 를 어떻게 할지 돌려준다.
    pub fn user_cancels_open(&self, label: &str) -> CloseVerdict {
        let (verdict, covered) = {
            let mut viewers = self.viewers();
            let covered = viewers.origin_of(label).map(str::to_string);
            (viewers.cancel_open(label), covered)
        };
        // 닫은 열기가 있을 때만 되돌린다. 닫지 않았으면 그 장치의 열기는 토큰을 쓰는 중이거나 이미 썼다.
        if let (CloseVerdict::GoHome, Some(origin)) = (verdict, covered) {
            self.restore_token(&origin);
        }
        verdict
    }
}

#[cfg(test)]
mod tests;
