//! Android 홈 화면 위젯의 데이터 길 (`docs/ARCHITECTURE.md` 8절의 「홈 화면 위젯」, 목록의 규칙은 15절).
//!
//! 위젯은 바로 연결 목록(`quick_connect`)을 보여 준다. 그 목록이 위젯에 닿는 길은 둘이다.
//!
//! - **앱이 떠 있을 때.** 끝난 탐색이 보관될 때마다 `quick_connect` 가 [`publish`] 로 넘겨주고, Kotlin 플러그인이
//!   받아 적어 둔 뒤 위젯을 다시 그린다.
//! - **앱이 떠 있지 않을 때.** 위젯의 새로 고침과 주기적인 갱신이 Kotlin 에서 이 라이브러리의 함수 하나
//!   (`Java_app_tailpilot_WidgetNative_refresh`)를 부른다. 그 함수는 저장된 호스트를 읽기만 하고, 앱과 같은
//!   탐색을 시간 한도 안에서 한 번 돌려, 같은 규칙으로 고른 목록을 JSON 으로 돌려준다.
//!
//! 두 번째 길은 Tauri 를 띄우지 않는다. 앱 상태(`AppState`)도, 플러그인도, 액티비티도 쓰지 않고 넘겨받은 폴더의
//! `hosts.json` 만 읽는다. 아무것도 쓰지 않는다. 앱이 같은 프로세스에서 돌고 있어도 서로 건드리는 것이 없다.
//!
//! 판단은 여기 순수 함수에 두고, JNI 와 플러그인을 다루는 일은 Android 로 빌드할 때만 들어간다.

use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tailpilot_core::model::DiscoveryReport;
use tailpilot_core::store::SavedHost;

use crate::hosts;
use crate::quick_connect::{QUICK_ENTRY_LIMIT, QuickEntry, quick_entries};

/// 앱 없이 장치를 다시 확인할 때 기다리는 시간의 상한. Kotlin 이 더 길게 달라고 해도 넘지 않는다.
///
/// 확인은 위젯의 브로드캐스트 리시버가 붙잡아 둔 동안에 돈다. 시스템은 그 리시버가 60초 안에 끝나지 않으면
/// 앱을 응답 없음으로 죽인다. `/api/peers` 하나가 20초까지 걸릴 수 있어(core 의 `probe`) 그보다 조금 길게 둔다.
const MAX_BUDGET: Duration = Duration::from_secs(25);
/// 하한. 이보다 짧으면 프로브 하나도 끝나지 못한다.
const MIN_BUDGET: Duration = Duration::from_secs(1);

/// 앱이 같은 목록을 위젯에 다시 보내는 간격(밀리초). 위젯은 적어 둔 시각으로 목록이 낡았는지 가리고
/// (Kotlin 의 `WidgetModels.isFresh`), 낡은 목록에는 그 시각을 분 단위로 보인다. 앱이 계속 확인하고 있는
/// 목록의 시각이 낡지 않게 한다.
const RESEND_AFTER_MS: u64 = 60_000;

/// Kotlin 이 넘긴 인자를 읽은 것.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckRequest {
    /// 앱이 쓰는 것과 같은 `hosts.json`. 읽기만 한다.
    hosts_file: PathBuf,
    /// 확인 전체에 쓰는 시간의 한도.
    budget: Duration,
}

/// 확인을 시작하지도 못한 까닭. Kotlin 에는 종류만 알린다(경로나 주소가 든 문구는 넘기지 않는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// 넘겨받은 폴더나 시간 한도를 쓸 수 없다.
    Arguments,
    /// 저장된 호스트의 파일을 읽지 못했다.
    Store,
    /// HTTP 클라이언트를 만들지 못했다.
    Client,
    /// 탐색을 돌릴 실행기를 만들지 못했다.
    Runtime,
    /// 확인하는 코드가 패닉으로 끝났다([`contained`]).
    Panic,
}

impl Failure {
    fn reason(self) -> &'static str {
        match self {
            Self::Arguments => "arguments",
            Self::Store => "store",
            Self::Client => "client",
            Self::Runtime => "runtime",
            Self::Panic => "panic",
        }
    }
}

/// 확인 한 번의 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// 탐색이 끝까지 돌았다. 목록이 비어 있어도 확인된 사실이다.
    Checked {
        /// 그 탐색을 시작한 시각(unix 밀리초).
        checked_at: u64,
        entries: Vec<QuickEntry>,
    },
    /// 시간 안에 끝나지 않았다. 위젯은 앞서 알던 목록과 그 시각을 그대로 둔다.
    TimedOut,
    Failed(Failure),
}

