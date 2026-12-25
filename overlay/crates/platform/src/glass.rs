//! 뒤가 비치는 유리. 창 뒤의 화면을 떠서 흐리고, 가장자리를 렌즈처럼 휘게 한다.
//!
//! Windows의 아크릴은 "투명 효과" 설정이 꺼지면 회색 판이 되고 휘어 보이지도 않아서 직접 그린다.
//! 절반 크기로 줄여서 계산하고, 뒤가 그대로면 아무것도 하지 않는다.

use crate::paint::Rect;

/// 유리판 하나 (픽셀).
#[derive(Clone, Copy)]
pub struct Pane {
    pub area: Rect,
    pub radius: f32,
}

/// 점 하나가 뒤 화면의 어디를 얼마나 또렷하게 비추는지.
#[derive(Clone, Copy, Default)]
struct Lens {
    dx: i8,
    dy: i8,
    /// 255면 흐리지 않은 그림.
    clear: u8,
    light: u8,
    /// 유리가 이 점을 얼마나 덮는지. 0이면 뚫린 곳이라 클릭도 아래 창으로 간다.
    cover: u8,
}

pub struct Glass {
    size: (usize, usize),
    /// 절반 크기.
    half: (usize, usize),
    blur: usize,
    lens: Vec<Lens>,
    sharp: Vec<u32>,
    soft: Vec<u32>,
    tone: [u8; 256],
    print: u64,
}

