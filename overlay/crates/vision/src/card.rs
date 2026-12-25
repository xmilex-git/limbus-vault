//! 테마팩을 카드 그림으로 알아본다. 이름 글씨는 팩마다 색도 장식도 달라 글자 읽기(OCR)가 자주
//! 놓치지만, 그림은 팩마다 다르다. 그림이 거의 같은 팩(4호선 두 구간 등)은 후보만 좁혀 준다.
//!
//! 무늬(`data/cards.bin`)는 `limbus-guide` 스킬의 `scripts/pack_cards.py`가 만든다.

use crate::frame::Frame;

const WIDE: usize = 16;
const TALL: usize = 28;
const SIZE: usize = WIDE * TALL * 3;
/// 칸마다 가로세로 이만큼씩 점을 본다.
const DOTS: usize = 3;

/// 카드 자리의 (너비, 높이, 매달린 데서 가운데까지). 고르는 화면의 기준 픽셀.
const PLAIN: (f32, f32, f32) = (363.0, 671.0, 339.0);
/// 익스트림 팩의 빨간 틀.
const FRAMED: (f32, f32, f32) = (379.0, 707.0, 337.0);

/// 카드가 매달려 흔들리는 각도 (라디안).
const TILTS: [f32; 9] = [0.0, -0.03, 0.03, -0.06, 0.06, -0.09, 0.09, -0.12, 0.12];

type Pattern = Vec<f32>;

struct Card {
    id: u16,
    extreme: bool,
    pattern: Pattern,
}

pub struct Cards(Vec<Card>);

/// 닮은 카드. 가장 닮은 것부터.
#[derive(Debug)]
pub struct Alike {
    pub ranked: Vec<(f32, u16)>,
    /// 익스트림 팩의 빨간 틀을 두른 카드인지. 이름이 더 아래에 있다.
    pub extreme: bool,
}

impl Alike {
    /// 그림만으로 어느 팩인지 확실한지. 다른 카드와 잘못 맞은 것은 0.76까지 나왔다.
    pub fn sure(&self) -> Option<u16> {
        let (score, id) = *self.ranked.first()?;
        let next = self.ranked.get(1).map_or(0.0, |r| r.0);
        (score >= 0.8 && score - next >= 0.08).then_some(id)
    }

    /// 그림이 거의 같은 팩들. 이름은 이 중에서만 찾는다.
    pub fn family(&self) -> Option<Vec<u16>> {
        let best = self.ranked.first()?.0;
        let close = self.ranked.iter().take_while(|r| best - r.0 < 0.08);
        (best >= 0.88).then(|| close.map(|r| r.1).collect())
    }
}

/// 돋보기 단추와 이름, 비닐의 위아래 끝은 빼고 본다.
fn covered(i: usize) -> bool {
    let u = (i % WIDE) as f32 / WIDE as f32;
    let v = (i / WIDE) as f32 / TALL as f32;
    (u > 0.55 && v < 0.22) || (0.74..0.93).contains(&v) || !(0.05..0.95).contains(&v)
}

/// 평균을 0, 크기를 1로 맞춘다. 곱해서 더하면 얼마나 닮았는지가 된다.
fn level(rgb: impl Iterator<Item = [f32; 3]>) -> Pattern {
    let seen = rgb.enumerate().filter(|(i, _)| !covered(*i));
    let mut v: Pattern = seen.flat_map(|(_, c)| c).collect();
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x -= mean);
    let size = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-3);
    v.iter_mut().for_each(|x| *x /= size);
    v
}

impl Cards {
    /// `id`는 팩 이름을 번호로 바꾼다. 모르는 이름의 카드는 버린다.
    pub fn built_in(id: impl Fn(&str) -> Option<u16>) -> Self {
        Self::parse(include_bytes!("../../../data/cards.bin"), id).expect("cards.bin이 깨짐")
    }

    fn parse(mut bytes: &[u8], id: impl Fn(&str) -> Option<u16>) -> Option<Self> {
        let mut all = Vec::new();
        while let Some((&long, rest)) = bytes.split_first() {
            let (name, rest) = rest.split_at_checked(long.into())?;
            let (&extreme, rest) = rest.split_first()?;
            let (picture, rest) = rest.split_at_checked(SIZE)?;
            bytes = rest;
            let Some(id) = id(std::str::from_utf8(name).ok()?) else {
                continue;
            };
            let rgb = picture.as_chunks::<3>().0.iter();
            all.push(Card {
                id,
                extreme: extreme == 1,
                pattern: level(rgb.map(|c| c.map(f32::from))),
            });
        }
        Some(Self(all))
    }

