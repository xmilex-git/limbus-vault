//! 전체 화면에서 게임이 두르는 검은 띠.
//!
//! 게임 안에서 고른 해상도와 모니터의 비율이 다르면 게임은 화면을 가운데에 맞추고 남는 자리를
//! 까맣게 비운다. 게임 화면의 어두운 가장자리는 조금이라도 밝은 점이 있거나 양쪽 너비가 다르다.
//! 띠는 완전히 까맣고 양쪽 너비가 같다. FPS 표시처럼 다른 프로그램이 띠 위에 그린 작은 글자는
//! 게임 화면으로 치지 않는다.

use std::collections::VecDeque;

use crate::frame::{Area, Frame};

/// 이보다 좁으면 띠로 보지 않는다.
const THIN: usize = 8;
/// 고른 해상도가 홀수로 떨어지면 양쪽이 이만큼 다를 수 있다.
const UNEVEN: usize = 2;
/// 이만큼 거듭 보여야 띠가 넓어진 것으로 친다.
const REPEAT: usize = 6;
/// 띠에서 글자가 있는 줄이 이만큼(몇 분의 일) 이하여야 덧그린 표시로 본다.
const NOTE: usize = 4;

/// 한쪽 띠의 너비(좌우)와 높이(위아래).
type Bars = (usize, usize);

/// 완전히 까만 그림에서는 알 수 없으므로 `None`.
fn measure(frame: &Frame) -> Option<Bars> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let pixels = frame.pixels.as_chunks::<4>().0;
    let lit = |p: &[u8; 4]| p[0] | p[1] | p[2] != 0;
    let row = |y: &usize| pixels[y * w..(y + 1) * w].iter().any(lit);
    let top = (0..h).find(row)?;
    let bottom = h - 1 - (0..h).rev().find(row)?;
    let (mut left, mut right) = (w, w);
    for y in top..h - bottom {
        let line = &pixels[y * w..(y + 1) * w];
        left = line[..left].iter().position(lit).unwrap_or(left);
        let dark = line[w - right..].iter().rev().position(lit);
        right = dark.unwrap_or(right);
    }
    let even = |a: usize, b: usize| {
        let real = a.min(b) >= THIN && a.abs_diff(b) <= UNEVEN;
        if real { a.min(b) } else { 0 }
    };
    // 비율을 맞추는 띠는 한 방향에만 생긴다.
    match (even(left, right), even(top, bottom)) {
        (0, 0) => Some(written_on(frame)),
        (x, 0) => Some((x, 0)),
        (0, y) => Some((0, y)),
        _ => Some((0, 0)),
    }
}

/// 덧그린 글자 때문에 양쪽이 달라 보이는 띠. 게임이 16:9로 그려졌을 때의 자리만 본다.
fn written_on(frame: &Frame) -> Bars {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let pixels = frame.pixels.as_chunks::<4>().0;
    let lit = |x: usize, y: usize| {
        let p = pixels[y * w + x];
        p[0] | p[1] | p[2] != 0
    };
    let x = w.saturating_sub(h * 16 / 9) / 2;
    let y = h.saturating_sub(w * 9 / 16) / 2;
    if x >= THIN {
        let few = |side: std::ops::Range<usize>| {
            let rows = (0..h).filter(|&y| side.clone().any(|x| lit(x, y))).count();
            rows <= h / NOTE
        };
        if few(0..x) && few(w - x..w) {
            return (x, 0);
        }
    } else if y >= THIN {
        let few = |side: std::ops::Range<usize>| {
            let columns = (0..w).filter(|&x| side.clone().any(|y| lit(x, y))).count();
            columns <= w / NOTE
        };
        if few(0..y) && few(h - y..h) {
            return (0, y);
        }
    }
    (0, 0)
}

/// 최근에 본 띠들. 어두운 화면에서는 띠가 넓어 보일 수 있어 가장 좁았던 것을 믿는다.
#[derive(Default)]
pub struct Border {
    recent: VecDeque<Bars>,
}

impl Border {
    pub fn add(&mut self, frame: &Frame) {
        if let Some(bars) = measure(frame) {
            self.recent.truncate(REPEAT - 1);
            self.recent.push_front(bars);
        }
    }