/// 인자를 읽는다. 폴더는 절대 경로여야 하고, 시간 한도는 [`MIN_BUDGET`]~[`MAX_BUDGET`] 로 맞춘다.
fn check_request(data_dir: &str, limit_ms: i64) -> Result<CheckRequest, Failure> {
    let folder = Path::new(data_dir.trim());
    if !folder.is_absolute() {
        return Err(Failure::Arguments);
    }
    let limit_ms = u64::try_from(limit_ms).map_err(|_| Failure::Arguments)?;
    if limit_ms == 0 {
        return Err(Failure::Arguments);
    }
    Ok(CheckRequest {
        hosts_file: folder.join(crate::HOSTS_FILE),
        budget: Duration::from_millis(limit_ms).clamp(MIN_BUDGET, MAX_BUDGET),
    })
}

/// 확인을 돌리다 난 패닉을 실패로 바꾼다. 패닉이 JNI 경계를 넘어 Java 의 호출 스택으로 번지지 않게 한다.
///
/// 릴리스 빌드는 패닉이 나면 그 자리에서 프로세스가 끝나므로(`panic = "abort"`) 여기서 잡을 것이 없다.
/// 그때는 같은 프로세스에서 보고 있던 원격 화면도 같이 끝난다. 앱이 돌리는 탐색과 같은 코드라 앱에서도 같다.
/// 패닉을 되감는 빌드(개발 빌드)에서는 위젯이 「확인하지 못함」으로 남고 앱은 그대로 돈다.
fn contained(check: impl FnOnce() -> Outcome) -> Outcome {
    catch_unwind(AssertUnwindSafe(check)).unwrap_or(Outcome::Failed(Failure::Panic))
}

/// `budget` 안에 끝난 탐색의 보고서. 넘기면 `None` 이고 그 탐색은 버린다.
async fn within_budget<F>(budget: Duration, discovery: F) -> Option<DiscoveryReport>
where
    F: Future<Output = DiscoveryReport>,
{
    tokio::time::timeout(budget, discovery).await.ok()
}

/// 끝난 탐색에서 위젯에 보일 목록을 고른다. 앱이 목록 화면과 메뉴에 쓰는 것과 같은 두 단계다:
/// 저장 기록으로 다듬고(`hosts::present`), 바로 연결할 수 있는 장치만 순서대로 고른다(`quick_entries`).
fn checked(saved: &[SavedHost], finished: Option<DiscoveryReport>) -> Outcome {
    let Some(report) = finished else {
        return Outcome::TimedOut;
    };
    let shown = hosts::present(saved, report);
    Outcome::Checked {
        checked_at: shown.started_at,
        entries: quick_entries(&shown, QUICK_ENTRY_LIMIT),
    }
}

/// Kotlin 에 돌려주는 JSON. `status` 는 `ok`, `timedOut`, `failed` 가운데 하나다.
fn outcome_json(outcome: &Outcome) -> String {
    let reply = match outcome {
        Outcome::Checked {
            checked_at,
            entries,
        } => json!({ "status": "ok", "checkedAt": checked_at, "entries": entries }),
        Outcome::TimedOut => json!({ "status": "timedOut" }),
        Outcome::Failed(failure) => json!({ "status": "failed", "reason": failure.reason() }),
    };
    reply.to_string()
}

/// 플러그인의 `setWidgetEntries` 에 넘기는 목록과 그 목록을 확인한 시각(unix 밀리초).
fn widget_payload(entries: &[QuickEntry], checked_at: u64) -> Value {
    json!({ "entries": entries, "checkedAt": checked_at })
}

/// 마지막으로 위젯에 보낸 것.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    entries: Vec<QuickEntry>,
    checked_at: u64,
}

/// 위젯에 다시 보내야 하는가. 목록이 달라졌거나, 같은 목록이어도 확인한 시각이 [`RESEND_AFTER_MS`] 넘게
/// 새로워졌으면 보낸다. 탐색은 10초마다 끝나는데 그때마다 위젯을 다시 그리게 하지는 않는다.
fn needs_send(last: Option<&Sent>, entries: &[QuickEntry], checked_at: u64) -> bool {
    let Some(last) = last else {
        return true;
    };
    if last.entries != entries {
        return true;
    }
    // 시계가 뒤로 갔으면 얼마나 낡았는지 알 수 없다. 다시 보내 맞춘다.
    checked_at < last.checked_at || checked_at - last.checked_at >= RESEND_AFTER_MS
}

/// 실제 기기에서 JNI 로 불리고 플러그인을 부르는 쪽.
#[cfg(target_os = "android")]
mod device {
    use std::sync::Mutex;

    use tailpilot_core::discovery::discover;
    use tailpilot_core::probe::Prober;
    use tailpilot_core::store::read_hosts;
    use tauri::wry::prelude::jni::JNIEnv;
    use tauri::wry::prelude::jni::objects::{JClass, JString};
    use tauri::wry::prelude::jni::sys::{jlong, jstring};
    use tauri::{AppHandle, Manager};

