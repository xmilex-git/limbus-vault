//! 패널과 본 창이 같이 쓰는 작은 그리기 도구.
//!
//! 그릴 때마다 눌리는 자리를 새로 적는다. 그래서 보이는 것과 눌리는 것이 어긋날 수 없다.

use guide::data::GiftId;
use platform::image;
use platform::paint::{Align, Color, Fill, Font, Pen, Rect, Weight};
use vision::icon::Icons;

use crate::reader::Reader;

pub const MINT: Color = Color(0x3D_DBB4, 1.0);
pub const GREY: Color = Color(0xA9_B4BE, 1.0);
pub const RED: Color = Color(0xFF_4D4F, 1.0);
pub const YELLOW: Color = Color(0xF2_C14E, 1.0);
/// 판의 바탕. 뒤의 게임 화면이 살짝 비친다.
pub const BACK: Color = Color(0x12_1923, 0.88);
/// 필수.
pub const TIER_S: Color = Color(0xF0_814E, 1.0);
pub const TIER_A: Color = Color(0x6B_A0FA, 1.0);
pub const TIER_B: Color = Color(0x9F_B0C0, 1.0);
pub const INK: Color = Color(0x08_1410, 1.0);
pub const TEXT: Color = Color(0xEE_F3F6, 1.0);
pub const DIM: Color = Color(0xA3_B0BA, 1.0);
pub const WHITE: Color = Color(0xFF_FFFF, 1.0);

pub const TITLE: Font = Font(20, Weight::Bold);
pub const HEAD: Font = Font(14, Weight::Bold);
pub const NAME: Font = Font(14, Weight::Medium);
pub const BODY: Font = Font(13, Weight::Regular);
pub const STRONG: Font = Font(13, Weight::Medium);
pub const SMALL: Font = Font(12, Weight::Regular);
pub const TINY: Font = Font(10, Weight::Medium);
pub const SYMBOL: Font = Font(12, Weight::Symbol);

/// 그림 글자 (Segoe MDL2 Assets).
pub mod sign {
    pub const CLOSE: &str = "\u{E8BB}";
    pub const MINIMISE: &str = "\u{E921}";
    pub const PIN: &str = "\u{E718}";
    pub const DOWN: &str = "\u{E70D}";
    pub const UP: &str = "\u{E70E}";
    pub const CHECK: &str = "\u{E73E}";
    pub const HOME: &str = "\u{E80F}";
    pub const BOOK: &str = "\u{E8F1}";
    pub const FLAG: &str = "\u{E7C1}";
    pub const GEAR: &str = "\u{E713}";
    pub const EYE: &str = "\u{E890}";
    pub const MINUS: &str = "\u{E738}";
    pub const BACK: &str = "\u{E72B}";
    pub const PLUS: &str = "\u{E710}";
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Guides,
    Run,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Now,
    Gifts,
    Crafts,
}

/// 누르면 일어나는 일.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Choose(usize),
    /// 고르지 않고 내용만 본다.
    Look(usize),
    /// 원본 공략 글을 편다.
    Read(usize),
    /// 글에서 정리한 것만 본다.
    Digest,
    /// 공략 글의 몇 번째 제목으로 간다.
    Jump(u8),
    /// 글 속 인터넷 주소를 연다.
    Browse(u16),
    Zoom(u16),
    Unzoom,
    Plan(u8),
    /// 덱 키워드 4단계를 전부 합성할지, 공략 것만 할지.
    FuseAll(bool),
    FloorDown,
    FloorUp,
    Toggle(GiftId),
    Tab(Tab),
    Fold,
    Page(Page),
    OpenHome,
    NewRun,
    Misread,
    /// 이 칸을 잘못 읽었다.
    Wrong(u8),
    /// 실제로는 이것이다.
    Answer(u16),
    /// 보기에 없거나, 화면 전체가 틀렸다.
    NoAnswer,
    CancelFix,
    ResetPlace,
    ShowMarks,
    ShowPanel,
    ShowCapture,
    /// 창을 닫아도 알림 영역에 남을지.
    Stay,
    ChangeKey,
    Update,
    OpenReleases,
    OpenFolder,
    /// 본 창을 다른 창보다 항상 위에 둘지.
    Pin,
    Minimise,
    Close,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Main,
    Quiet,
    Danger,
}

