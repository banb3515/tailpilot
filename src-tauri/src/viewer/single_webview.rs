//! 모바일의 `main` WebView 하나가 갈 수 있는 곳을 정하는 규칙 (`docs/ARCHITECTURE.md` 3·7절).
//!
//! 앱 상태를 쓰지 않는 순수 함수만 둔다. 모바일에서만 쓰이지만 데스크톱에서 테스트로 확인한다.

use tauri::Url;

/// Tauri 가 Android 에서 앱에 든 화면을 내주는 출처. 기본은 `http` 이고,
/// 창을 `use_https_scheme` 으로 만들면 `https` 다.
const BUNDLED_ORIGINS: [&str; 2] = ["http://tauri.localhost", "https://tauri.localhost"];
/// 웹 주소가 아니어도 막지 않는 형식. `about:blank` 와, iOS 에서 앱에 든 화면이 쓰는 `tauri:` 다.
const INTERNAL_SCHEMES: [&str; 2] = ["about", "tauri"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    /// 목록 화면이거나 지금 열어 둔 호스트다.
    Allow,
    /// 다른 웹 주소다. 기본 브라우저로 넘긴다.
    External,
    /// 웹 주소가 아니다(`intent:`, `tel:`, `content:` 등). 열지 않는다.
    Block,
}

/// 목록 화면이 뜨는 출처. 개발 서버 주소는 개발 빌드에서만 넣는다.
/// 배포 빌드에서는 그 주소(보통 `localhost`)에 이 기기의 다른 앱이 페이지를 띄울 수 있어서다.
pub fn home_origins(dev_url: Option<&Url>, is_dev: bool) -> Vec<String> {
    let dev_origin = dev_url
        .filter(|_| is_dev)
        .map(|url| url.origin().ascii_serialization());
    BUNDLED_ORIGINS
        .iter()
        .map(|origin| (*origin).to_string())
        .chain(dev_origin)
        .collect()
}

/// `target` 으로 가려는 탐색을 어떻게 할지 정한다.
/// `viewer_origin` 은 지금 열어 둔 호스트의 출처이고, 목록 화면만 떠 있으면 `None` 이다.
pub fn judge(target: &Url, home_origins: &[String], viewer_origin: Option<&str>) -> Navigation {
    if !matches!(target.scheme(), "http" | "https") {
        return if INTERNAL_SCHEMES.contains(&target.scheme()) {
            Navigation::Allow
        } else {
            Navigation::Block
        };
    }
    let origin = target.origin();
    if home_origins.contains(&origin.ascii_serialization()) {
        return Navigation::Allow;
    }
    let is_viewer = viewer_origin
        .and_then(|viewer| Url::parse(viewer).ok())
        .is_some_and(|viewer| viewer.origin() == origin);
    if is_viewer {
        Navigation::Allow
    } else {
        Navigation::External
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWER_ORIGIN: &str = "https://desk.tail1234.ts.net:7443";
    const DEV_SERVER: &str = "http://localhost:1420/";

    fn url(text: &str) -> Url {
        Url::parse(text).expect("주소")
    }

    /// 배포 빌드에서의 판단. 설정에는 개발 서버 주소가 그대로 남아 있다.
    fn judge_in_release(target: &str, viewer_origin: Option<&str>) -> Navigation {
        let home = home_origins(Some(&url(DEV_SERVER)), false);
        judge(&url(target), &home, viewer_origin)
    }

    #[test]
    fn home_origins_include_dev_server_only_in_dev_builds() {
        let dev_url = url("http://192.168.0.10:1420/");
        let bundled = ["http://tauri.localhost", "https://tauri.localhost"];
        assert_eq!(home_origins(Some(&dev_url), false), bundled);
        assert_eq!(home_origins(None, true), bundled);
        assert_eq!(
            home_origins(Some(&dev_url), true),
            [bundled[0], bundled[1], "http://192.168.0.10:1420"]
        );
    }

    #[test]
    fn allows_launcher_and_opened_host_only() {
        assert_eq!(
            judge_in_release("http://tauri.localhost/", None),
            Navigation::Allow
        );
        for target in [
            "https://desk.tail1234.ts.net:7443/",
            "https://desk.tail1234.ts.net:7443/display/1",
        ] {
            assert_eq!(
                judge_in_release(target, Some(VIEWER_ORIGIN)),
                Navigation::Allow,
                "{target}"
            );
            // 열어 둔 호스트가 없으면 같은 주소도 밖으로 넘긴다.
            assert_eq!(
                judge_in_release(target, None),
                Navigation::External,
                "{target}"
            );
        }
        assert_eq!(
            judge_in_release("https://other.tail1234.ts.net:7443/", Some(VIEWER_ORIGIN)),
            Navigation::External
        );
    }

    #[test]
    fn scheme_port_and_userinfo_are_part_of_the_origin() {
        for target in [
            "http://desk.tail1234.ts.net:7443/",
            "https://desk.tail1234.ts.net:7444/",
            "https://desk.tail1234.ts.net:7443@example.com/",
            "http://tauri.localhost.example.com/",
            "http://tauri.localhost:8080/",
        ] {
            assert_eq!(
                judge_in_release(target, Some(VIEWER_ORIGIN)),
                Navigation::External,
                "{target}"
            );
        }
    }

    #[test]
    fn dev_server_is_the_launcher_only_in_dev_builds() {
        assert_eq!(
            judge_in_release(DEV_SERVER, Some(VIEWER_ORIGIN)),
            Navigation::External
        );
        let dev_home = home_origins(Some(&url(DEV_SERVER)), true);
        assert_eq!(judge(&url(DEV_SERVER), &dev_home, None), Navigation::Allow);
    }

    #[test]
    fn blocks_non_web_schemes_except_internal_ones() {
        assert_eq!(judge_in_release("about:blank", None), Navigation::Allow);
        assert_eq!(
            judge_in_release("tauri://localhost/", None),
            Navigation::Allow
        );
        for target in [
            "intent://scan/#Intent;scheme=zxing;end",
            "tel:0123456789",
            "content://app.tailpilot.fileprovider/my_cache_images/x",
            "file:///sdcard/x.html",
            "data:text/html,x",
            "javascript:void(0)",
        ] {
            assert_eq!(
                judge_in_release(target, Some(VIEWER_ORIGIN)),
                Navigation::Block,
                "{target}"
            );
        }
    }
}
