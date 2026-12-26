//! 게임 화면의 배치. 기준은 2560×1369 창에서 잰 좌표다.
//!
//! 게임 UI는 창 **너비**에 맞춰 커지고, 위아래로는 가운데에 붙는다. 그래서 창이 낮으면 위아래가
//! 잘리고, 높으면 여백이 생긴다. 지도 층 이름과 위쪽 막대만 창 위에 붙는다.

use crate::frame::Area;

pub const WIDTH: f32 = 2560.0;
pub const HEIGHT: f32 = 1369.0;

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub scale: f32,
    /// 가운데 붙는 배치의 위쪽 여백 (창 픽셀, 낮은 창에서는 음수).
    pub top: f32,
}

impl Layout {
    pub fn new(width: u32, height: u32) -> Self {
        let scale = width as f32 / WIDTH;
        Self {
            scale,
            top: (height as f32 - HEIGHT * scale) / 2.0,
        }
    }

    /// 기준 좌표 → 창 픽셀.
    pub fn area(&self, a: Area) -> Area {
        let s = |v: i32| v as f32 * self.scale;
        Area::new(
            s(a.x).round() as i32,
            (s(a.y) + self.top).round() as i32,
            s(a.width).round() as i32,
            s(a.height).round() as i32,
        )
    }

    /// 창 맨 위에 붙는 자리.
    pub fn pinned(&self, a: Area) -> Area {
        Area {
            y: (a.y as f32 * self.scale).round() as i32,
            ..self.area(a)
        }
    }

    /// 창 픽셀 → 기준 좌표.
    pub fn x(&self, x: f32) -> f32 {
        x / self.scale
    }
    pub fn y(&self, y: f32) -> f32 {
        (y - self.top) / self.scale
    }
}

/// 이름과 표시 테두리가 놓이는 칸. 모두 기준 좌표.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// 이름이 적힌 자리.
    pub name: Area,
    /// 테두리를 그릴 자리.
    pub frame: Area,
}

/// 상점 진열대 8칸.
pub fn shop() -> impl Iterator<Item = Slot> {
    (0..8).map(|i| {
        let (cx, y) = (1248 + i % 4 * 307, 625 + i / 4 * 307);
        Slot {
            name: Area::new(cx - 146, y, 292, 48),
            frame: Area::new(cx - 84, y - 205, 168, 148),
        }
    })
}

/// 진열대에서 팔린 칸에 뜨는 "구매 완료"의 자리.
pub fn sold(slot: &Slot) -> Area {
    let f = slot.frame;
    Area::new(f.x + 18, f.y - 14, f.width - 36, 32)
}
/// 상점 왼쪽 텔레비전. 그림뿐이라 덮어도 된다.
pub const SHOP_PICTURE: Area = Area::new(252, 262, 656, 398);

/// 합성창 왼쪽. 창 테두리뿐이라 덮어도 된다. 위에는 「E.G.O 기프트」 단추가 있다.
pub const FUSE_SPARE: Area = Area::new(14, 141, 314, 1100);

/// 스킬 교체 화면의 "○○ 스킬 교체".
pub const SWAP_TITLE: Area = Area::new(440, 200, 700, 80);
/// "SKILL 1x3"의 끝 숫자 셋.
pub const SWAP_COUNTS: [Area; 3] = [
    Area::new(1342, 229, 20, 41),
    Area::new(1498, 229, 20, 41),
    Area::new(1653, 229, 20, 41),
];
/// 확인 단추 오른쪽의 빈자리.
pub const SWAP_SPARE: Area = Area::new(1842, 1002, 466, 106);
/// 교체 카드 셋: 1→2, 2→3, 1→3.
pub const SWAP_CARDS: [Area; 3] = [
    Area::new(322, 366, 606, 604),
    Area::new(975, 366, 606, 604),
    Area::new(1626, 366, 606, 604),
];

/// 기프트 카드 아래 붙은 고난: 적 레벨 증가의 붉은 바탕, 그 숫자, 내용. 내용은 한 줄에서 세 줄까지다.
pub fn trial(card: Area) -> [Area; 3] {
    [
        Area::new(card.x + 8, card.y + 552, 108, 86),
        Area::new(card.x + 22, card.y + 592, 80, 46),
        Area::new(card.x + 28, card.y + 648, 444, 136),
    ]
}

