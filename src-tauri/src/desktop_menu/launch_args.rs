//! 실행 인자로 온 바로 연결 요청(`--connect <장치 id>`).
//!
//! Windows 의 점프 목록 항목이 이 인자로 앱을 실행한다. 앱이 이미 떠 있으면 단일 실행 플러그인이
//! 같은 인자를 떠 있는 쪽으로 넘긴다. 인자는 누구나 줄 수 있는 입력이라 여기서는 꺼내기만 하고,
//! 열어도 되는 장치인지는 `quick_connect::open_from_outside` 가 본다.

use std::ffi::OsString;

/// 바로 연결할 장치 id 가 뒤따르는 인자.
pub const CONNECT_FLAG: &str = "--connect";

/// 다른 인자가 시작되는 글. 이것으로 시작하는 글은 장치 id 로 읽지 않는다.
const FLAG_PREFIX: &str = "--";

/// 실행 인자(실행 파일 이름은 뺀 것)에서 바로 연결할 장치 id 를 꺼낸다.
///
/// 처음 나오는 [`CONNECT_FLAG`] 바로 뒤의 칸이 id 다. 그 칸이 없거나, 비었거나, 또 다른 인자면 요청이 아니다.
pub fn connect_request<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut args = args.into_iter();
    args.find(|arg| arg.as_ref() == CONNECT_FLAG)?;
    let id = args.next()?;
    let id = id.as_ref();
    let is_id = !id.is_empty() && !id.starts_with(FLAG_PREFIX);
    is_id.then(|| id.to_string())
}

/// OS 가 준 그대로의 실행 인자(실행 파일 이름은 뺀 것)에서 바로 연결할 장치 id 를 꺼낸다. 앱을 켤 때 쓴다.
///
/// 유니코드가 아닌 인자는 대체 문자(U+FFFD)로 바꿔 읽는다. 단일 실행 플러그인이 인자를 떠 있는 쪽으로
/// 넘길 때와 같은 변환이라, 켤 때와 다시 실행됐을 때가 같은 글을 본다. `std::env::args` 는 그런 인자를
/// 만나면 패닉하므로 쓰지 않는다. 대체 문자가 든 id 는 장치 id 의 모양이 아니라서 여는 쪽이 거절한다.
pub fn connect_request_os<I>(args: I) -> Option<String>
where
    I: IntoIterator<Item = OsString>,
{
    connect_request(
        args.into_iter()
            .map(|arg| arg.to_string_lossy().into_owned()),
    )
}

/// 실행 인자 한 칸에 따옴표 없이 적어도 되는 글자인가. 장치 id(`스킴://호스트:포트`)에 나오는 글자만 받는다.
#[cfg(any(windows, test))]
fn is_plain_argument_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, ':' | '/' | '.' | '-' | '_' | '[' | ']' | '%')
}

/// 그 장치를 바로 여는 실행 인자 한 줄. 따옴표 없이 그대로 넘겨도 되는 id 일 때만 만든다.
///
/// 빈칸이나 따옴표가 든 글을 인자로 넘기려면 OS 마다 다른 규칙으로 감싸야 한다. 장치 id 에는 그런 글자가
/// 없으므로, 있으면 감싸지 않고 그 장치를 빼 버린다.
#[cfg(any(windows, test))]
pub fn connect_arguments(id: &str) -> Option<String> {
    let is_plain =
        !id.is_empty() && !id.starts_with(FLAG_PREFIX) && id.chars().all(is_plain_argument_char);
    is_plain.then(|| format!("{CONNECT_FLAG} {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: &str = "https://desk.tail1234.ts.net:7443";

    #[test]
    fn id_after_the_flag_is_the_request() {
        assert_eq!(connect_request([CONNECT_FLAG, DESK]).as_deref(), Some(DESK));
        // 다른 인자가 앞뒤에 있어도 찾는다.
        assert_eq!(
            connect_request(["--verbose", CONNECT_FLAG, DESK, "extra"]).as_deref(),
            Some(DESK)
        );
    }

    #[test]
    fn launch_without_the_flag_is_not_a_request() {
        assert_eq!(connect_request(Vec::<String>::new()), None);
        assert_eq!(connect_request(["--verbose"]), None);
        // 인자 없이 id 만 온 것은 받지 않는다.
        assert_eq!(connect_request([DESK]), None);
    }

    #[test]
    fn flag_without_an_id_is_not_a_request() {
        assert_eq!(connect_request([CONNECT_FLAG]), None);
        assert_eq!(connect_request([CONNECT_FLAG, ""]), None);
        // 뒤따르는 것이 또 다른 인자면 id 가 빠진 것이다.
        assert_eq!(connect_request([CONNECT_FLAG, "--verbose"]), None);
    }

    #[test]
    fn arguments_as_the_os_gave_them_are_read_like_text() {
        let args = ["--verbose", CONNECT_FLAG, DESK].map(OsString::from);
        assert_eq!(connect_request_os(args).as_deref(), Some(DESK));
        assert_eq!(connect_request_os(Vec::<OsString>::new()), None);
        assert_eq!(connect_request_os([OsString::from(CONNECT_FLAG)]), None);
    }

    #[cfg(unix)]
    #[test]
    fn argument_that_is_not_unicode_is_read_without_a_panic() {
        use std::os::unix::ffi::OsStringExt;

        // `std::env::args` 는 이런 인자를 만나면 패닉한다. 여기서는 대체 문자로 바꿔 읽는다.
        let broken = || OsString::from_vec(vec![b'd', 0xff, b'k']);
        // 깨진 인자가 다른 자리에 있어도 요청은 그대로 읽힌다.
        assert_eq!(
            connect_request_os([broken(), CONNECT_FLAG.into(), DESK.into()]).as_deref(),
            Some(DESK)
        );
        // 깨진 id 는 대체 문자가 든 글로 나온다. 장치 id 의 모양이 아니라서 여는 쪽이 거절한다.
        assert_eq!(
            connect_request_os([OsString::from(CONNECT_FLAG), broken()]).as_deref(),
            Some("d\u{FFFD}k")
        );
    }

    #[test]
    fn only_the_first_flag_counts() {
        const LAPTOP: &str = "https://laptop.tail1234.ts.net:7443";
        assert_eq!(
            connect_request([CONNECT_FLAG, DESK, CONNECT_FLAG, LAPTOP]).as_deref(),
            Some(DESK)
        );
    }

    #[test]
    fn arguments_written_for_a_device_read_back_as_the_same_request() {
        for id in [
            DESK,
            "http://192.168.0.10:7444",
            "http://[fd7a:115c:a1e0::1]:7444",
        ] {
            let line = connect_arguments(id).expect("인자");
            assert_eq!(line, format!("{CONNECT_FLAG} {id}"));
            // 빈칸도 따옴표도 없어서 OS 가 빈칸으로만 나눈다.
            assert_eq!(connect_request(line.split(' ')).as_deref(), Some(id));
        }
    }

    #[test]
    fn id_that_would_need_quoting_gets_no_arguments() {
        for id in [
            "",
            "http://desk local:7444",
            "http://desk\":7444",
            "http://desk\\:7444",
            "http://책상:7444",
            "--connect",
        ] {
            assert_eq!(connect_arguments(id), None, "{id}");
        }
    }
}
