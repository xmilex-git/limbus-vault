//! 축소한 화면을 비교해 "새 화면이 떠서 멈췄는지" 판단한다.

pub const THUMB_W: usize = 64;
pub const THUMB_H: usize = 36;
const CELLS: usize = THUMB_W * THUMB_H;

/// 밝기가 이만큼 넘게 달라야 바뀐 칸으로 센다. 은은하게 깜빡이는 배경을 무시하기 위한 값이다.
const CELL_DELTA: u8 = 14;
/// 연속한 두 장에서 바뀐 칸이 이 이하면 화면이 멈춘 것으로 본다.
const STILL_CELLS: usize = 24;
/// 이미 저장한 화면과 바뀐 칸이 이 이상이어야 새 화면이다. `STILL_CELLS`보다 커야 떨림을 새 화면으로 착각하지 않는다.
const NEW_CELLS: usize = 28;
/// 전투처럼 계속 움직이는 화면은 이 간격으로만 한 장씩 남긴다.
const MOVING_INTERVAL_MS: u64 = 60_000;
/// 비교용으로 기억하는 저장 화면 수. 한 장에 약 2.3KB다.
const REMEMBERED: usize = 512;

/// 화면을 64x36 밝기로 줄인 것.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thumb([u8; CELLS]);

impl Thumb {
    /// `THUMB_W` x `THUMB_H` 크기의 BGRA 픽셀에서 만든다.
    pub fn from_bgra(pixels: &[u8]) -> Self {
        assert_eq!(pixels.len(), CELLS * 4);
        let mut cells = [0; CELLS];
        for (cell, p) in cells.iter_mut().zip(pixels.as_chunks::<4>().0) {
            let luma = u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77;
            *cell = (luma >> 8) as u8;
        }
        Self(cells)
    }

    pub fn changed_cells(&self, other: &Self) -> usize {
        self.0
            .iter()
            .zip(&other.0)
            .filter(|(a, b)| a.abs_diff(**b) > CELL_DELTA)
            .count()
    }
}

/// 이만큼 바뀌면 화면이 통째로 바뀌는 중이다.
const JUMP_CELLS: usize = 90;

/// 화면이 지금 움직이는지. 자주 볼 때 쓴다.
#[derive(Default)]
pub struct Motion {
    /// 최근 두 장. 한 장만 보면 천천히 나타나는 화면을 멈춘 것으로 착각한다.
    recent: [Option<Thumb>; 2],
    now: Option<usize>,
    /// 요즘 늘 이만큼은 움직인다. 테마팩은 가만히 있어도 흔들린다.
    usual: usize,
    jumped: bool,
}

impl Motion {
    pub fn add(&mut self, thumb: Thumb) {
        let changed = |t: &Option<Thumb>| t.as_ref().map(|t| t.changed_cells(&thumb));
        self.now = match (changed(&self.recent[0]), changed(&self.recent[1])) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
        let now = self.now.unwrap_or(0);
        self.jumped = now >= JUMP_CELLS && now > self.usual * 2;
        self.usual = (self.usual * 7 + now) / 8;
        self.recent = [Some(thumb), self.recent[0]];
    }

    pub fn still(&self) -> bool {
        self.now.is_some_and(|n| n <= STILL_CELLS)
    }

    /// 평소보다 훨씬 크게 바뀌는 중이다.
    pub fn jumped(&self) -> bool {
        self.jumped
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// 처음 보는 화면이 떠서 멈췄다.
    Settled,
    /// 화면이 오래 계속 움직인다.
    Moving,
}

#[derive(Default)]
pub struct Watcher {
    previous: Option<Thumb>,
    saved: std::collections::VecDeque<Thumb>,
    moving_since: Option<u64>,
}

impl Watcher {
    /// 새로 읽은 축소 화면을 넣는다. 저장할 만한 화면이면 이유를 돌려준다.
    /// 실제로 저장했으면 `mark_saved`를 불러야 같은 화면이 다시 나오지 않는다.
    pub fn observe(&mut self, thumb: Thumb, now_ms: u64) -> Option<Reason> {
        let still = self
            .previous
            .replace(thumb)
            .is_some_and(|p| p.changed_cells(&thumb) <= STILL_CELLS);
        let reason = if still {
            self.moving_since = None;
            Reason::Settled
        } else {
            let since = *self.moving_since.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) < MOVING_INTERVAL_MS {
                return None;
            }
            self.moving_since = Some(now_ms);
            Reason::Moving
        };
        self.is_new(&thumb).then_some(reason)
    }

