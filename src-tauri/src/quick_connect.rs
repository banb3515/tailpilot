//! 첫 화면을 띄우지 않고 바로 연결하는 길 (`docs/ARCHITECTURE.md` 15절).
//!
//! macOS 의 Dock 메뉴, Windows 의 트레이 메뉴와 작업 표시줄 점프 목록, Android 의 앱 바로 가기와
//! 홈 화면 위젯이 모두 여기서 만든 목록을 보여 주고, 고른 장치를 여기로 넘겨 연다.

use serde::Serialize;
use tailpilot_core::address::HostAddress;
use tailpilot_core::discovery::sort_devices;
use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, DiscoveryReport};
use tailpilot_core::text::{MAX_HOST_TEXT_CHARS, clean_display_text};
use tauri::{AppHandle, Manager};

use crate::commands;
use crate::connect::Opened;
use crate::error::{CommandError, CommandResult, ErrorCode};
use crate::state::AppState;

/// 메뉴 한 줄에 보이는 이름의 최대 글자 수. 넘으면 끝을 「…」로 줄인다.
pub const QUICK_LABEL_MAX_CHARS: usize = 40;

/// 데스크톱의 메뉴(Dock, 트레이, 점프 목록)와 Android 의 홈 화면 위젯에 보이는 장치 수.
pub const QUICK_ENTRY_LIMIT: usize = 10;

/// Android 의 앱 바로 가기에 보이는 장치 수. 런처가 보여 주는 동적 바로 가기는 보통 넷까지다.
#[cfg(any(target_os = "android", test))]
const ANDROID_SHORTCUT_LIMIT: usize = 4;

const ELLIPSIS: char = '…';
const NEEDS_CONFIRMATION: &str = "처음 보는 장치는 첫 화면에서 확인한 뒤에 연결할 수 있습니다";

/// 바로 연결할 수 있는 장치 하나. Android 의 위젯과 앱 바로 가기에는 이 모양 그대로(JSON) 넘어간다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuickEntry {
    /// 첫 화면이 쓰는 장치 id(origin).
    pub id: String,
    /// 메뉴에 보이는 이름. 다듬고 줄인 것이다.
    pub label: String,
    /// 첫 화면이 아는 그 장치의 OS(`macos` | `windows` | `linux`). 모르면 `None`.
    /// Android 의 위젯과 앱 바로 가기가 OS 마다 다른 그림을 고르는 데 쓴다. 데스크톱의 메뉴는 쓰지 않는다.
    pub os: Option<String>,
}

/// 바깥(메뉴, 실행 인자, 바로 가기)에서 온 연결 요청을 받아 주지 않는 까닭.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// 장치 id 의 모양이 아니다. 경로나 쿼리가 붙은 주소(토큰이 든 주소 포함)도 여기다.
    Malformed,
    /// 저장돼 있지도, 마지막 탐색에 있지도 않은 장치다.
    Unknown,
    /// 처음 보는 LAN 장치라 첫 화면의 확인을 먼저 받아야 한다(13절).
    NeedsConfirmation,
}

impl From<Refusal> for CommandError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Malformed | Refusal::Unknown => CommandError::not_found("장치"),
            Refusal::NeedsConfirmation => {
                CommandError::new(ErrorCode::NotFound, NEEDS_CONFIRMATION)
            }
        }
    }
}

/// 같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치인가. 첫 화면의 `needsLanConfirmation` 과 같은 규칙이다.
///
/// 이런 장치는 그 네트워크의 누군가가 스스로 알린 것일 뿐이라, 첫 화면이 주소를 보여 주고 확인을 받은 뒤에만 연다.
fn needs_first_confirmation(device: &Device) -> bool {
    !device.saved && device.sources == [DeviceSource::Mdns]
}

/// 이름 대신 보일 주소. 셸이 해석한 호스트 이름이라 다듬을 것은 없지만, 253자까지 될 수 있어 같은 길이로 줄인다.
fn address_label(device: &Device) -> String {
    let address = &device.host_label;
    if address.chars().count() <= QUICK_LABEL_MAX_CHARS {
        return address.clone();
    }
    let head: String = address.chars().take(QUICK_LABEL_MAX_CHARS - 1).collect();
    format!("{head}{ELLIPSIS}")
}

/// 메뉴에 보일 이름. 장치의 이름은 다른 기기가 정한 글이라 다듬고, 길면 줄인다.
/// 다듬고 남는 글자가 없으면 주소를 보인다.
fn entry_label(device: &Device) -> String {
    let Some(name) = clean_display_text(&device.name, MAX_HOST_TEXT_CHARS) else {
        return address_label(device);
    };
    if name.chars().count() <= QUICK_LABEL_MAX_CHARS {
        return name;
    }
    // 줄임표 자리를 뺀 만큼만 남긴다. 잘린 끝의 빈칸은 다듬는 함수가 떼어 낸다.
    match clean_display_text(&name, QUICK_LABEL_MAX_CHARS - 1) {
        Some(head) => format!("{head}{ELLIPSIS}"),
        None => address_label(device),
    }
}

