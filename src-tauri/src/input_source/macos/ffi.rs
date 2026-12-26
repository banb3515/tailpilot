//! 입력 소스, 단축키, 전원 확인을 다루는 macOS 의 C 함수와 그것을 감싼 것.
//!
//! 여기 선언한 것은 모두 공개된 헤더에 있다(HIToolbox 의 `TextInputSources.h`·`CarbonEvents.h`, IOKit 의
//! `IOPMLib.h`, CoreFoundation 의 `CFNotificationCenter.h`). 권한을 묻는 것은 없다. 크레이트를 더하지 않으려고 쓰는
//! 것만 적었다. CoreFoundation 의 글·목록·사전은 Foundation 의 객체와 같은 것(toll-free bridging)이라 `objc2` 의 형식으로
//! 받는다.
//!
//! HIToolbox 의 함수는 주 스레드에서만 부른다(다른 스레드에서 부르면 macOS 가 앱을 끝내기도 한다). 그래서 그것을
//! 부르는 함수는 [`MainThreadMarker`] 를 받는다.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use tailpilot_core::contract::local_host::MACOS_BUNDLE_ID;

use crate::input_source::{InputSource, KEY_SPACE, MOD_CONTROL, PowerAssertion, SystemShortcut};

/// `OSStatus`, `IOReturn`. 0 이 성공이다.
type Status = i32;
const OK: Status = 0;

/// 전원 확인을 적은 사전의 키(`kIOPMAssertionNameKey`, `kIOPMAssertionLevelKey`).
const ASSERTION_NAME: &str = "AssertName";
const ASSERTION_LEVEL: &str = "AssertLevel";
/// 단축키를 적은 사전의 키(`CarbonEvents.h` 의 같은 이름의 매크로).
const SHORTCUT_CODE: &str = "kHISymbolicHotKeyCode";
const SHORTCUT_MODIFIERS: &str = "kHISymbolicHotKeyModifiers";
const SHORTCUT_ENABLED: &str = "kHISymbolicHotKeyEnabled";

/// 네 글자 코드로 적는 값(`OSType`).
const fn four_chars(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

/// `kEventClassKeyboard`, `kEventHotKeyPressed`.
const EVENT_CLASS_KEYBOARD: u32 = four_chars(b"keyb");
const EVENT_HOT_KEY_PRESSED: u32 = 5;
/// 우리 단축키의 이름표. 이 프로세스 안에서만 뜻이 있다.
const HOT_KEY_ID: EventHotKeyId = EventHotKeyId {
    signature: four_chars(b"TPis"),
    id: 1,
};
/// `kEventHotKeyNoOptions`
const HOT_KEY_NO_OPTIONS: u32 = 0;
/// `CFNotificationSuspensionBehaviorDeliverImmediately`. 앱이 뒤에 있을 때도 바로 받는다.
const DELIVER_IMMEDIATELY: isize = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

type EventHandler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> Status;
type NotificationCallback =
    extern "C" fn(*mut c_void, *mut c_void, *const c_void, *const c_void, *const c_void);

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyInputSourceCategory: &'static NSString;
    static kTISPropertyInputSourceIsSelectCapable: &'static NSString;
    static kTISPropertyInputSourceIsASCIICapable: &'static NSString;
    static kTISPropertyInputSourceID: &'static NSString;
    static kTISCategoryKeyboardInputSource: &'static NSString;
    static kTISNotifySelectedKeyboardInputSourceChanged: &'static NSString;

    fn TISCopyCurrentKeyboardInputSource() -> *mut AnyObject;
    fn TISCreateInputSourceList(filter: *const NSDictionary, all_installed: u8) -> *mut NSArray;
    fn TISGetInputSourceProperty(source: &AnyObject, key: &NSString) -> *const AnyObject;
    fn TISSelectInputSource(source: &AnyObject) -> Status;

    fn CopySymbolicHotKeys(shortcuts: *mut *mut NSArray) -> Status;
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: EventHandler,
        type_count: usize,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        installed: *mut *mut c_void,
    ) -> Status;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        registered: *mut *mut c_void,
    ) -> Status;
    fn UnregisterEventHotKey(hot_key: *mut c_void) -> Status;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMCopyAssertionsByProcess(by_process: *mut *mut NSDictionary) -> Status;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNotificationCenterGetDistributedCenter() -> *mut c_void;
    fn CFNotificationCenterAddObserver(
        center: *mut c_void,
        observer: *const c_void,
        callback: NotificationCallback,
        name: &NSString,
        object: *const c_void,
        suspension: isize,
    );
}

