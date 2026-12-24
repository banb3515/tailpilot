//! `parse.rs` 의 테스트.

use super::*;

const SUFFIX: &str = "tail1234.ts.net";

fn origin_of(input: &str, suffix: Option<&str>) -> String {
    parse_host_input(input, suffix)
        .unwrap_or_else(|error| panic!("{input}: {error}"))
        .address
        .origin()
}

#[test]
fn schemeless_ts_net_name_becomes_https_7443() {
    assert_eq!(
        origin_of("desk.tail1234.ts.net", None),
        "https://desk.tail1234.ts.net:7443"
    );
    assert_eq!(
        origin_of("  Desk.Tail1234.TS.net.  ", None),
        "https://desk.tail1234.ts.net:7443"
    );
}

#[test]
fn schemeless_short_name_uses_magic_dns_suffix_when_known() {
    assert_eq!(
        origin_of("desk", Some(SUFFIX)),
        "https://desk.tail1234.ts.net:7443"
    );
    assert_eq!(
        origin_of("Desk", Some(".tail1234.ts.net.")),
        "https://desk.tail1234.ts.net:7443"
    );
}

#[test]
fn schemeless_short_name_without_suffix_is_direct() {
    assert_eq!(origin_of("desk", None), "http://desk:7444");
    assert_eq!(origin_of("desk", Some("  ")), "http://desk:7444");
}

#[test]
fn schemeless_lan_hosts_are_direct_with_default_port() {
    assert_eq!(
        origin_of("192.168.0.10", Some(SUFFIX)),
        "http://192.168.0.10:7444"
    );
    assert_eq!(
        origin_of("desk.local", Some(SUFFIX)),
        "http://desk.local:7444"
    );
    assert_eq!(
        origin_of("localhost", Some(SUFFIX)),
        "http://localhost:7444"
    );
    assert_eq!(
        origin_of("nas.example.com", Some(SUFFIX)),
        "http://nas.example.com:7444"
    );
}

#[test]
fn explicit_port_is_kept() {
    assert_eq!(
        origin_of("192.168.0.10:8000", None),
        "http://192.168.0.10:8000"
    );
    assert_eq!(
        origin_of("desk.tail1234.ts.net:8443", None),
        "https://desk.tail1234.ts.net:8443"
    );
    assert_eq!(
        origin_of("https://desk.tail1234.ts.net:443", None),
        "https://desk.tail1234.ts.net:443"
    );
    assert_eq!(
        origin_of("http://192.168.0.10:80", None),
        "http://192.168.0.10:80"
    );
}

#[test]
fn explicit_scheme_picks_its_default_port_and_ignores_case() {
    assert_eq!(
        origin_of("HTTPS://desk.tail1234.ts.net", None),
        "https://desk.tail1234.ts.net:7443"
    );
    assert_eq!(
        origin_of("Http://192.168.0.10", None),
        "http://192.168.0.10:7444"
    );
    assert_eq!(
        origin_of("http://desk.tail1234.ts.net", None),
        "http://desk.tail1234.ts.net:7444"
    );
    assert_eq!(origin_of("https://desk", Some(SUFFIX)), "https://desk:7443");
}

#[test]
fn token_is_read_from_pairing_path() {
    let parsed = parse_host_input("http://192.168.0.10:7444/t/abc123", None).expect("해석");
    assert_eq!(parsed.address.origin(), "http://192.168.0.10:7444");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
}

#[test]
fn token_is_read_from_uppercase_qr_form() {
    let parsed = parse_host_input("HTTP://192.168.0.10:7444/T/ABC123", None).expect("해석");
    assert_eq!(parsed.address.origin(), "http://192.168.0.10:7444");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
}

#[test]
fn token_is_read_from_query() {
    let parsed =
        parse_host_input("192.168.0.10:7444/?lang=ko&token=abc-123#top", None).expect("해석");
    assert_eq!(parsed.address.origin(), "http://192.168.0.10:7444");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
}

#[test]
fn other_path_query_and_fragment_are_dropped() {
    let parsed =
        parse_host_input("https://desk.tail1234.ts.net:7443/display/2?x=1#y", None).expect("해석");
    assert_eq!(parsed.address.origin(), "https://desk.tail1234.ts.net:7443");
    assert_eq!(parsed.token, None);
}

