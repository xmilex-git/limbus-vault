//! 이벤트 화면 아래의 정신력 숫자를 읽는다. 작고 좁은 글꼴이라 글자 읽기(OCR)는 자주 틀린다.

use crate::frame::Frame;

const COLUMNS: usize = 6;
const ROWS: usize = 9;

/// 숫자마다 6×9칸이 얼마나 찼는지 (0~9). 게임 화면에서 뽑았다.
type Shape = [&'static [u8; COLUMNS]; ROWS];
#[rustfmt::skip]
const SHAPES: [Shape; 10] = [
    [b"799997", b"994499", b"991199", b"991199", b"991199", b"991199", b"991199", b"973499", b"699994"],
    [b"266999", b"977999", b"100999", b"000999", b"000999", b"000999", b"000999", b"000999", b"000999"],
    [b"699997", b"994379", b"530069", b"002479", b"279863", b"894100", b"991000", b"994333", b"799999"],
    [b"699997", b"994379", b"310069", b"007898", b"004478", b"000069", b"130069", b"994379", b"499996"],
    [b"960000", b"960002", b"960179", b"960199", b"998899", b"444599", b"000199", b"000199", b"000199"],
    [b"999999", b"994333", b"991000", b"995444", b"444599", b"000199", b"010069", b"794379", b"499996"],
    [b"799994", b"973498", b"960021", b"960000", b"998888", b"974599", b"960199", b"973499", b"699973"],
    [b"999999", b"333598", b"001793", b"004970", b"008930", b"039800", b"039800", b"039800", b"029800"],
    [b"799997", b"994499", b"991199", b"993499", b"699897", b"973299", b"960199", b"973499", b"499994"],
    [b"799994", b"970199", b"960199", b"995599", b"445899", b"000199", b"120199", b"973499", b"499994"],
];

/// 스킬 교체 화면의 숫자 (0~6). 획이 더 가는 다른 글꼴이다. 1·2·3은 게임 화면에서 뽑았고,
/// 나머지는 같은 획 굵기로 그렸다.
#[rustfmt::skip]
const THIN: [Shape; 7] = [
    [b"268862", b"893398", b"990099", b"990099", b"990099", b"990099", b"990099", b"893398", b"268862"],
    [b"002589", b"899999", b"111699", b"000699", b"000699", b"000599", b"000499", b"000499", b"000598"],
    [b"168862", b"794398", b"670099", b"000297", b"000881", b"007930", b"069400", b"497332", b"899998"],
    [b"268861", b"892397", b"660099", b"003496", b"008982", b"000198", b"660089", b"882398", b"278972"],
    [b"001992", b"004992", b"008992", b"039692", b"077592", b"293592", b"799999", b"455796", b"000592"],
    [b"699996", b"794332", b"790000", b"897796", b"781299", b"000099", b"660099", b"893397", b"268861"],
    [b"268861", b"893397", b"990066", b"995761", b"996598", b"990099", b"990099", b"893398", b"268862"],
];

const FINE: usize = 6;
type Cells = [i32; ROWS * COLUMNS];

fn off(shape: &Shape, cells: &Cells) -> i32 {
    let theirs = shape.iter().flat_map(|r| r.iter());
    theirs
        .zip(cells)
        .map(|(a, b)| (i32::from(a - b'0') - b).abs())
        .sum()
}

/// 밝은 획만 남긴 그림.
struct Strokes<'a> {
    picture: &'a Frame,
    floor: u8,
}

impl<'a> Strokes<'a> {
    fn new(picture: &'a Frame) -> Option<Self> {
        let top = picture.pixels.iter().skip(2).step_by(4).max()?;
        Some(Self {
            picture,
            floor: top / 2 + top / 16,
        })
    }

    fn lit(&self, x: usize, y: usize) -> bool {
        self.picture.pixels[(y * self.picture.width as usize + x) * 4 + 2] > self.floor
    }

