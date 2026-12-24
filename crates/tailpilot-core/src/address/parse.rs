//! 사용자가 입력한 주소를 조각으로 나누고 검증한다.
//!
//! `url` 크레이트를 쓰지 않는 이유: 그쪽은 `https://x:443` 의 포트를 기본값으로 보고 지워서
//! 「포트를 적지 않았다」와 구별할 수 없다. 여기서는 적지 않은 포트만 7443/7444 로 채워야 한다.

use std::net::{Ipv4Addr, Ipv6Addr};

use super::token::{normalize_token, token_from_path, token_from_query};
use super::{AddressError, HostAddress, ParsedInput, Scheme};
use crate::contract;

/// DNS 이름 전체 길이 제한.
const MAX_HOST_LENGTH: usize = 253;
/// DNS 이름 한 마디의 길이 제한.
const MAX_LABEL_LENGTH: usize = 63;
/// 이 이름은 짧은 이름이어도 MagicDNS 접미사를 붙이지 않는다.
const LOCALHOST: &str = "localhost";
/// 오류 문구에 싣는 입력의 최대 글자 수. 아주 긴 입력이 문구와 로그를 채우지 않게 한다.
const MAX_ERROR_TEXT_CHARS: usize = 80;
/// 잘라 낸 문구 끝에 붙이는 표시.
const ELLIPSIS: char = '…';

/// 입력을 나눈 결과. 호스트는 검증과 소문자 변환이 끝난 값이다.
pub(super) struct RawParts<'a> {
    pub scheme: Option<Scheme>,
    pub host: String,
    pub port: Option<u16>,
    pub path: &'a str,
    pub query: Option<&'a str>,
    pub has_fragment: bool,
    /// 입력에서 스킴과 호스트·포트까지의 앞부분. 오류 문구에는 이것만 싣는다.
    /// 뒤쪽(경로·쿼리)에는 토큰이 들어 있을 수 있다.
    pub head: &'a str,
}

/// 오류 문구에 실을 수 있게 길이를 줄인다.
pub(super) fn error_excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let excerpt: String = chars.by_ref().take(MAX_ERROR_TEXT_CHARS).collect();
    if chars.next().is_some() {
        format!("{excerpt}{ELLIPSIS}")
    } else {
        excerpt
    }
}

/// 주소 입력을 해석한다. 규칙은 `docs/ARCHITECTURE.md` 5절 `address` 를 따른다.
///
/// 스킴이 없으면 호스트 모양으로 접속 방식을 고른다. 적어 준 포트는 그대로 쓴다.
pub fn parse_host_input(
    input: &str,
    magic_dns_suffix: Option<&str>,
) -> Result<ParsedInput, AddressError> {
    let parts = split_raw(input)?;
    let token = extract_token(parts.path, parts.query)?;
    let (scheme, host) = match parts.scheme {
        Some(scheme) => (scheme, parts.host),
        // `http:`, `https:7443` 처럼 스킴 뒤를 잘못 쓴 입력이다. `http` 라는 이름의 호스트로 읽지 않는다.
        None if known_scheme(&parts.host).is_some() => {
            return Err(AddressError::InvalidHost(error_excerpt(parts.head)));
        }
        None => infer_scheme(parts.host, magic_dns_suffix),
    };
    let port = parts.port.unwrap_or_else(|| scheme.default_port());
    Ok(ParsedInput {
        address: HostAddress { scheme, host, port },
        token,
    })
}

/// 입력을 스킴·호스트·포트·경로·쿼리로 나눈다.
///
/// 공백과 제어 문자는 호스트·포트 검증에서 걸러진다. 경로·쿼리에 든 것은 토큰 정규화가 처리하거나 버려진다.
pub(super) fn split_raw(input: &str) -> Result<RawParts<'_>, AddressError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(AddressError::Empty);
    }
    let (scheme, rest) = split_scheme(text)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    if authority.contains('@') {
        return Err(AddressError::UserInfo);
    }
    let (host, port) = split_host_port(authority)?;
    // `tail` 은 `text` 의 끝부분이라 이 위치는 항상 글자 경계다.
    let head = &text[..text.len() - tail.len()];
    let (before_fragment, has_fragment) = match tail.split_once('#') {
        Some((before, _)) => (before, true),
        None => (tail, false),
    };
    let (path, query) = match before_fragment.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (before_fragment, None),
    };
    Ok(RawParts {
        scheme,
        host,
        port,
        path,
        query,
        has_fragment,
        head,
    })
}

fn split_scheme(text: &str) -> Result<(Option<Scheme>, &str), AddressError> {
    // `호스트/경로?u=http://...` 처럼 뒤쪽에 나온 `://` 는 스킴이 아니다.
    if let Some((prefix, rest)) = text.split_once("://")
        && is_scheme_name(prefix)
    {
        return match known_scheme(prefix) {
            Some(scheme) => Ok((Some(scheme), rest)),
            None => Err(AddressError::UnsupportedScheme(
                error_excerpt(prefix).to_ascii_lowercase(),
            )),
        };
    }
    // `http:/호스트` 처럼 `/` 가 하나 빠진 입력. 그냥 두면 `http` 가 호스트 이름으로 읽혀
    // 엉뚱한 주소(`https://http.<suffix>:7443`)가 된다. 브라우저처럼 스킴으로 받아 준다.
    if let Some((prefix, rest)) = text.split_once(":/")
        && let Some(scheme) = known_scheme(prefix)
    {
        return Ok((Some(scheme), rest));
    }
    Ok((None, text))
}

