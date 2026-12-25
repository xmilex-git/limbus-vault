//! 마우스를 올린 기프트나 팩의 설명 카드. 본 창, 안내 띠, 공략 글이 같이 쓴다.

use guide::advise::{Advisor, Rank, Tier};
use guide::data::{Data, GiftId, PackId};
use platform::paint::{Color, Font, Rect, Weight};

use crate::ui::*;

const WIDTH: f32 = 372.0;
const PAD: f32 = 16.0;
const NAME: Font = Font(16, Weight::Bold);
const PROSE: Color = Color(0xD3_DCE3, 1.0);
/// 이보다 많은 팩은 줄여서 적는다.
const PACKS: usize = 4;

/// 카드 안을 위에서 아래로 채운다. `show`가 거짓이면 높이만 잰다.
struct Column<'a, 'b> {
    ui: &'a Ui<'b>,
    left: Rect,
    show: bool,
}

impl Column<'_, '_> {
    fn gap(&mut self, h: f32) {
        self.left.cut_top(h);
    }

    /// `x`만큼 들여 쓴 글.
    fn prose(&mut self, x: f32, text: &str, font: Font, color: Color) {
        let w = self.left.w - x;
        let h = self.ui.pen.measure(text, font, w).1;
        let line = self.left.cut_top(h);
        if self.show {
            let at = Rect::new(line.x + x, line.y, w, h + 1.0);
            self.ui.text(at, text, font, color);
        }
    }

    /// 그림, 이름, 그 아래 알약들.
    fn title(&mut self, icon: Option<GiftId>, name: &str, chips: &[(String, Color)]) {
        const ICON: f32 = 48.0;
        let x = if icon.is_some() { ICON + 12.0 } else { 0.0 };
        let top = self.left.y;
        self.prose(x, name, NAME, TEXT);
        self.gap(6.0);
        let row = self.left.cut_top(20.0);
        if self.show {
            let mut at = row.x + x;
            for (label, color) in chips {
                at += self.ui.chip(at, row.y, label, *color) + 5.0;
            }
            if let Some(g) = icon {
                self.ui.gift(Rect::new(row.x, top, ICON, ICON), g, false);
            }
        }
        self.left.y = self.left.y.max(top + ICON.min(x));
    }

    /// 공략이 이것을 말하는 이유. 효과와 섞이지 않게 색 있는 판에 담는다.
    fn reason(&mut self, text: &str, color: Color) {
        self.gap(12.0);
        let h = self.ui.pen.measure(text, STRONG, self.left.w - 26.0).1 + 16.0;
        let r = self.left.cut_top(h);
        if self.show {
            self.ui.pen.fill(r, 9.0, color.fade(0.12));
            let bar = Rect::new(r.x, r.y + 8.0, 3.0, h - 16.0);
            self.ui.pen.fill(bar, 1.5, color);
            let at = Rect::new(r.x + 14.0, r.y + 8.0, r.w - 26.0, h - 15.0);
            self.ui.text(at, text, STRONG, TEXT);
        }
    }

    /// 한 문장에 한 줄.
    fn effect(&mut self, text: &str) {
        let all = sentences(text);
        if all.is_empty() {
            return;
        }
        self.gap(12.0);
        for (i, s) in all.iter().enumerate() {
            if i > 0 {
                self.gap(6.0);
            }
            if self.show && all.len() > 1 {
                let dot = Rect::new(self.left.x + 3.0, self.left.y + 7.0, 4.0, 4.0);
                self.ui.pen.fill(dot, 2.0, DIM.fade(0.8));
            }
            let x = if all.len() > 1 { 15.0 } else { 0.0 };
            self.prose(x, s, BODY, PROSE);
        }
    }

    /// 가는 줄과 작은 제목.
    fn head(&mut self, label: &str) {
        self.gap(12.0);
        let line = self.left.cut_top(1.0);
        if self.show {
            self.ui.pen.fill(line, 0.0, WHITE.fade(0.10));
        }
        self.gap(9.0);
        self.prose(0.0, label, TINY, DIM);
        self.gap(5.0);
    }

    /// 그림과 이름이 짝지어 이어진다. 자리가 없으면 짝째로 다음 줄에 간다.
    fn gifts(&mut self, data: &Data, all: &[GiftId]) {
        const ICON: f32 = 24.0;
        let mut x = 0.0;
        let mut row = self.left.cut_top(ICON);
        for g in all {
            let name = &data.gift(*g).name;
            let text = self.ui.pen.measure(name, SMALL, 400.0).0;
            let w = (ICON + 6.0 + text).min(row.w);
            if x > 0.0 && x + w > row.w {
                self.gap(5.0);
                row = self.left.cut_top(ICON);
                x = 0.0;
            }
            if self.show {
                let icon = Rect::new(row.x + x, row.y, ICON, ICON);
                self.ui.gift(icon, *g, false);
                let at = Rect::new(icon.right() + 6.0, row.y, w - ICON - 6.0, ICON);
                self.ui.text(at, name, SMALL, TEXT);
            }
            x += w + 14.0;
        }
    }
}

