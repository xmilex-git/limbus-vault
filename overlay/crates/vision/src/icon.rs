//! 기프트 아이콘 맞추기. 이름이 안 적힌 격자(기프트 목록, 합성, 관측, 팩 보너스)에 쓴다.
//!
//! 아이콘마다 투명하지 않은 점만 골라 화면과 비교한다. 바탕 무늬나 흐리게 덮인 정도는
//! 결과에 거의 영향을 주지 않는다.

use std::borrow::Cow;

use guide::names::Match;

use crate::frame::Frame;

const SIDE: usize = 16;
const POINTS: usize = SIDE * SIDE;
const FEATURE: usize = POINTS * 4;
/// 아이콘 뒤에 깔린 칸 바탕의 평균 색 (RGB).
const BACK: [f32; 3] = [42.0, 35.0, 31.0];

pub struct Icons {
    /// `pack/icons.bin` 그대로. 형식은 packer의 `icons.rs`에 있다.
    bytes: Cow<'static, [u8]>,
    count: usize,
    /// 아이콘마다 (투명도 합, 평균, 1/크기).
    stats: Vec<(f32, f32, f32)>,
}

/// 화면에서 잘라 16×16으로 줄인 칸.
struct Sample([[f32; 3]; POINTS]);

/// 등급 숫자(왼쪽 위)와 키워드 표시(오른쪽 아래)가 덮는 자리는 빼고 본다.
const fn covered(i: usize) -> bool {
    let (x, y) = (i % SIDE, i / SIDE);
    (x < 4 && y < 5) || (x > 11 && y > 10)
}

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

impl Icons {
    pub fn parse(bytes: impl Into<Cow<'static, [u8]>>) -> Option<Self> {
        let bytes = bytes.into();
        (bytes.get(..4)? == b"GDIC").then_some(())?;
        let count = number(&bytes, 4)?;
        let table = count.checked_mul(FEATURE)?.checked_add(8)?;
        let images = table + (count + 1) * 4;
        let mut last = 0;
        for i in 0..=count {
            let offset = number(&bytes, table + i * 4)?;
            (offset >= last).then_some(())?;
            last = offset;
        }
        (images + last == bytes.len()).then_some(())?;
        let stats = bytes[8..table]
            .as_chunks::<FEATURE>()
            .0
            .iter()
            .map(|f| stats(f))
            .collect();
        Some(Self {
            bytes,
            count,
            stats,
        })
    }

    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// 화면에 그릴 48×48 PNG.
    pub fn png(&self, id: u16) -> &[u8] {
        let table = 8 + self.count * FEATURE;
        let images = table + (self.count + 1) * 4;
        let at = |i: usize| images + number(&self.bytes, table + i * 4).unwrap_or(0);
        &self.bytes[at(id.into())..at(usize::from(id) + 1)]
    }

    /// 가운데가 `(cx, cy)`이고 한 변이 `size`픽셀쯤인 아이콘이 무엇인지 본다.
    /// `allowed`가 거짓인 기프트는 후보에서 뺀다.
    pub fn find(
        &self,
        frame: &Frame,
        (cx, cy): (f32, f32),
        size: f32,
        allowed: impl Fn(u16) -> bool,
    ) -> Option<Match> {
        let ranked = self.ranked(frame, (cx, cy), size, allowed)?;
        let (score, id) = *ranked.first()?;
        Some(Match {
            id,
            score,
            margin: score - ranked.get(1).map_or(0.0, |r| r.0),
        })
    }

    /// 닮은 순서로 `n`개까지. 잘못 읽은 칸을 사용자가 고칠 때 보기로 쓴다.
    pub fn nearest(&self, frame: &Frame, centre: (f32, f32), size: f32, n: usize) -> Vec<u16> {
        let ranked = self.ranked(frame, centre, size, |_| true);
        let ids = ranked.unwrap_or_default().into_iter().map(|r| r.1);
        ids.take(n).collect()
    }

