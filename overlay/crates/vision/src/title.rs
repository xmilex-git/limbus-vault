//! 화면 종류를 글자를 읽지 않고 가린다.
//!
//! 제목은 화면마다 늘 같은 자리에 같은 모양으로 나온다. 그 자리를 작은 흑백 무늬로 줄여
//! 미리 만들어 둔 무늬와 비교하면 OCR보다 훨씬 싸다. 애매할 때만 OCR로 넘긴다.
//! 무늬(`data/titles.bin`)는 `replay <폴더> --learn`이 모은 화면에서 만든다.

use crate::frame::{Area, Frame};
use crate::layout::Layout;
use crate::screen::Kind;

const W: usize = 64;
const H: usize = 12;
pub const SIZE: usize = W * H;

pub struct Spot {
    pub kind: Kind,
    area: Area,
    /// 창 맨 위에 붙는 자리인지. 아니면 가운데에 붙는다.
    pinned: bool,
}

const fn spot(kind: Kind, x: i32, y: i32, width: i32, height: i32) -> Spot {
    Spot {
        kind,
        area: Area::new(x, y, width, height),
        pinned: matches!(kind, Kind::Map),
    }
}

pub const SPOTS: [Spot; 21] = [
    spot(Kind::Formation, 2140, 206, 150, 52),
    spot(Kind::StartKeyword, 1560, 245, 440, 84),
    spot(Kind::Observe, 280, 40, 440, 100),
    spot(Kind::Packs, 1010, 145, 540, 105),
    spot(Kind::PackObserve, 640, 185, 380, 72),
    // 카드가 홀수 장일 때와 짝수 장일 때 글씨 자리가 다르고, 고른 카드는 조금 커지면서 떠오른다.
    spot(Kind::Cards, 1290, 264, 224, 48),
    spot(Kind::Cards, 1025, 264, 224, 48),
    spot(Kind::Cards, 1290, 251, 233, 50),
    spot(Kind::Cards, 1025, 251, 233, 50),
    spot(Kind::Acquired, 440, 285, 700, 90),
    spot(Kind::Map, 70, 160, 340, 90),
    spot(Kind::GiftList, 1010, 145, 540, 105),
    spot(Kind::Event, 1390, 172, 260, 100),
    spot(Kind::Shop, 1310, 246, 350, 44),
    spot(Kind::Buy, 860, 266, 480, 70),
    spot(Kind::Fuse, 1010, 145, 540, 105),
    spot(Kind::Upgrade, 1010, 145, 540, 105),
    spot(Kind::Sell, 1010, 145, 540, 105),
    spot(Kind::Keyword, 740, 150, 680, 104),
    // 제목에는 수감자 이름이 들어 있어 매번 다르다. 첫 카드의 "적당한 비용을 치룬다."는 늘 같다.
    spot(Kind::SkillSwap, 372, 342, 404, 54),
    spot(Kind::BattleReward, 960, 150, 640, 104),
];

/// 평균 0, 크기 1로 맞춘 밝기 무늬.
pub type Pattern = [f32; SIZE];

/// 그 자리에서 `(right, down)`(기준 좌표)만큼 옮긴 곳의 무늬. 밋밋한 자리면 `None`.
pub fn look(
    frame: &Frame,
    layout: &Layout,
    spot: &Spot,
    (right, down): (i32, i32),
) -> Option<Pattern> {
    let mut area = spot.area;
    area.x += right;
    area.y += down;
    let mut area = layout.area(area);
    if spot.pinned {
        area.y -= layout.top.round() as i32;
    }
    // 가로로 긴 창에서는 제목 칸의 빈 가장자리가 조금 잘린다. 그만큼은 가장자리 색으로 채운다.
    let (wide, tall) = (frame.width as i32, frame.height as i32);
    let spare = area.height / 7;
    if area.x < 0
        || area.y < -spare
        || area.x + area.width > wide
        || area.y + area.height > tall + spare
    {
        return None;
    }
    let mut p = [0.0; SIZE];
    let (sx, sy) = (area.width as f32 / W as f32, area.height as f32 / H as f32);
    for (i, v) in p.iter_mut().enumerate() {
        let (left, top) = (
            area.x as f32 + (i % W) as f32 * sx,
            area.y as f32 + (i / W) as f32 * sy,
        );
        for s in 0..16 {
            let x = left + ((s % 4) as f32 + 0.5) / 4.0 * sx;
            let y = top + ((s / 4) as f32 + 0.5) / 4.0 * sy;
            let y = y.clamp(0.0, tall as f32 - 1.0);
            let at = (y as usize * frame.width as usize + x as usize) * 4;
            let [b, g, r] = [0, 1, 2].map(|c| f32::from(frame.pixels[at + c]));
            *v += (r + g + b) / 48.0;
        }
    }
    (normalise(&mut p) > 8.0).then_some(p)
}

