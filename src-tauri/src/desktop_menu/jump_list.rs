//! Windows: 작업 표시줄 단추의 점프 목록에 바로 연결할 장치를 「작업」으로 넣는다.
//!
//! 작업 하나는 이 앱의 실행 파일을 `--connect <장치 id>` 로 여는 바로 가기다. 앱이 떠 있으면 단일 실행
//! 플러그인이 그 인자를 떠 있는 쪽으로 넘기고, 꺼져 있으면 그 인자로 켜진다(`launch_args.rs`).
//! 무엇을 넣을지는 `menu_model::jump_tasks` 가 정한다.
//!
//! 이 파일은 Windows 에서만 컴파일된다. `windows` 0.62.2 의 선언을 읽고 썼고, Windows 에서 컴파일하거나
//! 실행해 본 적은 없다. 그래서 여기서 나는 실패는 어느 것도 앱을 멈추지 않고 기록만 남긴다.
//!
//! 앱 사용자 모델 ID 는 따로 정하지 않는다. 목록은 이 프로세스에 OS 가 매긴 ID 에 붙는다.

use std::sync::Mutex;

use tauri::AppHandle;
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use windows::core::{BSTR, HSTRING, Interface, PCWSTR};

use super::locale::MenuLocale;
use super::menu_model::{JumpTask, jump_tasks};
use crate::state::recover;

const THREAD_NAME: &str = "tailpilot-jump-list";
/// 작업 옆에 보일 아이콘: 실행 파일에 든 첫 아이콘.
const EXE_ICON_INDEX: i32 = 0;

/// 갱신은 한 번에 하나만 한다. 늦게 시작한 갱신이 먼저 끝나 낡은 목록이 남는 일을 막는다.
static UPDATE: Mutex<()> = Mutex::new(());

/// 이 스레드에서 COM 을 쓰는 동안 쥐고 있는 표시. 버려질 때, 우리가 연 것이면 닫는다.
struct ComApartment {
    opened_here: bool,
}

impl ComApartment {
    fn enter() -> Self {
        // SAFETY: 예약 인자는 비워 두고, 이 스레드를 단일 스레드 아파트로 연다. 성공(이미 열려 있었다는
        // 답 포함)하면 같은 스레드에서 `CoUninitialize` 로 짝을 맞춰야 하고, 그것은 `Drop` 이 한다.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            opened_here: result.is_ok(),
        }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.opened_here {
            // SAFETY: 같은 스레드에서 성공한 `CoInitializeEx` 와 짝이다. 이 값은 COM 객체들보다 먼저
            // 만들어져 가장 나중에 버려지므로, 이때 남아 있는 COM 객체는 없다.
            unsafe { CoUninitialize() };
        }
    }
}

/// 지금의 바로 연결 목록으로 점프 목록을 다시 쓴다. 기다리지 않고 바로 돌아온다.
///
/// COM 을 다루는 일이라 따로 만든 스레드에서 한다. 창의 스레드가 COM 을 어떻게 열어 두었는지에 기대지 않는다.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name(THREAD_NAME.to_string())
        .spawn(move || {
            let _one_at_a_time = recover(UPDATE.lock());
            // 줄을 선 사이에 목록이 또 바뀌었을 수 있다. 지금 값을 읽는다.
            let tasks = jump_tasks(&super::current_entries(&app), MenuLocale::detect().texts());
            if let Err(err) = write_list(&tasks) {
                log::warn!("작업 표시줄의 점프 목록을 바꾸지 못함: {err}");
            }
        });
    if let Err(err) = spawned {
        log::warn!("점프 목록을 바꿀 스레드를 만들지 못함: {err}");
    }
}

fn write_list(tasks: &[JumpTask]) -> windows::core::Result<()> {
    let _apartment = ComApartment::enter();
    // SAFETY: COM 이 열린 스레드에서 셸의 COM 객체를 만들고 그 메서드를 부른다. 넘기는 포인터는 모두 이
    // 함수 안에서 살아 있는 값을 가리킨다.
    unsafe {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if tasks.is_empty() {
            // 넣을 것이 없으면 우리가 넣었던 목록을 지운다.
            return list.DeleteList(PCWSTR::null());
        }
        let mut shown_slots = 0u32;
        // 사용자가 목록에서 지운 항목이 돌아온다. 「작업」에는 해당하지 않아 쓰지 않는다.
        let _removed: IObjectArray = list.BeginList(&mut shown_slots)?;
        let links: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
        for task in tasks {
            links.AddObject(&shell_link(&exe, task)?)?;
        }
        list.AddUserTasks(&links)?;
        list.CommitList()
    }
}

/// 작업 하나: 이 실행 파일을 그 인자로 여는 바로 가기.
///
/// # Safety
///
/// COM 이 열린 스레드에서 불러야 한다.
unsafe fn shell_link(exe: &HSTRING, task: &JumpTask) -> windows::core::Result<IShellLinkW> {
    // SAFETY: 부른 쪽이 COM 을 열어 두었다. 넘기는 문자열은 이 함수가 끝날 때까지 살아 있다.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(exe)?;
        link.SetArguments(&HSTRING::from(task.arguments.as_str()))?;
        link.SetDescription(&HSTRING::from(task.description.as_str()))?;
        link.SetIconLocation(exe, EXE_ICON_INDEX)?;
        // 목록에 보이는 이름은 바로 가기의 「제목」 속성에서 온다.
        let properties: IPropertyStore = link.cast()?;
        let title = PROPVARIANT::from(BSTR::from(task.title.as_str()));
        properties.SetValue(&PKEY_Title, &title)?;
        properties.Commit()?;
        Ok(link)
    }
}
