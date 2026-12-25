//! 고른 것을 두르는 유리 고리. 뒤의 게임 화면이 휘어 비치고, 가장자리에서 색이 갈라지고, 둘레를
//! 도는 조명이 반사된다. 시간만 바꿔 다시 그리면 움직인다.
//!
//! 고리는 둥근 네모를 따라 구부린 유리관이다. 관의 단면이 원이라 점마다 표면의 기울기를 바로
//! 알 수 있어서, 한 번 구해 두고 매번 빛만 다시 계산한다. 그래픽 장치를 쓰지 않는다.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::sync::LazyLock;

use crate::paint::Rect;
use crate::{Area, Frame};

/// 유리의 굴절률.
const BEND: f32 = 1.5;
/// 빨강과 파랑이 초록보다 얼마나 더, 덜 휘는지.
const SPLIT: f32 = 0.16;
/// 뒤 화면을 흐리는 정도 (관 굵기의 몇 배).
const FROST: f32 = 0.16;
/// 조명 지도의 크기.
const SKY: (usize, usize) = (256, 128);
/// 고리가 여럿이어도 조명은 하나다.
static LAMPS: LazyLock<Vec<f32>> = LazyLock::new(sky);

/// 고리에 드는 점 하나.
struct Dot {
    x: f32,
    y: f32,
    /// 표면이 향하는 쪽. z가 보는 사람 쪽이다.
    normal: [f32; 3],
    /// 옆에서 본 만큼 거울처럼 비친다.
    mirror: f32,
    /// 고리 한가운데에서 이 점으로 가는 방향.
    way: (f32, f32),
    /// 둘레를 도는 빛줄기가 관의 이쪽 면에 맺히는 정도.
    crest: f32,
    cover: f32,
}

pub struct Crystal {
    size: (usize, usize),
    /// 관의 반지름.
    tube: f32,
    dots: Vec<Dot>,
    /// 뒤의 게임 화면 (0x00RRGGBB). 없으면 맑은 유리로 그린다.
    plate: Option<Vec<u32>>,
}

impl Crystal {
    /// `size`짜리 창에 `ring`을 따라 도는 고리. 모두 픽셀이고, `tube`는 관의 반지름이다.
    pub fn new(size: (i32, i32), ring: Rect, radius: f32, tube: f32) -> Self {
        let size = (size.0.max(1) as usize, size.1.max(1) as usize);
        let mut dots = Vec::new();
        for y in 0..size.1 {
            for x in 0..size.0 {
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                let (deep, (gx, gy)) = outside(ring, radius, at);
                let cover = (tube - deep.abs() + 0.5).clamp(0.0, 1.0);
                if cover == 0.0 {
                    continue;
                }
                let slope = (deep / tube).clamp(-1.0, 1.0);
                let facing = (1.0 - slope * slope).sqrt();
                let x_way = (at.0 - ring.x) / ring.w - 0.5;
                let y_way = (at.1 - ring.y) / ring.h - 0.5;
                let far = x_way.hypot(y_way).max(1e-3);
                dots.push(Dot {
                    x: at.0,
                    y: at.1,
                    normal: [gx * slope, gy * slope, facing],
                    mirror: (1.0 - facing).powi(2),
                    way: (x_way / far, y_way / far),
                    // 바깥 어깨에 굵게, 안쪽 어깨에 가늘게.
                    crest: (-((slope - 0.45) / 0.30).powi(2)).exp()
                        + 0.6 * (-((slope + 0.62) / 0.16).powi(2)).exp(),
                    cover,
                });
            }
        }
        Self {
            size,
            tube,
            dots,
            plate: None,
        }
    }

    /// 한 장에 계산할 점의 수.
    pub fn weight(&self) -> usize {
        self.dots.len()
    }

    /// 뒤에 있는 게임 화면을 알려 준다. `area`는 우리 창이 `frame` 안에서 놓인 자리다.
    pub fn set_back(&mut self, frame: &Frame, area: Area) {
        let (w, h) = self.size;
        let (pixels, _) = frame.pixels.as_chunks::<4>();
        let (right, bottom) = (frame.width as i32 - 1, frame.height as i32 - 1);
        if right < 0 || bottom < 0 {
            return;
        }
        let mut plate = Vec::with_capacity(w * h);
        for y in 0..h as i32 {
            let row = (area.y + y).clamp(0, bottom) * (right + 1);
            for x in 0..w as i32 {
                let p = pixels[(row + (area.x + x).clamp(0, right)) as usize];
                plate.push(u32::from_le_bytes([p[0], p[1], p[2], 0]));
            }
        }
        let by = (self.tube * FROST).round().max(1.0) as usize;
        let mut spare = vec![0; plate.len()];
        for _ in 0..2 {
            crate::glass::blur_and_turn(&plate, &mut spare, (w, h), by);
            crate::glass::blur_and_turn(&spare, &mut plate, (h, w), by);
        }
        self.plate = Some(plate);
    }

