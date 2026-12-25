//! 남이 정한 글을 화면과 저장 파일에 싣기 전에 다듬는다.
//!
//! 호스트가 알려 준 이름·플랫폼·버전, mDNS 광고의 이름, Tailscale 이 전해 준 다른 기기의 이름,
//! Viewer 페이지의 제목은 모두 다른 기기가 정한 글이다. 그대로 쓰면 줄바꿈이나 방향을 바꾸는 문자가
//! 목록과 확인 창의 문장을 흐트러뜨릴 수 있다. 그래서 받아들이는 자리마다 [`clean_display_text`] 하나를 거친다.

/// 호스트가 알려 준 표시용 글(이름, 플랫폼, 버전)로 받아들이는 최대 글자 수.
/// 이런 글은 탐색 알림과 저장 파일에 그대로 실린다. 응답 크기 한도만큼 길어지지 않게 앞부분만 남긴다.
pub const MAX_HOST_TEXT_CHARS: usize = 100;

/// 다음 글자 앞에 적으려고 미뤄 둔 것. 글자가 올 때에야 적으므로 글의 끝에는 남지 않는다.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Nothing,
    Space,
    Joiner(char),
}

/// 남이 정한 표시용 글을 다듬는다. 보이는 글자가 남지 않으면 `None` 이다(글이 없는 것과 같게 다룬다).
///
/// 1. 제어 문자(C0, C1)를 뺀다. 줄바꿈과 탭처럼 공백 구실을 하는 것은 공백으로 본다.
/// 2. 글의 방향을 바꾸는 문자와 폭 없는 공백을 뺀다.
/// 3. 연결자(U+200D)와 비연결자(U+200C)는 두 글자 사이에 바로 끼어 있을 때만 하나 남긴다.
///    이모지를 잇거나(가족, 직업) 페르시아어 같은 글의 맞춤법에 쓰이기 때문이다. 그 밖의 자리(맨 앞, 맨 끝,
///    공백 옆, 겹친 것)에서는 뺀다.
/// 4. 이어진 공백을 빈칸 하나로 줄이고 앞뒤 공백을 지운다.
/// 5. `max_chars` 글자까지만 남긴다. 잘린 끝에 빈칸이나 연결자를 남기지 않는다.
/// 6. 남은 것이 혼자서는 보이지 않는 문자뿐이면([`is_blank_looking`]) `None` 이다.
///
/// 한계: 글자는 코드 포인트로 센다. 그래서 이어 붙인 이모지나 결합 문자의 가운데에서 잘릴 수 있다.
/// 2번의 목록에 없는 보이지 않는 문자는 보이는 글자와 섞여 있으면 그대로 남는다.
pub fn clean_display_text(raw: &str, max_chars: usize) -> Option<String> {
    let mut cleaned = String::new();
    let mut kept_chars = 0usize;
    let mut pending = Pending::Nothing;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            pending = if kept_chars > 0 {
                Pending::Space
            } else {
                Pending::Nothing
            };
            continue;
        }
        if is_joiner(ch) {
            // 바로 앞에 글자가 있을 때만 미뤄 둔다. 맨 앞이나 공백 뒤의 연결자는 잇는 것이 없다.
            if kept_chars > 0 && pending == Pending::Nothing {
                pending = Pending::Joiner(ch);
            }
            continue;
        }
        if ch.is_control() || is_invisible_format(ch) {
            continue;
        }
        let needed = 1 + usize::from(pending != Pending::Nothing);
        if kept_chars + needed > max_chars {
            break;
        }
        match pending {
            Pending::Space => cleaned.push(' '),
            Pending::Joiner(joiner) => cleaned.push(joiner),
            Pending::Nothing => {}
        }
        pending = Pending::Nothing;
        cleaned.push(ch);
        kept_chars += needed;
    }
    let has_visible = cleaned.chars().any(|ch| ch != ' ' && !is_blank_looking(ch));
    has_visible.then_some(cleaned)
}

/// 폭 없는 비연결자(U+200C)와 연결자(U+200D).
fn is_joiner(ch: char) -> bool {
    matches!(ch, '\u{200C}' | '\u{200D}')
}