/// `http`, `https`(대소문자 무시)만 스킴으로 받는다.
fn known_scheme(name: &str) -> Option<Scheme> {
    [Scheme::Http, Scheme::Https]
        .into_iter()
        .find(|scheme| name.eq_ignore_ascii_case(scheme.as_str()))
}

fn is_scheme_name(text: &str) -> bool {
    let mut chars = text.chars();
    let starts_with_letter = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    starts_with_letter && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn split_host_port(authority: &str) -> Result<(String, Option<u16>), AddressError> {
    if let Some(rest) = authority.strip_prefix('[') {
        return split_ipv6_host_port(authority, rest);
    }
    if authority.matches(':').count() > 1 {
        // 대괄호 없는 IPv6 는 포트와 구별할 수 없다.
        return Err(AddressError::InvalidHost(error_excerpt(authority)));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => Ok((normalize_host(host)?, parse_port(port)?)),
        None => Ok((normalize_host(authority)?, None)),
    }
}

fn split_ipv6_host_port(
    authority: &str,
    after_bracket: &str,
) -> Result<(String, Option<u16>), AddressError> {
    let invalid = || AddressError::InvalidHost(error_excerpt(authority));
    let (inner, after) = after_bracket.split_once(']').ok_or_else(invalid)?;
    let ip: Ipv6Addr = inner.parse().map_err(|_| invalid())?;
    let port = match after.strip_prefix(':') {
        Some(port) => parse_port(port)?,
        None if after.is_empty() => None,
        None => return Err(invalid()),
    };
    Ok((ip.to_string(), port))
}

/// 포트를 해석한다. 빈 문자열은 「적지 않음」으로 본다.
fn parse_port(text: &str) -> Result<Option<u16>, AddressError> {
    if text.is_empty() {
        return Ok(None);
    }
    let invalid = || AddressError::InvalidPort(error_excerpt(text));
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    match text.parse::<u16>() {
        Ok(port) if port > 0 => Ok(Some(port)),
        _ => Err(invalid()),
    }
}

/// 호스트 이름 또는 IPv4 를 검증하고 소문자로 돌려준다. 끝의 점 하나는 지운다.
pub(super) fn normalize_host(raw: &str) -> Result<String, AddressError> {
    let invalid = || AddressError::InvalidHost(error_excerpt(raw));
    // 길이부터 본다. 아주 긴 입력을 소문자로 복사하지 않기 위해서다.
    if raw.len() > MAX_HOST_LENGTH + 1 {
        return Err(invalid());
    }
    let host = raw.strip_suffix('.').unwrap_or(raw).to_ascii_lowercase();
    if host.is_empty() || host.len() > MAX_HOST_LENGTH {
        return Err(invalid());
    }
    if !host.split('.').all(is_valid_label) {
        return Err(invalid());
    }
    let last_label = host.rsplit('.').next().unwrap_or_default();
    if last_label.bytes().all(|b| b.is_ascii_digit()) {
        // 숫자로 끝나면 IPv4 여야 한다. `1234`, `192.168.0.999` 같은 모양을 걸러 낸다.
        let ip: Ipv4Addr = host.parse().map_err(|_| invalid())?;
        return Ok(ip.to_string());
    }
    Ok(host)
}

fn is_valid_label(label: &str) -> bool {
    let has_valid_length = !label.is_empty() && label.len() <= MAX_LABEL_LENGTH;
    let has_valid_chars = label
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'));
    has_valid_length && has_valid_chars && !label.starts_with('-') && !label.ends_with('-')
}

/// 스킴이 없는 입력의 접속 방식을 호스트 모양으로 고른다.
fn infer_scheme(host: String, magic_dns_suffix: Option<&str>) -> (Scheme, String) {
    if host.ends_with(contract::TAILNET_DOMAIN_SUFFIX) {
        return (Scheme::Https, host);
    }
    match expand_short_name(&host, magic_dns_suffix) {
        Some(full_name) => (Scheme::Https, full_name),
        None => (Scheme::Http, host),
    }
}

/// 점이 없는 한 단어 이름인가. IP 와 `localhost` 는 아니다.
fn is_short_name(host: &str) -> bool {
    !host.contains(['.', ':']) && host != LOCALHOST
}

/// 짧은 이름에 MagicDNS 접미사를 붙인다. 짧은 이름이 아니거나 접미사를 모르면 `None`.
fn expand_short_name(host: &str, magic_dns_suffix: Option<&str>) -> Option<String> {
    let suffix = magic_dns_suffix?.trim().trim_matches('.');
    if suffix.is_empty() || !is_short_name(host) {
        return None;
    }
    normalize_host(&format!("{host}.{suffix}")).ok()
}

fn extract_token(path: &str, query: Option<&str>) -> Result<Option<String>, AddressError> {
    let raw = token_from_path(path).or_else(|| query.and_then(token_from_query));
    match raw {
        Some(raw) => normalize_token(raw)
            .map(Some)
            .ok_or(AddressError::InvalidToken),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests;
