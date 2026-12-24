//! LAN 모드 토큰. 저장하지 않고, 인증 주소를 한 번 여는 데만 쓴다.

use crate::contract;

/// 인증 경로의 첫 조각(`/t/<토큰>`). 대소문자를 가리지 않는다.
const PAIRING_SEGMENT: &str = "t";

/// 토큰을 호스트가 받는 모양으로 고친다. 형식에 맞지 않으면 `None`.
///
/// 6자 토큰은 대문자로 바꾸고 헷갈리는 글자(`O`, `I`, `L`)를 숫자로 고친다.
/// 그 밖에는 옛 형식(8~64자) 토큰만 받아서 그대로 돌려준다.
pub fn normalize_token(raw: &str) -> Option<String> {
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if compact.chars().count() == contract::TOKEN_LENGTH {
        return normalize_short_token(&compact);
    }
    let legacy = raw.trim();
    is_legacy_token(legacy).then(|| legacy.to_string())
}

fn normalize_short_token(compact: &str) -> Option<String> {
    let token: String = compact
        .chars()
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect();
    token
        .chars()
        .all(|c| contract::TOKEN_ALPHABET.contains(c))
        .then_some(token)
}

fn is_legacy_token(text: &str) -> bool {
    let length_range = contract::LEGACY_TOKEN_MIN_LENGTH..=contract::LEGACY_TOKEN_MAX_LENGTH;
    length_range.contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// 호스트가 쿠키를 심어 주는 인증 경로. 정규화한 토큰을 넘긴다.
pub fn pairing_path(token: &str) -> String {
    format!(
        "{}{}",
        contract::PAIRING_PATH_PREFIX,
        contract::encode_path_segment(token)
    )
}

/// 경로가 `/t/<토큰>` 모양이면 토큰 부분을 돌려준다.
pub(super) fn token_from_path(path: &str) -> Option<&str> {
    let mut segments = path.strip_prefix('/')?.split('/');
    let first = segments.next()?;
    if !first.eq_ignore_ascii_case(PAIRING_SEGMENT) {
        return None;
    }
    let token = segments.next().filter(|token| !token.is_empty())?;
    // 토큰 뒤에는 끝의 `/` 하나만 허용한다.
    let rest_is_empty = segments.all(str::is_empty);
    rest_is_empty.then_some(token)
}

/// 쿼리에 `token=` 이 있으면 값을 돌려준다. 빈 값은 없는 것으로 본다.
pub(super) fn token_from_query(query: &str) -> Option<&str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| key.eq_ignore_ascii_case(contract::TOKEN_QUERY_KEY))
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_character_token_is_uppercased() {
        assert_eq!(normalize_token("abc123").as_deref(), Some("ABC123"));
        assert_eq!(normalize_token("7k9mzq").as_deref(), Some("7K9MZQ"));
    }

    #[test]
    fn spaces_and_hyphens_are_removed() {
        assert_eq!(normalize_token(" abc-123 ").as_deref(), Some("ABC123"));
        assert_eq!(normalize_token("AB C1 23").as_deref(), Some("ABC123"));
    }

    #[test]
    fn confusable_letters_become_digits() {
        assert_eq!(normalize_token("OIL0il").as_deref(), Some("011011"));
    }

    #[test]
    fn letters_outside_the_alphabet_are_rejected() {
        assert_eq!(normalize_token("ABCDEU"), None);
        assert_eq!(normalize_token("ABC!23"), None);
        assert_eq!(normalize_token("가나다라마바"), None);
    }

    #[test]
    fn wrong_length_is_rejected() {
        assert_eq!(normalize_token(""), None);
        assert_eq!(normalize_token("ABC12"), None);
        assert_eq!(normalize_token("ABC1234"), None);
    }

    #[test]
    fn legacy_token_passes_through_unchanged() {
        let legacy = "a1B2c3D4e5F6a1B2c3D4e5F6a1B2c3D4";
        assert_eq!(normalize_token(legacy).as_deref(), Some(legacy));
        assert_eq!(normalize_token("ab_cd-ef12").as_deref(), Some("ab_cd-ef12"));
    }

    #[test]
    fn legacy_token_with_other_characters_or_length_is_rejected() {
        assert_eq!(normalize_token("abcd.efgh"), None);
        assert_eq!(normalize_token(&"a".repeat(65)), None);
    }

    #[test]
    fn pairing_path_puts_token_after_prefix() {
        assert_eq!(pairing_path("ABC123"), "/t/ABC123");
        assert_eq!(pairing_path("a/b"), "/t/a%2Fb");
    }

    #[test]
    fn token_from_path_accepts_both_cases_and_trailing_slash() {
        assert_eq!(token_from_path("/t/ABC123"), Some("ABC123"));
        assert_eq!(token_from_path("/T/ABC123/"), Some("ABC123"));
        assert_eq!(token_from_path("/t/"), None);
        assert_eq!(token_from_path("/t/ABC123/extra"), None);
        assert_eq!(token_from_path("/display/1"), None);
        assert_eq!(token_from_path(""), None);
    }

    #[test]
    fn token_from_query_finds_the_token_key() {
        assert_eq!(token_from_query("token=ABC123"), Some("ABC123"));
        assert_eq!(token_from_query("a=1&TOKEN=ABC123&b=2"), Some("ABC123"));
        assert_eq!(token_from_query("token="), None);
        assert_eq!(token_from_query("tokens=ABC123"), None);
    }
}