/// 카드가 `n`장일 때의 홀짝에 맞는 자리들. 실제로 몇 장인지는 읽어 봐야 안다.
pub fn cards(even: bool) -> impl Iterator<Item = Slot> {
    let count = if even { 4 } else { 3 };
    (0..count).map(move |i| {
        let cx = 1276.0 + (i as f32 - (count - 1) as f32 / 2.0) * 529.6;
        Slot {
            name: Area::new(cx as i32 - 215, 302, 430, 76),
            frame: Area::new(cx as i32 - 238, 262, 500, 790),
        }
    })
}

/// 테마팩 자리. 팩은 가만히 있지 않고 흔들려서 넉넉하게 잡는다.
pub fn packs(even: bool) -> impl Iterator<Item = Slot> {
    let count = if even { 4 } else { 5 };
    (0..count).map(move |i| {
        let cx = 1279 + (i * 2 - (count - 1)) * 210;
        Slot {
            name: Area::new(cx - 200, 826, 400, 100),
            frame: Area::new(cx - 190, 330, 380, 690),
        }
    })
}

/// 테마팩 이름 줄의 가운데 높이.
pub fn pack_middle(pack: &Slot) -> i32 {
    pack.name.y + 53
}

/// 익스트림 팩은 틀이 커서 이름이 이만큼 더 아래에 있다.
pub const EXTREME_NAME: i32 = 52;

/// 테마팩 이름 한 줄. 위의 영문 장식을 뺀 자리다.
pub fn pack_line(pack: &Slot) -> Area {
    Area::new(pack.name.x, pack.name.y + 22, pack.name.width, 64)
}

/// 테마팩 아래 클리어 보너스 아이콘 4개.
pub fn pack_bonus(pack: &Slot) -> [Area; 4] {
    let cx = pack.name.x + pack.name.width / 2;
    [-124, -36, 52, 140].map(|dx| Area::new(cx + dx - 46, 1044, 92, 92))
}

/// 보너스 기프트 아래의 「보유 중」.
pub fn bonus_tag(bonus: Area) -> Area {
    Area::new(bonus.x + 9, bonus.y + 92, 74, 28)
}

/// 기프트 카드 왼쪽 위의 「보유 중」. 카드가 뜨고 가라앉아 넉넉하게 잡는다.
pub fn card_tag(card: &Slot) -> Area {
    Area::new(card.frame.x + 22, card.frame.y - 4, 116, 52)
}

/// 기프트 창의 탭: 보유, 클리어 보상, 현재 팩 한정, 등장 가능. 창이 미끄러져 들어와 위아래로 넉넉하다.
pub const TABS: [Area; 4] = [
    Area::new(1242, 300, 210, 130),
    Area::new(1488, 300, 210, 130),
    Area::new(1735, 300, 210, 130),
    Area::new(1978, 300, 210, 130),
];

/// 합성 창의 「조합식」 단추.
pub const RECIPES: Area = Area::new(1210, 270, 260, 90);

/// 시작 키워드 고르기의 위 두 줄. 스크롤하지 않았을 때의 자리다.
pub fn keywords() -> impl Iterator<Item = Slot> {
    (0..8).map(|i| {
        let (cx, y) = (428 + i % 4 * 297, 262 + i / 4 * 410);
        Slot {
            name: Area::new(cx - 120, y + 12, 240, 54),
            frame: Area::new(cx - 142, y, 284, 392),
        }
    })
}

/// 상점 키워드 새로고침의 열 칸. 화면에 적힌 차례([`KEYWORDS`](crate::screen::KEYWORDS))는 늘 같다.
pub fn refresh_keywords() -> impl Iterator<Item = Area> {
    (0..10).map(|i| Area::new(557 + (i % 5) * 3073 / 10, 430 + i / 5 * 278, 222, 264))
}

/// 키워드 새로고침 창에서 "새로고침" 단추 오른쪽의 빈자리.
pub const REFRESH_SPARE: Area = Area::new(1828, 1036, 300, 108);

/// 지도 왼쪽 위의 테마팩 이름. 창 맨 위에 붙는 자리다.
pub const MAP_PACK: Area = Area::new(76, 238, 640, 52);

/// 편성 12칸. 수감자 순서와 같다.
pub fn formation() -> impl Iterator<Item = Slot> {
    (0..12).map(|i| {
        let (right, y) = (696.0 + (i % 6) as f32 * 264.7, 504 + i / 6 * 397);
        let right = right as i32;
        Slot {
            name: Area::new(right - 192, y, 196, 108),
            frame: Area::new(right - 232, y - 238, 252, 366),
        }
    })
}