impl Glass {
    /// `panes` 밖은 뚫려 있다. `scale`은 글자 배율이다.
    pub fn new(size: (i32, i32), scale: f32, panes: &[Pane]) -> Self {
        let size = (size.0.max(1) as usize, size.1.max(1) as usize);
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let mut lens = Vec::with_capacity(size.0 * size.1);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                let pane = panes.iter().find(|p| depth(p, at).0 > -0.5);
                lens.push(pane.map_or(Lens::default(), |p| bend(p, at, 24.0 * scale)));
            }
        }
        Self {
            size,
            half,
            blur: (4.0 * scale).round().max(1.0) as usize,
            lens,
            sharp: vec![0; half.0 * half.1],
            soft: vec![0; half.0 * half.1],
            tone: std::array::from_fn(tone),
            print: 0,
        }
    }

    pub fn fits(&self, size: (i32, i32)) -> bool {
        (self.size.0 as i32, self.size.1 as i32) == size
    }

    /// 창 뒤의 화면(BGRA)을 받는다. 지난번과 같으면 거짓.
    pub fn look(&mut self, screen: &[u8]) -> bool {
        let (w, h) = self.size;
        let (pixels, _) = screen.as_chunks::<4>();
        assert_eq!(pixels.len(), w * h);
        // FNV를 점 단위로. 바뀌었는지만 알면 된다.
        let mut print = 0xcbf2_9ce4_8422_2325u64;
        for (y, row) in self.sharp.chunks_exact_mut(self.half.0).enumerate() {
            let top = &pixels[2 * y * w..][..w];
            let bottom = &pixels[(2 * y + 1).min(h - 1) * w..][..w];
            for (x, out) in row.iter_mut().enumerate() {
                let (l, r) = (2 * x, (2 * x + 1).min(w - 1));
                let mean = |c: usize| {
                    let sum = u32::from(top[l][c])
                        + u32::from(top[r][c])
                        + u32::from(bottom[l][c])
                        + u32::from(bottom[r][c]);
                    sum as i32 / 4
                };
                let (b, g, r) = (mean(0), mean(1), mean(2));
                // 흐리면 색이 죽는다. 미리 조금 진하게 한다.
                let grey = (b + 6 * g + 3 * r) / 10;
                let vivid = |c: i32| {
                    let c = (grey + (c - grey) * 21 / 16).clamp(0, 255);
                    u32::from(self.tone[c as usize])
                };
                *out = vivid(b) | vivid(g) << 8 | vivid(r) << 16;
                print = (print ^ u64::from(*out)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        if print == self.print {
            return false;
        }
        self.print = print;
        self.soft.copy_from_slice(&self.sharp);
        let mut spare = vec![0; self.soft.len()];
        for _ in 0..3 {
            // 한 번에 가로로 흐리면서 뒤집는다. 두 번이면 가로세로가 다 된다.
            blur_and_turn(&self.soft, &mut spare, self.half, self.blur);
            blur_and_turn(
                &spare,
                &mut self.soft,
                (self.half.1, self.half.0),
                self.blur,
            );
        }
        true
    }

    /// 유리 위에 `layer`(곱해 둔 BGRA)를 얹어 `out`에 쓴다.
    pub fn paint(&self, layer: &[u8], out: &mut [u8]) {
        let (w, _) = self.size;
        let (layer, _) = layer.as_chunks::<4>();
        let (out, _) = out.as_chunks_mut::<4>();
        for (i, ((out, over), lens)) in out.iter_mut().zip(layer).zip(&self.lens).enumerate() {
            if lens.cover == 0 {
                *out = [0; 4];
                continue;
            }
            let over = u32::from_le_bytes(*over);
            let see = 255 - (over >> 24);
            if see == 0 && lens.cover == 255 {
                *out = over.to_le_bytes();
                continue;
            }
            // 절반 크기 그림에서의 자리. 1/256 단위다.
            let x = ((i % w) as i32 + i32::from(lens.dx)) * 128 - 64;
            let y = ((i / w) as i32 + i32::from(lens.dy)) * 128 - 64;
            let mut c = self.sample(&self.soft, x, y);
            if lens.clear > 0 {
                c = mix(c, self.sample(&self.sharp, x, y), u32::from(lens.clear));
            }
            if lens.light > 0 {
                c = mix(c, 0x00FF_FFFF, u32::from(lens.light));
            }
            let done = (over + scaled(c, see + (see >> 7))) | 0xFF00_0000;
            let cover = u32::from(lens.cover);
            *out = scaled(done, cover + (cover >> 7)).to_le_bytes();
        }
    }

    fn sample(&self, from: &[u32], x: i32, y: i32) -> u32 {
        let (w, h) = self.half;
        let split = |v: i32, len: usize| {
            let v = v.clamp(0, (len as i32 - 1) * 256);
            let at = (v >> 8) as usize;
            (at, (at + 1).min(len - 1), (v & 255) as u32)
        };
        let (x0, x1, fx) = split(x, w);
        let (y0, y1, fy) = split(y, h);
        let top = mix(from[y0 * w + x0], from[y0 * w + x1], fx);
        let bottom = mix(from[y1 * w + x0], from[y1 * w + x1], fx);
        mix(top, bottom, fy)
    }
}

/// 흰 글씨가 읽히게 어둡게 한다. 밝은 곳일수록 더 누른다.
fn tone(v: usize) -> u8 {
    let v = v as f32;
    (8.0 + v * (0.50 - 0.24 * v / 255.0)).round() as u8
}

/// 네 값을 한꺼번에 `by`/256배 한다.
fn scaled(c: u32, by: u32) -> u32 {
    let low = (((c & 0x00FF_00FF) * by) >> 8) & 0x00FF_00FF;
    let high = ((c >> 8 & 0x00FF_00FF) * by) & 0xFF00_FF00;
    low | high
}

fn mix(a: u32, b: u32, by: u32) -> u32 {
    scaled(a, 256 - by) + scaled(b, by)
}

/// 판의 가장자리에서 얼마나 안쪽인지와, 안쪽을 가리키는 방향.
fn depth(p: &Pane, at: (f32, f32)) -> (f32, (f32, f32)) {
    let (hw, hh) = (p.area.w / 2.0, p.area.h / 2.0);
    let (x, y) = (at.0 - p.area.x - hw, at.1 - p.area.y - hh);
    let radius = p.radius.min(hw).min(hh);
    let (qx, qy) = (x.abs() - (hw - radius), y.abs() - (hh - radius));
    let (sx, sy) = (-x.signum(), -y.signum());
    if qx > 0.0 && qy > 0.0 {
        let far = qx.hypot(qy).max(1e-3);
        (radius - far, (sx * qx / far, sy * qy / far))
    } else if qx > qy {
        (radius - qx, (sx, 0.0))
    } else {
        (radius - qy, (0.0, sy))
    }
}

/// 가장자리로 갈수록 두꺼운 유리처럼 안쪽 것이 휘어 보인다.
fn bend(p: &Pane, at: (f32, f32), band: f32) -> Lens {
    let (d, n) = depth(p, at);
    let t = (1.0 - d / band).clamp(0.0, 1.0);
    let cover = ((d + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    if t == 0.0 {
        return Lens {
            cover,
            ..Lens::default()
        };
    }
    let push = t * t * band * 1.5;
    // 왼쪽 위와 오른쪽 아래 모서리가 빛을 받는다.
    let facing = ((n.0 + n.1) * std::f32::consts::FRAC_1_SQRT_2).abs();
    let step = |v: f32| (v * push).round().clamp(-127.0, 127.0) as i8;
    Lens {
        dx: step(n.0),
        dy: step(n.1),
        clear: (t.sqrt() * 235.0) as u8,
        light: (t.powi(5) * (14.0 + 66.0 * facing * facing)) as u8,
        cover,
    }
}

/// 가로로 `r`칸씩 평균 내고, 가로세로를 바꿔 `to`에 쓴다.
pub(crate) fn blur_and_turn(from: &[u32], to: &mut [u32], (w, h): (usize, usize), r: usize) {
    let count = (2 * r + 1) as u32;
    let part = |c: u32, shift: u32| c >> shift & 255;
    for (y, row) in from.chunks_exact(w).enumerate() {
        let at = |x: isize| row[x.clamp(0, w as isize - 1) as usize];
        let mut sum = [0u32; 3];
        for x in -(r as isize)..=r as isize {
            let c = at(x);
            for (s, shift) in sum.iter_mut().zip([0, 8, 16]) {
                *s += part(c, shift);
            }
        }
        for x in 0..w {
            let [b, g, red] = sum.map(|s| (s + count / 2) / count);
            to[x * h + y] = b | g << 8 | red << 16;
            let (new, old) = (at((x + r + 1) as isize), at(x as isize - r as isize));
            for (s, shift) in sum.iter_mut().zip([0, 8, 16]) {
                *s = *s + part(new, shift) - part(old, shift);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(size: (i32, i32)) -> [Pane; 1] {
        [Pane {
            area: Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32),
            radius: 0.0,
        }]
    }

    #[test]
    fn outside_the_panes_is_a_hole() {
        let size = (40, 20);
        let pane = Pane {
            area: Rect::new(10.0, 0.0, 30.0, 20.0),
            radius: 8.0,
        };
        let mut glass = Glass::new(size, 0.5, &[pane]);
        glass.look(&flat(size, [90, 90, 90, 0]));
        let mut out = flat(size, [7; 4]);
        glass.paint(&flat(size, [0; 4]), &mut out);
        let at = |x: usize, y: usize| out[(y * 40 + x) * 4 + 3];
        assert_eq!((at(5, 10), at(10, 0)), (0, 0), "틈과 둥근 모서리 밖");
        assert_eq!(at(25, 10), 255);
        assert!(
            (1..255).contains(&at(12, 2)),
            "모서리는 부드럽게 {}",
            at(12, 2)
        );
    }

    fn flat(size: (i32, i32), colour: [u8; 4]) -> Vec<u8> {
        colour.repeat((size.0 * size.1) as usize)
    }

    #[test]
    fn a_flat_screen_stays_flat_away_from_the_edges() {
        let size = (61, 41);
        let mut glass = Glass::new(size, 0.5, &whole(size));
        assert!(glass.look(&flat(size, [200, 200, 200, 0])));
        assert!(!glass.look(&flat(size, [200, 200, 200, 0])), "그대로임");
        let mut out = flat(size, [0; 4]);
        glass.paint(&flat(size, [0; 4]), &mut out);
        let middle = (20 * 61 + 30) * 4;
        let want = i32::from(tone(200));
        for c in &out[middle..middle + 3] {
            assert!((i32::from(*c) - want).abs() <= 3, "{c} {want}");
        }
    }

    #[test]
    fn solid_drawing_hides_the_glass() {
        let size = (20, 20);
        let mut glass = Glass::new(size, 1.0, &whole(size));
        glass.look(&flat(size, [255, 255, 255, 0]));
        let mut out = flat(size, [0; 4]);
        glass.paint(&flat(size, [1, 2, 3, 255]), &mut out);
        assert!(out.as_chunks::<4>().0.iter().all(|p| *p == [1, 2, 3, 255]));
    }

    #[test]
    fn edges_look_inward() {
        let p = Pane {
            area: Rect::new(10.0, 10.0, 100.0, 60.0),
            radius: 12.0,
        };
        let left = bend(&p, (10.5, 40.0), 20.0);
        assert!(left.dx > 10 && left.dy == 0);
        let bottom = bend(&p, (60.0, 69.5), 20.0);
        assert!(bottom.dy < -10 && bottom.dx == 0);
        assert_eq!(bend(&p, (60.0, 40.0), 20.0).clear, 0);
        assert!(depth(&p, (10.5, 10.5)).0 < 0.0, "둥근 모서리 밖");
    }

    #[test]
    fn white_text_stays_readable_on_white() {
        let all: Vec<u8> = (0..256).map(tone).collect();
        assert!(all.is_sorted());
        assert!(all[255] < 100);
    }
}