/// 눈에 보이지 않으면서 글의 방향을 바꾸거나 자리만 차지하는 문자. 어디에 있든 뺀다.
fn is_invisible_format(ch: char) -> bool {
    matches!(
        ch,
        // 아랍 문자 방향 표시.
        '\u{061C}'
        // 폭 없는 공백.
        | '\u{200B}'
        // 좌→우·우→좌 표시.
        | '\u{200E}'..='\u{200F}'
        // 방향 끼워 넣기와 덮어쓰기.
        | '\u{202A}'..='\u{202E}'
        // 방향 격리.
        | '\u{2066}'..='\u{2069}'
        // 폭 없는 줄바꿈 없는 공백(BOM).
        | '\u{FEFF}'
    )
}

/// 혼자서는 화면에 아무것도 그리지 않는 문자. 이런 것만 남은 글은 빈 글로 본다.
///
/// 유니코드의 Default_Ignorable_Code_Point(소프트 하이픈, 한글 채움 문자, 낱말 잇기, 그림 모양 선택,
/// 태그 문자 등)와 점자 빈칸(U+2800)이다. 보이는 글자 옆에서는 쓸모가 있는 것이 많아서(이모지의 그림 모양
/// 선택, 지역 깃발의 태그) 지우지는 않고, 글에 보이는 글자가 있는지 가릴 때만 쓴다.
fn is_blank_looking(ch: char) -> bool {
    matches!(
        ch,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: usize = 100;

    fn clean(raw: &str) -> Option<String> {
        clean_display_text(raw, LIMIT)
    }

    #[test]
    fn ordinary_names_are_kept_as_they_are() {
        for name in [
            "Desk",
            "책상 Mac",
            "Büro-PC ①",
            "LG UltraFine (5K)",
            "2.4.0",
            // 결합 문자(풀어 쓴 악센트, 풀어 쓴 한글 자모)와 이모지 꾸밈(피부색, 그림 모양 선택, 국기).
            "Ame\u{301}lie",
            "\u{1112}\u{1161}\u{11AB} PC",
            "👩🏽 PC",
            "❤\u{FE0F} Mac",
            "🇰🇷 Desk",
        ] {
            assert_eq!(clean(name).as_deref(), Some(name));
        }
    }

    #[test]
    fn joiners_between_two_characters_are_kept() {
        // 연결자(U+200D)는 이모지 여럿을 하나로 잇고, 비연결자(U+200C)는 페르시아어 같은 글에서 맞춤법의 일부다.
        // 빼면 가족·직업 이모지가 낱개로 흩어지고 글자가 잘못 이어진다.
        for name in [
            "👨\u{200D}👩\u{200D}👧 Mac",
            "🧑\u{200D}💻",
            "🏳\u{FE0F}\u{200D}🌈 Desk",
            "لپ\u{200C}تاپ",
        ] {
            assert_eq!(clean(name).as_deref(), Some(name));
        }
    }

    #[test]
    fn joiners_that_join_nothing_are_removed() {
        // 앞뒤 글자를 잇지 않는 연결자는 보이지 않는 군더더기다. 이름의 끝, 공백 옆, 겹친 것은 뺀다.
        for joiner in ['\u{200C}', '\u{200D}'] {
            let ends = format!("{joiner}Desk{joiner}");
            assert_eq!(clean(&ends).as_deref(), Some("Desk"), "{joiner:?}");
            let by_spaces = format!("Desk{joiner} {joiner}Top");
            assert_eq!(clean(&by_spaces).as_deref(), Some("Desk Top"), "{joiner:?}");
            let doubled = format!("a{joiner}{joiner}b");
            let single = format!("a{joiner}b");
            assert_eq!(clean(&doubled), Some(single), "{joiner:?}");
            let alone = format!(" {joiner}{joiner} ");
            assert_eq!(clean(&alone), None, "{joiner:?}");
        }
        // 사이에 낀 빼는 문자는 없는 셈 친다.
        assert_eq!(
            clean("a\u{200D}\u{202E}\u{0}b").as_deref(),
            Some("a\u{200D}b")
        );
    }

    #[test]
    fn cut_text_does_not_end_with_a_joiner() {
        // 연결자도 한 글자로 센다. 이을 다음 글자가 한도 밖이면 연결자도 남기지 않는다.
        assert_eq!(clean_display_text("a\u{200D}b", 2).as_deref(), Some("a"));
        assert_eq!(
            clean_display_text("a\u{200D}b", 3).as_deref(),
            Some("a\u{200D}b")
        );
    }

    #[test]
    fn control_characters_are_removed() {
        // C0, DEL, C1. 터미널 색 바꾸기처럼 화면에 보이지 않는 명령이 섞여 와도 글자만 남는다.
        assert_eq!(clean("De\u{0}sk").as_deref(), Some("Desk"));
        assert_eq!(clean("\u{1b}[31mDesk\u{7f}").as_deref(), Some("[31mDesk"));
        assert_eq!(clean("De\u{9b}sk\u{80}\u{9f}").as_deref(), Some("Desk"));
        assert_eq!(clean("De\u{1c}\u{1f}sk").as_deref(), Some("Desk"));
    }

    #[test]
    fn line_breaks_and_tabs_count_as_one_space() {
        // 줄을 바꾸는 문자를 그냥 빼면 두 낱말이 붙어 다른 이름이 된다.
        assert_eq!(clean("Desk\r\n\tTop").as_deref(), Some("Desk Top"));
        assert_eq!(clean("Desk\u{85}Top").as_deref(), Some("Desk Top"));
        assert_eq!(
            clean("Desk\u{2028}\u{2029}Top").as_deref(),
            Some("Desk Top")
        );
    }

    #[test]
    fn direction_controls_are_removed() {
        // 방향을 바꾸는 문자는 이름 뒤에 오는 문장(주소, 단추 이름)까지 뒤집어 보이게 한다.
        let controls = [
            '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ];
        for control in controls {
            let name = format!("Desk{control}top{control}");
            assert_eq!(clean(&name).as_deref(), Some("Desktop"), "{control:?}");
        }
        assert_eq!(
            clean("invoice\u{202E}fdp.exe").as_deref(),
            Some("invoicefdp.exe")
        );
    }

    #[test]
    fn zero_width_spaces_are_removed() {
        for invisible in ['\u{200B}', '\u{FEFF}'] {
            let name = format!("{invisible}Desk{invisible}top");
            assert_eq!(clean(&name).as_deref(), Some("Desktop"), "{invisible:?}");
        }
    }

    #[test]
    fn whitespace_runs_collapse_and_ends_are_trimmed() {
        assert_eq!(
            clean("  Desk \u{3000}\u{a0}  Top  ").as_deref(),
            Some("Desk Top")
        );
        // 빼는 문자를 사이에 둔 공백도 하나로 합친다.
        assert_eq!(clean("Desk \u{200B}\u{0} Top").as_deref(), Some("Desk Top"));
        assert_eq!(clean("\u{200E} Desk").as_deref(), Some("Desk"));
    }

    #[test]
    fn length_is_limited_by_characters_after_cleaning() {
        let long = "가".repeat(LIMIT * 20);
        assert_eq!(clean(&long).map(|text| text.chars().count()), Some(LIMIT));
        // 빼는 문자는 글자 수에 들지 않는다.
        let padded = format!("{}abc", "\u{0}\u{200B} ".repeat(500));
        assert_eq!(clean_display_text(&padded, 3).as_deref(), Some("abc"));
        assert_eq!(clean_display_text("abcdef", 3).as_deref(), Some("abc"));
    }

    #[test]
    fn cut_text_does_not_end_with_a_space() {
        assert_eq!(clean_display_text("ab cd", 3).as_deref(), Some("ab"));
        assert_eq!(clean_display_text("ab cd", 4).as_deref(), Some("ab c"));
    }

    #[test]
    fn nothing_left_means_no_text() {
        for empty in [
            "",
            "   ",
            "\n\t",
            "\u{200B}\u{202E}\u{0}\u{FEFF}",
            " \u{2066} ",
        ] {
            assert_eq!(clean(empty), None, "{empty:?}");
        }
        assert_eq!(clean_display_text("Desk", 0), None);
    }

    #[test]
    fn text_made_only_of_blank_looking_characters_means_no_text() {
        // 지우는 목록에 없어도 혼자서는 보이지 않는 문자가 있다(한글 채움 문자, 낱말 잇기, 그림 모양 선택 등).
        // 이런 것만으로 된 이름을 받아들이면 목록에 빈 줄처럼 보인다.
        for blank in [
            "\u{3164}",
            "\u{115F}\u{1160}",
            "\u{FFA0}",
            "\u{2060}\u{2060}",
            "\u{00AD}",
            "\u{034F}",
            "\u{2800}",
            "\u{FE0F}",
            "\u{180E}",
            "\u{E0020}\u{E007F}",
            "\u{3164} \u{2800}\u{200D}\u{3164}",
        ] {
            assert_eq!(clean(blank), None, "{blank:?}");
        }
        // 보이는 글자가 하나라도 있으면 그대로 둔다.
        assert_eq!(clean("A\u{3164}B").as_deref(), Some("A\u{3164}B"));
    }

    /// 다듬은 글이 지켜야 하는 것. 어긋나면 무엇이 어긋났는지 알려 준다.
    fn broken_rule(text: &str, max_chars: usize) -> Option<&'static str> {
        let chars: Vec<char> = text.chars().collect();
        let is_edge = |ch: &char| *ch == ' ' || is_joiner(*ch);
        if chars.len() > max_chars {
            return Some("한도보다 길다");
        }
        if chars
            .iter()
            .any(|ch| ch.is_control() || is_invisible_format(*ch))
        {
            return Some("빼야 할 문자가 남았다");
        }
        if chars.iter().any(|ch| ch.is_whitespace() && *ch != ' ') {
            return Some("빈칸이 아닌 공백이 남았다");
        }
        if chars.first().is_none_or(is_edge) || chars.last().is_none_or(is_edge) {
            return Some("비었거나 공백·연결자로 시작하거나 끝난다");
        }
        if chars
            .windows(2)
            .any(|pair| is_edge(&pair[0]) && is_edge(&pair[1]))
        {
            return Some("공백이나 연결자가 겹쳤다");
        }
        if clean_display_text(text, max_chars).as_deref() != Some(text) {
            return Some("다시 다듬으면 달라진다");
        }
        None
    }

    #[test]
    fn cleaned_text_keeps_its_rules_for_mixed_input() {
        // 빼는 문자, 공백, 연결자, 보이지 않는 문자, 보이는 글자를 정해진 순서로 섞어 넣어 본다(난수 없이 되풀이된다).
        const PALETTE: [char; 20] = [
            'a', 'Z', '가', '👩', '\u{301}', '\u{FE0F}', ' ', '\t', '\n', '\u{3000}', '\u{0}',
            '\u{9b}', '\u{202E}', '\u{2066}', '\u{200B}', '\u{FEFF}', '\u{200C}', '\u{200D}',
            '\u{3164}', '\u{2060}',
        ];
        let mut seed: u64 = 0x5EED;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            // 윗자리가 고르게 섞인다. 팔레트 크기보다 작은 값이라 변환에서 잘리지 않는다.
            ((seed >> 33) % PALETTE.len() as u64) as usize
        };
        for round in 0..4000 {
            let length = round % 24;
            let raw: String = (0..length).map(|_| PALETTE[next()]).collect();
            for max_chars in [1, 2, 3, 7, LIMIT] {
                if let Some(text) = clean_display_text(&raw, max_chars) {
                    assert_eq!(broken_rule(&text, max_chars), None, "{raw:?} -> {text:?}");
                    assert!(
                        text.chars().any(|ch| ch != ' ' && !is_blank_looking(ch)),
                        "보이는 글자가 없다: {raw:?} -> {text:?}"
                    );
                }
            }
        }
    }
}
