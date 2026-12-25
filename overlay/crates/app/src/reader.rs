//! 보관함의 공략 글을 그대로 보여 주는 화면. 글을 한 번 놓아 두고, 보이는 것만 그린다.
//!
//! 큰 그림은 보이는 동안만 메모리에 푼다.

use guide::data::{Data, GiftId, PackId};
use guide::note::{Block, Line, Link, Note, Piece, Tone};
use guide::shelf::Shelf;
use platform::image;
use platform::laid::{Laid, Run};
use platform::paint::{Align, Color, Fill, Painter, Pen, Rect, Weight};

use crate::state::State;
use crate::supply;
use crate::ui::*;

const BLUE: Color = Color(0x8F_B8FF, 1.0);
const LINK: Color = Color(0x8C_E6CF, 1.0);
const BODY_TEXT: Color = Color(0xD9_E1E7, 1.0);
const CODE: Color = Color(0xF0_C98A, 1.0);

/// `Painter`가 그림을 기억하는 번호. 기프트는 0부터 쓴다.
const FACES: u32 = 0x1_0000;
const CHARTS: u32 = 0x2_0000;
const WHOLE: u32 = 0x4_0000;

/// 공략표 원본의 가로세로 비.
const SHAPE: f32 = 9.0 / 16.0;

pub struct Reader {
    pub guide: usize,
    shelf: Shelf,
    note: Option<Note>,
    sheet: Option<Sheet>,
    /// 지금 메모리에 풀어 둔 큰 그림.
    loaded: Vec<u32>,
}

/// 어느 너비에 맞춰 다 놓은 글.
struct Sheet {
    width: f32,
    things: Vec<Thing>,
    /// 큰 제목과 그 높이. 차례에 쓴다.
    heads: Vec<(f32, String)>,
    tall: f32,
}

struct Thing {
    area: Rect,
    what: What,
}

enum What {
    Text(Laid, Vec<(Rect, Spot)>),
    Plate(Color, Color),
    Chart(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Gift(GiftId),
    /// 그림으로 나온 기프트.
    Icon(GiftId),
    Face(usize),
    Pack(PackId),
    Web(u16),
}

impl Reader {
    pub fn open(s: &State, guide: usize) -> Self {
        let g = &s.data().guides[guide];
        let shelf = supply::shelf(s.saved(), s.data());
        let note = shelf
            .text(&format!("공략/{} - {}.md", g.deck, g.level))
            .map(Note::parse);
        Self {
            guide,
            shelf,
            note,
            sheet: None,
            loaded: Vec::new(),
        }
    }

    /// 풀어 둔 그림을 놓아준다. 화면을 떠날 때 부른다.
    pub fn close(self, painter: &Painter) {
        for key in self.loaded {
            painter.forget(key);
        }
    }

    /// 차례의 `n`번째 제목까지의 높이.
    pub fn head(&self, n: usize) -> Option<f32> {
        self.sheet.as_ref()?.heads.get(n).map(|h| h.0)
    }

    /// 글 속 인터넷 주소.
    pub fn address(&self, link: u16) -> Option<&str> {
        match self.note.as_ref()?.links.get(usize::from(link))? {
            Link::Web(url) if url.starts_with("https://") => Some(url),
            _ => None,
        }
    }

