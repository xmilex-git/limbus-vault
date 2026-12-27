//! 화면 종류를 글자를 읽지 않고 가린다.
//!
//! 제목은 화면마다 늘 같은 자리에 같은 모양으로 나온다. 그 자리를 작은 흑백 무늬로 줄여
//! 미리 만들어 둔 무늬와 비교하면 OCR보다 훨씬 싸다. 애매할 때만 OCR로 넘긴다.
//! 무늬(`data/titles.bin`)는 `replay <폴더> --learn`이 모은 화면에서 만든다.

use std::ops::Range;

use crate::frame::{Area, Frame};
use crate::layout::{Layout, observe_tab};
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

/// 와이드 화면에서 제목 윗부분이 잘려도 이만큼까지는 남은 줄로 알아본다.
const CUT: usize = H * 5 / 12;

/// 가운데 맞춘 제목은 층 숫자의 너비에 따라 좌우로 밀린다. 잘린 제목은 이만큼씩 옮겨 가며 본다.
const SWAY: [i32; 6] = [-8, -4, 0, 4, 8, 12];

/// 지도 제목 「1층 탐사 중」은 왼쪽 맞춤이라, 숫자가 넓거나 두 자리면 뒤의 글자가 이만큼까지 오른쪽으로 밀린다.
/// 무늬는 1층에서 뽑았다.
const PUSHED: [(i32, i32); 15] = {
    let mut all = [(0, 0); 15];
    let mut i = 0;
    while i < all.len() {
        all[i].0 = i as i32 * 4;
        i += 1;
    }
    all
};

/// 그 자리에서 `(right, down)`(기준 좌표)만큼 옮긴 곳의 픽셀 자리.
fn place(layout: &Layout, spot: &Spot, (right, down): (i32, i32)) -> Area {
    let mut area = spot.area;
    area.x += right;
    area.y += down;
    let mut area = layout.area(area);
    if spot.pinned {
        area.y -= layout.top.round() as i32;
    }
    area
}

/// 그 자리의 무늬. 밋밋한 자리면 `None`.
pub fn look(frame: &Frame, layout: &Layout, spot: &Spot, by: (i32, i32)) -> Option<Pattern> {
    let area = place(layout, spot, by);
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
    sample(frame, area)
}

/// 아는 무늬와 얼마나 닮았는지.
fn alike(
    frame: &Frame,
    layout: &Layout,
    spot: &Spot,
    by: (i32, i32),
    known: &Pattern,
) -> Option<f32> {
    if spot.kind == Kind::Observe && by.1 != 0 {
        let clear = above_tabs(spot, by);
        return (H / 2..H)
            .contains(&clear)
            .then_some(())
            .and_then(|()| look(frame, layout, spot, by))
            .map(|p| compare_rows(known, &p, 0..clear));
    }
    let whole = look(frame, layout, spot, by).map(|p| compare(known, &p));
    // 16:9보다 납작한 화면만 위가 잘린다.
    let cut = if layout.top < 0.0 {
        cut_of(frame, place(layout, spot, by))
    } else {
        0
    };
    if cut == 0 || cut > CUT {
        return whole;
    }
    let left = SWAY.iter().filter_map(|right| {
        let area = place(layout, spot, (by.0 + right, by.1));
        sample(frame, area).map(|p| compare_rows(known, &p, cut..H))
    });
    whole.into_iter().chain(left).max_by(f32::total_cmp)
}

/// 화면 밖이거나 까만 띠에 들어간 무늬 줄 수.
fn cut_of(frame: &Frame, area: Area) -> usize {
    let gone = (dark_above(frame, area) - area.y).max(0) as usize;
    (gone * H).div_ceil(area.height as usize)
}

/// `area`의 너비에서 화면 위쪽 끝부터 이어진 까만 줄이 끝나는 높이. 띠가 없으면 0이다.
pub fn dark_above(frame: &Frame, area: Area) -> i32 {
    let (wide, tall) = (frame.width as i32, frame.height as i32);
    if area.x < 0 || area.x + area.width > wide || area.y + area.height > tall {
        return 0;
    }
    let pixels = frame.pixels.as_chunks::<4>().0;
    let lit = |y: &i32| {
        let start = (y * wide + area.x) as usize;
        let row = &pixels[start..start + area.width as usize];
        row.iter().any(|p| p[0] | p[1] | p[2] != 0)
    };
    let bottom = area.y + area.height;
    (0..bottom).find(lit).unwrap_or(0)
}

/// 와이드 관측 화면에서는 키워드 칸이 제목 바로 아래까지 올라온다. 거기 안 닿는 무늬 줄 수.
fn above_tabs(spot: &Spot, by: (i32, i32)) -> usize {
    let room = observe_tab(0).y - (spot.area.y + by.1);
    (room.max(0) as usize * H / spot.area.height as usize).min(H)
}