    /// `window` 가운데 게임이 실제로 그려지는 자리.
    pub fn inside(&self, window: Area) -> Area {
        let least = |of: fn(&Bars) -> usize| self.recent.iter().map(of).min().unwrap_or(0) as i32;
        let (x, y) = (least(|b| b.0), least(|b| b.1));
        Area::new(
            window.x + x,
            window.y + y,
            window.width - 2 * x,
            window.height - 2 * y,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Area = Area::new(10, 20, 200, 60);

    /// 양쪽과 위아래를 비우고 나머지를 칠한 화면.
    fn screen((left, right): (usize, usize), (top, bottom): (usize, usize)) -> Frame {
        let (w, h) = (WINDOW.width as usize, WINDOW.height as usize);
        let inside = |i: usize| {
            let (x, y) = (i % w, i / w);
            (left..w - right).contains(&x) && (top..h - bottom).contains(&y)
        };
        Frame {
            width: w as u32,
            height: h as u32,
            pixels: (0..w * h)
                .flat_map(|i| {
                    if inside(i) {
                        [1, 0, 0, 255]
                    } else {
                        [0, 0, 0, 255]
                    }
                })
                .collect(),
        }
    }

    fn inside(frames: &[Frame]) -> Area {
        let mut border = Border::default();
        frames.iter().for_each(|f| border.add(f));
        border.inside(WINDOW)
    }

    #[test]
    fn even_black_bars_are_not_the_game() {
        let sides = inside(&[screen((30, 30), (0, 0))]);
        assert_eq!(sides, Area::new(40, 20, 140, 60));
        let ends = inside(&[screen((0, 0), (9, 10))]);
        assert_eq!(ends, Area::new(10, 29, 200, 42));
    }

    /// 띠 위에 다른 프로그램이 글자를 쓴 화면.
    fn noted(mut frame: Frame, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>) -> Frame {
        for y in ys {
            for x in xs.clone() {
                frame.pixels[(y * frame.width as usize + x) * 4 + 1] = 200;
            }
        }
        frame
    }

    #[test]
    fn a_frame_counter_on_a_bar_is_not_the_game() {
        // 3440×1440에서 오른쪽 위 띠에 FPS가 떠 있던 화면을 20분의 1로 줄인 비율이다.
        let (w, h) = (WINDOW.width as usize, WINDOW.height as usize);
        let side = (w - h * 16 / 9) / 2;
        let bars = || screen((side, side), (0, 0));
        let clean = inside(&[bars()]);
        assert_eq!(inside(&[noted(bars(), 190..198, 1..5)]), clean);
        assert_eq!(inside(&[noted(bars(), 2..30, 1..12)]), clean);
        // 띠 자리에 길게 그려진 것은 게임이다.
        assert_eq!(inside(&[noted(bars(), 190..198, 0..40)]), WINDOW);
    }

    #[test]
    fn a_frame_counter_on_the_top_bar_is_not_the_game() {
        let tall = |note: bool| {
            let (w, h) = (160, 110);
            let frame = Frame {
                width: w,
                height: h,
                pixels: (0..w * h)
                    .flat_map(|i| [u8::from((10..100).contains(&(i / w))), 0, 0, 255])
                    .collect(),
            };
            let frame = if note {
                noted(frame, 140..158, 1..5)
            } else {
                frame
            };
            let mut border = Border::default();
            border.add(&frame);
            border.inside(Area::new(0, 0, w as i32, h as i32))
        };
        assert_eq!(tall(true), Area::new(0, 10, 160, 90));
        assert_eq!(tall(true), tall(false));
    }

    #[test]
    fn dark_edges_are_the_game() {
        for dark in [
            ((23, 0), (0, 0)),
            ((40, 9), (0, 0)),
            ((30, 0), (0, 20)),
            ((3, 3), (0, 0)),
        ] {
            assert_eq!(inside(&[screen(dark.0, dark.1)]), WINDOW);
        }
        assert_eq!(inside(&[screen((100, 100), (0, 0))]), WINDOW);
    }

    #[test]
    fn a_dim_screen_does_not_widen_the_bars_but_a_new_resolution_does() {
        let (usual, dim) = (|| screen((30, 30), (0, 0)), || screen((50, 50), (0, 0)));
        let seen = inside(&[usual(), dim(), dim()]);
        assert_eq!(seen, inside(&[usual()]));
        let changed: Vec<Frame> = std::iter::once(usual())
            .chain(std::iter::repeat_with(dim).take(REPEAT))
            .collect();
        assert_eq!(inside(&changed), inside(&[dim()]));
        // 띠가 있던 자리에 뭔가 그려지면 바로 안다.
        assert_eq!(inside(&[usual(), screen((0, 0), (0, 0))]), WINDOW);
    }
}