    /// `time`초일 때의 모습을 `size`짜리 `out`(곱해 둔 BGRA)의 `at`에 그린다. 고리 밖은
    /// 건드리지 않고, `out` 밖으로 나가는 부분은 버린다.
    pub fn paint(&self, time: f32, out: &mut [u8], size: (i32, i32), at: (i32, i32)) {
        let (out, _) = out.as_chunks_mut::<4>();
        let lamps = LAMPS.as_slice();
        // 고리 자체는 제자리에 두고 살짝 기울었다 돌아오는 것처럼 비친다.
        let (lean, nod) = (0.30 * (time * 1.1).sin(), 0.22 * (time * 0.8).cos());
        let ((ls, lc), (ns, nc)) = (lean.sin_cos(), nod.sin_cos());
        // 조명은 한 바퀴를 계속 돈다.
        let spin = (time / TAU).fract();
        // 마주 보는 빛줄기 둘. 색마다 조금씩 어긋나 앞뒤로 파랑과 주황이 번진다.
        let streaks = [-1.0, 0.0, 1.0].map(|c| (time * 0.9 + c * SPLIT * 0.7).sin_cos());
        for dot in &self.dots {
            let (px, py) = (dot.x as i32 + at.0, dot.y as i32 + at.1);
            if px < 0 || py < 0 || px >= size.0 || py >= size.1 {
                continue;
            }
            let [x, y, z] = dot.normal;
            let (x, z) = (x * lc + z * ls, z * lc - x * ls);
            let (y, z) = (y * nc + z * ns, z * nc - y * ns);
            let z = z.max(0.02);

            // 스넬의 법칙. 곧장 들어온 빛이 유리 안에서 꺾이는 방향이다.
            let eta = 1.0 / BEND;
            let push = eta * z - (1.0 - eta * eta * (1.0 - z * z)).sqrt();
            let (dx, dy) = (x * push * 4.0 * self.tube, y * push * 4.0 * self.tube);

            // 거울에 비친 방향 → 조명 지도의 자리.
            let (rx, ry, rz) = (2.0 * z * x, 2.0 * z * y, 2.0 * z * z - 1.0);
            let around = angle(rz, rx) / TAU + spin;
            let up = ry * 0.5 + 0.5;

            let mut alpha = 1.0f32;
            let mut color = [0.0f32; 3];
            for (i, c) in color.iter_mut().enumerate() {
                // BGR 순서. 파랑이 덜 휘고 빨강이 더 휜다.
                let split = (i as f32 - 1.0) * SPLIT;
                let light = light(lamps, around + split * 0.10, up);
                let (sin, cos) = streaks[i];
                let streak = if dot.crest > 0.01 {
                    // 40제곱. 점마다 하는 일이라 powi를 부르지 않는다.
                    let near = dot.way.0 * cos + dot.way.1 * sin;
                    let near = near * near;
                    let near = near * near;
                    let near = near * near;
                    near * near * near * near * near
                } else {
                    0.0
                };
                let through = match &self.plate {
                    Some(plate) => {
                        let by = 1.0 + split;
                        self.see(plate, dot.x + dx * by, dot.y + dy * by, i)
                    }
                    None => {
                        alpha = dot.mirror.mul_add(0.85, 0.0).max(0.25);
                        0.5 + 0.5 * light
                    }
                };
                let glass = through * 0.72 + (light - through) * dot.mirror * 0.85;
                *c = glass + light * 0.07 + streak * dot.crest * 1.15;
            }
            alpha *= dot.cover;
            let c = color.map(|c| (c.clamp(0.0, 1.0) * alpha * 255.0) as u8);
            out[(py * size.0 + px) as usize] = [c[0], c[1], c[2], (alpha * 255.0) as u8];
        }
    }

    fn see(&self, plate: &[u32], x: f32, y: f32, part: usize) -> f32 {
        let (w, h) = self.size;
        let x = (x.max(0.0) as usize).min(w - 1);
        let y = (y.max(0.0) as usize).min(h - 1);
        (plate[y * w + x] >> (8 * part) & 255) as f32 / 255.0
    }
}

fn light(lamps: &[f32], around: f32, up: f32) -> f32 {
    // 음수가 되지 않게 몇 바퀴 더한다.
    let x = ((around + 4.0) * SKY.0 as f32) as i32 as usize % SKY.0;
    let y = ((up * SKY.1 as f32) as i32).clamp(0, SKY.1 as i32 - 1) as usize;
    lamps[y * SKY.0 + x]
}

/// 빠른 atan2. 0.005라디안까지 맞고, 조명을 찾는 데는 그걸로 넉넉하다.
fn angle(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    let t = ax.min(ay) / ax.max(ay).max(1e-6);
    let a = t * (FRAC_PI_4 + 0.273 * (1.0 - t));
    let a = if ay > ax { FRAC_PI_2 - a } else { a };
    let a = if x < 0.0 { PI - a } else { a };
    if y < 0.0 { -a } else { a }
}

