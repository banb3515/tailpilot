//! `android_widget` 의 테스트: Kotlin 이 넘긴 인자 읽기, 시간 한도, 돌려주는 JSON 의 모양, 앱이 보내는 목록.

use std::future::pending;
use std::path::Path;

use serde_json::json;
use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, DiscoveryReport, ProviderState};
use tailpilot_core::store::SavedHost;

use super::*;
use crate::quick_connect::QUICK_ENTRY_LIMIT;
use crate::test_support::{device, report};

/// Kotlin 이 넘기는 앱 데이터 폴더. 이 테스트는 Windows 에서도 돌고, 거기서는 드라이브 문자가 있어야 절대 경로다.
const DATA_DIR: &str = if cfg!(windows) {
    r"C:\data\user\0\app.tailpilot"
} else {
    "/data/user/0/app.tailpilot"
};
const DESK: &str = "https://desk.tail1234.ts.net:7443";
const LAPTOP: &str = "https://laptop.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";
const LIMIT_MS: i64 = 20_000;
const CHECKED_AT: u64 = 1_800_000_000_000;

const THIS_MODULE: &str = include_str!("../android_widget.rs");
/// Kotlin 쪽 약속. 이름이나 수가 어긋나면 위젯이 빈 채로 남거나 기기에서만 드러나는 오류가 된다.
const KOTLIN_NATIVE: &str =
    include_str!("../../gen/android/app/src/main/java/app/tailpilot/WidgetNative.kt");
const KOTLIN_ENTRIES: &str =
    include_str!("../../gen/android/app/src/main/java/app/tailpilot/WidgetEntries.kt");
/// 네이티브 함수의 답을 읽는 쪽(`WidgetReplies`).
const KOTLIN_STORE: &str =
    include_str!("../../gen/android/app/src/main/java/app/tailpilot/WidgetStore.kt");
/// 앱이 보내는 목록을 받는 쪽(`setWidgetEntries`).
const KOTLIN_PLUGIN: &str =
    include_str!("../../gen/android/app/src/main/java/app/tailpilot/TailscalePlugin.kt");

fn named(origin: &str, name: &str, status: DeviceStatus) -> Device {
    Device {
        name: name.to_string(),
        status,
        ..device(origin, vec![DeviceSource::Saved])
    }
}

fn finished(devices: Vec<Device>) -> DiscoveryReport {
    DiscoveryReport {
        started_at: CHECKED_AT,
        ..report(devices, ProviderState::Unsupported, true)
    }
}

fn saved(origin: &str, last_connected_at: Option<u64>) -> SavedHost {
    SavedHost {
        origin: origin.to_string(),
        alias: None,
        last_name: None,
        os: None,
        device_type: None,
        added_manually: true,
        last_connected_at,
    }
}

fn entry(id: &str, label: &str) -> QuickEntry {
    QuickEntry {
        id: id.to_string(),
        label: label.to_string(),
        os: None,
    }
}

#[test]
fn request_reads_the_hosts_file_of_the_app_data_folder() {
    let request = check_request(DATA_DIR, LIMIT_MS).expect("요청");

    // 앱이 쓰는 것과 같은 파일이어야 같은 장치를 본다(`lib.rs` 의 `setup`).
    assert_eq!(
        request.hosts_file,
        Path::new(DATA_DIR).join(crate::HOSTS_FILE)
    );
    assert_eq!(request.budget, Duration::from_millis(20_000));
}

#[test]
fn request_without_a_usable_folder_is_refused() {
    for folder in ["", "   ", "files", "./app.tailpilot", "../data"] {
        assert_eq!(
            check_request(folder, LIMIT_MS).err(),
            Some(Failure::Arguments),
            "{folder:?}"
        );
    }
}