/// 편성 화면의 이름은 아래에 맞춰 많아야 세 줄이다. 위에서부터 한 줄씩.
pub fn name_lines(slot: &Slot) -> [Area; 3] {
    let a = slot.name;
    [6, 39, 71].map(|y| Area::new(a.x, a.y + y, a.width - 8, 32))
}

/// 합성·판매·강화 화면의 보유 기프트 격자가 시작되는 열들.
pub const GRID_COLUMNS: [i32; 5] = [1367, 1550, 1734, 1917, 2101];
/// 합성 화면만 간격이 조금 넓다.
pub const FUSE_COLUMNS: [i32; 5] = [1356, 1548, 1740, 1932, 2124];
/// 기프트 목록 화면의 열들.
pub const LIST_COLUMNS: [i32; 5] = [1344, 1526, 1708, 1888, 2068];
/// 관측 화면의 열들.
pub const OBSERVE_COLUMNS: [i32; 8] = [264, 432, 600, 764, 930, 1098, 1262, 1428];

/// 관측 화면의 키워드 칸. `KEYWORDS` 차례이고 마지막은 범용이다.
pub fn observe_tab(i: usize) -> Area {
    Area::new(173 + 124 * i as i32, 291, 110, 105)
}
/// 관측 화면 오른쪽, 고른 기프트 셋의 이름.
pub const OBSERVE_PICKS: [Area; 3] = [
    Area::new(1853, 392, 520, 50),
    Area::new(1853, 613, 520, 50),
    Area::new(1853, 834, 520, 50),
];

/// 관측 화면의 "선택 1/3" 단추.
pub const OBSERVE_DONE: Area = Area::new(2040, 1066, 330, 106);

/// 시작 키워드 화면 오른쪽, 그 키워드가 주는 기프트 셋의 이름.
pub const START_GIFTS: [Area; 3] = [
    Area::new(1728, 404, 600, 54),
    Area::new(1728, 618, 600, 54),
    Area::new(1728, 830, 600, 54),
];
/// 시작 키워드 화면의 "선택 0/3".
pub const START_COUNT: Area = Area::new(2040, 1096, 300, 84);

/// 테마팩 화면의 "새로고침 4/5" 단추.
pub const REFRESH: Area = Area::new(2000, 54, 330, 87);

/// 상점 오른쪽 위의 "새로고침"과 "키워드 새로고침" 단추.
pub const SHOP_REFRESH: Area = Area::new(1866, 164, 258, 84);
pub const SHOP_KEYWORD: Area = Area::new(2152, 164, 260, 84);

/// 테마팩 화면 왼쪽 위의 "테마팩 관측" 단추.
pub const OBSERVE_PACK: Area = Area::new(245, 52, 264, 82);

/// 테마팩 관측 창에서 팩이 걸린 파란 선반의 색을 볼 세로줄. 팩과 팩 사이다.
pub const RAIL_X: i32 = 1405;
/// 팩이 보이는 위아래 끝.
pub const RAIL_ROOM: (i32, i32) = (354, 1016);

/// 관측 창의 팩은 고르는 화면의 팩을 이만큼 줄인 것이다.
pub const HUNG: f32 = 0.525;

/// 선반 위 끝이 `rail`일 때 거기 걸린 팩 다섯.
pub fn hung_packs(rail: i32) -> impl Iterator<Item = Slot> {
    (0..5).map(move |i| {
        let cx = 1288 + i * 2346 / 10;
        Slot {
            name: Area::new(cx - 108, rail + 310, 216, 50),
            frame: Area::new(cx - 97, rail + 42, 194, 362),
        }
    })
}

/// 편성 화면 오른쪽 아래의 "별빛 보너스". 던전에 들어가기 전에만 있다.
pub const STARLIGHT: Area = Area::new(2160, 1008, 130, 66);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taller_window_moves_the_centre_down() {
        let full = Layout::new(2560, 1440);
        assert_eq!(full.area(Area::new(1100, 625, 100, 48)).y, 661);
        let half = Layout::new(1280, 685);
        let a = half.area(Area::new(1100, 625, 100, 48));
        assert_eq!((a.x, a.width, a.height), (550, 50, 24));
    }

    #[test]
    fn low_windows_cut_the_top() {
        let l = Layout::new(2504, 877);
        assert!(l.top < 0.0);
        let a = l.area(Area::new(0, 700, 10, 10));
        assert!((l.y(a.y as f32) - 700.0).abs() < 1.0);
    }
}