#[test]
fn malformed_token_is_rejected() {
    for input in [
        "http://192.168.0.10:7444/t/ABCDE",
        "http://192.168.0.10:7444/t/ABCDU1",
        "http://192.168.0.10:7444/?token=abc!23",
    ] {
        assert_eq!(
            parse_host_input(input, None),
            Err(AddressError::InvalidToken),
            "{input}"
        );
    }
}

#[test]
fn empty_input_is_rejected() {
    assert_eq!(parse_host_input("", None), Err(AddressError::Empty));
    assert_eq!(parse_host_input("   \t", None), Err(AddressError::Empty));
}

#[test]
fn non_http_schemes_are_rejected() {
    for input in [
        "ftp://192.168.0.10",
        "tailremote://desk",
        "javascript://x",
        "file:///etc/hosts",
    ] {
        assert!(
            matches!(
                parse_host_input(input, None),
                Err(AddressError::UnsupportedScheme(_))
            ),
            "{input}"
        );
    }
}

#[test]
fn user_info_is_rejected() {
    assert_eq!(
        parse_host_input("http://user:pw@192.168.0.10:7444", None),
        Err(AddressError::UserInfo)
    );
    assert_eq!(
        parse_host_input("user@desk.tail1234.ts.net", None),
        Err(AddressError::UserInfo)
    );
}

#[test]
fn hosts_with_forbidden_characters_are_rejected() {
    for input in [
        "desk*.ts.net",
        "http://exa mple.com",
        "http://desk..local",
        "http://-desk.local",
        "http://데스크.local",
        "http://192.168.0.999",
        "http://1234",
        "http://",
        "http://%64esk.local",
        "::1",
        "http://[::1",
        "http://[zz::1]",
    ] {
        assert!(
            matches!(
                parse_host_input(input, None),
                Err(AddressError::InvalidHost(_))
            ),
            "{input}"
        );
    }
}

#[test]
fn invalid_ports_are_rejected() {
    for input in [
        "192.168.0.10:0",
        "192.168.0.10:65536",
        "desk.local:74a4",
        "http://[::1]:x",
    ] {
        assert!(
            matches!(
                parse_host_input(input, None),
                Err(AddressError::InvalidPort(_))
            ),
            "{input}"
        );
    }
}

#[test]
fn bracketed_ipv6_is_accepted() {
    assert_eq!(origin_of("[::1]:7444", None), "http://[::1]:7444");
    assert_eq!(origin_of("[::1]", Some(SUFFIX)), "http://[::1]:7444");
    assert_eq!(
        origin_of("http://[FD7A:115C:A1E0::1]:8000/t/ABC123", None),
        "http://[fd7a:115c:a1e0::1]:8000"
    );
}

#[test]
fn scheme_like_text_later_in_the_input_is_not_a_scheme() {
    assert_eq!(
        origin_of("192.168.0.10:7444/?next=http://example.com", None),
        "http://192.168.0.10:7444"
    );
    assert_eq!(
        origin_of("192.168.0.10:7444/?next=http:/example.com", None),
        "http://192.168.0.10:7444"
    );
}

#[test]
fn scheme_with_a_single_slash_is_not_read_as_a_host_named_http() {
    // 고치기 전에는 `https://http.tail1234.ts.net:7443` 이 되었다.
    assert_eq!(
        origin_of("http:/192.168.0.10", Some(SUFFIX)),
        "http://192.168.0.10:7444"
    );
    assert_eq!(
        origin_of("HTTPS:/Desk.Tail1234.ts.net", Some(SUFFIX)),
        "https://desk.tail1234.ts.net:7443"
    );
    let parsed = parse_host_input("HTTP:/192.168.0.10:7444/T/ABC123", Some(SUFFIX)).expect("해석");
    assert_eq!(parsed.address.origin(), "http://192.168.0.10:7444");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
    for input in ["http:/", "http:///t/ABC123", "https:/?token=ABC123"] {
        assert!(
            matches!(
                parse_host_input(input, Some(SUFFIX)),
                Err(AddressError::InvalidHost(_))
            ),
            "{input}"
        );
    }
}