#[test]
fn request_keeps_the_time_limit_inside_the_allowed_range() {
    // 한도가 없거나 뒤집힌 요청은 받지 않는다. 끝나지 않는 확인이 리시버를 붙잡아 두면 시스템이 앱을 죽인다.
    for limit in [0, -1, i64::MIN] {
        assert_eq!(
            check_request(DATA_DIR, limit).err(),
            Some(Failure::Arguments)
        );
    }
    let longest = check_request(DATA_DIR, i64::MAX).expect("요청");
    assert_eq!(longest.budget, MAX_BUDGET);
    let shortest = check_request(DATA_DIR, 1).expect("요청");
    assert_eq!(shortest.budget, MIN_BUDGET);
    assert!(MAX_BUDGET < Duration::from_secs(60));
}

#[tokio::test]
async fn discovery_that_finishes_in_time_is_used() {
    let done = finished(vec![named(DESK, "Desk", DeviceStatus::Online)]);

    let got = within_budget(Duration::from_secs(5), async { done.clone() }).await;

    assert_eq!(got, Some(done));
}

#[tokio::test]
async fn discovery_that_outlasts_the_limit_is_given_up() {
    let got = within_budget(Duration::from_millis(20), pending::<DiscoveryReport>()).await;

    assert_eq!(got, None);
}

#[test]
fn checked_list_holds_the_connectable_devices_with_the_time_of_the_check() {
    let shown = finished(vec![
        named(LAPTOP, "Laptop", DeviceStatus::Offline),
        named(DESK, "Desk", DeviceStatus::Online),
        named(LAN, "Living room", DeviceStatus::NeedsPairing),
    ]);

    let outcome = checked(&[saved(DESK, None), saved(LAN, None)], Some(shown));

    assert_eq!(
        outcome,
        Outcome::Checked {
            checked_at: CHECKED_AT,
            entries: vec![entry(DESK, "Desk")],
        }
    );
}

#[test]
fn checked_list_treats_a_lan_host_connected_before_like_the_launcher_does() {
    // 쿠키가 남아 있을 LAN 모드 호스트는 목록 화면에서도 「연결 가능」이다(`hosts::present`).
    let shown = finished(vec![named(LAN, "Living room", DeviceStatus::NeedsPairing)]);

    let outcome = checked(&[saved(LAN, Some(1_800_000_000))], Some(shown));

    assert_eq!(
        outcome,
        Outcome::Checked {
            checked_at: CHECKED_AT,
            entries: vec![entry(LAN, "Living room")],
        }
    );
}

#[test]
fn checked_list_never_holds_more_devices_than_the_quick_connect_list() {
    let many: Vec<Device> = (0..QUICK_ENTRY_LIMIT + 5)
        .map(|n| {
            let origin = format!("https://pc{n:02}.tail1234.ts.net:7443");
            named(&origin, &format!("PC {n:02}"), DeviceStatus::Online)
        })
        .collect();

    let Outcome::Checked { entries, .. } = checked(&[], Some(finished(many))) else {
        panic!("확인된 목록이어야 한다");
    };

    assert_eq!(entries.len(), QUICK_ENTRY_LIMIT);
    assert_eq!(entries[0].label, "PC 00");
}

#[test]
fn discovery_given_up_is_reported_as_timed_out_not_as_an_empty_list() {
    // 빈 목록으로 알리면 위젯이 「연결할 수 있는 장치가 없습니다」를 확인된 사실처럼 보인다.
    assert_eq!(checked(&[saved(DESK, None)], None), Outcome::TimedOut);
}

#[test]
fn reply_for_a_checked_list_has_the_agreed_shape_and_nothing_else() {
    let outcome = Outcome::Checked {
        checked_at: CHECKED_AT,
        entries: vec![entry(DESK, "책상 Mac"), entry(LAPTOP, "Laptop")],
    };

    let reply: serde_json::Value = serde_json::from_str(&outcome_json(&outcome)).expect("JSON");

    assert_eq!(
        reply,
        json!({
            "status": "ok",
            "checkedAt": CHECKED_AT,
            "entries": [
                { "id": DESK, "label": "책상 Mac", "os": null },
                { "id": LAPTOP, "label": "Laptop", "os": null },
            ],
        })
    );
}