    /// 닮은 정도와 번호. 좋은 것부터 24개까지.
    fn ranked(
        &self,
        frame: &Frame,
        (cx, cy): (f32, f32),
        size: f32,
        allowed: impl Fn(u16) -> bool,
    ) -> Option<Vec<(f32, u16)>> {
        let centre = Sample::take(frame, cx, cy, size)?;
        // 먼저 제자리에서 후보를 추리고, 후보만 조금씩 움직여 가며 다시 본다.
        let mut ranked: Vec<(f32, u16)> = (0..self.count as u16)
            .filter(|i| allowed(*i))
            .map(|i| (self.score(&centre, i), i))
            .collect();
        let best_first = |a: &(f32, u16), b: &(f32, u16)| b.0.total_cmp(&a.0);
        ranked.sort_unstable_by(best_first);
        ranked.truncate(24);
        let mut whole = [-1.0f32; 24];
        let step = size * 0.035;
        for scale in [0.93, 1.0, 1.07] {
            for i in 0..9 {
                let (dx, dy) = ((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0);
                let Some(s) = Sample::take(frame, cx + dx * step, cy + dy * step, size * scale)
                else {
                    continue;
                };
                for (score, id) in &mut ranked {
                    *score = score.max(self.score(&s, *id));
                }
                // 모양 안쪽만 보면 작은 아이콘이 큰 아이콘의 일부와 닮아 보인다. 바깥이 비었는지도 본다.
                for ((_, id), whole) in ranked.iter().zip(&mut whole) {
                    *whole = whole.max(self.whole(&s, *id));
                }
            }
        }
        for ((score, _), whole) in ranked.iter_mut().zip(whole) {
            *score = *score * 0.7 + whole * 0.3;
        }
        ranked.sort_unstable_by(best_first);
        Some(ranked)
    }

    /// 투명도를 무게로 한 상관계수 (-1~1).
    fn score(&self, sample: &Sample, id: u16) -> f32 {
        let (weight, mean, scale) = self.stats[usize::from(id)];
        let feature = &self.bytes[8 + usize::from(id) * FEATURE..][..FEATURE];
        let (mut sum, mut square, mut cross) = (0.0f32, 0.0f32, 0.0f32);
        for (i, (p, s)) in feature.as_chunks::<4>().0.iter().zip(&sample.0).enumerate() {
            if covered(i) {
                continue;
            }
            let w = f32::from(p[3]);
            let [r, g, b] = *s;
            sum += w * (r + g + b);
            square += w * (r * r + g * g + b * b);
            cross += w
                * (r * (f32::from(p[0]) - mean)
                    + g * (f32::from(p[1]) - mean)
                    + b * (f32::from(p[2]) - mean));
        }
        let spread = square - sum * sum / weight;
        // 거의 한 색인 칸은 아이콘이 아니다. 점마다 평균 4쯤은 달라야 한다.
        if spread < weight * 16.0 {
            return 0.0;
        }
        cross * scale / spread.sqrt()
    }

    /// 바탕까지 칠한 그림과의 상관계수.
    fn whole(&self, sample: &Sample, id: u16) -> f32 {
        let feature = &self.bytes[8 + usize::from(id) * FEATURE..][..FEATURE];
        let (mut n, mut a, mut b, mut aa, mut bb, mut ab) = (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, (p, s)) in feature.as_chunks::<4>().0.iter().zip(&sample.0).enumerate() {
            if covered(i) {
                continue;
            }
            let w = f32::from(p[3]) / 255.0;
            for c in 0..3 {
                let (x, y) = (s[c], f32::from(p[c]) * w + BACK[c] * (1.0 - w));
                n += 1.0;
                a += x;
                b += y;
                aa += x * x;
                bb += y * y;
                ab += x * y;
            }
        }
        (ab - a * b / n) / ((aa - a * a / n) * (bb - b * b / n)).sqrt().max(1.0)
    }
}

fn stats(feature: &[u8]) -> (f32, f32, f32) {
    let points = || {
        feature
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| !covered(*i))
            .flat_map(|(_, p)| (0..3).map(|c| (f32::from(p[3]), f32::from(p[c]))))
    };
    let weight = points().map(|(w, _)| w).sum::<f32>().max(1.0);
    let mean = points().map(|(w, v)| w * v).sum::<f32>() / weight;
    let spread = points().map(|(w, v)| w * (v - mean).powi(2)).sum::<f32>();
    (weight, mean, 1.0 / spread.sqrt().max(1.0))
}