/// 둥근 네모의 선에서 얼마나 바깥인지와, 바깥으로 가는 방향.
fn outside(r: Rect, radius: f32, at: (f32, f32)) -> (f32, (f32, f32)) {
    let (hw, hh) = (r.w / 2.0, r.h / 2.0);
    let radius = radius.min(hw).min(hh);
    let (x, y) = (at.0 - r.x - hw, at.1 - r.y - hh);
    let (qx, qy) = (x.abs() - (hw - radius), y.abs() - (hh - radius));
    if qx > 0.0 && qy > 0.0 {
        let far = qx.hypot(qy).max(1e-3);
        let way = (x.signum() * qx / far, y.signum() * qy / far);
        (far - radius, way)
    } else if qx > qy {
        (qx - radius, (x.signum(), 0.0))
    } else {
        (qy - radius, (0.0, y.signum()))
    }
}

/// 유리에 비칠 조명: 어두운 방의 양옆과 위에 놓인 부드러운 등 셋. 가로는 한 바퀴, 세로는 위아래다.
fn sky() -> Vec<f32> {
    // (가운데, 반너비, 밝기)
    let lamps = [
        ((0.20, 0.50), (0.14, 0.30), 2.4),
        ((0.80, 0.50), (0.14, 0.30), 2.4),
        ((0.50, 0.05), (0.16, 0.14), 2.2),
    ];
    let mut out = Vec::with_capacity(SKY.0 * SKY.1);
    for y in 0..SKY.1 {
        for x in 0..SKY.0 {
            let (u, v) = (x as f32 / SKY.0 as f32, y as f32 / SKY.1 as f32);
            let mut light = 0.55f32;
            for ((cx, cy), (hw, hh), power) in lamps {
                let far = ((u - cx).abs() - hw).max((v - cy).abs() - hh).max(0.0);
                let ramp = 1.0 - 0.6 * ((v - cy) / hh * 0.5 + 0.5).clamp(0.0, 1.0);
                light = light.max(power * ramp * (1.0 - far / 0.07).clamp(0.0, 1.0).powi(2));
            }
            out.push(light);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (120, 90);

    fn ring() -> Crystal {
        Crystal::new(SIZE, Rect::new(20.0, 20.0, 80.0, 50.0), 10.0, 8.0)
    }

    fn painted(c: &Crystal, time: f32) -> Vec<u8> {
        let mut out = vec![0; (SIZE.0 * SIZE.1 * 4) as usize];
        c.paint(time, &mut out, SIZE, (0, 0));
        out
    }

    #[test]
    fn only_the_ring_is_covered() {
        let mut c = ring();
        let frame = Frame {
            width: 120,
            height: 90,
            pixels: [40, 90, 200, 0].repeat(120 * 90),
        };
        c.set_back(&frame, Area::new(0, 0, SIZE.0, SIZE.1));
        let out = painted(&c, 0.7);
        let alpha = |x: usize, y: usize| out[(y * 120 + x) * 4 + 3];
        assert_eq!(alpha(60, 45), 0, "가운데는 게임이 그대로 보인다");
        assert_eq!(alpha(3, 3), 0);
        assert_eq!(alpha(60, 20), 255);
        assert_eq!(alpha(20, 45), 255);
        // 곱해 둔 색은 투명도를 넘지 않는다.
        assert!(
            out.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[..3].iter().all(|c| *c <= p[3]))
        );
    }

    #[test]
    fn it_moves_and_works_without_the_screen_behind() {
        let c = ring();
        let (a, b) = (painted(&c, 0.0), painted(&c, 1.0));
        assert_ne!(a, b);
        let alpha = a[(20 * 120 + 60) * 4 + 3];
        assert!((40..255).contains(&alpha), "맑은 유리 {alpha}");
    }

    #[test]
    fn the_quick_angle_is_close_enough() {
        for i in 0..360 {
            let a = (i as f32 - 179.5).to_radians();
            let got = angle(a.sin() * 3.0, a.cos() * 3.0);
            assert!((got - a).abs() < 0.006, "{a} {got}");
        }
    }

    /// 창이 게임 화면 가장자리에 걸려도 된다.
    #[test]
    fn the_back_may_stick_out_of_the_screen() {
        let mut c = ring();
        let frame = Frame {
            width: 50,
            height: 40,
            pixels: vec![255; 50 * 40 * 4],
        };
        c.set_back(&frame, Area::new(-30, 20, SIZE.0, SIZE.1));
        painted(&c, 0.0);
        // 그릴 곳보다 고리가 커도 된다.
        c.paint(0.0, &mut [0; 30 * 20 * 4], (30, 20), (-40, 5));
    }
}
