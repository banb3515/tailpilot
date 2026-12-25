use tailpilot_core::model::{Device, DeviceSource, DeviceStatus, ProviderState};

use super::*;
use crate::test_support::{device, report};

const DESK: &str = "https://desk.tail1234.ts.net:7443";
const LAPTOP: &str = "https://laptop.tail1234.ts.net:7443";
const STUDIO: &str = "https://studio.tail1234.ts.net:7443";
const LAN: &str = "http://192.168.0.10:7444";

fn named(origin: &str, name: &str, sources: Vec<DeviceSource>) -> Device {
    Device {
        name: name.to_string(),
        ..device(origin, sources)
    }
}

fn with_status(device: Device, status: DeviceStatus) -> Device {
    Device { status, ..device }
}

fn finished(devices: Vec<Device>) -> tailpilot_core::model::DiscoveryReport {
    report(devices, ProviderState::Ok, true)
}

fn ids(entries: &[QuickEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.id.as_str()).collect()
}

#[test]
fn entries_are_the_devices_the_launcher_lists_as_connectable() {
    let tailscale = || vec![DeviceSource::Tailscale];
    let shown = finished(vec![
        named(DESK, "Desk", tailscale()),
        with_status(named(LAPTOP, "Laptop", tailscale()), DeviceStatus::Offline),
        with_status(named(STUDIO, "Studio", tailscale()), DeviceStatus::Probing),
    ]);

    let entries = quick_entries(&shown, QUICK_ENTRY_LIMIT);

    assert_eq!(
        entries,
        vec![QuickEntry {
            id: DESK.to_string(),
            label: "Desk".to_string(),
        }]
    );
}

#[test]
fn entries_follow_the_order_of_the_list_whatever_order_the_report_is_in() {
    let tailscale = || vec![DeviceSource::Tailscale];
    let shown = finished(vec![
        named(STUDIO, "studio", tailscale()),
        named(DESK, "Desk", tailscale()),
        named(LAPTOP, "laptop", tailscale()),
    ]);

    let entries = quick_entries(&shown, QUICK_ENTRY_LIMIT);

    assert_eq!(ids(&entries), vec![DESK, LAPTOP, STUDIO]);
}

#[test]
fn device_that_asks_for_a_pairing_code_is_left_out() {
    let lan = with_status(
        named(LAN, "Den", vec![DeviceSource::Saved]),
        DeviceStatus::NeedsPairing,
    );
    let shown = finished(vec![
        lan,
        named(DESK, "Desk", vec![DeviceSource::Tailscale]),
    ]);

    assert_eq!(ids(&quick_entries(&shown, QUICK_ENTRY_LIMIT)), vec![DESK]);
}

#[test]
fn device_found_only_by_the_same_network_search_is_left_out_until_it_is_saved() {
    // 저장된 적 없이 같은 네트워크 검색으로만 보이는 장치는 첫 화면이 주소를 보여 주고 확인을 받는다(13절).
    let unknown = named(LAN, "Den", vec![DeviceSource::Mdns]);
    assert!(quick_entries(&finished(vec![unknown.clone()]), QUICK_ENTRY_LIMIT).is_empty());

    let saved = Device {
        saved: true,
        sources: vec![DeviceSource::Mdns, DeviceSource::Saved],
        ..unknown.clone()
    };
    assert_eq!(
        ids(&quick_entries(&finished(vec![saved]), QUICK_ENTRY_LIMIT)),
        vec![LAN]
    );

    // 첫 화면의 규칙(`needsLanConfirmation`)과 같게 저장 표시만 보고도 확인이 끝난 것으로 본다.
    // 알게 된 경로에 `saved` 가 아직 실리지 않은 보고서라도 그렇다.
    let marked_saved = Device {
        saved: true,
        ..unknown.clone()
    };
    assert_eq!(admit(Some(&marked_saved), false), Ok(()));
    assert_eq!(
        ids(&quick_entries(
            &finished(vec![marked_saved]),
            QUICK_ENTRY_LIMIT
        )),
        vec![LAN]
    );

    // Tailscale 로도 보이는 장치는 누군가 스스로 알린 것만이 아니다.
    let also_tailscale = Device {
        sources: vec![DeviceSource::Tailscale, DeviceSource::Mdns],
        ..unknown
    };
    assert_eq!(
        ids(&quick_entries(
            &finished(vec![also_tailscale]),
            QUICK_ENTRY_LIMIT
        )),
        vec![LAN]
    );
}

#[test]
fn limit_keeps_the_first_entries_of_the_list() {
    let tailscale = || vec![DeviceSource::Tailscale];
    let shown = finished(vec![
        named(STUDIO, "Studio", tailscale()),
        named(LAPTOP, "Laptop", tailscale()),
        named(DESK, "Desk", tailscale()),
    ]);

    assert_eq!(ids(&quick_entries(&shown, 2)), vec![DESK, LAPTOP]);
    assert!(quick_entries(&shown, 0).is_empty());
}

#[test]
fn long_name_is_cut_with_an_ellipsis() {
    let long = "가".repeat(QUICK_LABEL_MAX_CHARS + 20);
    let shown = finished(vec![named(DESK, &long, vec![DeviceSource::Tailscale])]);

    let label = quick_entries(&shown, QUICK_ENTRY_LIMIT).remove(0).label;

    assert_eq!(label.chars().count(), QUICK_LABEL_MAX_CHARS);
    assert!(label.ends_with('…'), "{label}");
    assert!(label.starts_with("가가"), "{label}");
}