    pub fn paint(&mut self, ui: &mut Ui, s: &State, area: &mut Rect) {
        let Some(note) = &self.note else {
            ui.para(area, "공략 글 없음. 설정에서 '다시 확인' 필요.", BODY, DIM);
            return;
        };
        if self.sheet.as_ref().is_none_or(|t| t.width != area.w) {
            let mut b = Builder {
                pen: ui.pen,
                data: s.data(),
                note,
                shelf: &self.shelf,
                things: Vec::new(),
                heads: Vec::new(),
            };
            let tall = b.contents(area.w);
            let tall = b.blocks(&note.blocks, 0.0, tall, area.w);
            self.sheet = Some(Sheet {
                width: area.w,
                things: b.things,
                heads: b.heads,
                tall,
            });
            for key in self.loaded.drain(..) {
                ui.pen.forget(key);
            }
        }
        let Some(sheet) = &self.sheet else { return };
        let (x, y) = (area.x, area.y);
        let view = ui.limit.unwrap_or(*area);
        contents(ui, sheet, Rect::new(x, y, area.w, 0.0));
        let mut seen = Vec::new();
        let mut over = None;
        for t in &sheet.things {
            let r = t.area.moved(x, y);
            if r.bottom() < view.y || r.y > view.bottom() {
                continue;
            }
            match &t.what {
                What::Plate(fill, edge) => {
                    let round = if r.w < 6.0 { 1.5 } else { 12.0 };
                    ui.pen.fill(r, round, *fill);
                    if edge.1 > 0.0 {
                        ui.pen.stroke(r.inset(0.5), round, 1.0, *edge);
                    }
                }
                What::Text(laid, spots) => {
                    ui.pen.laid(laid, (r.x, r.y));
                    for (at, spot) in spots {
                        let at = at.moved(r.x, r.y);
                        if spot.paint(ui, at, &self.shelf) {
                            over = Some((at, *spot));
                        }
                    }
                }
                What::Chart(n) => {
                    let key = CHARTS + *n as u32;
                    seen.push(key);
                    let most = (r.w * ui.pen.scale).ceil() as u32;
                    ui.pen.picture(key, r, 1.0, || {
                        image::unpack_within(self.shelf.get(*n), most).ok()
                    });
                    if ui.touch(r, Act::Zoom(*n as u16)) {
                        ui.pen.stroke(r.inset(-1.0), 2.0, 2.0, MINT.fade(0.9));
                        let tag = Rect::new(r.right() - 96.0, r.y + 10.0, 86.0, 24.0);
                        ui.pen.fill(tag, 12.0, Color(0x0E_151C, 0.88));
                        ui.pen.text(tag, "크게 보기", SMALL, Align::Centre, TEXT);
                    }
                }
            }
        }
        for key in std::mem::replace(&mut self.loaded, seen) {
            if !self.loaded.contains(&key) {
                ui.pen.forget(key);
            }
        }
        area.cut_top(sheet.tall);
        if let Some((at, spot)) = over {
            spot.explain(ui, s.data(), at, view);
        }
    }

    /// 창을 다 쓰는 큰 그림. 다 안 들어가면 마우스 쪽을 보여 준다.
    pub fn zoom(&mut self, ui: &mut Ui, n: u16, window: Rect) {
        ui.hot.clear();
        ui.touch(window, Act::Unzoom);
        ui.pen.fill(window, 0.0, Color(0x06_090C, 0.94));
        let key = WHOLE + u32::from(n);
        if !self.loaded.contains(&key) {
            self.loaded.push(key);
        }
        // 원본 한 점이 화면 한 점이 되게. 창이 더 크면 창에 맞춘다.
        let w = (1600.0 / ui.pen.scale).max(window.w - 24.0);
        let h = w * SHAPE;
        let mouse = ui.mouse.unwrap_or((window.w / 2.0, window.h / 2.0));
        let slide = |room: f32, size: f32, at: f32| {
            let spare = size + 24.0 - room;
            if spare <= 0.0 {
                -spare / 2.0 + 12.0
            } else {
                // 가장자리까지 안 가도 끝이 보이게.
                12.0 - spare * ((at / room - 0.1) / 0.8).clamp(0.0, 1.0)
            }
        };
        let at = Rect::new(
            slide(window.w, w, mouse.0),
            slide(window.h, h, mouse.1),
            w,
            h,
        );
        ui.pen.picture(key, at, 1.0, || {
            image::unpack(self.shelf.get(n.into())).ok()
        });
        let tag = Rect::new(window.w / 2.0 - 110.0, window.h - 44.0, 220.0, 28.0);
        ui.pen.fill(tag, 14.0, Color(0x0E_151C, 0.9));
        ui.pen.stroke(tag.inset(0.5), 14.0, 1.0, WHITE.fade(0.2));
        let text = "마우스로 이동 · 누르면 닫힘";
        ui.pen.text(tag, text, SMALL, Align::Centre, TEXT);
    }