/// 지금 바로 연결할 수 있는 장치를 첫 화면의 목록 순서로 `limit` 대까지 고른다.
///
/// 첫 화면이 「연결 가능」 묶음에 보이는 장치(`online`)만 넣는다. 접속 코드를 물어야 하는 장치
/// (`needsPairing`)와, 처음 연결할 때 확인을 받아야 하는 장치(13절)는 뺀다. 메뉴에서는 묻거나 확인할 수 없다.
///
/// 순서는 셸이 목록을 다듬을 때 쓰는 것(`sort_devices`: 이름, 그다음 주소)과 같다. 첫 화면은 이름 안의
/// 숫자를 수로 견주므로(「PC 9」가 「PC 10」보다 먼저) 그런 이름에서는 순서가 다를 수 있다.
pub fn quick_entries(report: &DiscoveryReport, limit: usize) -> Vec<QuickEntry> {
    let mut connectable: Vec<Device> = report
        .devices
        .iter()
        .filter(|device| device.status == DeviceStatus::Online)
        .filter(|device| !needs_first_confirmation(device))
        .cloned()
        .collect();
    sort_devices(&mut connectable);
    connectable
        .iter()
        .take(limit)
        .map(|device| QuickEntry {
            id: device.id.clone(),
            label: entry_label(device),
            os: device.os.clone(),
        })
        .collect()
}

/// 바로 연결 목록에서 Android 의 앱 바로 가기로 올릴 앞부분.
///
/// 목록은 이미 순서대로 잘라 낸 것이라, 앞의 넷은 처음부터 넷만 고른 것과 같다.
#[cfg(any(target_os = "android", test))]
fn shortcut_entries(entries: &[QuickEntry]) -> &[QuickEntry] {
    &entries[..entries.len().min(ANDROID_SHORTCUT_LIMIT)]
}

/// 바깥에서 온 글을 장치 id 로 읽는다. 첫 화면의 명령과 같은 해석기를 쓴다.
///
/// 경로·쿼리가 붙은 주소는 거절하므로 접속 코드(`/t/<코드>`, `token=`)가 든 주소는 여기서 걸린다.
fn outside_origin(id: &str) -> Result<String, Refusal> {
    HostAddress::parse_origin(id)
        .map(|address| address.origin())
        .map_err(|_| Refusal::Malformed)
}

/// 그 장치를 확인 없이 열어도 되는지 본다.
///
/// `known` 은 탐색 결과에 있는 그 장치, `saved` 는 저장된 호스트에 있는지다. 저장된 장치는 이 앱으로
/// 연결했거나 사용자가 직접 추가한 것이라 확인이 끝난 것으로 본다.
fn admit(known: Option<&Device>, saved: bool) -> Result<(), Refusal> {
    match known {
        None if saved => Ok(()),
        None => Err(Refusal::Unknown),
        Some(device) if needs_first_confirmation(device) && !saved => {
            Err(Refusal::NeedsConfirmation)
        }
        Some(_) => Ok(()),
    }
}

/// 바깥에서 온 id 가 가리키는 장치를 열어도 되면 그 id(origin)를 돌려준다.
pub fn admitted_origin(app: &AppHandle, id: &str) -> Result<String, Refusal> {
    let origin = outside_origin(id)?;
    let state = app.state::<AppState>();
    let known = state.known_device(&origin);
    let saved = state.store().get(&origin).is_some();
    admit(known.as_ref(), saved)?;
    Ok(origin)
}

/// 끝난 탐색의 결과가 보관될 때마다 불린다. 그 결과로 바로 연결 목록을 다시 만든다.
pub fn on_report_stored(app: &AppHandle, report: &DiscoveryReport) {
    #[cfg(desktop)]
    crate::desktop_menu::refresh(app, quick_entries(report, QUICK_ENTRY_LIMIT));
    #[cfg(target_os = "android")]
    {
        // 위젯은 목록 전체를, 앱 바로 가기는 그 앞의 넷을 쓴다. 고르는 규칙과 순서는 하나다.
        let entries = quick_entries(report, QUICK_ENTRY_LIMIT);
        crate::android_shortcuts::refresh(app, shortcut_entries(&entries));
        crate::android_widget::publish(app, entries, report.started_at);
    }
    // iOS 에는 목록을 보여 줄 자리가 없다.
    #[cfg(not(any(desktop, target_os = "android")))]
    let _ = (app, report);
}

/// 첫 화면을 띄우지 않고 장치를 연다. 여는 방법은 첫 화면의 「연결」과 같다(`commands::open_device`).
///
/// `id` 는 믿지 않는 입력이다(메뉴 항목, 실행 인자, 바로 가기 인텐트). 저장돼 있거나 마지막 탐색에 있는
/// 장치만 열고, 처음 연결할 때 확인이 필요한 장치(13절)는 열지 않는다. 접속 코드는 받지 않는다.
///
/// 호스트가 답하는지 확인하느라 몇 초 걸릴 수 있다. 닿지 못했으면 거절하지 않고 [`Opened::Failed`] 를 돌려준다.
/// 그 까닭은 실패 기록으로 남아 목록 화면이 알린다.
pub async fn open_from_outside(app: &AppHandle, id: &str) -> CommandResult<Opened> {
    let origin = admitted_origin(app, id)?;
    commands::open_device(app, &origin, None).await
}

#[cfg(test)]
mod tests;
