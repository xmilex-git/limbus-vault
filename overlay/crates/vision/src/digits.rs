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

/// 어두운 바탕의 밝은 숫자들. 하나라도 어떤 숫자인지 애매하면 `None`.
/// `picture`에는 숫자만 있어야 하고, 빨간빛으로 바탕과 가른다.
pub fn read(picture: &Frame) -> Option<u32> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let red = |x: usize, y: usize| picture.pixels[(y * w + x) * 4 + 2];
    let top = picture.pixels.iter().skip(2).step_by(4).max()?;
    let lit = |x: usize, y: usize| red(x, y) > top / 2 + top / 16;
    let filled: Vec<bool> = (0..w)
        .map(|x| (0..h).filter(|y| lit(x, *y)).count() * 12 > h)
        .collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for x in (0..w).filter(|x| filled[*x]) {
        match runs.last_mut() {
            Some(r) if r.1 == x => r.1 = x + 1,
            _ => runs.push((x, x + 1)),
        }
    }
    let mut value = 0;
    for (left, right) in &runs {
        let row = |y: &usize| (*left..*right).any(|x| lit(x, *y));
        let (from, to) = ((0..h).find(row)?, (0..h).rfind(row)? + 1);
        value = value * 10 + digit(*left, *right, from, to, lit)?;
    }
    (!runs.is_empty()).then_some(value)
}

fn digit(
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
    lit: impl Fn(usize, usize) -> bool,
) -> Option<u32> {
    let (w, h) = (right - left, bottom - top);
    // 숫자는 세로로 길다. 1은 더 좁다.
    if h < 8 || w * 10 > h * 7 {
        return None;
    }
    if w * 10 < h * 3 {
        return Some(1);
    }
    const FINE: usize = 6;
    let part = |i: usize, parts: usize, size: usize| (i * 2 + 1) * size / (parts * 2);
    let cell = |r: usize, c: usize| {
        let spots = (0..FINE * FINE).filter(|i| {
            let y = top + part(r * FINE + i / FINE, ROWS * FINE, h);
            let x = left + part(c * FINE + i % FINE, COLUMNS * FINE, w);
            lit(x, y)
        });
        (spots.count() * 9) as i32 / (FINE * FINE) as i32
    };
    let mine: Vec<i32> = (0..ROWS * COLUMNS)
        .map(|i| cell(i / COLUMNS, i % COLUMNS))
        .collect();
    let mut ranked: Vec<(i32, u32)> = (0..10)
        .map(|d| {
            let theirs = SHAPES[d].iter().flat_map(|r| r.iter());
            let off = theirs
                .zip(&mine)
                .map(|(a, b)| (i32::from(a - b'0') - b).abs());
            (off.sum(), d as u32)
        })
        .collect();
    ranked.sort_unstable();
    let (first, second) = (ranked[0], ranked[1]);
    // 칸 하나가 평균 2 넘게 다르거나 둘째와 비슷하면 모르는 것으로 둔다.
    (first.0 < 2 * (ROWS * COLUMNS) as i32 && first.0 * 4 < second.0 * 3).then_some(first.1)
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

    #[test]
    fn shapeless_blots_are_not_numbers() {
        assert_eq!(read(&picture("####\n####\n####", 200)), None);
        assert_eq!(read(&picture(&THIRTY_TWO.replace('.', "#"), 200)), None);
    }
}