    /// 크게 본 그림을 놓아준다.
    pub fn unzoom(&mut self, painter: &Painter) {
        self.loaded.retain(|key| {
            let whole = *key >= WHOLE;
            if whole {
                painter.forget(*key);
            }
            !whole
        });
    }
}

const CHIP: f32 = 26.0;

/// 큰 제목으로 바로 가는 단추들의 자리.
fn chips<'a>(pen: &Pen, heads: impl Iterator<Item = &'a str>, width: f32) -> Vec<Rect> {
    let (mut x, mut y) = (0.0, 0.0);
    heads
        .map(|h| {
            let w = pen.measure(h, SMALL, 400.0).0 + 22.0;
            if x > 0.0 && x + w > width {
                (x, y) = (0.0, y + CHIP + 6.0);
            }
            let r = Rect::new(x, y, w, CHIP);
            x += w + 6.0;
            r
        })
        .collect()
}

fn contents(ui: &mut Ui, sheet: &Sheet, at: Rect) {
    let places = chips(ui.pen, sheet.heads.iter().map(|h| h.1.as_str()), at.w);
    for (i, ((_, name), r)) in sheet.heads.iter().zip(places).enumerate() {
        let r = r.moved(at.x, at.y);
        let over = ui.touch(r, Act::Jump(i as u8));
        let fill = WHITE.fade(if over { 0.20 } else { 0.08 });
        ui.pen.fill(r, CHIP / 2.0, fill);
        ui.pen
            .stroke(r.inset(0.5), CHIP / 2.0, 1.0, WHITE.fade(0.16));
        ui.pen.text(r, name, SMALL, Align::Centre, TEXT);
    }
}

impl Spot {
    /// 그리고, 설명을 띄워야 하면 참.
    fn paint(self, ui: &mut Ui, at: Rect, shelf: &Shelf) -> bool {
        match self {
            Self::Icon(g) => ui.gift(at, g, false),
            Self::Face(n) => {
                ui.pen.fill(at, at.h * 0.2, Color(0x05_070B, 0.6));
                let load = || image::unpack(shelf.get(n)).ok();
                ui.pen.picture(FACES + n as u32, at.inset(1.0), 1.0, load);
                return false;
            }
            Self::Web(link) => {
                if ui.touch(at, Act::Browse(link)) {
                    ui.pen.fill(at, 4.0, BLUE.fade(0.16));
                }
                return false;
            }
            Self::Gift(_) | Self::Pack(_) => {}
        }
        let over = ui.hovered(at);
        if over && !matches!(self, Self::Icon(_)) {
            ui.pen.fill(at, 4.0, LINK.fade(0.14));
        }
        over
    }