    /// 빈 줄로 나뉜 숫자들의 (왼쪽, 오른쪽, 위, 아래).
    fn boxes(&self) -> Vec<(usize, usize, usize, usize)> {
        let (w, h) = (self.picture.width as usize, self.picture.height as usize);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for x in (0..w).filter(|x| (0..h).filter(|y| self.lit(*x, *y)).count() * 12 > h) {
            match runs.last_mut() {
                Some(r) if r.1 == x => r.1 = x + 1,
                _ => runs.push((x, x + 1)),
            }
        }
        let tall = |(left, right): (usize, usize)| {
            let row = |y: &usize| (left..right).any(|x| self.lit(x, *y));
            Some((left, right, (0..h).find(row)?, (0..h).rfind(row)? + 1))
        };
        runs.into_iter().filter_map(tall).collect()
    }

    /// 칸마다 얼마나 찼는지 (0~9).
    fn cells(&self, (left, right, top, bottom): (usize, usize, usize, usize)) -> Cells {
        let (w, h) = (right - left, bottom - top);
        let part = |i: usize, parts: usize, size: usize| (i * 2 + 1) * size / (parts * 2);
        std::array::from_fn(|i| {
            let (r, c) = (i / COLUMNS, i % COLUMNS);
            let spots = (0..FINE * FINE).filter(|i| {
                let y = top + part(r * FINE + i / FINE, ROWS * FINE, h);
                let x = left + part(c * FINE + i % FINE, COLUMNS * FINE, w);
                self.lit(x, y)
            });
            (spots.count() * 9) as i32 / (FINE * FINE) as i32
        })
    }
}

/// 어두운 바탕의 밝은 숫자들. 하나라도 어떤 숫자인지 애매하면 `None`.
/// `picture`에는 숫자만 있어야 하고, 빨간빛으로 바탕과 가른다.
pub fn read(picture: &Frame) -> Option<u32> {
    let strokes = Strokes::new(picture)?;
    let boxes = strokes.boxes();
    let mut value = 0;
    for b in &boxes {
        value = value * 10 + digit(&strokes, *b)?;
    }
    (!boxes.is_empty()).then_some(value)
}

/// 붉은 바탕의 노란 "+2". 부호 뒤의 숫자만 읽는다.
pub fn plus(mut picture: Frame) -> Option<u32> {
    for p in picture.pixels.as_chunks_mut::<4>().0 {
        p[2] = p[1];
    }
    let strokes = Strokes::new(&picture)?;
    let boxes = strokes.boxes();
    // 부호는 숫자보다 낮다. 가로획이 얇아 안 잡히면 세로획만 남아 1처럼 보인다.
    let tall = |b: &(usize, usize, usize, usize)| b.3 - b.2;
    let tallest = boxes.iter().map(tall).max()?;
    let number = boxes.iter().filter(|b| tall(b) * 6 > tallest * 5);
    if number.clone().count() == boxes.len() {
        return None;
    }
    let mut value = 0;
    for b in number {
        value = value * 10 + digit(&strokes, *b)?;
    }
    Some(value)
}

fn digit(strokes: &Strokes, place: (usize, usize, usize, usize)) -> Option<u32> {
    let (w, h) = (place.1 - place.0, place.3 - place.2);
    // 숫자는 세로로 길다. 1은 더 좁다.
    if h < 8 || w * 10 > h * 7 {
        return None;
    }
    if w * 10 < h * 3 {
        return Some(1);
    }
    let mine = strokes.cells(place);
    let mut ranked: Vec<(i32, u32)> = (0..10)
        .map(|d| (off(&SHAPES[d], &mine), d as u32))
        .collect();
    ranked.sort_unstable();
    let (first, second) = (ranked[0], ranked[1]);
    // 칸 하나가 평균 2 넘게 다르거나 둘째와 비슷하면 모르는 것으로 둔다.
    (first.0 < 2 * (ROWS * COLUMNS) as i32 && first.0 * 4 < second.0 * 3).then_some(first.1)
}