#[test]
fn reply_for_an_empty_checked_list_still_says_it_was_checked() {
    let outcome = Outcome::Checked {
        checked_at: CHECKED_AT,
        entries: Vec::new(),
    };

    let reply: serde_json::Value = serde_json::from_str(&outcome_json(&outcome)).expect("JSON");

    assert_eq!(
        reply,
        json!({ "status": "ok", "checkedAt": CHECKED_AT, "entries": [] })
    );
}

#[test]
fn reply_for_a_check_that_did_not_finish_carries_no_list() {
    let timed_out: serde_json::Value =
        serde_json::from_str(&outcome_json(&Outcome::TimedOut)).expect("JSON");
    assert_eq!(timed_out, json!({ "status": "timedOut" }));

    for (failure, reason) in [
        (Failure::Arguments, "arguments"),
        (Failure::Store, "store"),
        (Failure::Client, "client"),
        (Failure::Runtime, "runtime"),
        (Failure::Panic, "panic"),
    ] {
        let failed: serde_json::Value =
            serde_json::from_str(&outcome_json(&Outcome::Failed(failure))).expect("JSON");
        // 까닭은 종류만 알린다. 경로나 주소가 든 오류 문구는 싣지 않는다.
        assert_eq!(failed, json!({ "status": "failed", "reason": reason }));
    }
}

#[test]
fn panic_inside_the_check_becomes_a_failure_instead_of_crossing_into_java() {
    // 패닉 훅을 거치지 않고 바로 되감는다. 테스트 출력에 패닉 문구가 남지 않는다.
    let outcome = contained(|| std::panic::resume_unwind(Box::new("check")));

    assert_eq!(outcome, Outcome::Failed(Failure::Panic));
}

#[test]
fn check_that_does_not_panic_keeps_its_own_outcome() {
    let done = Outcome::Checked {
        checked_at: CHECKED_AT,
        entries: vec![entry(DESK, "Desk")],
    };

    assert_eq!(contained(|| done.clone()), done);
    assert_eq!(contained(|| Outcome::TimedOut), Outcome::TimedOut);
}

#[test]
fn checked_list_carries_the_os_of_each_device_to_the_widget() {
    let mac = Device {
        os: Some("macos".to_string()),
        ..named(DESK, "Desk", DeviceStatus::Online)
    };

    let outcome = checked(&[], Some(finished(vec![mac])));

    let reply: serde_json::Value = serde_json::from_str(&outcome_json(&outcome)).expect("JSON");
    assert_eq!(
        reply["entries"],
        json!([{ "id": DESK, "label": "Desk", "os": "macos" }])
    );
}

#[test]
fn plugin_gets_the_list_with_the_time_it_was_checked() {
    let entries = [entry(DESK, "책상 Mac"), entry(LAPTOP, "Laptop")];

    assert_eq!(
        widget_payload(&entries, CHECKED_AT),
        json!({
            "checkedAt": CHECKED_AT,
            "entries": [
                { "id": DESK, "label": "책상 Mac", "os": null },
                { "id": LAPTOP, "label": "Laptop", "os": null },
            ],
        })
    );
    // 빈 목록도 보낸다. 받는 쪽이 「연결할 수 있는 장치가 없습니다」를 보인다.
    assert_eq!(
        widget_payload(&[], CHECKED_AT),
        json!({ "checkedAt": CHECKED_AT, "entries": [] })
    );
}

#[test]
fn list_is_sent_again_when_it_changed_or_its_time_is_a_minute_old() {
    let desk = vec![entry(DESK, "Desk")];
    let sent = Sent {
        entries: desk.clone(),
        checked_at: CHECKED_AT,
    };

    assert!(needs_send(None, &desk, CHECKED_AT));
    // 탐색은 10초마다 끝난다. 달라진 것이 없으면 위젯을 다시 그리게 하지 않는다.
    assert!(!needs_send(Some(&sent), &desk, CHECKED_AT + 10_000));
    assert!(!needs_send(
        Some(&sent),
        &desk,
        CHECKED_AT + RESEND_AFTER_MS - 1
    ));
    // 위젯은 적어 둔 시각으로 목록이 낡았는지 가린다. 앱이 계속 확인하고 있는 목록의 시각이 낡지 않게
    // 1분마다는 다시 보낸다.
    assert!(needs_send(Some(&sent), &desk, CHECKED_AT + RESEND_AFTER_MS));
    assert!(needs_send(Some(&sent), &[], CHECKED_AT + 10_000));
    assert!(needs_send(
        Some(&sent),
        &[entry(DESK, "책상")],
        CHECKED_AT + 10_000
    ));
    // 시계가 뒤로 갔으면 낡았는지 알 수 없다. 다시 보내 맞춘다.
    assert!(needs_send(Some(&sent), &desk, CHECKED_AT - 1));
}