    /// 마우스 가까이에 뜨는 설명.
    fn explain(self, ui: &Ui, data: &Data, at: Rect, view: Rect) {
        let names = |all: &[GiftId]| {
            let all: Vec<&str> = all.iter().map(|g| data.gift(*g).name.as_str()).collect();
            all.join(" + ")
        };
        let (icon, title, mut lines) = match self {
            Self::Gift(g) | Self::Icon(g) => {
                let gift = data.gift(g);
                let grade = ["", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "EX"]
                    .get(usize::from(gift.grade))
                    .unwrap_or(&"");
                let mut lines = vec![format!("{} {grade}", gift.keyword)];
                if !gift.recipe.is_empty() {
                    lines.push(format!("합성: {}", names(&gift.recipe)));
                }
                if !gift.packs.is_empty() {
                    let packs = gift.packs.iter().map(|p| data.pack(*p).name.as_str());
                    let packs: Vec<&str> = packs.collect();
                    lines.push(format!("{} 한정", packs.join(" · ")));
                }
                lines.push(gift.effect.clone());
                (Some(g), &gift.name, lines)
            }
            Self::Pack(p) => {
                let pack = data.pack(p);
                let floors: Vec<String> = pack.floors.iter().map(u8::to_string).collect();
                let floors = if floors.is_empty() {
                    "익스트림 11~15층".into()
                } else {
                    format!("하드 {}층", floors.join("·"))
                };
                let gifts = names(&pack.gifts).replace(" + ", " · ");
                (None, &pack.name, vec![floors, gifts])
            }
            Self::Face(_) | Self::Web(_) => return,
        };
        lines.retain(|l| !l.trim().is_empty());
        let text = lines.join("\n");
        let left = if icon.is_some() { 52.0 } else { 0.0 };
        let room = 300.0;
        let (_, h) = ui.pen.measure(&text, SMALL, room);
        let (w, h) = (room + left + 28.0, (h + 44.0).max(64.0));
        let x = at.x.min(view.right() - w - 8.0).max(view.x + 8.0);
        let below = at.bottom() + 8.0;
        let y = if below + h < view.bottom() {
            below
        } else {
            (at.y - h - 8.0).max(view.y)
        };
        let r = Rect::new(x, y, w, h);
        ui.pen.fill(r, 14.0, Color(0x10_171E, 0.97));
        ui.rim(r, 14.0);
        if let Some(g) = icon {
            ui.gift(Rect::new(x + 14.0, y + 12.0, 40.0, 40.0), g, false);
        }
        let mut inner = Rect::new(x + 14.0 + left, y + 11.0, room, h);
        ui.text(inner.cut_top(20.0), title, STRONG, TEXT);
        ui.para(&mut inner, &text, SMALL, DIM);
    }
}

/// 글을 위에서 아래로 놓는다. 좌표는 글의 왼쪽 위가 (0, 0)이다.
struct Builder<'a> {
    pen: &'a Pen<'a>,
    data: &'a Data,
    note: &'a Note,
    shelf: &'a Shelf,
    things: Vec<Thing>,
    heads: Vec<(f32, String)>,
}

/// 글의 크기와 기본 색.
#[derive(Clone, Copy)]
struct Look(u16, Weight, Color);

const NORMAL: Look = Look(13, Weight::Regular, BODY_TEXT);