fn checked(status: Status) -> Result<(), Status> {
    if status == OK { Ok(()) } else { Err(status) }
}

/// 사전에서 정수 하나를 꺼낸다. 참·거짓도 0 과 1 로 읽힌다.
fn number(entry: &NSDictionary, key: &str) -> Option<i64> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    let value = value.downcast_ref::<NSNumber>()?;
    Some(value.as_i64())
}

fn text(entry: &NSDictionary, key: &str) -> Option<String> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    Some(value.downcast_ref::<NSString>()?.to_string())
}

// ---------------------------------------------------------------- 조종받는 중인가 (어느 스레드에서나)

/// 이 Mac 에 TailRemote 가 떠 있는가.
pub fn is_host_running() -> bool {
    autoreleasepool(|_| {
        let id = NSString::from_str(MACOS_BUNDLE_ID);
        !NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).is_empty()
    })
}

/// 지금 모든 프로세스가 쥐고 있는 전원 확인. 읽지 못하면 비어 있다.
pub fn power_assertions() -> Vec<PowerAssertion> {
    autoreleasepool(|_| {
        let mut by_process: *mut NSDictionary = ptr::null_mut();
        // SAFETY: 결과를 받을 자리 하나를 넘긴다. 성공하면 부른 쪽이 놓아야 하는 사전이 들어온다.
        let status = unsafe { IOPMCopyAssertionsByProcess(&mut by_process) };
        // SAFETY: 위 사전의 소유권을 받는다. 실패했으면 NULL 그대로라 `None` 이다.
        let by_process = unsafe { Retained::from_raw(by_process) };
        let Some(by_process) = by_process.filter(|_| status == OK) else {
            return Vec::new();
        };
        by_process
            .allValues()
            .iter()
            .filter_map(|list| list.downcast::<NSArray>().ok())
            .flat_map(|list| list.to_vec())
            .filter_map(|entry| entry.downcast::<NSDictionary>().ok())
            .filter_map(|entry| {
                Some(PowerAssertion {
                    name: text(&entry, ASSERTION_NAME)?,
                    level: number(&entry, ASSERTION_LEVEL)?,
                })
            })
            .collect()
    })
}

// ---------------------------------------------------------------- 입력 소스 (주 스레드)

/// 고를 수 있는 키보드 입력 소스. 사용자가 시스템 설정에서 더해 둔 것만 나온다.
fn selectable(_mtm: MainThreadMarker) -> Vec<Retained<AnyObject>> {
    // SAFETY: HIToolbox 가 내보내는 상수 글이다. 프로세스가 끝날 때까지 바뀌지 않는다.
    let (category, keyboard, select_capable) = unsafe {
        (
            kTISPropertyInputSourceCategory,
            kTISCategoryKeyboardInputSource,
            kTISPropertyInputSourceIsSelectCapable,
        )
    };
    let yes = NSNumber::new_bool(true);
    let values: [&AnyObject; 2] = [keyboard.as_ref(), yes.as_ref()];
    let filter = NSDictionary::from_slices(&[category, select_capable], &values);
    // SAFETY: `filter` 는 부르는 동안 살아 있는 사전이고, 키와 값은 헤더가 적은 형식이다. 돌려받는 것은 부른 쪽이
    // 놓아야 하는 목록이거나 NULL 이다. 주 스레드인 것은 `_mtm` 이 보인다.
    let list = unsafe {
        let filter: *const NSDictionary<NSString, AnyObject> = &*filter;
        Retained::from_raw(TISCreateInputSourceList(filter.cast(), 0))
    };
    list.map(|list| list.to_vec()).unwrap_or_default()
}