    pub fn mark_saved(&mut self, thumb: Thumb) {
        if self.saved.len() == REMEMBERED {
            self.saved.pop_front();
        }
        self.saved.push_back(thumb);
    }

    /// 창 크기가 바뀌거나 게임을 떠났다 돌아오면 직전 화면과의 비교를 새로 시작한다.
    pub fn interrupt(&mut self) {
        self.previous = None;
        self.moving_since = None;
    }

    /// 창 비율이 달라지면 같은 화면이라도 다시 모아야 하므로 저장 기억까지 지운다.
    pub fn forget_saved(&mut self) {
        self.interrupt();
        self.saved.clear();
    }

    fn is_new(&self, thumb: &Thumb) -> bool {
        self.saved
            .iter()
            .rev()
            .all(|s| s.changed_cells(thumb) >= NEW_CELLS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(level: u8) -> Thumb {
        Thumb([level; CELLS])
    }

    /// 앞쪽 `n`칸만 밝은 화면.
    fn lit(n: usize) -> Thumb {
        let mut t = flat(20);
        t.0[..n].fill(200);
        t
    }

    fn settle(w: &mut Watcher, t: Thumb, now: u64) -> Option<Reason> {
        w.observe(t, now);
        let r = w.observe(t, now + 500);
        if r.is_some() {
            w.mark_saved(t);
        }
        r
    }

    #[test]
    fn waits_until_the_screen_stops() {
        let mut w = Watcher::default();
        assert_eq!(w.observe(flat(0), 0), None);
        assert_eq!(w.observe(flat(100), 500), None);
        assert_eq!(w.observe(flat(100), 1000), Some(Reason::Settled));
    }

    #[test]
    fn does_not_save_a_known_screen_again() {
        let mut w = Watcher::default();
        assert_eq!(settle(&mut w, flat(0), 0), Some(Reason::Settled));
        assert_eq!(settle(&mut w, flat(100), 1000), Some(Reason::Settled));
        assert_eq!(settle(&mut w, flat(0), 2000), None);
    }

    #[test]
    fn retries_when_saving_failed() {
        let mut w = Watcher::default();
        w.observe(flat(0), 0);
        assert!(w.observe(flat(0), 500).is_some());
        assert!(w.observe(flat(0), 1000).is_some());
    }

    #[test]
    fn flicker_is_not_a_new_screen_but_one_changed_card_is() {
        let mut w = Watcher::default();
        settle(&mut w, lit(0), 0);
        assert_eq!(settle(&mut w, lit(STILL_CELLS), 1000), None);
        assert_eq!(settle(&mut w, lit(NEW_CELLS), 2000), Some(Reason::Settled));
    }

    #[test]
    fn constant_motion_is_sampled_once_per_interval() {
        let mut w = Watcher::default();
        let mut hits = Vec::new();
        for i in 0..=260u64 {
            // 매번 크게 달라지는 화면
            let t = flat((i * 37 % 251) as u8);
            let now = i * 500;
            if let Some(r) = w.observe(t, now) {
                hits.push((now, r));
            }
        }
        assert_eq!(hits, [(60_000, Reason::Moving), (120_000, Reason::Moving)]);
    }

    #[test]
    fn a_new_window_shape_collects_known_screens_again() {
        let mut w = Watcher::default();
        settle(&mut w, flat(50), 0);
        w.forget_saved();
        assert_eq!(settle(&mut w, flat(50), 1000), Some(Reason::Settled));
    }

    #[test]
    fn a_swaying_screen_is_neither_still_nor_jumping_but_a_new_one_jumps() {
        let mut m = Motion::default();
        for i in 0..40 {
            m.add(lit(if i % 4 < 2 { 0 } else { 150 }));
        }
        assert!(!m.still() && !m.jumped());
        m.add(flat(120));
        assert!(m.jumped());
        for _ in 0..3 {
            m.add(flat(120));
        }
        assert!(m.still() && !m.jumped());
    }

    #[test]
    fn a_slow_fade_is_not_still() {
        let mut m = Motion::default();
        for i in 0..5 {
            m.add(flat(i * 10));
        }
        assert!(!m.still());
    }

    #[test]
    fn luma_uses_bgra_order() {
        let px = |b, g, r| Thumb::from_bgra(&[b, g, r, 255].repeat(CELLS)).0[0];
        assert!(px(0, 255, 0) > px(0, 0, 255));
        assert!(px(0, 0, 255) > px(255, 0, 0));
    }
}