/// `rows`줄만 줄마다 따로 비교한다. 하드 층은 화면 가장자리로 갈수록 제목이 어두워지고
/// 그 정도가 층마다 달라서, 줄끼리의 밝기 차이는 보지 않는다. 아는 무늬에 글씨가 많은 줄일수록 크게 친다.
fn compare_rows(known: &Pattern, seen: &Pattern, lines: Range<usize>) -> f32 {
    let (mut sum, mut all) = (0.0, 0.0);
    let rows = known.as_chunks::<W>().0.iter().zip(seen.as_chunks::<W>().0);
    for (k, s) in rows.take(lines.end).skip(lines.start) {
        let mean = |r: &[f32; W]| r.iter().sum::<f32>() / W as f32;
        let (km, sm) = (mean(k), mean(s));
        let (mut both, mut kk, mut ss) = (0.0, 0.0, 0.0);
        for (k, s) in k.iter().zip(s) {
            let (k, s) = (k - km, s - sm);
            both += k * s;
            kk += k * k;
            ss += s * s;
        }
        let weight = kk.sqrt();
        sum += weight * both / (kk * ss).sqrt().max(1e-9);
        all += weight;
    }
    sum / all.max(1e-9)
}

fn sample(frame: &Frame, area: Area) -> Option<Pattern> {
    let tall = frame.height as i32;
    if area.x < 0 || area.x + area.width > frame.width as i32 {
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
        let to_top = (-layout.top / layout.scale).round() as i32;
        let scores: Vec<(f32, Kind)> = SPOTS
            .iter()
            .zip(&self.0)
            .filter_map(|(s, known)| {
                let moves: &[(i32, i32)] = match s.kind {
                    // 마우스를 올린 카드는 그 사이 어디쯤에 있다.
                    Kind::Cards => &[(0, 0), (0, 4), (0, -4), (0, -8)],
                    // 와이드 화면에서는 제목만 창 맨 위에 붙는다.
                    Kind::Observe => &[(0, 0), (0, to_top)],
                    Kind::Map => &PUSHED,
                    _ => &[(0, 0)],
                };
                let known = known.as_ref()?;
                moves
                    .iter()
                    .filter_map(|d| alike(frame, layout, s, *d, known))
                    .max_by(f32::total_cmp)
                    .map(|score| (score, s.kind))
            })
            .collect();
        match decide(&scores) {
            Guess::Unclear if layout.top < 0.0 => stands_out(&scores),
            guess => guess,
        }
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

/// 제목이 잘린 납작한 화면. 점수는 낮아도 하나만 닮았으면 그 화면이다.
fn stands_out(scores: &[(f32, Kind)]) -> Guess {
    const LIKELY: f32 = 0.76;
    const APART: f32 = 0.2;
    let best = scores.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0));
    match best {
        Some((best, kind))
            if best >= LIKELY && scores.iter().all(|(s, k)| *k == kind || best - s >= APART) =>
        {
            Guess::Sure(kind)
        }
        _ => Guess::Unclear,
    }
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

    /// 3440×1440에서 위 35줄이 띠에 잘리고, 남은 제목도 위로 갈수록 어두운 테마팩 화면.
    fn wide_packs(titles: &Titles, kept: f32, right: i32) -> Frame {
        let (w, h) = (3440u32, 1440u32);
        let at = SPOTS.iter().position(|s| s.kind == Kind::Packs).unwrap();
        let known = titles.0[at].unwrap();
        let area = place(&Layout::new(w, h), &SPOTS[at], (right, 0));
        let mut pixels = vec![0; (w * h * 4) as usize];
        for y in 35..h as i32 {
            for x in 0..w as i32 {
                let (u, v) = (x - area.x, y - area.y);
                let title = (0..area.width).contains(&u) && (0..area.height).contains(&v);
                let light = if title {
                    let (i, j) = (u as usize * W / area.width as usize, v as usize * H);
                    let fade = (0.5 + (y - 35) as f32 / 120.0).min(1.0);
                    20.0 + (known[j / area.height as usize * W + i] * 2500.0 + 60.0) * fade * kept
                } else {
                    20.0
                };
                let p = ((y * w as i32 + x) * 4) as usize;
                pixels[p..p + 3].fill(light.clamp(1.0, 255.0) as u8);
            }
        }
        Frame {
            width: w,
            height: h,
            pixels,
        }
    }

    #[test]
    fn a_title_cut_by_a_wide_screen_is_still_known() {
        let titles = Titles::built_in();
        let guess = |f: &Frame| titles.find(f, &Layout::new(f.width, f.height));
        for right in [0, 4, 10] {
            let packs = wide_packs(&titles, 1.0, right);
            assert_eq!(guess(&packs), Guess::Sure(Kind::Packs), "{right}");
        }
        assert_eq!(guess(&wide_packs(&titles, 0.0, 0)), Guess::Nothing);
    }

    #[test]
    fn only_a_clear_winner_stands_out() {
        let lone = [(0.8, Kind::Packs), (0.5, Kind::Shop)];
        assert_eq!(stands_out(&lone), Guess::Sure(Kind::Packs));
        let close = [(0.8, Kind::Packs), (0.7, Kind::Shop)];
        assert_eq!(stands_out(&close), Guess::Unclear);
        assert_eq!(stands_out(&[(0.7, Kind::Packs)]), Guess::Unclear);
    }

    #[test]
    fn every_spot_has_a_pattern() {
        assert!(Titles::built_in().0.iter().all(Option::is_some));
    }
}