fn property<'a>(source: &'a AnyObject, key: &NSString) -> Option<&'a AnyObject> {
    // SAFETY: `source` 는 HIToolbox 가 준 입력 소스다. 돌려받는 값은 그 입력 소스가 쥔 것이라 `source` 가 사는 동안
    // 유효하고, 없으면 NULL 이다.
    unsafe { TISGetInputSourceProperty(source, key).as_ref() }
}

fn source_id(source: &AnyObject) -> Option<String> {
    // SAFETY: HIToolbox 가 내보내는 상수 글이다.
    let key = unsafe { kTISPropertyInputSourceID };
    let id = property(source, key)?.downcast_ref::<NSString>()?;
    Some(id.to_string())
}

/// 고를 수 있는 키보드 입력 소스의 목록.
pub fn selectable_sources(mtm: MainThreadMarker) -> Vec<InputSource> {
    // SAFETY: HIToolbox 가 내보내는 상수 글이다.
    let ascii_capable = unsafe { kTISPropertyInputSourceIsASCIICapable };
    selectable(mtm)
        .iter()
        .filter_map(|source| {
            let is_ascii = property(source, ascii_capable)
                .and_then(|value| value.downcast_ref::<NSNumber>())
                .is_some_and(NSNumber::as_bool);
            Some(InputSource {
                id: source_id(source)?,
                is_ascii,
            })
        })
        .collect()
}

/// 지금 쓰는 입력 소스.
pub fn current_source(_mtm: MainThreadMarker) -> Option<String> {
    // SAFETY: 인자가 없고, 부른 쪽이 놓아야 하는 입력 소스나 NULL 을 돌려준다. 주 스레드인 것은 `_mtm` 이 보인다.
    let source = unsafe { Retained::from_raw(TISCopyCurrentKeyboardInputSource()) }?;
    source_id(&source)
}

/// `id` 의 입력 소스를 고른다. 목록에 없으면 거짓이다.
pub fn select_source(mtm: MainThreadMarker, id: &str) -> bool {
    selectable(mtm)
        .iter()
        .find(|source| source_id(source).as_deref() == Some(id))
        // SAFETY: 방금 목록에서 받은, 살아 있는 입력 소스다. 주 스레드인 것은 `mtm` 이 보인다.
        .is_some_and(|source| unsafe { TISSelectInputSource(source) } == OK)
}

/// 입력 소스가 바뀔 때마다 `callback` 을 주 스레드에서 부르게 한다. 우리가 바꾼 것도 알려 온다.
///
/// 한 번만 부른다. 알림은 앱이 끝날 때까지 듣고, 풀지 않는다.
pub fn observe_selected_source(_mtm: MainThreadMarker, callback: NotificationCallback) {
    // SAFETY: `callback` 은 고정된 함수다. 관찰자와 대상은 쓰지 않으므로 NULL 이어도 된다. 알림은 이 함수를 부른
    // 스레드의 실행 고리에서 오는데 그것이 주 스레드인 것은 `_mtm` 이 보인다.
    unsafe {
        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDistributedCenter(),
            ptr::null(),
            callback,
            kTISNotifySelectedKeyboardInputSourceChanged,
            ptr::null(),
            DELIVER_IMMEDIATELY,
        );
    }
}

// ---------------------------------------------------------------- 단축키 (주 스레드)

