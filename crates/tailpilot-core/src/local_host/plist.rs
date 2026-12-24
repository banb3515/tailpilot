//! XML 형식 `Info.plist` 에서 문자열 값을 꺼낸다.
//!
//! 번들 id 와 버전 두 값만 필요해서 plist 전체를 풀지 않는다. 원본은 `Info.plist` 를 XML 로 넣는다.
//! 이진 형식(`bplist00`)이면 값을 찾지 못하고, 그 번들은 설치되지 않은 것으로 본다.

use crate::lenient::non_empty;

const COMMENT_OPEN: &str = "!--";
const COMMENT_CLOSE: &str = "-->";
const KEY_CLOSE: &str = "</key>";
const STRING_CLOSE: &str = "</string>";
/// 최상위 사전의 깊이. 그 안에 든 사전·배열의 같은 이름 키는 보지 않는다.
const TOP_LEVEL_DEPTH: usize = 1;

/// 최상위 사전에서 `key` 의 문자열 값을 찾는다. 값이 문자열이 아니거나 비어 있으면 `None`.
pub(super) fn plist_string(xml: &str, key: &str) -> Option<String> {
    let mut rest = xml;
    let mut depth = 0_usize;
    // 바로 앞에 나온 키가 찾는 키인가.
    let mut wanted = false;
    while let Some((tag, after)) = next_tag(rest) {
        rest = after;
        match tag {
            "dict" | "array" => {
                depth += 1;
                wanted = false;
            }
            "/dict" | "/array" => {
                depth = depth.saturating_sub(1);
                wanted = false;
            }
            "key" => {
                let (text, after) = rest.split_once(KEY_CLOSE)?;
                rest = after;
                wanted = depth == TOP_LEVEL_DEPTH && unescape(text) == key;
            }
            "string" if wanted => {
                let (text, _) = rest.split_once(STRING_CLOSE)?;
                return non_empty(&unescape(text));
            }
            _ => wanted = false,
        }
    }
    None
}

/// 다음 태그의 이름(꺾쇠 안쪽)과 그 뒤의 글. 주석은 건너뛴다.
fn next_tag(text: &str) -> Option<(&str, &str)> {
    let mut rest = text;
    loop {
        let (_, after_open) = rest.split_once('<')?;
        if let Some(comment) = after_open.strip_prefix(COMMENT_OPEN) {
            rest = comment.split_once(COMMENT_CLOSE)?.1;
            continue;
        }
        let (tag, after) = after_open.split_once('>')?;
        return Some((tag.trim(), after));
    }
}

/// XML 의 기본 문자 참조 다섯 개를 푼다.
fn unescape(text: &str) -> String {
    text.trim()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>com.reddawn.tailremote</string>
    <key>CFBundleExecutable</key>
    <string>TailRemote</string>
    <key>CFBundleShortVersionString</key>
    <string>2.4.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSLocalNetworkUsageDescription</key>
    <string>Connects your browser &amp; this Mac.</string>
</dict>
</plist>
"#;

    #[test]
    fn reads_top_level_strings() {
        assert_eq!(
            plist_string(INFO_PLIST, "CFBundleIdentifier").as_deref(),
            Some("com.reddawn.tailremote")
        );
        assert_eq!(
            plist_string(INFO_PLIST, "CFBundleShortVersionString").as_deref(),
            Some("2.4.0")
        );
    }

    #[test]
    fn unescapes_character_references() {
        assert_eq!(
            plist_string(INFO_PLIST, "NSLocalNetworkUsageDescription").as_deref(),
            Some("Connects your browser & this Mac.")
        );
        let xml = "<plist><dict><key>K</key><string>&lt;a&gt; &quot;b&quot; &amp;amp;</string></dict></plist>";
        assert_eq!(plist_string(xml, "K").as_deref(), Some("<a> \"b\" &amp;"));
    }

    #[test]
    fn missing_keys_and_non_string_values_give_nothing() {
        assert_eq!(plist_string(INFO_PLIST, "CFBundleVersion"), None);
        assert_eq!(plist_string(INFO_PLIST, "LSUIElement"), None);
        let empty = "<plist><dict><key>K</key><string>  </string></dict></plist>";
        assert_eq!(plist_string(empty, "K"), None);
    }

    #[test]
    fn value_must_directly_follow_its_key() {
        let xml = "<plist><dict><key>K</key><integer>1</integer><key>Other</key><string>x</string></dict></plist>";
        assert_eq!(plist_string(xml, "K"), None);
        assert_eq!(plist_string(xml, "Other").as_deref(), Some("x"));
    }

    #[test]
    fn nested_keys_with_the_same_name_are_ignored() {
        let xml = "<plist><dict>\
            <key>Nested</key><dict><key>CFBundleIdentifier</key><string>com.example.other</string></dict>\
            <key>List</key><array><dict><key>CFBundleIdentifier</key><string>com.example.third</string></dict></array>\
            <key>CFBundleIdentifier</key><string>com.reddawn.tailremote</string>\
            </dict></plist>";
        assert_eq!(
            plist_string(xml, "CFBundleIdentifier").as_deref(),
            Some("com.reddawn.tailremote")
        );
        let only_nested = "<plist><dict><key>Nested</key><dict><key>K</key><string>x</string></dict></dict></plist>";
        assert_eq!(plist_string(only_nested, "K"), None);
    }

    #[test]
    fn comments_are_skipped() {
        let xml = "<plist><dict><!-- <key>K</key><string>commented</string> -->\
            <key>K</key><string>real</string></dict></plist>";
        assert_eq!(plist_string(xml, "K").as_deref(), Some("real"));
    }

    #[test]
    fn binary_and_broken_files_give_nothing() {
        assert_eq!(
            plist_string("bplist00\u{1}\u{2}", "CFBundleIdentifier"),
            None
        );
        assert_eq!(plist_string("", "CFBundleIdentifier"), None);
        let truncated = "<plist><dict><key>CFBundleIdentifier</key><string>com.reddawn";
        assert_eq!(plist_string(truncated, "CFBundleIdentifier"), None);
        let unclosed_key = "<plist><dict><key>CFBundleIdentifier";
        assert_eq!(plist_string(unclosed_key, "CFBundleIdentifier"), None);
    }
}
