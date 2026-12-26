//! 기록의 기본 동작(창 이름, 보고 반영, 대표 상태)을 확인한다. 기록의 갈래마다의 규칙은 그 모듈의 테스트에 있다.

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

/// 장치의 창을 상한까지 열고, 연 창의 이름을 연 순서대로 돌려준다.
fn open_until_full(registry: &mut ViewerRegistry, origin: &str) -> Vec<String> {
    let mut opened = Vec::new();
    while registry.has_room(origin) {
        let label = registry.allocate_label(origin);
        assert!(
            registry.origin_of(&label).is_none(),
            "열려 있는 창의 이름을 다시 주면 안 된다: {label}"
        );
        registry.insert(&label, origin, None);
        opened.push(label);
    }
    opened
}

#[test]
fn closed_extra_window_gives_its_label_to_the_next_one() {
    // 호스트의 페이지는 창을 열고 스스로 닫기를 되풀이할 수 있다. 그때마다 새 이름을 주면
    // 이름마다 만드는 실행 중 권한이 끝없이 쌓인다(권한은 지울 방법이 없다).
    let mut registry = ViewerRegistry::default();
    let first = registry.allocate_label(A);
    registry.insert(&first, A, None);
    let mut handed_out = HashSet::new();
    for _ in 0..100 {
        let label = registry.allocate_label(A);
        registry.insert(&label, A, None);
        registry.remove(&label);
        handed_out.insert(label);
    }
    assert_eq!(handed_out.len(), 1, "{handed_out:?}");
    assert!(!handed_out.contains(&first));
}

#[test]
fn labels_of_a_device_never_outnumber_its_window_limit() {
    let mut registry = ViewerRegistry::default();
    let mut handed_out: HashSet<String> = HashSet::new();
    for round in 0..12 {
        // 꽉 찰 때까지 연다. 앞선 바퀴에서 닫힌 자리만 다시 채워진다.
        handed_out.extend(open_until_full(&mut registry, A));
        assert_eq!(registry.labels_for(A).len(), MAX_WINDOWS_PER_DEVICE);
        // 바퀴마다 다른 창들을 닫는다. 첫 창이 닫히는 바퀴도, 남는 바퀴도 있다.
        let closing: Vec<String> = registry
            .labels_for(A)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| (index + round) % 3 != 0)
            .map(|(_, label)| label)
            .collect();
        for label in &closing {
            registry.remove(label);
        }
    }
    assert_eq!(handed_out.len(), MAX_WINDOWS_PER_DEVICE, "{handed_out:?}");
}

#[test]
fn label_freed_in_the_middle_is_reused_before_a_new_one_is_made() {
    let mut registry = ViewerRegistry::default();
    let labels: Vec<String> = (0..4)
        .map(|_| {
            let label = registry.allocate_label(A);
            registry.insert(&label, A, None);
            label
        })
        .collect();
    registry.remove(&labels[2]);

    let reused = registry.allocate_label(A);
    assert_eq!(reused, labels[2]);
    registry.insert(&reused, A, None);
    let fresh = registry.allocate_label(A);
    assert!(
        !labels.contains(&fresh),
        "열려 있는 창의 이름과 달라야 한다"
    );

    // 첫 창이 닫히면 출처에서 정해지는 이름이 먼저 다시 쓰인다.
    registry.remove(&labels[0]);
    assert_eq!(registry.allocate_label(A), labels[0]);
}

#[test]
fn labels_of_different_devices_stay_apart() {
    let mut registry = ViewerRegistry::default();
    let of_a = open_until_full(&mut registry, A);
    let of_b = open_until_full(&mut registry, B);
    assert!(of_a.iter().all(|label| !of_b.contains(label)));
    assert_eq!(registry.labels_for(A).len(), MAX_WINDOWS_PER_DEVICE);
    assert_eq!(registry.labels_for(B).len(), MAX_WINDOWS_PER_DEVICE);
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
    assert_eq!(
        limit_title("DESK · TailRemote").as_deref(),
        Some("DESK · TailRemote")
    );
}

#[test]
fn title_from_the_host_page_loses_control_and_direction_characters() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);

    let state = registry
        .set_title("viewer-a", "DE\u{202E}SK\n\u{200B}· Tail\u{0}Remote")
        .expect("등록된 창");

    assert_eq!(state.title.as_deref(), Some("DESK · TailRemote"));
    assert_eq!(
        limit_title("\u{202E}DESK\t· TailRemote ").as_deref(),
        Some("DESK · TailRemote")
    );
    // 보이는 글자가 없는 제목은 빈 제목과 같다. 둘 다 쓸 제목이 없는 것이다.
    assert_eq!(limit_title("\u{200B}\u{202E}"), None);
    assert_eq!(limit_title(""), None);
}

