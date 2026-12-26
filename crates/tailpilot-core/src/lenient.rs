//! 남이 만든 JSON 을 너그럽게 읽는 도우미.
//!
//! Tailscale CLI 와 호스트 응답은 필드가 빠지거나 형식이 달라질 수 있다.
//! 그래서 고정된 구조체로 풀지 않고 필요한 값만 하나씩 꺼낸다.

use serde_json::Value;

use crate::text::{MAX_HOST_TEXT_CHARS, clean_display_text};

/// Go 의 시간 영값. 온라인 노드나 본 적 없는 노드의 마지막 시각에 들어 있다.
const GO_ZERO_TIME_PREFIX: &str = "0001-01-01";

/// 문자열 필드. 앞뒤 공백을 지우고, 빈 문자열과 `null` 은 없는 것으로 본다.
pub(crate) fn string_field(value: &Value, key: &str) -> Option<String> {
    non_empty(value.get(key)?.as_str()?)
}

/// 다른 기기가 정한, 화면에 보일 글(이름, 플랫폼, 버전) 필드.
///
/// [`clean_display_text`] 로 다듬고 [`MAX_HOST_TEXT_CHARS`] 글자까지만 남긴다.
/// 다듬고 나서 남는 글자가 없으면 [`string_field`] 의 빈 문자열처럼 없는 것으로 본다.
pub(crate) fn display_text_field(value: &Value, key: &str) -> Option<String> {
    clean_display_text(value.get(key)?.as_str()?, MAX_HOST_TEXT_CHARS)
}

/// 마지막으로 본 시각 필드. Tailscale 이 「모름」을 나타내는 Go 의 시간 영값은 없는 것으로 본다.
///
/// 걸러 내지 않으면 목록에 「2,027년 전」처럼 보인다.
pub(crate) fn last_seen_field(value: &Value, key: &str) -> Option<String> {
    display_text_field(value, key).filter(|seen| !seen.starts_with(GO_ZERO_TIME_PREFIX))
}

/// 문자열 또는 숫자 필드를 문자열로 돌려준다(모니터 id 처럼 형식이 섞이는 값).
pub(crate) fn string_or_number_field(value: &Value, key: &str) -> Option<String> {
    match value.get(key)? {
        Value::String(text) => non_empty(text),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// 진짜 불리언일 때만 값을 돌려준다.
pub(crate) fn bool_field(value: &Value, key: &str) -> Option<bool> {
    value.get(key)?.as_bool()
}

/// 0 이상의 수를 `u32` 로 돌려준다. 소수는 반올림하고 범위를 넘으면 최댓값으로 맞춘다.
pub(crate) fn u32_field(value: &Value, key: &str) -> Option<u32> {
    let number = f64_field(value, key)?;
    if number < 0.0 {
        return None;
    }
    // `as` 는 범위를 넘는 값을 최댓값으로 맞춘다.
    Some(number.round() as u32)
}

/// 유한한 수.
pub(crate) fn f64_field(value: &Value, key: &str) -> Option<f64> {
    value.get(key)?.as_f64().filter(|number| number.is_finite())
}

/// 문자열 배열. 문자열이 아닌 항목과 빈 문자열은 건너뛴다.
pub(crate) fn string_array_field(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(non_empty)
                .collect()
        })
        .unwrap_or_default()
}

/// 앞뒤 공백을 지운 뒤 비어 있으면 `None`.
pub(crate) fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn empty_string_and_null_are_treated_as_missing() {
        let value = json!({ "a": "", "b": null, "c": "  x  ", "d": 3 });
        assert_eq!(string_field(&value, "a"), None);
        assert_eq!(string_field(&value, "b"), None);
        assert_eq!(string_field(&value, "c").as_deref(), Some("x"));
        assert_eq!(string_field(&value, "d"), None);
        assert_eq!(string_field(&value, "missing"), None);
    }

    #[test]
    fn display_text_is_cleaned_limited_and_missing_when_nothing_is_left() {
        let long = "가".repeat(MAX_HOST_TEXT_CHARS * 3);
        let value = json!({
            "a": " De\u{202E}sk\n\u{200B}Top\u{0} ",
            "b": "\u{200B}\u{202E}",
            "c": "",
            "d": null,
            "e": 3,
            "f": long
        });
        assert_eq!(display_text_field(&value, "a").as_deref(), Some("Desk Top"));
        for missing in ["b", "c", "d", "e", "missing"] {
            assert_eq!(display_text_field(&value, missing), None, "{missing}");
        }
        assert_eq!(
            display_text_field(&value, "f").map(|text| text.chars().count()),
            Some(MAX_HOST_TEXT_CHARS)
        );
    }

    #[test]
    fn string_or_number_stringifies_numbers() {
        let value = json!({ "a": 69734208, "b": "virtual", "c": true });
        assert_eq!(
            string_or_number_field(&value, "a").as_deref(),
            Some("69734208")
        );
        assert_eq!(
            string_or_number_field(&value, "b").as_deref(),
            Some("virtual")
        );
        assert_eq!(string_or_number_field(&value, "c"), None);
    }

    #[test]
    fn bool_field_requires_a_real_boolean() {
        let value = json!({ "a": true, "b": "true", "c": 1 });
        assert_eq!(bool_field(&value, "a"), Some(true));
        assert_eq!(bool_field(&value, "b"), None);
        assert_eq!(bool_field(&value, "c"), None);
    }

    #[test]
    fn u32_field_rounds_and_rejects_negatives() {
        let value = json!({ "a": 12, "b": 12.6, "c": -1, "d": "12", "e": 1e12 });
        assert_eq!(u32_field(&value, "a"), Some(12));
        assert_eq!(u32_field(&value, "b"), Some(13));
        assert_eq!(u32_field(&value, "c"), None);
        assert_eq!(u32_field(&value, "d"), None);
        assert_eq!(u32_field(&value, "e"), Some(u32::MAX));
    }

    #[test]
    fn string_array_skips_non_strings() {
        let value = json!({ "a": ["x", 1, "", null, "y"], "b": "x" });
        assert_eq!(string_array_field(&value, "a"), vec!["x", "y"]);
        assert!(string_array_field(&value, "b").is_empty());
        assert!(string_array_field(&value, "missing").is_empty());
    }
}
