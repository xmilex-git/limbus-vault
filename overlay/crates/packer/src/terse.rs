//! 노트의 해요체를 앱에서 쓰는 짧은 말투로 바꾼다. "부여해요." → "부여함."

/// 규칙대로 하면 어색한 것.
const ODD: [(&str, &str); 4] = [
    ("이에요", ""),
    ("예요", ""),
    ("올라요", "오름"),
    ("늘어요", "늘어남"),
];
const FIRST: u32 = 0xAC00;
/// 받침 ㅁ.
const M: u32 = 16;

pub fn terse(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('요') {
        let end = at + '요'.len_utf8();
        let ends = rest[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        out += &rest[..at];
        if !(ends && shorten(&mut out)) {
            out.push('요');
        }
        rest = &rest[end..];
    }
    out + rest
}

/// `out`은 "요" 바로 앞까지다. 풀이말이 아니면 거짓이고 그대로 둔다.
fn shorten(out: &mut String) -> bool {
    for (from, to) in ODD {
        if let Some(stem) = out.strip_suffix(from.trim_end_matches('요')) {
            *out = format!("{stem}{to}");
            return true;
        }
    }
    let Some(last) = out.chars().last().and_then(split) else {
        return false;
    };
    let (first, vowel, 0) = last else {
        return false;
    };
    let vowel = match (first, vowel) {
        // 없어, 맞아, 바뀌어: 어·아를 떼고 앞 글자에 붙인다.
        (11, 0 | 4) => {
            let mut chars = out.chars();
            chars.next_back();
            let Some(stem) = chars.next_back().and_then(split) else {
                return false;
            };
            *out = chars.collect();
            match stem {
                (f, v, 0) => out.push(join(f, v, M)),
                (f, v, last) => {
                    out.push(join(f, v, last));
                    out.push('음');
                }
            }
            return true;
        }
        // 해 → 함, 돼 → 됨
        (18, 1) => 0,
        (_, 10) => 11,
        // 져 → 짐, 줘 → 줌, 와 → 옴, 써 → 씀
        (_, 6) => 20,
        (_, 14) => 13,
        (_, 9) => 8,
        (_, 4) => 18,
        (_, 0) => 0,
        _ => return false,
    };
    out.pop();
    out.push(join(first, vowel, M));
    true
}

/// 한글 한 글자를 (첫소리, 가운뎃소리, 받침) 번호로.
fn split(c: char) -> Option<(u32, u32, u32)> {
    let i = (c as u32).checked_sub(FIRST).filter(|i| *i < 11_172)?;
    Some((i / 588, i % 588 / 28, i % 28))
}

fn join(first: u32, vowel: u32, last: u32) -> char {
    char::from_u32(FIRST + first * 588 + vowel * 28 + last).unwrap_or('?')
}

#[cfg(test)]
mod tests {
    use super::terse;

    #[test]
    fn endings_become_short() {
        for (from, to) in [
            (
                "파열 위력을 부여해요. 그리고 3.",
                "파열 위력을 부여함. 그리고 3.",
            ),
            ("1이 돼요.", "1이 됨."),
            ("호흡을 얻어요 (최대 3)", "호흡을 얻음 (최대 3)"),
            ("효과는 안 나와요.", "효과는 안 나옴."),
            (
                "축복으로 바뀌어요. 저주 기프트예요.",
                "축복으로 바뀜. 저주 기프트.",
            ),
            ("강제로 흐트러뜨려요.", "강제로 흐트러뜨림."),
            ("더 줘요. 켜져요. 맞아요.", "더 줌. 켜짐. 맞음."),
            ("재료 셋의 강화판이에요.", "재료 셋의 강화판."),
            ("레벨이 5 올라요.", "레벨이 5 오름."),
            ("진동 폭발을 일으켜요.", "진동 폭발을 일으킴."),
            ("담요를 써요", "담요를 씀"),
            ("담요", "담요"),
        ] {
            assert_eq!(terse(from), to);
        }
    }
}