impl Builder<'_> {
    /// 차례가 차지할 높이. 제목의 높이는 글을 놓으면서 채운다.
    fn contents(&self, width: f32) -> f32 {
        let names: Vec<String> = self
            .note
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading(2, line) => Some(plain(line)),
                _ => None,
            })
            .collect();
        chips(self.pen, names.iter().map(String::as_str), width)
            .last()
            .map_or(0.0, |r| r.bottom() + 16.0)
    }

    /// 덩어리들을 놓고 끝난 높이를 돌려준다.
    fn blocks(&mut self, blocks: &[Block], x: f32, mut y: f32, w: f32) -> f32 {
        for (i, block) in blocks.iter().enumerate() {
            // 제목에는 이미 줄이 있어서 바로 앞 가로줄은 겹쳐 보인다.
            if matches!(blocks[i..], [Block::Rule, Block::Heading(..), ..]) {
                continue;
            }
            let last = i + 1 == blocks.len();
            y = self.block(block, x, y, w) + if last { 0.0 } else { 10.0 };
        }
        y
    }

    fn block(&mut self, block: &Block, x: f32, y: f32, w: f32) -> f32 {
        match block {
            // 덱 이름은 창 위에 이미 있다.
            Block::Heading(1, _) => y - 10.0,
            Block::Heading(2, line) => {
                self.heads.push((y, plain(line)));
                let end = self.text(line, Look(19, Weight::Bold, TEXT), x, y + 14.0, w);
                self.plate(
                    Rect::new(x, end + 5.0, w, 1.0),
                    WHITE.fade(0.16),
                    WHITE.fade(0.0),
                );
                end + 8.0
            }
            Block::Heading(_, line) => self.text(line, Look(15, Weight::Bold, TEXT), x, y + 8.0, w),
            Block::Text(line) => self.text(line, NORMAL, x, y, w),
            Block::Picture(name) => {
                let Some(n) = self.shelf.find(name) else {
                    return y;
                };
                let area = Rect::new(x, y, w, w * SHAPE);
                self.push(area, What::Chart(n));
                area.bottom()
            }
            Block::List(first, items) => self.list(*first, items, x, y, w),
            Block::Quote(tone, inner) => self.quote(*tone, inner, x, y, w),
            Block::Table(rows) => self.table(rows, x, y, w),
            Block::Code(text) => {
                let line = vec![Piece::Words(guide::note::Words {
                    text: text.clone(),
                    code: true,
                    ..Default::default()
                })];
                self.text(&line, NORMAL, x + 12.0, y, w - 24.0)
            }
            Block::Rule => {
                let r = Rect::new(x, y + 4.0, w, 1.0);
                self.plate(r, WHITE.fade(0.16), WHITE.fade(0.0));
                y + 9.0
            }
        }
    }

    fn list(&mut self, first: Option<u64>, items: &[Vec<Block>], x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        for (i, item) in items.iter().enumerate() {
            let mark = first.map_or("•".to_owned(), |f| format!("{}.", f + i as u64));
            let mark = vec![Piece::Words(guide::note::Words {
                text: mark,
                ..Default::default()
            })];
            let look = Look(13, Weight::Medium, MINT);
            self.text(&mark, look, x + 4.0, y, 24.0);
            y = self.blocks(item, x + 22.0, y, w - 22.0) + 4.0;
        }
        y - 4.0
    }

    fn quote(&mut self, tone: Tone, inner: &[Block], x: f32, y: f32, w: f32) -> f32 {
        let color = match tone {
            Tone::Plain => GREY,
            Tone::Note => BLUE,
            Tone::Tip => MINT,
            Tone::Important => Color(0xC0_9BFF, 1.0),
            Tone::Warning => YELLOW,
            Tone::Caution => RED,
        };
        // 판이 글보다 먼저 그려져야 해서 자리를 잡아 두고 높이는 나중에 채운다.
        let place = self.things.len();
        self.plate(Rect::default(), color.fade(0.075), color.fade(0.30));
        self.plate(Rect::default(), color.fade(0.85), color.fade(0.0));
        let end = self.blocks(inner, x + 18.0, y + 12.0, w - 32.0) + 12.0;
        self.things[place].area = Rect::new(x, y, w, end - y);
        self.things[place + 1].area = Rect::new(x + 6.0, y + 12.0, 3.0, end - y - 24.0);
        end
    }

    fn table(&mut self, rows: &[Vec<Line>], x: f32, y: f32, w: f32) -> f32 {
        const PAD: f32 = 9.0;
        let count = rows.iter().map(Vec::len).max().unwrap_or(0);
        if count == 0 {
            return y;
        }
        let head = Look(12, Weight::Medium, DIM);
        let mut natural = vec![0f32; count];
        let mut cells: Vec<Vec<Option<Thing>>> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let look = if i == 0 { head } else { NORMAL };
            let laid: Vec<_> = row.iter().map(|c| self.lay(c, look, 10_000.0)).collect();
            for (n, t) in natural.iter_mut().zip(&laid) {
                *n = n.max(t.as_ref().map_or(0.0, |t| t.area.w));
            }
            cells.push(laid);
        }
        let widths = columns(&natural, w - 2.0 * PAD * count as f32);
        let place = self.things.len();
        self.plate(Rect::default(), Color(0x00_0000, 0.20), WHITE.fade(0.12));
        let mut top = y;
        for (i, (row, source)) in cells.into_iter().zip(rows).enumerate() {
            if i > 0 {
                let line = Rect::new(x + 1.0, top, w - 2.0, 1.0);
                self.plate(line, WHITE.fade(0.08), WHITE.fade(0.0));
            }
            let mut left = x + PAD;
            let mut fitted = Vec::new();
            for ((cell, line), width) in row.into_iter().zip(source).zip(&widths) {
                if let Some(mut t) = cell {
                    if let What::Text(laid, spots) = &mut t.what {
                        laid.fit(*width);
                        t.area = Rect::new(left, 0.0, laid.size.0, laid.size.1);
                        *spots = self.spots(line, laid);
                    }
                    fitted.push(t);
                }
                left += width + 2.0 * PAD;
            }
            let tall = fitted.iter().map(|t| t.area.h).fold(16.0, f32::max);
            for mut t in fitted {
                t.area.y = top + 7.0 + (tall - t.area.h) / 2.0;
                self.things.push(t);
            }
            top += tall + 14.0;
        }
        self.things[place].area = Rect::new(x, y, w, top - y);
        top
    }

    fn push(&mut self, area: Rect, what: What) {
        self.things.push(Thing { area, what });
    }

    fn plate(&mut self, area: Rect, fill: Color, edge: Color) {
        self.push(area, What::Plate(fill, edge));
    }

    fn text(&mut self, line: &Line, look: Look, x: f32, y: f32, w: f32) -> f32 {
        let Some(mut t) = self.lay(line, look, w) else {
            return y;
        };
        t.area = t.area.moved(x, y);
        let end = t.area.bottom();
        self.things.push(t);
        end
    }

    fn lay(&self, line: &Line, look: Look, w: f32) -> Option<Thing> {
        let Look(size, weight, color) = look;
        let runs: Vec<Run> = line
            .iter()
            .enumerate()
            .map(|(i, p)| match p {
                Piece::Icon { size, .. } => Run::Gap(f32::from(*size) + 4.0),
                Piece::Words(words) => {
                    let link = words.link.and_then(|l| self.target(l));
                    let color = match link {
                        _ if words.code => CODE,
                        Some(Spot::Web(_) | Spot::Pack(_)) => BLUE,
                        Some(_) => LINK,
                        None if words.bold || words.link.is_some() => TEXT,
                        None => color,
                    };
                    let weight = match weight {
                        Weight::Regular if words.bold => Weight::Bold,
                        other => other,
                    };
                    Run::Text {
                        text: beside_icon(line, i, &words.text),
                        weight,
                        color,
                        under: matches!(link, Some(Spot::Web(_))),
                        struck: words.struck,
                    }
                }
            })
            .collect();
        let laid = self.pen.lay_out(&runs, size, w).ok()?;
        let spots = self.spots(line, &laid);
        Some(Thing {
            area: Rect::new(0.0, 0.0, laid.size.0, laid.size.1),
            what: What::Text(laid, spots),
        })
    }

    fn target(&self, link: u16) -> Option<Spot> {
        match self.note.links.get(usize::from(link))? {
            Link::Web(_) => Some(Spot::Web(link)),
            Link::Note(folder, name) if folder == "에고기프트" => {
                self.data.gift_id(name).map(Spot::Gift)
            }
            Link::Note(folder, name) if folder == "테마팩" => {
                self.data.pack_id(name).map(Spot::Pack)
            }
            Link::Note(..) => None,
        }
    }

    /// 글 속 그림과 링크가 놓인 자리.
    fn spots(&self, line: &Line, laid: &Laid) -> Vec<(Rect, Spot)> {
        let mut all = Vec::new();
        for (i, piece) in line.iter().enumerate() {
            let spot = match piece {
                Piece::Words(w) => w.link.and_then(|l| self.target(l)),
                Piece::Icon { name, .. } => match name.strip_prefix("기프트/") {
                    Some(g) => self
                        .data
                        .gift_id(g.trim_end_matches(".webp"))
                        .map(Spot::Icon),
                    None => self.shelf.find(name).map(Spot::Face),
                },
            };
            let Some(spot) = spot else { continue };
            for r in laid.areas(i) {
                let r = match piece {
                    // 줄 높이가 아니라 그림 크기로 맞춘다.
                    Piece::Icon { size, .. } => {
                        let side = f32::from(*size);
                        Rect::new(r.x + 2.0, r.y + (r.h - side) / 2.0, side, side)
                    }
                    Piece::Words(_) => r,
                };
                all.push((r, spot));
            }
        }
        all
    }
}