#[test]
fn document_title_with_nothing_to_show_keeps_the_title_known_so_far() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, Some("책상".into()));
    registry
        .set_title("viewer-a", "DESK · TailRemote")
        .expect("등록된 창");

    // 페이지가 제목을 비우거나 보이지 않는 글자만 넣어도 창 제목이 빈칸이 되면 안 된다.
    for blank in ["", "   ", "\u{200B}\u{202E}"] {
        let state = registry.set_title("viewer-a", blank).expect("등록된 창");
        assert_eq!(
            state.title.as_deref(),
            Some("DESK · TailRemote"),
            "{blank:?}"
        );
    }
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
fn window_opened_in_fullscreen_is_corrected_only_when_the_system_refused() {
    // 설정에 따라 새 창을 전체 화면으로 열면 만들자마자 전체 화면으로 적어 둔다.
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);
    assert!(registry.set_fullscreen("viewer-a", true));

    // 전환이 끝난 뒤 실제 상태를 읽었더니 전체 화면이다. 바뀐 것이 없으니 페이지에 다시 알리지 않는다.
    assert!(registry.begin_fullscreen_check("viewer-a"));
    registry.end_fullscreen_check("viewer-a");
    assert!(!registry.set_fullscreen("viewer-a", true));
    assert_eq!(registry.fullscreen("viewer-a"), Some(true));

    // OS 가 전환을 받아 주지 않았으면 실제 상태로 고치고, 그때 한 번 알린다.
    registry.insert("viewer-b", B, None);
    registry.set_fullscreen("viewer-b", true);
    assert!(registry.set_fullscreen("viewer-b", false));
    assert!(!registry.set_fullscreen("viewer-b", false));
    assert_eq!(registry.fullscreen("viewer-b"), Some(false));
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

#[test]
fn failure_reasons_serialize_with_the_names_the_list_screen_reads() {
    // 첫 화면(`src/lib/types.ts` 의 `FailureReason`)이 이 이름 그대로 읽는다.
    let agreed = [
        (FailureReason::TailscaleOff, "tailscaleOff"),
        (FailureReason::NameNotFound, "nameNotFound"),
        (FailureReason::NoAnswer, "noAnswer"),
        (FailureReason::NotTailRemote, "notTailRemote"),
        (FailureReason::PageFailed, "pageFailed"),
    ];

    for (reason, name) in agreed {
        let json = serde_json::to_value(reason).expect("직렬화");

        assert_eq!(json, name, "{reason:?}");
    }
}

#[test]
fn state_without_a_reason_sends_null_like_its_other_empty_fields() {
    let state = ViewerState::new(A, ViewerPhase::Failed, None);

    let json = serde_json::to_value(&state).expect("직렬화");

    // 빠뜨리지 않고 `null` 로 싣는다. `title`, `codec` 같은 이웃 필드와 같은 방식이다.
    let fields = json.as_object().expect("객체");
    assert_eq!(fields.get("reason"), Some(&serde_json::Value::Null));
    assert_eq!(fields.get("codec"), Some(&serde_json::Value::Null));
}

#[test]
fn state_with_a_reason_carries_it_in_camel_case() {
    let state = ViewerState {
        reason: Some(FailureReason::TailscaleOff),
        ..ViewerState::new(A, ViewerPhase::Failed, Some("책상".into()))
    };

    let json = serde_json::to_value(&state).expect("직렬화");

    assert_eq!(json["phase"], "failed");
    assert_eq!(json["reason"], "tailscaleOff");
    assert_eq!(json["title"], "책상");
}

#[test]
fn window_whose_page_reports_failed_has_no_reason() {
    // 까닭은 창 없는 실패 기록에만 실린다. 아직 떠 있는 창이 `failed` 를 보고한 것과 그것으로 가른다.
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);

    let state = registry
        .apply_report("viewer-a", report(ViewerPhase::Failed))
        .expect("등록된 창")
        .state;

    assert_eq!(state.phase, ViewerPhase::Failed);
    assert_eq!(state.reason, None);
}

#[test]
fn first_report_of_an_open_is_told_apart_from_the_ones_that_follow() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);

    // 단계는 묻지 않는다. 호스트가 자기 안내를 `failed` 로 띄운 페이지도 호스트의 문서다.
    let first = registry.apply_report("viewer-a", report(ViewerPhase::Failed));
    let second = registry.apply_report("viewer-a", report(ViewerPhase::Connecting));

    assert!(first.expect("등록된 창").first_report);
    assert!(!second.expect("등록된 창").first_report);
}

#[test]
fn each_window_and_each_new_open_has_a_first_report_of_its_own() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);
    registry.apply_report("viewer-a", report(ViewerPhase::Connected));

    // 같은 장치의 다른 창.
    registry.insert("viewer-a-1", A, None);
    let other_window = registry.apply_report("viewer-a-1", report(ViewerPhase::Connecting));
    assert!(other_window.expect("등록된 창").first_report);

    // 모바일은 `main` 하나를 지웠다가 다시 넣는다. 새 열기의 첫 보고는 다시 첫 보고다.
    registry.insert("main", B, None);
    registry.apply_report("main", report(ViewerPhase::Connected));
    registry.remove("main");
    registry.insert("main", B, None);
    let reopened = registry.apply_report("main", report(ViewerPhase::Connecting));
    assert!(reopened.expect("등록된 창").first_report);
}