#[test]
fn kotlin_side_declares_the_function_this_library_exports() {
    // JNI 는 이름으로 잇는다: `Java_<패키지>_<클래스>_<메서드>`. 이 함수는 Android 로 빌드할 때만 들어가므로
    // 데스크톱의 테스트에서는 소스의 글자로 확인한다.
    assert!(THIS_MODULE.contains("extern \"system\" fn Java_app_tailpilot_WidgetNative_refresh<"));
    assert!(KOTLIN_NATIVE.contains("package app.tailpilot\n"));
    assert!(KOTLIN_NATIVE.contains("internal object WidgetNative {"));
    assert!(
        KOTLIN_NATIVE.contains("external fun refresh(dataDir: String, limitMillis: Long): String?")
    );
    assert!(KOTLIN_NATIVE.contains("System.loadLibrary(\"tailpilot_lib\")"));
}

#[test]
fn kotlin_side_keeps_as_many_rows_as_the_quick_connect_list_has() {
    let declared = format!("const val MAX_ROWS = {QUICK_ENTRY_LIMIT}\n");
    assert!(KOTLIN_ENTRIES.contains(&declared), "{declared}");
}

/// `text` 가 `value` 라는 글자를 값으로 하는 상수를 적어 두었는가(`const val KEY_… = "value"`).
fn declares(text: &str, value: &str) -> bool {
    text.lines().any(|line| {
        line.contains("const val ") && line.trim_end().ends_with(&format!("= \"{value}\""))
    })
}

/// JSON 객체의 칸 이름들.
fn keys(value: &serde_json::Value) -> Vec<String> {
    value.as_object().expect("객체").keys().cloned().collect()
}

#[test]
fn kotlin_side_reads_the_reply_by_the_names_this_library_writes() {
    // 답은 글(JSON)로 건너간다. 한쪽에서만 이름을 바꾸면 컴파일은 되고, 위젯은 앱 없이는 늘 「확인하지 못함」이 된다.
    let checked = Outcome::Checked {
        checked_at: CHECKED_AT,
        entries: vec![entry(DESK, "Desk")],
    };
    let failed = Outcome::Failed(Failure::Store);
    let mut names = Vec::new();
    for outcome in [&checked, &Outcome::TimedOut, &failed] {
        let reply: serde_json::Value = serde_json::from_str(&outcome_json(outcome)).expect("JSON");
        names.extend(keys(&reply));
        names.push(reply["status"].as_str().expect("status").to_string());
    }
    let reply: serde_json::Value = serde_json::from_str(&outcome_json(&checked)).expect("JSON");
    names.extend(keys(&reply["entries"][0]));
    // `failed` 는 Kotlin 쪽이 따로 이름 붙이지 않는다. `ok` 도 `timedOut` 도 아닌 것은 모두 실패로 읽는다.
    names.retain(|name| name != "failed");

    // 같은 파일의 저장소(`WidgetStore`)도 비슷한 이름을 쓴다. 답을 읽는 쪽만 본다.
    let reader = KOTLIN_STORE
        .split("internal object WidgetReplies {")
        .nth(1)
        .expect("WidgetReplies");
    for name in names {
        assert!(declares(reader, &name), "{name}");
    }
}

#[test]
fn kotlin_plugin_reads_the_list_by_the_names_the_shell_sends() {
    let payload = widget_payload(&[entry(DESK, "Desk")], CHECKED_AT);
    let mut names = keys(&payload);
    names.extend(keys(&payload["entries"][0]));

    for name in names {
        assert!(declares(KOTLIN_PLUGIN, &name), "{name}");
    }
}