fn plain(line: &Line) -> String {
    line.iter()
        .filter_map(|p| match p {
            Piece::Words(w) => Some(w.text.as_str()),
            Piece::Icon { .. } => None,
        })
        .collect()
}

/// 칸 너비를 나눈다. 짧은 칸은 줄이 안 바뀌게 다 주고, 남는 자리를 긴 칸들이 나눠 갖는다.
fn columns(natural: &[f32], room: f32) -> Vec<f32> {
    let mut widths = vec![None; natural.len()];
    let mut left = room.max(natural.len() as f32 * 20.0);
    loop {
        let open = widths.iter().filter(|w| w.is_none()).count();
        if open == 0 {
            break;
        }
        let share = left / open as f32;
        let mut fixed = false;
        for (w, n) in widths.iter_mut().zip(natural) {
            if w.is_none() && *n <= share {
                *w = Some(*n);
                left -= n;
                fixed = true;
            }
        }
        if !fixed {
            // 모두 길다. 긴 만큼 더 주되 차이를 누그러뜨린다.
            let all = widths.iter().zip(natural).filter(|(w, _)| w.is_none());
            let total: f32 = all.map(|(_, n)| n.sqrt()).sum();
            for (w, n) in widths.iter_mut().zip(natural) {
                w.get_or_insert(left * n.sqrt() / total);
            }
            left = 0.0;
        }
    }
    let mut widths: Vec<f32> = widths.into_iter().flatten().collect();
    if let Some(last) = widths.last_mut() {
        *last += left.max(0.0);
    }
    widths
}

