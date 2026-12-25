//! 그림과 위치. 화면을 찍는 쪽과 읽는 쪽이 같이 쓴다.

/// 사각형. 화면 좌표로도, 그림 안의 좌표로도 쓴다.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

/// 읽은 글 한 줄. 좌표는 읽은 그림 기준이다.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// 위에서 아래로 저장된 BGRA 그림.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Frame {
    /// 캡처가 막힌 환경에서는 전부 검은 그림이 나온다. 듬성듬성 봐서 그런 그림인지 판단한다.
    pub fn is_blank(&self) -> bool {
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .step_by(97)
            .all(|p| p[0] < 4 && p[1] < 4 && p[2] < 4)
    }

    /// 안쪽만 남긴다. 그림을 하나 더 만들지 않는다.
    pub fn keep(&mut self, area: Area) {
        let whole = self.width as usize * 4;
        let (left, row) = (area.x as usize * 4, area.width as usize * 4);
        if (area.width as u32, area.height as u32) == (self.width, self.height) {
            return;
        }
        for y in 0..area.height as usize {
            let from = (y + area.y as usize) * whole + left;
            self.pixels.copy_within(from..from + row, y * row);
        }
        self.pixels.truncate(area.height as usize * row);
        (self.width, self.height) = (area.width as u32, area.height as u32);
    }

    /// 일부를 잘라 `scale`배로 키우거나 줄인다. 그림 밖으로 나간 부분은 잘린다.
    pub fn crop(&self, area: Area, scale: f32) -> Frame {
        let (w, h) = (self.width as i32, self.height as i32);
        let (x0, y0) = (area.x.clamp(0, w), area.y.clamp(0, h));
        let (x1, y1) = (
            (area.x + area.width).clamp(x0, w),
            (area.y + area.height).clamp(y0, h),
        );
        let (cw, ch) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let (width, height) = (
            (cw as f32 * scale).round() as usize,
            (ch as f32 * scale).round() as usize,
        );
        if width == 0 || height == 0 {
            return Frame {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            };
        }
        // 가로 위치마다 (왼쪽 칸, 오른쪽 칸, 오른쪽 비율 0~256)을 미리 구해 둔다.
        let at = |i: usize, count: usize| {
            let p = ((i as f32 + 0.5) / scale - 0.5).clamp(0.0, count as f32 - 1.0);
            let a = p as usize;
            (a, (a + 1).min(count - 1), ((p - a as f32) * 256.0) as u32)
        };
        let columns: Vec<_> = (0..width).map(|x| at(x, cw)).collect();
        let stride = self.width as usize * 4;
        let start = |y: usize| (y0 as usize + y) * stride + x0 as usize * 4;
        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let (ya, yb, fy) = at(y, ch);
            let top = &self.pixels[start(ya)..start(ya) + cw * 4];
            let bottom = &self.pixels[start(yb)..start(yb) + cw * 4];
            for &(xa, xb, fx) in &columns {
                for c in 0..4 {
                    let mix = |row: &[u8]| {
                        u32::from(row[xa * 4 + c]) * (256 - fx) + u32::from(row[xb * 4 + c]) * fx
                    };
                    pixels.push(((mix(top) * (256 - fy) + mix(bottom) * fy) >> 16) as u8);
                }
            }
        }
        Frame {
            width: width as u32,
            height: height as u32,
            pixels,
        }
    }
}