    use super::*;
    use crate::state::recover;
    use crate::{android_bridge, commands};

    /// 앱이 위젯에 넘기는 목록의 기록. `android_bridge` 가 플러그인을 등록할 때 앱 상태로 올린다.
    #[derive(Default)]
    pub struct WidgetState {
        /// 위젯에 보이고 싶은 목록(가장 최근에 끝난 탐색의 것)과 그 탐색을 시작한 시각.
        wanted: Mutex<Option<Sent>>,
        /// 마지막으로 보낸 것. 보내는 일은 이 잠금을 쥔 채로 하나씩 한다.
        sent: tokio::sync::Mutex<Option<Sent>>,
    }

    /// 끝난 탐색의 목록을 위젯에 넘긴다. `quick_connect::on_report_stored` 가 부른다.
    ///
    /// 장치의 이름과 주소(장치 id)가 이 앱의 저장소에 남고, 이름은 홈 화면에 보인다.
    pub fn publish(app: &AppHandle, entries: Vec<QuickEntry>, checked_at: u64) {
        let Some(state) = app.try_state::<WidgetState>() else {
            return;
        };
        *recover(state.wanted.lock()) = Some(Sent {
            entries,
            checked_at,
        });
        let app = app.clone();
        // 플러그인 호출은 화면(UI) 스레드에 일을 맡기고 기다린다. 탐색의 알림은 그 스레드에서도 오므로 따로 돌린다.
        tauri::async_runtime::spawn(async move { send_wanted(&app).await });
    }

    async fn send_wanted(app: &AppHandle) {
        let Some(state) = app.try_state::<WidgetState>() else {
            return;
        };
        let mut sent = state.sent.lock().await;
        let Some(wanted) = recover(state.wanted.lock()).clone() else {
            return;
        };
        if !needs_send(sent.as_ref(), &wanted.entries, wanted.checked_at) {
            return;
        }
        let payload = widget_payload(&wanted.entries, wanted.checked_at);
        match android_bridge::set_widget_entries(app, payload).await {
            Ok(()) => *sent = Some(wanted),
            Err(reason) => {
                // 보내지 못한 것으로 적어 두어, 다음 탐색이 같은 목록이어도 다시 보내게 한다.
                log::warn!("위젯에 장치 목록을 넘기지 못함: {reason}");
                *sent = None;
            }
        }
    }

    /// 저장된 호스트를 읽고 탐색을 한 번 돌린다. 부른 스레드를 `budget` 까지 붙잡는다.
    fn run(data_dir: &str, limit_ms: i64) -> Outcome {
        let request = match check_request(data_dir, limit_ms) {
            Ok(request) => request,
            Err(failure) => return Outcome::Failed(failure),
        };
        let Ok(saved) = read_hosts(&request.hosts_file) else {
            return Outcome::Failed(Failure::Store);
        };
        let Ok(prober) = Prober::new(&crate::user_agent(env!("CARGO_PKG_VERSION"))) else {
            return Outcome::Failed(Failure::Client);
        };
        // 이 일만 하고 버리는 실행기다. 앱의 실행기(Tauri)는 앱이 떠 있지 않으면 없고, 띄우지도 않는다.
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return Outcome::Failed(Failure::Runtime);
        };
        // 모바일에는 같은 네트워크 검색이 없다(`setup::mdns_enabled`).
        let options = commands::discovery_options(false);
        let finished = runtime.block_on(within_budget(request.budget, async {
            discover(&saved, &options, &prober, &|_report: &DiscoveryReport| {}).await
        }));
        // 시간 초과로 버린 탐색이 남긴 이름 풀이(막는 호출)가 끝나기를 기다리지 않는다.
        runtime.shutdown_background();
        checked(&saved, finished)
    }

    /// Kotlin 의 `WidgetNative.refresh(dataDir, limitMillis)`. 답은 [`outcome_json`] 의 JSON 이고,
    /// 글을 만들지도 못했으면 `null` 이다. 화면(UI) 스레드에서 부르면 안 된다.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_tailpilot_WidgetNative_refresh<'local>(
        mut env: JNIEnv<'local>,
        _class: JClass<'local>,
        data_dir: JString<'local>,
        limit_millis: jlong,
    ) -> jstring {
        let outcome = match env.get_string(&data_dir) {
            Ok(folder) => {
                let folder = String::from(folder);
                contained(|| run(&folder, limit_millis))
            }
            Err(_) => Outcome::Failed(Failure::Arguments),
        };
        match env.new_string(outcome_json(&outcome)) {
            Ok(reply) => reply.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

#[cfg(target_os = "android")]
pub use device::{WidgetState, publish};

#[cfg(test)]
mod tests;
