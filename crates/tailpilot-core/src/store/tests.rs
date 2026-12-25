//! `store.rs` 의 테스트.

use std::ffi::OsString;

use super::*;

const TAILNET_ORIGIN: &str = "https://desk.tail1234.ts.net:7443";
const DIRECT_ORIGIN: &str = "http://192.168.0.10:7444";

fn host(origin: &str) -> SavedHost {
    SavedHost {
        origin: origin.to_string(),
        alias: None,
        last_name: None,
        os: None,
        device_type: None,
        added_manually: false,
        last_connected_at: None,
    }
}

fn full_host() -> SavedHost {
    SavedHost {
        origin: TAILNET_ORIGIN.to_string(),
        alias: Some("작업실".to_string()),
        last_name: Some("Desk".to_string()),
        os: Some("macos".to_string()),
        device_type: Some("desktop".to_string()),
        added_manually: true,
        last_connected_at: Some(1_800_000_000),
    }
}

fn store_path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("hosts.json")
}

#[test]
fn missing_file_loads_as_an_empty_list_without_creating_it() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let store = Store::load(store_path(&dir)).expect("불러오기");
    assert!(store.hosts().is_empty());
    assert!(!store_path(&dir).exists());
}

#[test]
fn hosts_survive_a_round_trip() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(full_host()).expect("저장");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    let reloaded = Store::load(store_path(&dir)).expect("다시 불러오기");
    assert_eq!(reloaded.hosts(), &[full_host(), host(DIRECT_ORIGIN)]);
}

#[test]
fn file_has_a_version_and_camel_case_fields_and_no_token() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(full_host()).expect("저장");

    let text = fs::read_to_string(store_path(&dir)).expect("파일 읽기");
    let json: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(
        json,
        serde_json::json!({
            "version": 1,
            "hosts": [{
                "origin": TAILNET_ORIGIN,
                "alias": "작업실",
                "lastName": "Desk",
                "os": "macos",
                "deviceType": "desktop",
                "addedManually": true,
                "lastConnectedAt": 1_800_000_000_u64
            }]
        })
    );
    assert!(!text.to_lowercase().contains("token"));
}

#[test]
fn upsert_replaces_the_entry_with_the_same_origin() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");
    store.upsert(full_host()).expect("저장");
    let replacement = SavedHost {
        origin: "HTTPS://Desk.Tail1234.ts.net:7443/".to_string(),
        alias: Some("  ".to_string()),
        ..full_host()
    };
    store.upsert(replacement).expect("저장");

    assert_eq!(store.hosts().len(), 2);
    assert_eq!(store.hosts()[1].origin, TAILNET_ORIGIN);
    assert_eq!(store.hosts()[1].alias, None);
}

#[test]
fn upsert_rejects_an_invalid_origin_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    let result = store.upsert(host("desk.tail1234.ts.net"));
    assert!(matches!(result, Err(StoreError::InvalidOrigin(_))));
    assert!(store.hosts().is_empty());
    assert!(!store_path(&dir).exists());
}

#[test]
fn get_ignores_case_and_trailing_slash() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(full_host()).expect("저장");
    assert!(store.get(TAILNET_ORIGIN).is_some());
    assert!(store.get("https://DESK.tail1234.ts.net:7443/").is_some());
    assert!(store.get(DIRECT_ORIGIN).is_none());
    assert!(store.get("not an origin").is_none());
}

#[test]
fn write_leaves_no_temporary_file_and_creates_missing_folders() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = dir.path().join("nested").join("deeper").join("hosts.json");
    let mut store = Store::load(path.clone()).expect("불러오기");
    store.upsert(full_host()).expect("저장");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    assert!(path.is_file());
    assert!(!with_suffix(&path, TEMP_SUFFIX).exists());
    let names: Vec<_> = fs::read_dir(path.parent().expect("부모"))
        .expect("폴더 읽기")
        .map(|entry| entry.expect("항목").file_name())
        .collect();
    assert_eq!(names, vec![OsString::from("hosts.json")]);
}

#[test]
fn failed_write_keeps_the_previous_list_in_memory() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    let mut store = Store::load(path.clone()).expect("불러오기");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");
    // 파일 자리에 폴더를 두면 이름 바꾸기가 실패한다.
    fs::remove_file(&path).expect("파일 지우기");
    fs::create_dir(&path).expect("폴더 만들기");

    let result = store.upsert(full_host());
    assert!(matches!(result, Err(StoreError::Io { .. })));
    assert_eq!(store.hosts(), &[host(DIRECT_ORIGIN)]);
    assert!(!with_suffix(&path, TEMP_SUFFIX).exists());
}

