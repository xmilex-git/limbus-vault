//! 테마팩 이름 끝의 영문 「BokGak」을 모양으로 찾는다. 작고 색도 팩마다 달라 글자 읽기(OCR)는 자주
//! 빠뜨리는데, 글꼴이 늘 같고 이름의 오른쪽 끝에 붙어 있어 맞대어 보면 확실하다.

use crate::frame::Frame;

const COLUMNS: usize = 56;
const ROWS: usize = 12;

/// 칸마다 획이 얼마나 찼는지 (0~9). 게임 화면에서 뽑았다.
#[rustfmt::skip]
const SHAPE: [&[u8; COLUMNS]; ROWS] = [
    b"05554100000000000002750000000000134420000000000037400000",
    b"08888870000000000003850000000027888880000000001158500000",
    b"08734784000000000003850000000388865660000000000268500000",
    b"08600186000002200003850000001884000000000012000068500000",
    b"08702684000588882004850684005860000000004888850058506730",
    b"08888880005871388003864870007810034443000632881058658600",
    b"08878885008800058403888800007800068888000003784048888000",
    b"08600088008800048603888500006840023488002886885048885000",
    b"08600088008800048503888800002881000088008600285048888000",
    b"18834787007830078104873870000588622488008500585048648600",
    b"18888870000888885003850683000048888888006888885048507820",
    b"05554100000057720002740176000000578750000242131037303760",
];

/// 이만큼 닮았으면 「BokGak」이다. 진짜는 0.77부터, 다른 팩 이름은 0.41까지 나온다.
const ALIKE: f32 = 0.6;
/// 이름 가운데에서 왼쪽으로 이만큼부터 본다.
pub const BEFORE: i32 = 20;
/// 보는 자리의 크기.
pub const SIZE: (i32, i32) = (192, 54);
/// 「BokGak」이 붙은 이름은 늘 같은 너비로 맞춰져, 오른쪽 끝이 가운데에서 이만큼 떨어져 있다.
const END: usize = 155;
/// 카드가 흔들려서 끝이 이만큼은 어긋난다.
const SWAY: usize = 8;

/// 기준 크기로 자른 이름 줄에서 「BokGak」이 시작하는 자리. 이름 가운데에서 잰 값이다.
/// 이름이 길수록 글자가 작아지므로 크기를 바꿔 가며 찾는다.
pub fn find(picture: &Frame) -> Option<i32> {
    let (score, x) = best(picture);
    (score >= ALIKE).then_some(x - BEFORE)
}

fn best(picture: &Frame) -> (f32, i32) {
    let (w, h) = (picture.width as usize, picture.height as usize);
    // 팩마다 색이 다르니 가장 밝은 빛만 본다.
    let grey: Vec<f32> = picture
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[b, g, r, _]| f32::from(*b.max(g).max(r)))
        .collect();
    let shape: Vec<f32> = SHAPE
        .iter()
        .flat_map(|r| r.iter().map(|c| f32::from(c - b'0')))
        .collect();
    let shape = level(shape);
    let mut best = (0.0, 0);
    for wide in (76..=156).step_by(4) {
        let tall = wide * 32 / 148;
        if wide > w || tall > h {
            break;
        }
        let middle = (h - tall) / 2;
        for top in (middle.saturating_sub(SWAY)..=(middle + SWAY).min(h - tall)).step_by(2) {
            let end = BEFORE as usize + END;
            for right in (end - SWAY..=(end + SWAY).min(w)).step_by(2) {
                let left = right - wide;
                let cells = (0..ROWS * COLUMNS).map(|i| {
                    let y = top + (i / COLUMNS * 2 + 1) * tall / (ROWS * 2);
                    let x = left + (i % COLUMNS * 2 + 1) * wide / (COLUMNS * 2);
                    grey[y * w + x]
                });
                let cells = level(cells.collect());
                let score = cells.iter().zip(&shape).map(|(a, b)| a * b).sum();
                if score > best.0 {
                    best = (score, left as i32);
                }
            }
        }
    }
    best
}

/// 평균을 0, 크기를 1로 맞춘다. 곱해서 더하면 얼마나 닮았는지(상관)가 된다.
fn level(mut v: Vec<f32>) -> Vec<f32> {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x -= mean);
    let size = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-3);
    v.iter_mut().for_each(|x| *x /= size);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 무늬를 `wide` 너비로 그린 이름 줄. `flip`이면 좌우를 뒤집어 다른 글자로 만든다.
    fn line(wide: usize, shift: usize, flip: bool) -> Frame {
        let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
        let tall = wide * 32 / 148;
        let (left, top) = (BEFORE as usize + END + shift - wide, (h - tall) / 2 + 3);
        let mut pixels = vec![40; w * h * 4];
        for y in 0..tall {
            for x in 0..wide {
                let column = x * COLUMNS / wide;
                let column = if flip { COLUMNS - 1 - column } else { column };
                let ink = SHAPE[y * ROWS / tall][column] - b'0';
                // 파란 글자.
                pixels[((top + y) * w + left + x) * 4] = 40 + ink * 20;
            }
        }
        Frame {
            width: w as u32,
            height: h as u32,
            pixels,
        }
    }

    #[test]
    fn the_tail_is_found_at_any_size() {
        for wide in [90, 98, 118, 148] {
            let start = find(&line(wide, 4, false)).unwrap();
            let real = (END + 4 - wide) as i32;
            assert!((start - real).abs() <= 6, "{wide}: {start} {real}");
            assert_eq!(find(&line(wide, 4, true)), None);
        }
    }
}