/// 문장마다 나눈다. 괄호 안에서는 안 나누고, 끝의 마침표는 뗀다.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut depth) = (0, 0);
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '.' if depth <= 0 && chars.peek().is_none_or(|(_, n)| *n == ' ') => {
                out.push(text[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push(text[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

fn grade(n: u8) -> &'static str {
    ["", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "EX"]
        .get(usize::from(n))
        .unwrap_or(&"")
}

fn fill_gift(c: &mut Column, data: &Data, advisor: Option<&Advisor>, id: GiftId) {
    let gift = data.gift(id);
    let advice = advisor.and_then(|a| a.worth(id));
    let mut chips = vec![
        (format!("{}등급", grade(gift.grade)), YELLOW),
        (gift.keyword.clone(), GREY),
    ];
    chips.retain(|(label, _)| !label.is_empty() && label != "등급");
    let mut accent = MINT;
    if let Some(a) = &advice {
        let (label, color) = match (a.rank, a.tier()) {
            (Rank::Avoid, _) => ("피하기", RED),
            (_, Tier::S) => ("필수", TIER_S),
            (_, Tier::A) => ("합성 재료", TIER_A),
            _ => ("노릴 기프트", TIER_B),
        };
        accent = color;
        chips.push((label.into(), color));
    }
    if advisor.is_some_and(|a| a.progress.owned.contains(&id)) {
        chips.push(("얻음".into(), MINT));
    }
    c.title(Some(id), &gift.name, &chips);
    // 공략에 이유가 없으면 효과가 대신 들어온다. 두 번 적지 않는다.
    if let Some(a) = advice.filter(|a| a.why != gift.effect) {
        c.reason(&a.why, accent);
    }
    c.effect(&gift.effect);
    if !gift.recipe.is_empty() {
        c.head("합성 재료");
        c.gifts(data, &gift.recipe);
    }
    if !gift.packs.is_empty() {
        c.head("나오는 테마팩");
        let names = gift.packs.iter().map(|p| data.pack(*p).name.as_str());
        let mut text = names.take(PACKS).collect::<Vec<_>>().join(" · ");
        if gift.packs.len() > PACKS {
            text += &format!(" 외 {}개", gift.packs.len() - PACKS);
        }
        c.prose(0.0, &text, SMALL, TEXT);
    }
}

fn fill_pack(c: &mut Column, data: &Data, id: PackId) {
    let pack = data.pack(id);
    let floors: Vec<String> = pack.floors.iter().map(u8::to_string).collect();
    let floors = if floors.is_empty() {
        "익스트림 11~15층".into()
    } else {
        format!("하드 {}층", floors.join("·"))
    };
    c.title(None, &pack.name, &[(floors, MINT)]);
    if !pack.gifts.is_empty() {
        c.head("여기서만 나오는 기프트");
        c.gifts(data, &pack.gifts);
    }
}

/// `area` 위쪽부터 기프트 설명을 쓰고, 쓴 만큼 깎는다. 바탕은 부르는 쪽이 그린다.
pub fn gift(ui: &Ui, advisor: &Advisor, id: GiftId, area: &mut Rect) {
    let mut c = Column {
        ui,
        left: *area,
        show: true,
    };
    fill_gift(&mut c, advisor.data, Some(advisor), id);
    let used = c.left.y - area.y;
    area.cut_top(used);
}

/// `at` 가까이에 띄운다. `view`를 벗어나지 않고 `at`을 가리지 않는다.
fn float(ui: &Ui, at: Rect, view: Rect, fill: impl Fn(&mut Column)) {
    let w = WIDTH.min(view.w - 16.0);
    let mut measure = Column {
        ui,
        left: Rect::new(0.0, 0.0, w - 2.0 * PAD, 10_000.0),
        show: false,
    };
    fill(&mut measure);
    let h = measure.left.y + 2.0 * PAD;
    let x = (at.x + at.w / 2.0 - w / 2.0)
        .min(view.right() - w - 8.0)
        .max(view.x + 8.0);
    let (above, below) = (at.y - 8.0 - h, at.bottom() + 8.0);
    let y = if below + h <= view.bottom() - 8.0 {
        below
    } else if above >= view.y + 8.0 {
        above
    } else {
        (view.bottom() - h - 8.0).max(view.y + 8.0)
    };
    let r = Rect::new(x, y, w, h);
    for (out, by) in [(9.0, 0.10), (5.0, 0.16), (2.0, 0.22)] {
        let shade = r.inset(-out).moved(0.0, 4.0);
        ui.pen.fill(shade, 16.0 + out, Color(0x00_0000, by));
    }
    ui.pen.fill(r, 16.0, Color(0x14_1C24, 0.985));
    ui.rim(r, 16.0);
    let mut c = Column {
        ui,
        left: Rect::new(x + PAD, y + PAD, w - 2.0 * PAD, h),
        show: true,
    };
    fill(&mut c);
}

pub fn float_gift(ui: &Ui, data: &Data, a: Option<&Advisor>, id: GiftId, at: Rect, view: Rect) {
    float(ui, at, view, |c| fill_gift(c, data, a, id));
}

pub fn float_pack(ui: &Ui, data: &Data, id: PackId, at: Rect, view: Rect) {
    float(ui, at, view, |c| fill_pack(c, data, id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_split_by_sentence_only() {
        assert_eq!(
            sentences("합 위력 +1. 피해량 1.5배 (최대 2회. 턴당). 끝"),
            ["합 위력 +1", "피해량 1.5배 (최대 2회. 턴당)", "끝"]
        );
        assert_eq!(sentences("한 문장."), ["한 문장"]);
        assert!(sentences("").is_empty());
    }
}