#[test]
fn corrupt_file_is_moved_to_bak_and_the_list_starts_empty() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    fs::write(&path, b"{ this is not json").expect("파일 쓰기");

    let mut store = Store::load(path.clone()).expect("불러오기");
    assert!(store.hosts().is_empty());
    assert!(!path.exists());
    let backup = with_suffix(&path, BACKUP_SUFFIX);
    assert_eq!(fs::read(&backup).expect("백업 읽기"), b"{ this is not json");

    store.upsert(full_host()).expect("저장");
    let reloaded = Store::load(path).expect("다시 불러오기");
    assert_eq!(reloaded.hosts(), &[full_host()]);
}

#[test]
fn file_from_a_newer_version_is_backed_up_instead_of_overwritten() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    fs::write(&path, br#"{"version":99,"hosts":[]}"#).expect("파일 쓰기");

    let store = Store::load(path.clone()).expect("불러오기");
    assert!(store.hosts().is_empty());
    assert!(with_suffix(&path, BACKUP_SUFFIX).is_file());
}

#[test]
fn invalid_and_duplicate_entries_are_skipped_on_load() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    let text = serde_json::json!({
        "version": 1,
        "hosts": [
            { "origin": TAILNET_ORIGIN, "alias": "첫째" },
            { "origin": "ftp://192.168.0.10" },
            { "origin": "https://DESK.tail1234.ts.net:7443", "alias": "둘째" },
            { "origin": "http://192.168.0.10" }
        ]
    })
    .to_string();
    fs::write(&path, text).expect("파일 쓰기");

    let store = Store::load(path).expect("불러오기");
    let origins: Vec<&str> = store.hosts().iter().map(|h| h.origin.as_str()).collect();
    assert_eq!(origins, vec![TAILNET_ORIGIN, DIRECT_ORIGIN]);
    assert_eq!(store.hosts()[0].alias.as_deref(), Some("첫째"));
    assert!(!store.hosts()[1].added_manually);
}

#[test]
fn one_malformed_entry_does_not_hide_the_other_hosts() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    let original = serde_json::json!({
        "version": 1,
        "hosts": [
            { "origin": TAILNET_ORIGIN, "alias": "첫째" },
            { "origin": "http://192.168.0.11:7444", "alias": 5 },
            { "alias": "주소 없음" },
            "객체가 아님",
            { "origin": "http://192.168.0.12:7444", "lastConnectedAt": -1 },
            { "origin": DIRECT_ORIGIN, "futureField": { "x": 1 } }
        ]
    })
    .to_string();
    fs::write(&path, &original).expect("파일 쓰기");

    let mut store = Store::load(path.clone()).expect("불러오기");
    let origins: Vec<&str> = store.hosts().iter().map(|h| h.origin.as_str()).collect();
    assert_eq!(origins, vec![TAILNET_ORIGIN, DIRECT_ORIGIN]);
    assert_eq!(store.hosts()[0].alias.as_deref(), Some("첫째"));

    // 읽지 못한 항목은 다음 저장 때 사라진다. 그 전에 원본을 남겨 둔다.
    let backup = with_suffix(&path, BACKUP_SUFFIX);
    assert_eq!(fs::read_to_string(&backup).expect("백업 읽기"), original);
    assert_eq!(fs::read_to_string(&path).expect("원본 읽기"), original);

    store
        .set_alias(DIRECT_ORIGIN, Some("거실".to_string()))
        .expect("별칭");
    let rewritten = fs::read_to_string(&path).expect("파일 읽기");
    assert!(!rewritten.contains("192.168.0.11"));
    assert_eq!(fs::read_to_string(&backup).expect("백업 읽기"), original);
}

#[test]
fn readable_file_leaves_no_backup() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let path = store_path(&dir);
    let mut store = Store::load(path.clone()).expect("불러오기");
    store.upsert(full_host()).expect("저장");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    let reloaded = Store::load(path.clone()).expect("다시 불러오기");
    assert_eq!(reloaded.hosts().len(), 2);
    assert!(!with_suffix(&path, BACKUP_SUFFIX).exists());
}

#[test]
fn wrong_top_level_shapes_are_treated_as_a_corrupt_file() {
    for text in [
        "",
        "[]",
        "null",
        r#"{"version":"1","hosts":[]}"#,
        r#"{"version":1,"hosts":{}}"#,
    ] {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = store_path(&dir);
        fs::write(&path, text).expect("파일 쓰기");

        let store = Store::load(path.clone()).expect("불러오기");
        assert!(store.hosts().is_empty(), "{text:?}");
        assert!(!path.exists(), "{text:?}");
        let backup = with_suffix(&path, BACKUP_SUFFIX);
        assert_eq!(fs::read_to_string(&backup).expect("백업"), text, "{text:?}");
    }
}