/// 글 뒤에 까는 어두운 판. 유리 뒤가 어지러워도 긴 글이 읽힌다.
pub fn back(ui: &Ui, body: Rect) {
    let dark = Color(0x0A_0E13, 0.46);
    ui.pen.fill(body.inset(6.0), 14.0, Fill::Flat(dark));
}

/// 그림 바로 뒤 이름이 다음 줄로 떨어지지 않게 사이 빈칸을 안 끊기는 것으로 바꾼다.
/// 그림끼리만 이어질 때는 그대로 둬야 줄이 넘어간다.
fn beside_icon(line: &Line, i: usize, text: &str) -> String {
    let after_icon = i > 0 && matches!(line[i - 1], Piece::Icon { .. });
    let named = !text.trim().is_empty() || matches!(line.get(i + 1), Some(Piece::Words(_)));
    match text.strip_prefix(' ') {
        Some(rest) if after_icon && named => format!("\u{a0}{rest}"),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_columns_keep_one_line_and_long_ones_share() {
        assert_eq!(columns(&[40.0, 60.0], 300.0), [40.0, 260.0]);
        let w = columns(&[40.0, 900.0, 400.0], 640.0);
        assert_eq!(w[0], 40.0);
        assert!(w[1] > w[2] && w[2] > 200.0, "{w:?}");
        assert!((w.iter().sum::<f32>() - 640.0).abs() < 0.01);
    }
}