pub struct Ui<'a> {
    pub pen: &'a Pen<'a>,
    pub icons: &'a Icons,
    pub mouse: Option<(f32, f32)>,
    /// 키보드로 고른 순서.
    pub focus: Option<usize>,
    pub hot: Vec<(Rect, Act)>,
    /// 이 밖의 것은 눌리지 않는다. 스크롤되는 곳에서 쓴다.
    pub limit: Option<Rect>,
    /// 이보다 위에서 구르면 본문이 움직인다. 본문 전체 높이를 적어 둔다.
    pub tall: f32,
    /// 마우스가 올라간 기프트와 그 자리.
    pub over: Option<(GiftId, Rect)>,
    /// 펼쳐 둔 공략 글. 다음에 그릴 때 다시 넣어 주면 새로 놓지 않는다.
    pub reader: Option<Reader>,
}

impl<'a> Ui<'a> {
    pub fn new(pen: &'a Pen<'a>, icons: &'a Icons, mouse: Option<(f32, f32)>) -> Self {
        Self {
            pen,
            icons,
            mouse,
            focus: None,
            hot: Vec::new(),
            limit: None,
            tall: 0.0,
            over: None,
            reader: None,
        }
    }

    /// 마우스가 여기 있는지.
    pub fn hovered(&self, area: Rect) -> bool {
        self.mouse
            .is_some_and(|m| area.contains(m) && self.limit.is_none_or(|l| l.contains(m)))
    }

    /// 눌리는 자리로 적고, 강조해서 그려야 하는지 돌려준다.
    pub fn touch(&mut self, area: Rect, act: Act) -> bool {
        let visible = self
            .limit
            .is_none_or(|l| area.bottom() > l.y + 4.0 && area.y < l.bottom() - 4.0);
        if !visible {
            return false;
        }
        let focused = self.focus == Some(self.hot.len());
        // 잘려서 안 보이는 부분은 눌리지 않는다.
        let seen = self.limit.map_or(area, |l| {
            let y = area.y.max(l.y);
            Rect::new(area.x, y, area.w, area.bottom().min(l.bottom()) - y)
        });
        self.hot.push((seen, act));
        if focused {
            self.pen.stroke(area.inset(-3.0), 10.0, 2.0, MINT.fade(0.9));
        }
        focused || self.hovered(area)
    }

    /// 누른 자리의 일. 겹치면 나중에 그린 것이 이긴다.
    pub fn hit(hot: &[(Rect, Act)], at: (f32, f32)) -> Option<Act> {
        hot.iter()
            .rev()
            .find(|(r, _)| r.contains(at))
            .map(|(_, a)| *a)
    }

    pub fn text(&self, area: Rect, text: &str, font: Font, color: Color) {
        self.pen.text(area, text, font, Align::Left, color);
    }

    /// 여러 줄 글. 쓴 만큼 `area`를 위에서 깎는다.
    pub fn para(&self, area: &mut Rect, text: &str, font: Font, color: Color) {
        let (_, h) = self.pen.measure(text, font, area.w);
        let mut line = area.cut_top(h);
        // 잰 높이 그대로면 마지막 줄이 반올림 때문에 잘릴 수 있다.
        line.h += 1.0;
        self.pen.text(line, text, font, Align::Left, color);
    }

    pub fn button(&mut self, area: Rect, label: &str, act: Act, style: Style) {
        let over = self.touch(area, act);
        let r = area.h / 2.0;
        let (fill, line, ink): (Fill, Color, Color) = match style {
            Style::Main => (
                Fill::Down(
                    MINT.fade(if over { 1.0 } else { 0.92 }),
                    Color(0x25_B892, if over { 1.0 } else { 0.92 }),
                ),
                WHITE.fade(0.45),
                INK,
            ),
            Style::Quiet => (
                Fill::Down(
                    WHITE.fade(if over { 0.24 } else { 0.13 }),
                    WHITE.fade(if over { 0.14 } else { 0.05 }),
                ),
                WHITE.fade(0.22),
                TEXT,
            ),
            Style::Danger => (
                Fill::Flat(RED.fade(if over { 0.35 } else { 0.18 })),
                RED.fade(0.5),
                TEXT,
            ),
        };
        self.pen.fill(area, r, fill);
        self.pen.stroke(area.inset(0.5), r, 1.0, line);
        self.pen.text(area, label, STRONG, Align::Centre, ink);
    }

    /// 그림 글자 하나짜리 둥근 단추.
    pub fn round(&mut self, area: Rect, symbol: &str, act: Act) {
        let over = self.touch(area, act);
        self.pen.fill(
            area,
            area.h / 2.0,
            WHITE.fade(if over { 0.26 } else { 0.10 }),
        );
        self.pen.text(area, symbol, SYMBOL, Align::Centre, TEXT);
    }