#[test]
fn bare_scheme_word_is_not_a_host_name() {
    for input in ["http", "https", "http:", "HTTPS:7443", "http?token=ABC123"] {
        for suffix in [None, Some(SUFFIX)] {
            assert!(
                matches!(
                    parse_host_input(input, suffix),
                    Err(AddressError::InvalidHost(_))
                ),
                "{input}"
            );
        }
    }
    // 스킴을 제대로 적으면 그런 이름의 호스트도 쓸 수 있다.
    assert_eq!(origin_of("http://http", None), "http://http:7444");
    assert_eq!(origin_of("httpd", None), "http://httpd:7444");
}

#[test]
fn spaces_are_allowed_in_the_token_but_not_in_the_host_or_port() {
    let parsed = parse_host_input(" 192.168.0.10:7444/t/abc 123 ", None).expect("해석");
    assert_eq!(parsed.address.origin(), "http://192.168.0.10:7444");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));
    let parsed = parse_host_input("192.168.0.10/?token=AB C1 23", None).expect("해석");
    assert_eq!(parsed.token.as_deref(), Some("ABC123"));

    for input in [
        "192.168.0.10 :7444",
        "192.168 .0.10",
        "desk\t.local",
        "http ://192.168.0.10",
        "192.168.0.10\n/t/ABC123",
    ] {
        assert!(
            matches!(
                parse_host_input(input, None),
                Err(AddressError::InvalidHost(_))
            ),
            "{input:?}"
        );
    }
    for input in ["192.168.0.10:74 44", "192.168.0.10:7444 /t/ABC123"] {
        assert!(
            matches!(
                parse_host_input(input, None),
                Err(AddressError::InvalidPort(_))
            ),
            "{input:?}"
        );
    }
    assert_eq!(
        parse_host_input("192.168.0.10/t/ABC123\u{0}", None),
        Err(AddressError::InvalidToken)
    );
}

#[test]
fn error_text_is_short_and_never_carries_the_path() {
    /// 한글 문구와 잘라 낸 입력을 합쳐도 넘지 않아야 하는 길이.
    const MAX_MESSAGE_BYTES: usize = 400;
    let huge = "x".repeat(200_000);
    let inputs = [
        huge.clone(),
        format!("http://{huge}"),
        format!("192.168.0.10:{huge}"),
        format!("{huge}://192.168.0.10"),
        format!("[{huge}]:7444"),
        format!("a:b:{huge}"),
    ];
    for input in &inputs {
        let error = parse_host_input(input, None).expect_err("거절");
        let message = error.to_string();
        assert!(message.len() <= MAX_MESSAGE_BYTES, "{}", message.len());
    }

    let error = parse_host_input("192.168.0.10 /t/SECRET", None).expect_err("거절");
    assert!(!error.to_string().contains("SECRET"), "{error}");
    let error = parse_host_input("bad host/?token=SECRET", None).expect_err("거절");
    assert!(!error.to_string().contains("SECRET"), "{error}");
}

#[test]
fn error_excerpt_marks_truncation_only_when_it_cuts() {
    assert_eq!(error_excerpt("desk.local"), "desk.local");
    let exact = "가".repeat(MAX_ERROR_TEXT_CHARS);
    assert_eq!(error_excerpt(&exact), exact);
    let longer = "가".repeat(MAX_ERROR_TEXT_CHARS + 1);
    assert_eq!(error_excerpt(&longer), format!("{exact}{ELLIPSIS}"));
}

#[test]
fn very_long_input_is_rejected_quickly() {
    let label = "a".repeat(63);
    let long_name = [label.as_str(); 5].join(".");
    assert!(matches!(
        parse_host_input(&long_name, None),
        Err(AddressError::InvalidHost(_))
    ));
    let longest_valid = format!("{}.{}", [label.as_str(); 3].join("."), "a".repeat(61));
    assert_eq!(longest_valid.len(), MAX_HOST_LENGTH);
    assert!(parse_host_input(&longest_valid, None).is_ok());
    assert!(parse_host_input(&format!("{longest_valid}."), None).is_ok());
}