#[test]
fn early_report_is_a_first_report_and_so_is_the_first_one_from_the_parsed_document() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);

    // shim 은 호스트의 문서가 시작될 때 자리를 잡으며 이른 보고를 한 번 보내고, 문서를 다 읽은 뒤부터 평소의 보고를 보낸다.
    let early = registry.apply_early_report("viewer-a", report(ViewerPhase::Connecting));
    let parsed = registry.apply_report("viewer-a", report(ViewerPhase::Connecting));
    let later = registry.apply_report("viewer-a", report(ViewerPhase::Connected));

    assert!(early.expect("등록된 창").first_report);
    // 이른 보고는 문서가 시작됐다는 것까지만 알린다. 다 읽은 문서의 첫 보고에 할 일이 따로 있어서
    // (모바일은 그때 가림 화면을 내린다) 그 보고도 처음 온 것으로 알린다.
    assert!(parsed.expect("등록된 창").first_report);
    assert!(!later.expect("등록된 창").first_report);
}

#[test]
fn early_report_of_a_later_document_is_not_a_first_report() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, None);
    registry.apply_report("viewer-a", report(ViewerPhase::Connected));

    // 보던 창의 페이지가 다시 불려 왔다(새로 고침, 인증 뒤 이동). 새 문서도 시작하면서 이른 보고를 보낸다.
    let reloaded = registry.apply_early_report("viewer-a", report(ViewerPhase::Connecting));
    let parsed_again = registry.apply_report("viewer-a", report(ViewerPhase::Connecting));

    assert!(!reloaded.expect("등록된 창").first_report);
    assert!(!parsed_again.expect("등록된 창").first_report);

    // 문서를 다 읽기 전에 다시 불려 와 이른 보고만 두 번 온 창도 같다. 두 번째는 처음이 아니다.
    registry.insert("viewer-b", B, None);
    let first = registry.apply_early_report("viewer-b", report(ViewerPhase::Connecting));
    let second = registry.apply_early_report("viewer-b", report(ViewerPhase::Connecting));
    assert!(first.expect("등록된 창").first_report);
    assert!(!second.expect("등록된 창").first_report);
}

#[test]
fn early_report_changes_the_state_of_the_window_like_any_other_report() {
    let mut registry = ViewerRegistry::default();
    registry.insert("viewer-a", A, Some("책상".into()));

    let outcome = registry
        .apply_early_report("viewer-a", report(ViewerPhase::Connecting))
        .expect("등록된 창");

    // 데스크톱은 이 보고에 창을 보인다. 그 장치의 줄도 그때부터 창이 알린 단계를 보인다.
    assert_eq!(outcome.state.phase, ViewerPhase::Connecting);
    assert_eq!(outcome.state.title.as_deref(), Some("책상"));
    assert!(!outcome.became_connected);
    assert!(
        registry
            .apply_early_report("viewer-x", report(ViewerPhase::Connecting))
            .is_none(),
        "모르는 창의 보고는 받지 않는다"
    );
}

#[test]
fn hidden_window_is_shown_once_by_its_first_report_whether_that_one_is_early_or_not() {
    for starts_early in [true, false] {
        let mut registry = ViewerRegistry::default();
        registry.insert_watched("viewer-a", A, None);
        let connecting = report(ViewerPhase::Connecting);
        let first = if starts_early {
            registry.apply_early_report("viewer-a", connecting)
        } else {
            registry.apply_report("viewer-a", connecting)
        };

        // 셸은 처음 온 보고마다 그 창을 보이려 한다(`viewer::first_report`).
        assert!(first.expect("등록된 창").first_report, "{starts_early}");
        assert_eq!(
            registry.reveal("viewer-a"),
            Some(ViewerPhase::Connecting),
            "이른 보고인가: {starts_early}"
        );

        // 이른 보고 뒤에 온 첫 보고도 처음 온 것으로 알리지만, 이미 보인 창을 다시 앞으로 가져오지 않는다.
        let next = registry.apply_report("viewer-a", report(ViewerPhase::Connected));
        assert_eq!(next.expect("등록된 창").first_report, starts_early);
        assert_eq!(registry.reveal("viewer-a"), None, "{starts_early}");
    }
}

#[test]
fn only_the_shim_marker_counts_as_an_alive_answer() {
    assert!(is_alive_answer("1"));
    assert!(is_alive_answer(" 1\n"));
    // shim 이 없는 문서(오류 화면 등), 값 없는 답, 엔진이 실패를 알리며 준 빈 글.
    for dead in ["0", "", "null", "true", "\"1\"", "11"] {
        assert!(!is_alive_answer(dead), "{dead:?}");
    }
}

#[test]
fn only_a_plain_zero_says_the_document_has_no_shim() {
    assert!(is_shimless_answer("0"));
    assert!(is_shimless_answer(" 0\n"));
    // 답이 없는 것(빈 글, 값 없는 답)은 「shim 이 없다」가 아니다. 아직 문서가 없거나 엔진이 답하지 못한 것이다.
    for other in ["", "null", "1", "false", "\"0\"", "00", "0.0"] {
        assert!(!is_shimless_answer(other), "{other:?}");
    }
}