/// macOS 가 스스로 처리하는 단축키의 목록. 읽지 못하면 `None`.
pub fn system_shortcuts(_mtm: MainThreadMarker) -> Option<Vec<SystemShortcut>> {
    let mut list: *mut NSArray = ptr::null_mut();
    // SAFETY: 결과를 받을 자리 하나를 넘긴다. 성공하면 부른 쪽이 놓아야 하는 목록이 들어온다. 주 스레드에서만 불러야
    // 하는 함수이고 그것은 `_mtm` 이 보인다.
    let status = unsafe { CopySymbolicHotKeys(&mut list) };
    // SAFETY: 위 목록의 소유권을 받는다. 실패했으면 NULL 그대로라 `None` 이다.
    let list = unsafe { Retained::from_raw(list) }.filter(|_| status == OK)?;
    let shortcuts = list
        .to_vec()
        .into_iter()
        .filter_map(|entry| entry.downcast::<NSDictionary>().ok())
        .filter_map(|entry| {
            Some(SystemShortcut {
                key_code: number(&entry, SHORTCUT_CODE)?,
                modifiers: number(&entry, SHORTCUT_MODIFIERS)?,
                is_enabled: number(&entry, SHORTCUT_ENABLED)? != 0,
            })
        })
        .collect();
    Some(shortcuts)
}

/// 이 앱의 단축키가 눌리면 `handler` 를 주 스레드에서 부르게 한다. 한 번만 부르고, 풀지 않는다.
///
/// 이 프로세스가 등록하는 단축키는 [`HotKey`] 하나뿐이라 어느 것이 눌렸는지는 가리지 않는다.
pub fn install_hot_key_handler(
    _mtm: MainThreadMarker,
    handler: EventHandler,
) -> Result<(), Status> {
    let pressed = EventTypeSpec {
        class: EVENT_CLASS_KEYBOARD,
        kind: EVENT_HOT_KEY_PRESSED,
    };
    // SAFETY: `handler` 는 고정된 함수이고, 이벤트 종류의 목록은 부르는 동안만 읽힌다. 넘길 값과 돌려받을 자리는
    // 없어도 된다(NULL). 주 스레드인 것은 `_mtm` 이 보인다.
    checked(unsafe {
        InstallEventHandler(
            GetApplicationEventTarget(),
            handler,
            1,
            &pressed,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    })
}

/// 쥐고 있는 Control+Space. 쥔 동안 이 키는 앞에 있는 앱으로 가지 않고 [`install_hot_key_handler`] 의 함수로 온다.
/// 버리면 놓는다.
pub struct HotKey {
    registered: NonNull<c_void>,
    /// 놓는 것도 주 스레드에서 해야 한다. 이 표식이 있으면 다른 스레드로 넘길 수 없다.
    _mtm: MainThreadMarker,
}

impl HotKey {
    pub fn control_space(mtm: MainThreadMarker) -> Result<Self, Status> {
        let mut registered: *mut c_void = ptr::null_mut();
        // SAFETY: 결과를 받을 자리 하나를 넘긴다. 나머지는 값이다. 주 스레드인 것은 `mtm` 이 보인다.
        let status = unsafe {
            RegisterEventHotKey(
                KEY_SPACE,
                MOD_CONTROL,
                HOT_KEY_ID,
                GetApplicationEventTarget(),
                HOT_KEY_NO_OPTIONS,
                &mut registered,
            )
        };
        checked(status)?;
        let registered = NonNull::new(registered).ok_or(status)?;
        Ok(Self {
            registered,
            _mtm: mtm,
        })
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: 우리가 등록해 받은 것이고 여기서 한 번만 놓는다. `_mtm` 때문에 등록한 주 스레드에서 버려진다.
        let status = unsafe { UnregisterEventHotKey(self.registered.as_ptr()) };
        if let Err(status) = checked(status) {
            log::warn!("Control+Space 를 놓지 못함: {status}");
        }
    }
}

// HIToolbox 의 함수는 주 스레드에서만 부를 수 있어 여기서 시험하지 못한다(시험은 다른 스레드에서 돈다).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_assertions_of_this_mac_are_read_with_their_names_and_levels() {
        // 무엇이 쥐어져 있는지는 그때그때 다르다. 읽은 것이 사전의 형식에 맞는지만 본다.
        for assertion in power_assertions() {
            assert!(assertion.level >= 0, "{assertion:?}");
        }
    }

    #[test]
    fn asking_for_the_host_works_off_the_main_thread() {
        // 살피는 작업은 주 스레드에서 돌지 않는다. 답은 이 Mac 에 TailRemote 가 떠 있는지에 달렸다.
        assert_eq!(is_host_running(), is_host_running());
    }
}