/// 스킬 개수 셋. 언제나 합이 여섯이라, 하나씩 정하지 않고 가장 잘 맞는 조합을 찾는다.
/// 그림마다 앞의 "x"가 조금 걸쳐 있어도 된다.
pub fn six(pictures: &[Frame; 3]) -> Option<[u8; 3]> {
    let mut far = [[0i32; 7]; 3];
    for (picture, far) in pictures.iter().zip(&mut far) {
        let strokes = Strokes::new(picture)?;
        // "x"는 숫자보다 낮다.
        let tallest = |b: &(usize, usize, usize, usize)| (b.3 - b.2, b.0);
        let place = strokes.boxes().into_iter().max_by_key(tallest)?;
        if place.3 - place.2 < 8 {
            return None;
        }
        let mine = strokes.cells(place);
        *far = std::array::from_fn(|d| off(&THIN[d], &mine));
    }
    let mut all: Vec<(i32, [u8; 3])> = (0..=6u8)
        .flat_map(|a| (0..=6 - a).map(move |b| [a, b, 6 - a - b]))
        .map(|n| ((0..3).map(|i| far[i][usize::from(n[i])]).sum(), n))
        .collect();
    all.sort_unstable();
    let size = (ROWS * COLUMNS) as i32;
    (all[0].0 < 6 * size && all[0].0 + size / 2 < all[1].0).then_some(all[0].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 게임 화면에서 옮긴 32와 24.
    const THIRTY_TWO: &str = "
..#########......#########..
..##########.....##########.
.###########....###########.
.###########....###########.
.####....###....####....###.
.####....###....####....###.
.##......###....###.....###.
.........###....#.......###.
........####............###.
.....#######............###.
.....#######..........#####.
.....######.........#######.
.....#######......########..
.........###.....#######....
.........###.....#####......
.........###....#####.......
.........###....####........
.........###....####........
.........###....####........
...##....###....####........
.####....###....####........
.####....###....####........
.###########....###########.
.###########....###########.
..##########....###########.
...#######.......##########.";

    fn picture(art: &str, ink: u8) -> Frame {
        let rows: Vec<&str> = art.trim().lines().collect();
        let mut pixels = Vec::new();
        for c in rows.iter().flat_map(|r| r.bytes()) {
            pixels.extend([160, 90, if c == b'#' { ink } else { 30 }, 255]);
        }
        Frame {
            width: rows[0].len() as u32,
            height: rows.len() as u32,
            pixels,
        }
    }

    #[test]
    fn numbers_are_read_by_shape() {
        assert_eq!(read(&picture(THIRTY_TWO, 200)), Some(32));
        // 창이 반으로 작아도 읽는다.
        let big = picture(THIRTY_TWO, 200);
        let all = crate::frame::Area::new(0, 0, big.width as i32, big.height as i32);
        assert_eq!(read(&big.crop(all, 0.6)), Some(32));
    }

    /// 3440×1440에서 가로획이 칸 높이의 12분의 1도 안 되는 "+1".
    #[test]
    fn a_thin_plus_is_not_a_one() {
        let mut rows = vec![".".repeat(70); 62];
        let mut draw = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| {
            for row in &mut rows[y] {
                row.replace_range(x.clone(), &"#".repeat(x.len()));
            }
        };
        draw(12..18, 21..49);
        draw(2..28, 33..38);
        draw(36..42, 12..52);
        draw(31..36, 13..20);
        let mut frame = picture(&rows.join("\n"), 200);
        for p in frame.pixels.as_chunks_mut::<4>().0 {
            p[1] = p[2];
        }
        assert_eq!(plus(frame), Some(1));
    }

    #[test]
    fn shapeless_blots_are_not_numbers() {
        assert_eq!(read(&picture("####\n####\n####", 200)), None);
        assert_eq!(read(&picture(&THIRTY_TWO.replace('.', "#"), 200)), None);
    }
}