    /// `hook`(창 픽셀)에 매달린 카드가 어느 팩인지 본다. `scale`은 고르는 화면의 기준 크기에
    /// 곱할 배율.
    pub fn find(&self, frame: &Frame, hook: (f32, f32), scale: f32) -> Alike {
        let mut best = vec![-1.0f32; self.0.len()];
        for (extreme, shape) in [(false, PLAIN), (true, FRAMED)] {
            for tilt in TILTS {
                for lift in [-6.0, 0.0, 6.0] {
                    let sample = sample(frame, hook, scale, shape, tilt, lift);
                    let kin = self.0.iter().zip(&mut best);
                    for (card, best) in kin.filter(|(c, _)| c.extreme == extreme) {
                        let pairs = sample.iter().zip(&card.pattern);
                        *best = best.max(pairs.map(|(a, b)| a * b).sum());
                    }
                }
            }
        }
        let mut order: Vec<usize> = (0..best.len()).collect();
        order.sort_unstable_by(|a, b| best[*b].total_cmp(&best[*a]));
        Alike {
            extreme: order
                .first()
                .is_some_and(|&i| best[i] > 0.5 && self.0[i].extreme),
            ranked: order.iter().map(|&i| (best[i], self.0[i].id)).collect(),
        }
    }
}

fn sample(
    frame: &Frame,
    (hx, hy): (f32, f32),
    scale: f32,
    (wide, tall, drop): (f32, f32, f32),
    tilt: f32,
    lift: f32,
) -> Pattern {
    let (sin, cos) = tilt.sin_cos();
    let (last_x, last_y) = (frame.width as f32 - 1.0, frame.height as f32 - 1.0);
    let cells = (0..WIDE * TALL).map(|i| {
        let mut sum = [0.0; 3];
        if covered(i) {
            return sum;
        }
        for dot in 0..DOTS * DOTS {
            let part = |cell: usize, dot: usize, cells: usize| {
                (cell as f32 + (dot as f32 + 0.5) / DOTS as f32) / cells as f32 - 0.5
            };
            let x = part(i % WIDE, dot % DOTS, WIDE) * wide * scale;
            let y = (part(i / WIDE, dot / DOTS, TALL) * tall + drop + lift) * scale;
            let px = (hx + x * cos - y * sin).clamp(0.0, last_x) as usize;
            let py = (hy + x * sin + y * cos).clamp(0.0, last_y) as usize;
            let at = (py * frame.width as usize + px) * 4;
            for (sum, colour) in sum.iter_mut().zip([2, 1, 0]) {
                *sum += f32::from(frame.pixels[at + colour]);
            }
        }
        sum
    });
    level(cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 카드 무늬를 기울여 걸어 놓은 화면.
    fn hang(card: usize, tilt: f32) -> Frame {
        let mut bytes: &[u8] = include_bytes!("../../../data/cards.bin");
        let mut skip = |n: usize| {
            let (a, b) = bytes.split_at(n);
            bytes = b;
            a
        };
        for _ in 0..card {
            let n = skip(1)[0];
            skip(usize::from(n) + 1 + SIZE);
        }
        let n = skip(1)[0];
        skip(n.into());
        let (w, h, drop) = if skip(1)[0] == 1 { FRAMED } else { PLAIN };
        let picture = skip(SIZE);
        let (width, height) = (600usize, 760usize);
        let mut pixels = vec![10; width * height * 4];
        let (sin, cos) = tilt.sin_cos();
        for y in 0..height {
            for x in 0..width {
                let (dx, dy) = (x as f32 - 300.0, y as f32 - 20.0);
                let u = (dx * cos + dy * sin) / w + 0.5;
                let v = (dy * cos - dx * sin - drop) / h + 0.5;
                if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                    let cell = (v * TALL as f32) as usize * WIDE + (u * WIDE as f32) as usize;
                    for c in 0..3 {
                        pixels[(y * width + x) * 4 + c] = picture[cell * 3 + 2 - c];
                    }
                }
            }
        }
        Frame {
            width: width as u32,
            height: height as u32,
            pixels,
        }
    }

    #[test]
    fn every_card_is_known_even_when_it_swings() {
        let count = std::cell::Cell::new(0);
        let cards = Cards::built_in(|_| Some(count.replace(count.get() + 1)));
        for (i, card) in cards.0.iter().enumerate() {
            let tilt = [-0.1, 0.05, 0.0][i % 3];
            let found = cards.find(&hang(i, tilt), (300.0, 20.0), 1.0);
            assert_eq!(found.ranked[0].1, card.id, "{i}");
            assert_eq!(found.extreme, card.extreme, "{i}");
        }
    }

    #[test]
    fn an_empty_place_is_no_card() {
        let cards = Cards::built_in(|_| Some(0));
        let blank = Frame {
            width: 600,
            height: 760,
            pixels: vec![12; 600 * 760 * 4],
        };
        let found = cards.find(&blank, (300.0, 20.0), 1.0);
        assert!(found.sure().is_none() && found.family().is_none() && !found.extreme);
    }
}