    pub fn switch(&mut self, area: Rect, on: bool, act: Act) {
        let over = self.touch(area, act);
        let r = area.h / 2.0;
        let back = if on {
            MINT.fade(0.85)
        } else {
            WHITE.fade(if over { 0.25 } else { 0.15 })
        };
        self.pen.fill(area, r, back);
        self.pen.stroke(area.inset(0.5), r, 1.0, WHITE.fade(0.25));
        let x = if on { area.right() - area.h } else { area.x };
        self.pen
            .fill(Rect::new(x, area.y, area.h, area.h).inset(3.0), r, WHITE);
    }

    /// 얇은 띠의 바탕. 테두리는 옅은 색 1점이다.
    pub fn plate(&self, area: Rect, edge: Color) {
        self.pen.fill(area, 16.0, BACK);
        self.pen.stroke(area.inset(0.5), 16.0, 1.0, edge.fade(0.42));
    }

    /// 등급 글자가 든 네모.
    pub fn badge(&self, area: Rect, letter: &str, color: Color) {
        let radius = area.h * 0.28;
        self.pen.fill(area, radius, color.fade(0.17));
        self.pen
            .stroke(area.inset(0.5), radius, 1.0, color.fade(0.38));
        // "2/3"처럼 길면 조금 작게.
        let size = if letter.chars().count() > 1 {
            0.38
        } else {
            0.45
        };
        let font = Font((area.h * size).round() as u16, Weight::Bold);
        self.pen.text(area, letter, font, Align::Centre, color);
    }

    /// 두세 글자가 든 네모. 층을 적는다.
    pub fn badge_wide(&self, area: Rect, label: &str) {
        self.pen.fill(area, 11.0, MINT.fade(0.15));
        self.pen.stroke(area.inset(0.5), 11.0, 1.0, MINT.fade(0.35));
        self.pen.text(area, label, HEAD, Align::Centre, MINT);
    }

    /// 이름 옆에 붙는 "추천" 알약. 차지한 너비를 돌려준다.
    pub fn pill(&self, x: f32, middle: f32, label: &str, color: Color) -> f32 {
        let w = self.pen.measure(label, TINY, 200.0).0 + 13.0;
        let area = Rect::new(x, middle - 8.5, w, 17.0);
        self.pen.fill(area, 8.5, color);
        self.pen.text(area, label, TINY, Align::Centre, INK);
        w
    }

    /// 작은 알약 모양 글. 차지한 너비를 돌려준다.
    pub fn chip(&self, x: f32, y: f32, label: &str, color: Color) -> f32 {
        let w = self.pen.measure(label, TINY, 400.0).0 + 16.0;
        let area = Rect::new(x, y, w, 20.0);
        self.pen.fill(area, 10.0, color.fade(0.16));
        self.pen
            .stroke(area.inset(0.5), 10.0, 1.0, color.fade(0.35));
        self.pen.text(area, label, TINY, Align::Centre, color);
        w
    }

    /// 유리판. 위쪽 가장자리가 빛을 받고 아래로 갈수록 옅어진다.
    pub fn glass(&self, area: Rect, radius: f32) {
        let p = self.pen;
        p.fill(
            area,
            radius,
            Fill::Slant(WHITE.fade(0.09), WHITE.fade(0.025), WHITE.fade(0.05)),
        );
        self.rim(area, radius);
    }

    /// 유리 테두리에 도는 빛.
    pub fn rim(&self, area: Rect, radius: f32) {
        self.pen.stroke(
            area.inset(0.5),
            radius,
            1.0,
            Fill::Slant(WHITE.fade(0.55), WHITE.fade(0.08), WHITE.fade(0.28)),
        );
        self.pen.stroke(
            area.inset(1.5),
            radius - 1.0,
            1.0,
            Fill::Down(WHITE.fade(0.14), WHITE.fade(0.0)),
        );
    }

    /// 기프트 그림. `faded`면 흐리게.
    pub fn gift(&self, area: Rect, id: GiftId, faded: bool) {
        self.pen.fill(area, area.h * 0.2, Color(0x05_070B, 0.75));
        let load = || image::unpack(self.icons.png(id)).ok();
        self.pen.picture(
            id.into(),
            area.inset(1.0),
            if faded { 0.35 } else { 1.0 },
            load,
        );
    }
}
