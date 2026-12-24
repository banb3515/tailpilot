//! 남이 만든 JSON 을 너그럽게 읽는 도우미.
//!
//! Tailscale CLI 와 호스트 응답은 필드가 빠지거나 형식이 달라질 수 있다.
//! 그래서 고정된 구조체로 풀지 않고 필요한 값만 하나씩 꺼낸다.

use serde_json::Value;

/// 문자열 필드. 앞뒤 공백을 지우고, 빈 문자열과 `null` 은 없는 것으로 본다.
pub(crate) fn string_field(value: &Value, key: &str) -> Option<String> {
    non_empty(value.get(key)?.as_str()?)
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
