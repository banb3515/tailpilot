//! 메뉴 문구와 그 언어.
//!
//! Dock 메뉴, 트레이 메뉴, 점프 목록의 글은 셸이 만든다. 첫 화면(웹)이 쓰는 규칙(`src/i18n/translate.ts` 의
//! `pickLocale`)과 같게, OS 의 화면 언어가 한국어면 한국어로, 아니면 영어로 적는다.

/// 메뉴에 쓰는 언어.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuLocale {
    Ko,
    En,
}

/// 메뉴에 나오는 문구 한 벌.
#[derive(Debug, PartialEq, Eq)]
pub struct MenuTexts {
    /// 목록 창을 여는 항목.
    pub open_launcher: &'static str,
    /// 앱을 끝내는 항목.
    pub quit: &'static str,
    /// 전체 화면인 원격 화면 창을 평소 창으로 되돌리는 항목(Windows 의 트레이 메뉴).
    pub leave_fullscreen: &'static str,
    /// 바로 연결할 장치가 없을 때 그 자리에 두는, 누를 수 없는 줄.
    pub no_devices: &'static str,
    /// 점프 목록 항목의 설명. `{name}` 자리에 장치 이름이 들어간다.
    connect_to: &'static str,
}

#[cfg(any(windows, test))]
const NAME_PLACEHOLDER: &str = "{name}";
#[cfg(any(target_os = "macos", test))]
const KOREAN: &str = "ko";
#[cfg(any(target_os = "macos", test))]
const KOREAN_WITH_REGION: &str = "ko-";

const KO: MenuTexts = MenuTexts {
    open_launcher: "TailPilot 열기",
    quit: "종료",
    leave_fullscreen: "전체 화면 끝내기",
    no_devices: "연결할 수 있는 장치가 없습니다",
    connect_to: "{name}에 연결",
};

const EN: MenuTexts = MenuTexts {
    open_launcher: "Open TailPilot",
    quit: "Quit",
    leave_fullscreen: "Exit full screen",
    no_devices: "No devices to connect to",
    connect_to: "Connect to {name}",
};

impl MenuTexts {
    /// 「<장치 이름>에 연결」.
    #[cfg(any(windows, test))]
    pub fn connect_to(&self, name: &str) -> String {
        self.connect_to.replace(NAME_PLACEHOLDER, name)
    }
}

impl MenuLocale {
    pub fn texts(self) -> &'static MenuTexts {
        match self {
            MenuLocale::Ko => &KO,
            MenuLocale::En => &EN,
        }
    }

    /// OS 의 화면 언어로 고른다. 사용자가 고른 언어 목록의 첫째이고, 첫 화면의 `navigator.language` 가 따르는 값이다.
    #[cfg(target_os = "macos")]
    pub fn detect() -> Self {
        let first = objc2_foundation::NSLocale::preferredLanguages()
            .firstObject()
            .map(|tag| tag.to_string());
        pick_locale(first.as_deref())
    }

    /// OS 의 화면 언어로 고른다. WebView2 가 따로 정해 주지 않았을 때 쓰는 값(사용자의 표시 언어)과 같다.
    #[cfg(windows)]
    pub fn detect() -> Self {
        // SAFETY: 인자도 미리 갖출 조건도 없는 조회다.
        let langid = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        if is_korean_langid(langid) {
            MenuLocale::Ko
        } else {
            MenuLocale::En
        }
    }
}

/// 언어 태그(`ko-KR`, `en-US`)로 메뉴 언어를 고른다.
///
/// 첫 화면과 같다. 한국어(`ko`, `ko-…`)면 한국어, 다른 언어면 영어이고, 언어를 알 수 없으면 한국어다.
#[cfg(any(target_os = "macos", test))]
pub fn pick_locale(tag: Option<&str>) -> MenuLocale {
    let tag = tag.map(|tag| tag.trim().to_lowercase()).unwrap_or_default();
    if tag.is_empty() {
        return MenuLocale::Ko;
    }
    if tag == KOREAN || tag.starts_with(KOREAN_WITH_REGION) {
        MenuLocale::Ko
    } else {
        MenuLocale::En
    }
}

/// Windows 의 언어 식별자(LANGID)가 한국어인가. 아래 10비트가 주 언어이고 나머지는 지역이다.
#[cfg(any(windows, test))]
pub fn is_korean_langid(langid: u16) -> bool {
    const PRIMARY_LANGUAGE_MASK: u16 = 0x03ff;
    const LANG_KOREAN: u16 = 0x12;
    langid & PRIMARY_LANGUAGE_MASK == LANG_KOREAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_tags_pick_korean() {
        for tag in ["ko", "ko-KR", "KO-kr", " ko-KR ", "ko-Kore-KR"] {
            assert_eq!(pick_locale(Some(tag)), MenuLocale::Ko, "{tag}");
        }
    }

    #[test]
    fn other_languages_pick_english() {
        for tag in ["en", "en-US", "ja-JP", "zh-Hans-CN", "kok-IN", "kor"] {
            assert_eq!(pick_locale(Some(tag)), MenuLocale::En, "{tag}");
        }
    }

    #[test]
    fn unknown_language_picks_the_default_of_the_first_screen() {
        // 첫 화면은 언어를 알 수 없을 때 한국어로 뜬다(DEFAULT_LOCALE).
        assert_eq!(pick_locale(None), MenuLocale::Ko);
        assert_eq!(pick_locale(Some("")), MenuLocale::Ko);
        assert_eq!(pick_locale(Some("   ")), MenuLocale::Ko);
    }

    #[test]
    fn windows_language_id_is_korean_whatever_its_region() {
        const KOREAN_KOREA: u16 = 0x0412;
        const ENGLISH_US: u16 = 0x0409;
        const JAPANESE: u16 = 0x0411;
        // 주 언어가 한국어이고 지역만 다른 값.
        const KOREAN_OTHER_REGION: u16 = 0x0812;
        assert!(is_korean_langid(KOREAN_KOREA));
        assert!(is_korean_langid(KOREAN_OTHER_REGION));
        assert!(!is_korean_langid(ENGLISH_US));
        assert!(!is_korean_langid(JAPANESE));
    }

    #[test]
    fn each_language_has_its_own_texts() {
        assert_eq!(MenuLocale::Ko.texts().open_launcher, "TailPilot 열기");
        assert_eq!(MenuLocale::Ko.texts().quit, "종료");
        assert_eq!(
            MenuLocale::Ko.texts().no_devices,
            "연결할 수 있는 장치가 없습니다"
        );
        assert_eq!(MenuLocale::En.texts().open_launcher, "Open TailPilot");
        assert_eq!(MenuLocale::En.texts().quit, "Quit");
        assert_eq!(
            MenuLocale::En.texts().no_devices,
            "No devices to connect to"
        );
    }

    #[test]
    fn connect_phrase_carries_the_device_name() {
        assert_eq!(MenuLocale::Ko.texts().connect_to("Desk"), "Desk에 연결");
        assert_eq!(MenuLocale::En.texts().connect_to("Desk"), "Connect to Desk");
    }
}
