//! 잘못 읽힌 글자를 공식명에 맞춘다.
//!
//! 한글을 자모로 풀어서 비교하면 "녹슨 입마개"가 "녹슨 임마개"로 읽혀도 거의 같다고 본다.

/// 비교하기 좋게 다듬은 글. 띄어쓰기와 문장 부호를 버리고 자모로 푼다.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Key(Vec<char>);

impl Key {
    pub fn new(text: &str) -> Self {
        let mut out = Vec::with_capacity(text.len());
        for c in text.chars() {
            let code = c as u32;
            if (0xAC00..=0xD7A3).contains(&code) {
                let i = code - 0xAC00;
                // 초성과 받침은 같은 모양이라도 자리가 다르면 다른 글자로 본다.
                out.push(char::from_u32(0x1100 + i / 588).unwrap());
                out.push(char::from_u32(0x1161 + i % 588 / 28).unwrap());
                if i % 28 != 0 {
                    out.push(char::from_u32(0x11A7 + i % 28).unwrap());
                }
            } else if c.is_alphanumeric() {
                out.extend(c.to_lowercase());
            }
        }
        Self(out)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// 0(전혀 다름)~1(같음).
pub fn similarity(a: &Key, b: &Key) -> f32 {
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0.0;
    }
    1.0 - distance(&a.0, &b.0) as f32 / longest as f32
}

/// `needle`이 `text` 안 어딘가에 들어 있는 정도. 앞뒤에 붙은 군더더기를 봐준다.
pub fn contained(needle: &Key, text: &Key) -> f32 {
    if needle.is_empty() || text.is_empty() {
        return 0.0;
    }
    // 첫 줄을 0으로 두면 어디서 시작해도 되고, 끝 줄의 최솟값을 쓰면 어디서 끝나도 된다.
    let mut row = vec![0u16; text.len() + 1];
    for (i, n) in needle.0.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i as u16 + 1;
        for (j, t) in text.0.iter().enumerate() {
            let next = (corner + u16::from(n != t))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    let best = *row.iter().min().unwrap();
    1.0 - f32::from(best) / needle.len() as f32
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<u16> = (0..=b.len() as u16).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i as u16 + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + u16::from(x != y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    usize::from(row[b.len()])
}

/// 이름 찾기 결과.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Match {
    pub id: u16,
    pub score: f32,
    /// 2등과의 차이. 작으면 비슷한 이름이 또 있다는 뜻이다.
    pub margin: f32,
}

impl Match {
    /// 표시해도 될 만큼 확실한지. 아니면 화면에 "?"를 띄운다.
    pub fn sure(&self) -> bool {
        (self.score >= 0.8 && self.margin >= 0.02) || (self.score >= 0.6 && self.margin >= 0.12)
    }
    /// 이름이 있긴 한 칸인지. 이보다 낮으면 빈 칸이나 다른 글자로 본다.
    pub fn plausible(&self) -> bool {
        self.score >= 0.45
    }
}

/// 공식명 목록. 켤 때 한 번 만들어 계속 쓴다.
pub struct Index(Vec<Key>);

impl Index {
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        Self(names.into_iter().map(Key::new).collect())
    }

    pub fn find(&self, text: &str) -> Option<Match> {
        self.find_in(text, |_| true)
    }

    /// 비슷한 순서로 `n`개까지.
    pub fn nearest(&self, text: &str, n: usize) -> Vec<u16> {
        let key = Key::new(text);
        let mut all: Vec<(f32, u16)> = (0u16..)
            .zip(&self.0)
            .map(|(i, name)| (similarity(&key, name), i))
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().take(n).map(|a| a.1).collect()
    }

    /// `allowed`에 드는 이름 중에서만 찾는다.
    pub fn find_in(&self, text: &str, allowed: impl Fn(u16) -> bool) -> Option<Match> {
        let key = Key::new(text);
        if key.len() < 2 {
            return None;
        }
        let mut best: Option<Match> = None;
        let mut second = 0.0f32;
        for (i, name) in self.0.iter().enumerate() {
            if !allowed(i as u16) {
                continue;
            }
            let mut score = similarity(&key, name);
            // 옆의 테두리가 글자로 읽혀 붙는 일이 잦다. 온전히 들어 있으면 조금만 깎는다.
            // 테두리는 대개 영문자로 읽히니, 한글이 남으면 더 긴 다른 이름일 수 있다.
            if name.len() >= 6 && key.len() > name.len() {
                let hangul = |k: &Key| k.0.iter().filter(|c| **c >= '\u{1100}').count();
                let extra = (key.len() - name.len()) as f32 * 0.02
                    + hangul(&key).saturating_sub(hangul(name)) as f32 * 0.03;
                score = score.max(contained(name, &key) - 0.05 - extra);
            }
            match best {
                Some(b) if b.score >= score => second = second.max(score),
                _ => {
                    second = best.map_or(0.0, |b| b.score);
                    best = Some(Match {
                        id: i as u16,
                        score,
                        margin: 0.0,
                    });
                }
            }
        }
        best.map(|b| Match {
            margin: b.score - second,
            ..b
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn misread_names_still_match() {
        let names = Index::new(["황금색 항아리", "녹슨 입마개", "진동형 팔찌", "녹슨 시계침"]);
        for (read, id) in [("왕금팩항아킺", 0), ("녹슨 임마개", 1), ("진동행 팔찌", 2)]
        {
            let m = names.find(read).unwrap();
            assert_eq!(m.id, id, "{read}");
            assert!(m.sure(), "{read}: {m:?}");
        }
    }

    #[test]
    fn border_noise_around_a_name_is_ignored() {
        let names = Index::new(["사랑할 수 없는", "속하지 못하는"]);
        let m = names.find("사랑할 수 없는\\ I,L딥").unwrap();
        assert_eq!(m.id, 0);
        assert!(m.sure());
    }

    #[test]
    fn a_shorter_name_does_not_swallow_a_longer_one() {
        let names = Index::new(["안식", "안식처"]);
        assert_eq!(names.find("안식치").unwrap().id, 1);
        assert_eq!(names.find("안식").unwrap().id, 0);
    }

    #[test]
    fn unrelated_text_is_not_sure() {
        let names = Index::new(["황금색 항아리", "녹슨 입마개"]);
        assert!(!names.find("히스클리프 스킬 교체").unwrap().sure());
        assert!(names.find("1").is_none());
    }

    #[test]
    fn names_that_differ_by_one_letter_need_an_exact_read() {
        let names = Index::new(["회중시계 타입 E", "회중시계 타입 Y"]);
        let m = names.find("회중시계 타입 Y").unwrap();
        assert_eq!((m.id, m.sure()), (1, true));
    }
}