#[test]
fn alias_can_be_set_and_cleared() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(host(TAILNET_ORIGIN)).expect("저장");

    assert!(
        store
            .set_alias(TAILNET_ORIGIN, Some(" 거실 PC ".to_string()))
            .expect("별칭")
    );
    assert_eq!(
        store.get(TAILNET_ORIGIN).and_then(|h| h.alias.as_deref()),
        Some("거실 PC")
    );
    let reloaded = Store::load(store_path(&dir)).expect("다시 불러오기");
    assert_eq!(reloaded.hosts()[0].alias.as_deref(), Some("거실 PC"));

    assert!(
        store
            .set_alias(TAILNET_ORIGIN, Some("   ".to_string()))
            .expect("별칭")
    );
    assert_eq!(
        store.get(TAILNET_ORIGIN).and_then(|h| h.alias.clone()),
        None
    );
    assert!(store.set_alias(TAILNET_ORIGIN, None).expect("별칭"));
    assert!(
        !store
            .set_alias(DIRECT_ORIGIN, Some("x".to_string()))
            .expect("별칭")
    );
}

#[test]
fn remove_deletes_only_the_matching_host() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(host(TAILNET_ORIGIN)).expect("저장");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    assert!(store.remove(TAILNET_ORIGIN).expect("삭제"));
    assert!(!store.remove(TAILNET_ORIGIN).expect("삭제"));
    assert_eq!(store.hosts(), &[host(DIRECT_ORIGIN)]);
    let reloaded = Store::load(store_path(&dir)).expect("다시 불러오기");
    assert_eq!(reloaded.hosts(), &[host(DIRECT_ORIGIN)]);
}

#[test]
fn touch_connected_records_the_time() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    assert!(
        store
            .touch_connected(DIRECT_ORIGIN, 1_800_000_123)
            .expect("시각")
    );
    assert!(!store.touch_connected(TAILNET_ORIGIN, 1).expect("시각"));
    let reloaded = Store::load(store_path(&dir)).expect("다시 불러오기");
    assert_eq!(reloaded.hosts()[0].last_connected_at, Some(1_800_000_123));
}

/// 폴더 안의 파일 이름들. 읽기만 하는 길이 아무것도 만들거나 옮기지 않았는지 보는 데 쓴다.
fn file_names(dir: &tempfile::TempDir) -> Vec<OsString> {
    let mut names: Vec<OsString> = fs::read_dir(dir.path())
        .expect("폴더 읽기")
        .map(|entry| entry.expect("항목").file_name())
        .collect();
    names.sort();
    names
}

#[test]
fn reading_only_gives_the_same_hosts_as_loading() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    let mut store = Store::load(store_path(&dir)).expect("불러오기");
    store.upsert(full_host()).expect("저장");
    store.upsert(host(DIRECT_ORIGIN)).expect("저장");

    let hosts = read_hosts(&store_path(&dir)).expect("읽기");

    assert_eq!(hosts, vec![full_host(), host(DIRECT_ORIGIN)]);
}

#[test]
fn reading_only_a_missing_file_gives_an_empty_list_and_creates_nothing() {
    let dir = tempfile::tempdir().expect("임시 폴더");

    let hosts = read_hosts(&store_path(&dir)).expect("읽기");

    assert!(hosts.is_empty());
    assert!(file_names(&dir).is_empty());
}

#[test]
fn reading_only_never_moves_or_copies_a_file_the_loader_would_repair() {
    // `Store::load` 는 깨진 파일을 `.bak` 으로 옮기고, 일부만 읽은 파일은 `.bak` 으로 복사한다.
    // 읽기만 하는 길은 같은 목록을 돌려주되 파일은 그대로 둔다.
    let partly_readable = serde_json::json!({
        "version": 1,
        "hosts": [
            { "origin": TAILNET_ORIGIN, "alias": "첫째" },
            { "alias": "주소 없음" },
            { "origin": "https://DESK.tail1234.ts.net:7443", "alias": "겹침" },
            { "origin": DIRECT_ORIGIN }
        ]
    })
    .to_string();
    let cases: [(&str, Vec<&str>); 3] = [
        ("{ this is not json", Vec::new()),
        (
            r#"{"version":99,"hosts":[{"origin":"http://192.168.0.10:7444"}]}"#,
            Vec::new(),
        ),
        (&partly_readable, vec![TAILNET_ORIGIN, DIRECT_ORIGIN]),
    ];
    for (text, expected) in cases {
        let dir = tempfile::tempdir().expect("임시 폴더");
        let path = store_path(&dir);
        fs::write(&path, text).expect("파일 쓰기");

        let hosts = read_hosts(&path).expect("읽기");

        let origins: Vec<&str> = hosts.iter().map(|host| host.origin.as_str()).collect();
        assert_eq!(origins, expected, "{text}");
        assert_eq!(
            file_names(&dir),
            vec![OsString::from("hosts.json")],
            "{text}"
        );
        assert_eq!(fs::read_to_string(&path).expect("원본 읽기"), text);
    }
}

#[test]
fn reading_only_reports_a_file_that_cannot_be_read() {
    let dir = tempfile::tempdir().expect("임시 폴더");
    // 폴더는 파일처럼 읽을 수 없다.
    let result = read_hosts(dir.path());
    assert!(matches!(result, Err(StoreError::Io { .. })));
}