/// 점 하나의 평균적인 밝기 차이를 돌려준다.
pub fn normalise(p: &mut Pattern) -> f32 {
    let mean = p.iter().sum::<f32>() / SIZE as f32;
    let size = p.iter().map(|v| (v - mean).powi(2)).sum::<f32>().sqrt();
    p.iter_mut().for_each(|v| *v = (*v - mean) / size.max(1e-6));
    size / (SIZE as f32).sqrt()
}

pub fn compare(a: &Pattern, b: &Pattern) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// 미리 만들어 둔 무늬들. `SPOTS` 차례대로 점마다 1바이트.
pub struct Titles(Vec<Option<Pattern>>);

impl Titles {
    pub fn built_in() -> Self {
        Self::parse(include_bytes!("../../../data/titles.bin"))
    }

    fn parse(bytes: &[u8]) -> Self {
        let mut all: Vec<Option<Pattern>> = bytes
            .as_chunks::<SIZE>()
            .0
            .iter()
            .map(|b| {
                let mut p = [0.0; SIZE];
                for (v, b) in p.iter_mut().zip(b) {
                    *v = f32::from(*b);
                }
                (normalise(&mut p) > 1.0).then_some(p)
            })
            .collect();
        all.resize(SPOTS.len(), None);
        Self(all)
    }

    pub fn find(&self, frame: &Frame, layout: &Layout) -> Guess {
        let scores: Vec<(f32, Kind)> = SPOTS
            .iter()
            .zip(&self.0)
            .filter_map(|(s, known)| {
                // 마우스를 올린 카드는 그 사이 어디쯤에 있다.
                let moves: &[(i32, i32)] = match s.kind {
                    Kind::Cards => &[(0, 0), (0, 4), (0, -4), (0, -8)],
                    _ => &[(0, 0)],
                };
                let known = known.as_ref()?;
                moves
                    .iter()
                    .filter_map(|d| Some(compare(known, &look(frame, layout, s, *d)?)))
                    .max_by(f32::total_cmp)
                    .map(|score| (score, s.kind))
            })
            .collect();
        decide(&scores)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Guess {
    Sure(Kind),
    /// 아는 제목이 하나도 없다. 전투나 로딩 화면이다.
    Nothing,
    /// 닮긴 했는데 확실하지 않다. OCR로 확인해야 한다.
    Unclear,
}

fn decide(scores: &[(f32, Kind)]) -> Guess {
    // 실제 화면에서 맞는 제목은 0.87 이상, 엉뚱한 제목은 (끝 글자만 다른 것을 빼면) 0.72 이하였다.
    const SURE: f32 = 0.85;
    const NOTHING: f32 = 0.6;
    // 이 창들은 다른 화면 위에 뜨고, 아래 화면 제목이 그대로 비친다.
    for popup in [Kind::Acquired, Kind::Buy] {
        if scores.iter().any(|(s, k)| *k == popup && *s >= SURE) {
            return Guess::Sure(popup);
        }
    }
    let Some((best, kind)) = scores.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)) else {
        return Guess::Nothing;
    };
    let second = scores
        .iter()
        .filter(|(_, k)| *k != kind)
        .fold(0.0f32, |m, (s, _)| m.max(*s));
    if best < NOTHING {
        Guess::Nothing
    } else if best >= SURE && best - second >= 0.02 {
        Guess::Sure(kind)
    } else {
        Guess::Unclear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_wins_over_the_screen_behind_it() {
        let scores = [(0.99, Kind::BattleReward), (0.96, Kind::Acquired)];
        assert_eq!(decide(&scores), Guess::Sure(Kind::Acquired));
    }

    #[test]
    fn close_or_weak_scores_go_to_ocr() {
        assert_eq!(
            decide(&[(0.94, Kind::Sell), (0.93, Kind::Upgrade)]),
            Guess::Unclear
        );
        assert_eq!(decide(&[(0.7, Kind::Shop)]), Guess::Unclear);
        assert_eq!(decide(&[(0.4, Kind::Shop)]), Guess::Nothing);
        assert_eq!(decide(&[]), Guess::Nothing);
    }

    #[test]
    fn every_spot_has_a_pattern() {
        assert!(Titles::built_in().0.iter().all(Option::is_some));
    }
}