/// 이만하면 맞다고 본다. 틀린 후보는 대개 0.6 아래에 머문다.
pub fn sure(m: &Match) -> bool {
    (m.score >= 0.7 && m.margin >= 0.05) || (m.score >= 0.6 && m.margin >= 0.1)
}

impl Sample {
    fn take(frame: &Frame, cx: f32, cy: f32, size: f32) -> Option<Self> {
        let (left, top, step) = (cx - size / 2.0, cy - size / 2.0, size / SIDE as f32);
        if left < 0.0
            || top < 0.0
            || left + size >= frame.width as f32
            || top + size >= frame.height as f32
        {
            return None;
        }
        let stride = frame.width as usize * 4;
        let mut points = [[0.0; 3]; POINTS];
        for (i, point) in points.iter_mut().enumerate() {
            // 칸 안의 3×3 점 평균.
            for s in 0..9 {
                let x = left + ((i % SIDE) as f32 + ((s % 3) as f32 + 0.5) / 3.0) * step;
                let y = top + ((i / SIDE) as f32 + ((s / 3) as f32 + 0.5) / 3.0) * step;
                let at = y as usize * stride + x as usize * 4;
                for (c, v) in point.iter_mut().enumerate() {
                    *v += f32::from(frame.pixels[at + 2 - c]) / 9.0;
                }
            }
        }
        Some(Self(points))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 무늬가 다른 아이콘 셋을 만들고, 하나를 어둡게 해서 화면에 그려 찾아본다.
    #[test]
    fn finds_a_dimmed_icon() {
        let mut bytes = b"GDIC".to_vec();
        bytes.extend(3u32.to_le_bytes());
        let colour = |id: usize, i: usize| -> [u8; 3] {
            let (x, y) = (i % SIDE, i / SIDE);
            match id {
                0 => [(x * 16) as u8, 20, 200],
                1 => [200, (y * 16) as u8, 10],
                _ => [((x ^ y) * 16) as u8, ((x + y) * 8) as u8, 90],
            }
        };
        for id in 0..3 {
            for i in 0..POINTS {
                bytes.extend(colour(id, i));
                bytes.push(255);
            }
        }
        bytes.extend([0u8; 16]);
        let icons = Icons::parse(bytes).unwrap();

        let mut frame = Frame {
            width: 200,
            height: 200,
            pixels: vec![10; 200 * 200 * 4],
        };
        for y in 0..64 {
            for x in 0..64 {
                let c = colour(2, y / 4 * SIDE + x / 4);
                let at = ((y + 50) * 200 + x + 50) * 4;
                for k in 0..3 {
                    frame.pixels[at + 2 - k] = c[k] / 3 + 15;
                }
            }
        }
        let m = icons.find(&frame, (83.0, 81.0), 64.0, |_| true).unwrap();
        assert_eq!(m.id, 2);
        assert!(sure(&m), "{} {}", m.score, m.margin);
        assert!(
            icons
                .find(&frame, (150.0, 20.0), 30.0, |_| true)
                .unwrap()
                .score
                < 0.1
        );
        assert!(icons.find(&frame, (2.0, 2.0), 64.0, |_| true).is_none());
        assert_eq!(icons.png(1), b"");
        assert!(Icons::parse(b"GDIC\xff\xff\xff\xff".to_vec()).is_none());
    }
}