#[test]
fn name_that_fits_is_shown_whole() {
    let exact = "a".repeat(QUICK_LABEL_MAX_CHARS);
    let shown = finished(vec![named(DESK, &exact, vec![DeviceSource::Tailscale])]);

    assert_eq!(
        quick_entries(&shown, QUICK_ENTRY_LIMIT).remove(0).label,
        exact
    );
}

#[test]
fn label_drops_control_and_direction_characters() {
    // 줄바꿈과 방향을 바꾸는 문자가 메뉴의 줄을 흐트러뜨리지 못하게 한다.
    let shown = finished(vec![named(
        DESK,
        "Desk\n\u{202E}Top",
        vec![DeviceSource::Tailscale],
    )]);

    assert_eq!(
        quick_entries(&shown, QUICK_ENTRY_LIMIT).remove(0).label,
        "Desk Top"
    );
}

#[test]
fn name_without_visible_characters_falls_back_to_the_address() {
    let shown = finished(vec![named(
        DESK,
        "\u{200B}\u{200B}",
        vec![DeviceSource::Tailscale],
    )]);

    assert_eq!(
        quick_entries(&shown, QUICK_ENTRY_LIMIT).remove(0).label,
        "desk.tail1234.ts.net"
    );
}

#[test]
fn address_shown_in_place_of_a_name_is_cut_like_a_name() {
    // 이름에 보이는 글자가 없어 주소를 대신 보일 때도 메뉴 한 줄의 길이를 넘기지 않는다.
    let long_host = format!("https://{}.tail1234.ts.net:7443", "a".repeat(60));
    let shown = finished(vec![named(
        &long_host,
        "\u{200B}",
        vec![DeviceSource::Tailscale],
    )]);

    let label = quick_entries(&shown, QUICK_ENTRY_LIMIT).remove(0).label;

    assert_eq!(label.chars().count(), QUICK_LABEL_MAX_CHARS);
    assert!(label.ends_with('…'), "{label}");
    assert!(label.starts_with("aaaa"), "{label}");
}

#[test]
fn outside_id_with_a_replacement_character_is_refused() {
    // 유니코드가 아닌 실행 인자는 대체 문자(U+FFFD)가 든 글로 온다(`launch_args::connect_request_os`).
    for id in ["d\u{FFFD}k", "https://de\u{FFFD}k.tail1234.ts.net:7443"] {
        assert_eq!(outside_origin(id), Err(Refusal::Malformed), "{id}");
    }
}

#[test]
fn outside_id_is_read_with_the_parser_of_the_launcher() {
    assert_eq!(outside_origin(DESK).as_deref(), Ok(DESK));
    // 같은 장치를 가리키는 다른 표기는 첫 화면의 id 로 맞춘다.
    assert_eq!(
        outside_origin("HTTPS://Desk.Tail1234.ts.net:7443/").as_deref(),
        Ok(DESK)
    );
}

#[test]
fn outside_id_with_a_token_or_anything_but_an_origin_is_refused() {
    let refused = [
        "http://192.168.0.10:7444/t/ABC123",
        "http://192.168.0.10:7444/?token=ABC123",
        "http://192.168.0.10:7444/display/1",
        "desk.tail1234.ts.net",
        "file:///etc/hosts",
        "--connect",
        "",
    ];
    for id in refused {
        assert_eq!(outside_origin(id), Err(Refusal::Malformed), "{id}");
    }
}

#[test]
fn device_in_the_list_or_in_the_saved_hosts_is_admitted() {
    let listed = named(DESK, "Desk", vec![DeviceSource::Tailscale]);
    assert_eq!(admit(Some(&listed), false), Ok(()));
    // 앱을 막 켜서 탐색 결과가 아직 없어도 저장된 장치는 연다.
    assert_eq!(admit(None, true), Ok(()));
    // 꺼져 있는 장치도 첫 화면의 「연결」과 같이 연다(창이 실패를 보여 준다).
    let offline = with_status(listed, DeviceStatus::Offline);
    assert_eq!(admit(Some(&offline), false), Ok(()));
}

#[test]
fn device_nobody_knows_is_refused() {
    assert_eq!(admit(None, false), Err(Refusal::Unknown));
}

#[test]
fn device_that_needs_the_first_time_confirmation_is_refused() {
    let unknown = named(LAN, "Den", vec![DeviceSource::Mdns]);
    assert_eq!(
        admit(Some(&unknown), false),
        Err(Refusal::NeedsConfirmation)
    );
    // 방금 연결돼 저장됐는데 보고서에는 아직 반영되지 않은 장치는 이미 확인을 받은 것이다.
    assert_eq!(admit(Some(&unknown), true), Ok(()));
}

#[test]
fn refusals_reach_the_caller_as_not_found_without_the_address() {
    for refusal in [
        Refusal::Malformed,
        Refusal::Unknown,
        Refusal::NeedsConfirmation,
    ] {
        let error = CommandError::from(refusal);
        assert_eq!(error.code, ErrorCode::NotFound);
        assert!(!error.message.contains("192.168"), "{}", error.message);
    }
    // 처음 보는 장치는 까닭을 따로 알려 준다.
    assert_ne!(
        CommandError::from(Refusal::NeedsConfirmation).message,
        CommandError::from(Refusal::Unknown).message
    );
}
