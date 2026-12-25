//! 본 창의 내용. 흐린 배경 위에 뜬 유리판들로 그린다.

use guide::advise::{Advisor, Fit};
use guide::data::{GiftId, Guide, SINNERS};
use platform::image;
use platform::paint::{Align, Color, Fill, Font, Rect, Weight};

use crate::card::{self, sentences};
use crate::panel::{fit_text, floor_label, gift_grid, grade};
use crate::reader::{self, Reader};
use crate::state::{State, Status};
use crate::supply::VERSION;
use crate::ui::*;

pub const SIZE: (f32, f32) = (980.0, 660.0);
pub const SMALLEST: (f32, f32) = (800.0, 520.0);
/// 이 높이까지는 끌어서 창을 옮긴다.
pub const CAPTION: f32 = 56.0;
const SIDE: f32 = 196.0;
const GAP: f32 = 14.0;
pub const RADIUS: f32 = 22.0;
const BIG: Font = Font(26, Weight::Bold);
const ICON: Font = Font(15, Weight::Symbol);

/// 떠 있는 유리판 두 장의 자리. 창에는 이 둘만 있고 나머지는 뚫려 있다.
pub fn panes(size: (f32, f32)) -> [Rect; 2] {
    let x = SIDE + GAP;
    [
        Rect::new(0.0, 0.0, SIDE, size.1),
        Rect::new(x, 0.0, size.0 - x, size.1),
    ]
}

/// 창 전체를 그린다. `solid`면 뒤를 볼 수 없는 PC라 바탕을 칠한다.
pub fn paint(ui: &mut Ui, s: &State, size: (f32, f32), scroll: f32, solid: bool) {
    let [side, pane] = panes(size);
    if solid {
        background(ui, side);
        background(ui, pane);
    }
    sidebar(ui, s, side);
    ui.glass(pane, RADIUS);
    let mut top = Rect::new(pane.x + 26.0, pane.y, pane.w - 52.0, 62.0);
    window_buttons(ui, pane);
    top.cut_right(78.0);
    header(ui, s, top);

    let body = Rect::new(pane.x + 1.0, pane.y + 62.0, pane.w - 2.0, pane.h - 74.0);
    let reading = s.looking.filter(|_| s.page == Page::Guides && s.reading);
    if let Some(old) = ui.reader.take_if(|r| Some(r.guide) != reading) {
        old.close(ui.pen);
    }
    if reading.is_some() {
        reader::back(ui, body);
    }
    ui.limit = Some(body);
    let mut area = Rect::new(
        pane.x + 26.0,
        body.y + 2.0 - scroll,
        pane.w - 52.0,
        100_000.0,
    );
    let start = area.y;
    let pen = ui.pen;
    pen.clip(body, || {
        match (s.page, s.looking) {
            (Page::Guides, Some(g)) if s.reading => {
                let mut r = ui.reader.take().unwrap_or_else(|| Reader::open(s, g));
                r.paint(ui, s, &mut area);
                ui.reader = Some(r);
            }
            (Page::Guides, Some(g)) => guide(ui, s, g, &mut area),
            (Page::Guides, None) => guides(ui, s, &mut area),
            (Page::Run, _) => run(ui, s, &mut area),
            (Page::Log, _) => log(ui, s, &mut area),
            (Page::Settings, _) => settings(ui, s, &mut area),
        }
        ui.tall = area.y - start + 14.0;
    });
    ui.limit = None;
    if ui.tall > body.h {
        let track = body.h - 12.0;
        let h = (body.h / ui.tall * track).max(36.0);
        let y = body.y + 6.0 + scroll / (ui.tall - body.h) * (track - h);
        let bar = Rect::new(pane.right() - 9.0, y, 4.0, h);
        ui.pen.fill(bar, 2.0, WHITE.fade(0.28));
    }
    if let Some((g, at)) = ui.over.filter(|_| !s.reading) {
        let guide = s.looking.or(s.progress.guide);
        let advisor = guide.map(|g| Advisor {
            data: s.data(),
            guide: &s.data().guides[g],
            progress: &s.progress,
        });
        card::float_gift(ui, s.data(), advisor.as_ref(), g, at, pane);
    }
    if let Some(n) = &s.notice {
        let w = ui.pen.measure(n, STRONG, 600.0).0 + 36.0;
        let r = Rect::new(pane.x + (pane.w - w) / 2.0, pane.bottom() - 54.0, w, 36.0);
        ui.pen.fill(r, 18.0, Color(0x1C_2630, 0.96));
        ui.rim(r, 18.0);
        ui.pen.text(r, n, STRONG, Align::Centre, TEXT);
    }
    if let Some(mut r) = ui.reader.take() {
        match s.zoom {
            Some(n) => r.zoom(ui, n, pane, RADIUS),
            None => r.unzoom(ui.pen),
        }
        ui.reader = Some(r);
    }
}

/// 굴릴 수 있는 만큼.
pub fn deepest(size: (f32, f32), tall: f32) -> f32 {
    (tall - (size.1 - 74.0)).max(0.0)
}

fn background(ui: &Ui, pane: Rect) {
    let (top, bottom) = (Color(0x15_2A2B, 1.0), Color(0x14_1628, 1.0));
    let middle = Color(0x0C_1117, 1.0);
    ui.pen.fill(pane, RADIUS, Fill::Slant(top, middle, bottom));
}

fn sidebar(ui: &mut Ui, s: &State, area: Rect) {
    ui.glass(area, RADIUS);
    let mut inner = Rect::new(area.x + 12.0, area.y + 18.0, area.w - 24.0, area.h);
    let brand = inner.cut_top(44.0);
    let mark = Rect::new(brand.x + 2.0, brand.y + 3.0, 38.0, 38.0);
    logo(ui, mark);
    let x = mark.right() + 10.0;
    let w = brand.right() - x;
    ui.text(
        Rect::new(x, brand.y + 4.0, w, 20.0),
        crate::NAME,
        HEAD,
        TEXT,
    );
    ui.text(
        Rect::new(x, brand.y + 23.0, w, 15.0),
        "시지프의 거울",
        SMALL,
        DIM,
    );
    inner.cut_top(16.0);
    let pages = [
        (Page::Guides, sign::BOOK, "공략"),
        (Page::Run, sign::FLAG, "이번 등반"),
        (Page::Log, sign::CLOCK, "지난 등반"),
        (Page::Settings, sign::GEAR, "설정"),
    ];
    for (page, symbol, label) in pages {
        let r = inner.cut_top(40.0);
        inner.cut_top(4.0);
        let over = ui.touch(r, Act::Page(page));
        let on = s.page == page;
        if on {
            let fill = Fill::Slant(WHITE.fade(0.24), WHITE.fade(0.10), WHITE.fade(0.16));
            ui.pen.fill(r, 12.0, fill);
            ui.rim(r, 12.0);
        } else if over {
            ui.pen.fill(r, 12.0, WHITE.fade(0.08));
        }
        let ink = if on { TEXT } else { DIM };
        let icon = Rect::new(r.x + 8.0, r.y, 26.0, r.h);
        let color = if on { MINT } else { DIM };
        ui.pen.text(icon, symbol, ICON, Align::Centre, color);
        ui.text(
            Rect::new(r.x + 42.0, r.y, r.w - 50.0, r.h),
            label,
            STRONG,
            ink,
        );
        if page == Page::Settings && s.new_version.is_some() {
            let dot = Rect::new(r.right() - 18.0, r.y + 16.0, 8.0, 8.0);
            ui.pen.fill(dot, 4.0, MINT);
        }
    }

    // 지금 무엇을 보고 있는지.
    let card = Rect::new(area.x + 12.0, area.bottom() - 82.0, area.w - 24.0, 70.0);
    ui.pen.fill(card, 14.0, Color(0x00_0000, 0.22));
    let (color, title, text) = match s.status {
        Status::Waiting => (GREY, "게임 대기 중", "림버스 실행 필요".into()),
        Status::Watching => (
            MINT,
            "화면 인식 중",
            match s.screen.as_ref().map(|s| s.kind.label()) {
                None => "읽는 중".to_owned(),
                Some("없음") => "도울 것이 없는 화면".into(),
                Some(kind) => format!("{} · {kind}", floor_label(&s.progress)),
            },
        ),
        Status::NoReader => (YELLOW, "글자 인식 불가", "설정에서 해결 방법 확인".into()),
    };
    let dot = Rect::new(card.x + 14.0, card.y + 20.0, 8.0, 8.0);
    ui.pen
        .glow((dot.x + 4.0, dot.y + 4.0), 13.0, color.fade(0.55));
    ui.pen.fill(dot, 4.0, color);
    let x = card.x + 32.0;
    let w = card.w - 40.0;
    ui.text(Rect::new(x, card.y + 14.0, w, 20.0), title, STRONG, TEXT);
    ui.text(Rect::new(x, card.y + 35.0, w, 18.0), &text, SMALL, DIM);
}

/// 로고 그림을 기억하는 번호. 처음 그린 크기로 풀어 두므로 크기를 바꾸면 잊어야 한다.
pub const LOGO: u32 = u32::MAX;

/// 버스 메피스토펠레스의 앞모습. 실행 파일 아이콘도 이것을 쓴다.
/// 작으면 가늘어서 안 보이므로 시계가 있는 얼굴을 키운다.
pub fn logo(ui: &Ui, area: Rect) {
    const PICTURE: &[u8] = include_bytes!("../logo.png");
    /// 원본 그림의 한 변.
    const SIDE: f32 = 256.0;
    let r = area.h * 0.24;
    let (top, bottom) = (Color(0x34_1A1A, 1.0), Color(0x0E_0A0C, 1.0));
    ui.pen.fill(area, r, Fill::Down(top, bottom));
    // 원본에서 보여 줄 네모: 왼쪽, 위, 한 변.
    let (x, y, side) = if area.h * ui.pen.scale < 60.0 {
        (74.0, 82.0, 108.0)
    } else {
        (0.0, 0.0, SIDE)
    };
    let zoom = area.w * 0.96 / side;
    let at = Rect::new(
        area.x + area.w * 0.02 - x * zoom,
        area.y + area.h * 0.02 - y * zoom,
        SIDE * zoom,
        SIDE * zoom,
    );
    let most = (at.w * ui.pen.scale).ceil() as u32;
    ui.pen.clip(area.inset(area.h * 0.02), || {
        ui.pen
            .picture(LOGO, at, 1.0, || image::unpack_within(PICTURE, most).ok());
    });
    let edge = Fill::Down(Color(0xF2_C14E, 0.55), Color(0xB0_2A2A, 0.45));
    let line = (area.h * 0.03).max(1.0 / ui.pen.scale);
    ui.pen.stroke(area.inset(line / 2.0), r, line, edge);
}

fn window_buttons(ui: &mut Ui, pane: Rect) {
    let pill = Rect::new(pane.right() - 86.0, pane.y + 14.0, 72.0, 32.0);
    ui.glass(pill, 16.0);
    let all = [
        (sign::MINIMISE, Act::Minimise, WHITE.fade(0.18)),
        (sign::CLOSE, Act::Close, RED.fade(0.75)),
    ];
    for (i, (symbol, act, hover)) in all.into_iter().enumerate() {
        let r = Rect::new(pill.x + 4.0 + i as f32 * 32.0, pill.y + 4.0, 32.0, 24.0);
        if ui.touch(r, act) {
            ui.pen.fill(r, 12.0, hover);
        }
        ui.pen
            .text(r, symbol, Font(10, Weight::Symbol), Align::Centre, TEXT);
    }
}

fn header(ui: &mut Ui, s: &State, mut area: Rect) {
    let title = match (s.page, s.looking) {
        (Page::Guides, Some(g)) => {
            let back = area.cut_left(44.0);
            let r = Rect::new(back.x - 4.0, back.y + 15.0, 32.0, 32.0);
            ui.round(r, sign::BACK, Act::Page(Page::Guides));
            let r = area.cut_right(116.0);
            let r = Rect::new(r.x, r.y + 14.0, r.w, 34.0);
            if s.progress.guide == Some(g) {
                ui.pen.fill(r, 17.0, MINT.fade(0.14));
                ui.pen.text(r, "사용 중", STRONG, Align::Centre, MINT);
            } else {
                ui.button(r, "이 공략 쓰기", Act::Choose(g), Style::Main);
            }
            area.cut_right(10.0);
            let r = area.cut_right(150.0);
            let r = Rect::new(r.x, r.y + 14.0, r.w, 34.0);
            two_way(ui, r, s.reading, g);
            area.cut_right(10.0);
            s.data().guides[g].deck.as_str()
        }
        (Page::Guides, None) => "공략",
        (Page::Run, _) => "이번 등반",
        (Page::Log, _) => "지난 등반",
        (Page::Settings, _) => "설정",
    };
    ui.text(area, title, TITLE, TEXT);
}

/// 정리한 것과 원본 글을 오가는 단추.
fn two_way(ui: &mut Ui, area: Rect, reading: bool, guide: usize) {
    ui.pen.fill(area, 17.0, Color(0x00_0000, 0.28));
    ui.pen.stroke(area.inset(0.5), 17.0, 1.0, WHITE.fade(0.16));
    let w = area.w / 2.0;
    let sides = [
        ("요약", Act::Digest, !reading),
        ("공략 글", Act::Read(guide), reading),
    ];
    for (i, (label, act, on)) in sides.into_iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * w, area.y, w, area.h).inset(3.0);
        let over = ui.touch(r, act);
        if on || over {
            ui.pen
                .fill(r, 14.0, WHITE.fade(if on { 0.22 } else { 0.10 }));
        }
        let ink = if on { TEXT } else { DIM };
        ui.pen.text(r, label, STRONG, Align::Centre, ink);
    }
}

fn section(ui: &Ui, area: &mut Rect, text: &str) {
    area.cut_top(6.0);
    ui.text(area.cut_top(28.0), text, HEAD, TEXT);
}

/// 유리 카드를 그리고 안쪽 자리를 돌려준다.
fn card(ui: &Ui, area: &mut Rect, h: f32) -> Rect {
    let r = area.cut_top(h);
    area.cut_top(10.0);
    ui.pen.fill(r, 16.0, WHITE.fade(0.055));
    ui.pen.stroke(
        r.inset(0.5),
        16.0,
        1.0,
        Fill::Down(WHITE.fade(0.20), WHITE.fade(0.05)),
    );
    Rect::new(r.x + 16.0, r.y, r.w - 32.0, r.h)
}

fn guides(ui: &mut Ui, s: &State, area: &mut Rect) {
    let known = !s.progress.lineup.is_empty();
    let hint = if known {
        "게임에서 읽은 편성과 잘 맞는 순서."
    } else {
        "게임에서 편성 화면을 열면 잘 맞는 공략 추천함."
    };
    ui.para(area, hint, BODY, DIM);
    area.cut_top(12.0);
    let mut order: Vec<(usize, Option<&Fit>)> = if known {
        s.fits.iter().map(|f| (f.guide, Some(f))).collect()
    } else {
        Vec::new()
    };
    for g in 0..s.data().guides.len() {
        if !order.iter().any(|(o, _)| *o == g) {
            order.push((g, None));
        }
    }
    let (columns, gap, h) = (2, 12.0, 116.0);
    let w = (area.w - gap) / 2.0;
    for row in order.chunks(columns) {
        let line = area.cut_top(h);
        area.cut_top(gap);
        for (i, (id, fit)) in row.iter().enumerate() {
            let r = Rect::new(line.x + i as f32 * (w + gap), line.y, w, h);
            guide_card(ui, s, r, *id, *fit);
        }
    }
}

fn guide_card(ui: &mut Ui, s: &State, r: Rect, id: usize, fit: Option<&Fit>) {
    let g = &s.data().guides[id];
    let over = ui.touch(r, Act::Look(id));
    let chosen = s.progress.guide == Some(id);
    let light = if over { 0.17 } else { 0.10 };
    let fill = Fill::Slant(WHITE.fade(light), WHITE.fade(0.035), WHITE.fade(0.07));
    ui.pen.fill(r, 18.0, fill);
    if chosen {
        ui.pen.fill(r, 18.0, MINT.fade(0.08));
    }
    ui.rim(r, 18.0);
    if chosen {
        ui.pen.stroke(r.inset(0.5), 18.0, 1.5, MINT.fade(0.8));
    }
    let mut inner = Rect::new(r.x + 18.0, r.y + 14.0, r.w - 36.0, r.h);
    if let Some(f) = fit {
        let b = inner.cut_right(34.0);
        let (letter, color) = grade(f);
        ui.badge(Rect::new(b.x, r.y + 16.0, 34.0, 34.0), letter, color);
        inner.cut_right(8.0);
    }
    let title = inner.cut_top(24.0);
    let w = ui.pen.measure(&g.deck, HEAD, 400.0).0.min(title.w - 62.0);
    ui.text(Rect { w, ..title }, &g.deck, HEAD, TEXT);
    if chosen {
        ui.pill(title.x + w + 8.0, title.y + 13.0, "사용 중", MINT);
    }
    let under = match fit {
        Some(f) => {
            let room = inner.w - 50.0;
            format!(
                "{} · {}",
                g.level,
                fit_text(ui, s.data(), &s.progress, f, room)
            )
        }
        None => g.level.clone(),
    };
    ui.text(inner.cut_top(20.0), &under, SMALL, DIM);
    // 핵심 기프트 그림. 어떤 덱인지 한눈에 보인다.
    let must = g.wants.iter().filter(|w| w.must).map(|w| w.gift);
    let shown = (r.w - 36.0 + 6.0) / 38.0;
    for (i, gift) in must.take(shown as usize).enumerate() {
        let at = Rect::new(r.x + 18.0 + i as f32 * 38.0, r.y + 70.0, 32.0, 32.0);
        ui.gift(at, gift, false);
    }
}

fn guide(ui: &mut Ui, s: &State, id: usize, area: &mut Rect) {
    let g = &s.data().guides[id];
    let advisor = Advisor {
        data: s.data(),
        guide: g,
        progress: &s.progress,
    };
    let mut x = area.x;
    let y = area.cut_top(30.0).y;
    x += ui.chip(x, y, &g.level, MINT) + 6.0;
    for k in &g.keywords {
        x += ui.chip(x, y, k, GREY) + 6.0;
    }
    for note in &g.notes {
        ui.para(area, note, BODY, DIM);
        area.cut_top(4.0);
    }

    section(ui, area, "편성");
    members(ui, s, g, area);

    section(ui, area, "시작");
    if !g.start_keyword.is_empty() {
        let label = format!("시작 키워드 {}", g.start_keyword);
        gift_line(ui, area, &label, "", &g.start_gifts);
    }
    for p in &g.plans {
        gift_line(ui, area, &format!("관측 {}", p.name), &p.why, &p.observe);
    }

    section(ui, area, "층마다 갈 팩");
    for stop in &g.stops {
        let floors = floors(&stop.floors);
        let pack = stop.name(s.data());
        let mut label = format!("{floors}  {pack}");
        if stop.spare {
            label += " (대신)";
        }
        if let Some(p) = stop.plan.and_then(|p| g.plans.get(usize::from(p))) {
            label += &format!(" · {}", p.name);
        }
        gift_line(ui, area, &label, &stop.why, &stop.gifts);
    }
    if !g.avoid_packs.is_empty() {
        section(ui, area, "피할 팩");
        for a in &g.avoid_packs {
            let label = format!("{}  {}", floors(&a.floors), s.data().pack(a.pack).name);
            gift_line(ui, area, &label, &a.why, &[]);
        }
    }

    section(ui, area, "합성");
    for c in &g.crafts {
        let made = s.data().gift(c.to);
        let star = if c.must { "필수 · " } else { "" };
        let label = format!("{}  ←  {}", made.name, advisor.names(&made.recipe));
        let mut all = vec![c.to];
        all.extend(&made.recipe);
        gift_line(ui, area, &label, &format!("{star}{}", c.why), &all);
    }
    for c in &g.avoid_crafts {
        let label = format!("{} 제작 금지", s.data().gift(c.to).name);
        gift_line(ui, area, &label, &c.why, &[c.to]);
    }

    section(ui, area, "꼭 얻을 기프트");
    for w in g.wants.iter().filter(|w| w.must) {
        let gift = s.data().gift(w.gift);
        let why = if w.why.is_empty() {
            sentences(&gift.effect).join("\n")
        } else {
            w.why.clone()
        };
        gift_line(ui, area, &gift.name, &why, &[w.gift]);
    }
    let rest: Vec<GiftId> = g.wants.iter().filter(|w| !w.must).map(|w| w.gift).collect();
    if !rest.is_empty() {
        section(ui, area, "있으면 좋은 기프트");
        plain_grid(ui, area, &rest);
        hint(ui, area);
    }
}

/// "1·3층"
fn floors(all: &[u8]) -> String {
    match all {
        [] => String::new(),
        [one] => format!("{one}층"),
        [first, .., last] if usize::from(last - first) + 1 == all.len() => {
            format!("{first}~{last}층")
        }
        _ => {
            let all: Vec<String> = all.iter().map(u8::to_string).collect();
            format!("{}층", all.join("·"))
        }
    }
}

fn members(ui: &mut Ui, s: &State, g: &Guide, area: &mut Rect) {
    let (gap, h) = (8.0, 48.0);
    let w = (area.w - 2.0 * gap) / 3.0;
    for row in g.members.chunks(3) {
        let line = area.cut_top(h);
        area.cut_top(gap);
        for (i, m) in row.iter().enumerate() {
            let r = Rect::new(line.x + i as f32 * (w + gap), line.y, w, h);
            let id = &s.data().identities[usize::from(m.identity)];
            let have = s.progress.lineup.contains(&m.identity);
            ui.pen.fill(r, 12.0, WHITE.fade(0.05));
            if have {
                ui.pen.stroke(r.inset(0.5), 12.0, 1.0, MINT.fade(0.55));
            }
            let x = r.x + 12.0;
            let ink = if m.bench { DIM } else { TEXT };
            let sinner = SINNERS.get(usize::from(id.sinner)).copied().unwrap_or("");
            let name = Rect::new(x, r.y + 5.0, r.w - 24.0, 19.0);
            let w = ui.pen.measure(sinner, STRONG, 300.0).0;
            ui.text(name, sinner, STRONG, ink);
            if m.core {
                ui.pill(x + w + 6.0, name.y + 10.0, "핵심", MINT);
            }
            let side = if m.bench { "대기" } else { &m.skill };
            let side_w = ui.pen.measure(side, SMALL, 120.0).0 + 1.0;
            let at = Rect::new(name.right() - side_w, name.y, side_w, 19.0);
            ui.text(at, side, SMALL, DIM);
            let line = Rect::new(x, r.y + 24.0, r.w - 24.0, 18.0);
            ui.text(line, &id.shown_title(), SMALL, DIM);
        }
    }
}

/// 글 한두 줄과 기프트 그림들이 든 카드. 글이 길면 그만큼 커진다.
fn gift_line(ui: &mut Ui, area: &mut Rect, label: &str, why: &str, gifts: &[GiftId]) {
    let icons = gifts.len().min(7) as f32 * 38.0;
    let room = area.w - 32.0 - icons - if icons > 0.0 { 12.0 } else { 0.0 };
    let under = if why.is_empty() {
        0.0
    } else {
        ui.pen.measure(why, SMALL, room).1 + 4.0
    };
    let title = ui.pen.measure(label, STRONG, room).1;
    let h = (title + under + 24.0).max(if icons > 0.0 { 52.0 } else { 42.0 });
    let r = card(ui, area, h);
    area.cut_top(-3.0);
    let mut text = Rect::new(r.x, r.y + (r.h - title - under) / 2.0, room, r.h);
    ui.para(&mut text, label, STRONG, TEXT);
    if !why.is_empty() {
        text.cut_top(4.0);
        ui.para(&mut text, why, SMALL, DIM);
    }
    let first = r.right() - icons + 6.0;
    for (i, g) in gifts.iter().take(7).enumerate() {
        let at = Rect::new(
            first + i as f32 * 38.0,
            r.y + (r.h - 32.0) / 2.0,
            32.0,
            32.0,
        );
        ui.gift(at, *g, false);
        if ui.hovered(at) {
            ui.over = Some((*g, at));
        }
    }
}

/// 눌리지 않는 그림 표.
fn plain_grid(ui: &mut Ui, area: &mut Rect, gifts: &[GiftId]) {
    let per = ((area.w + 6.0) / 44.0).floor().max(1.0) as usize;
    for row in gifts.chunks(per) {
        let line = area.cut_top(44.0);
        for (i, g) in row.iter().enumerate() {
            let at = Rect::new(line.x + i as f32 * 44.0, line.y, 38.0, 38.0);
            ui.gift(at, *g, false);
            if ui.hovered(at) {
                ui.over = Some((*g, at));
            }
        }
    }
}

/// 그림만 늘어놓은 곳 아래의 한마디.
fn hint(ui: &Ui, area: &mut Rect) {
    let text = "그림에 마우스 올리면 설명 표시됨";
    ui.text(area.cut_top(24.0), text, SMALL, DIM);
}

fn run(ui: &mut Ui, s: &State, area: &mut Rect) {
    let Some(a) = s.advisor() else {
        ui.para(
            area,
            "고른 공략 없음. 공략을 고르면 층과 얻은 기프트가 자동으로 기록됨.",
            BODY,
            DIM,
        );
        area.cut_top(12.0);
        let mut row = area.cut_top(36.0);
        let r = row.cut_left(130.0);
        ui.button(r, "공략 고르기", Act::Page(Page::Guides), Style::Main);
        return;
    };
    let mut r = card(ui, area, 84.0);
    let new = r.cut_right(104.0);
    ui.button(
        Rect::new(new.x, r.y + 25.0, new.w, 34.0),
        "새 등반",
        Act::NewRun,
        Style::Quiet,
    );
    if let Some(g) = s.progress.guide {
        let read = r.cut_right(100.0);
        let at = Rect::new(read.x, r.y + 25.0, 92.0, 34.0);
        ui.button(at, "공략 글", Act::Read(g), Style::Quiet);
    }
    ui.round(
        Rect::new(r.x, r.y + 27.0, 30.0, 30.0),
        sign::MINUS,
        Act::FloorDown,
    );
    let label = Rect::new(r.x + 34.0, r.y, 74.0, r.h);
    let floor = floor_label(a.progress);
    ui.pen.text(label, &floor, BIG, Align::Centre, MINT);
    ui.round(
        Rect::new(r.x + 112.0, r.y + 27.0, 30.0, 30.0),
        sign::PLUS,
        Act::FloorUp,
    );
    let x = r.x + 164.0;
    let w = r.right() - x - 12.0;
    ui.text(Rect::new(x, r.y + 22.0, w, 20.0), &a.guide.deck, HEAD, TEXT);
    let must: Vec<GiftId> = a
        .guide
        .wants
        .iter()
        .filter(|w| w.must)
        .map(|w| w.gift)
        .collect();
    let have = |list: &[GiftId]| list.iter().filter(|g| a.progress.owned.contains(g)).count();
    let line = format!(
        "필수 {}/{} · 얻은 기프트 {}개",
        have(&must),
        must.len(),
        a.progress.owned.len()
    );
    ui.text(Rect::new(x, r.y + 43.0, w, 18.0), &line, SMALL, DIM);

    if a.guide.plans.len() > 1 {
        section(ui, area, "관측 세트");
        let mut row = area.cut_top(34.0);
        for (i, p) in a.guide.plans.iter().enumerate() {
            let on = usize::from(a.progress.plan.unwrap_or(0)) == i;
            let style = if on { Style::Main } else { Style::Quiet };
            let w = ui.pen.measure(&p.name, STRONG, 400.0).0 + 36.0;
            let r = row.cut_left(w);
            row.cut_left(8.0);
            ui.button(r, &p.name, Act::Plan(i as u8), style);
        }
        area.cut_top(6.0);
    }
    if !a.progress.visited.is_empty() {
        section(ui, area, "지나온 팩");
        let mut line = area.cut_top(26.0);
        for (floor, pack) in &a.progress.visited {
            let label = format!("{floor}층 {}", a.data.pack(*pack).name);
            let w = ui.pen.measure(&label, TINY, 400.0).0 + 22.0;
            if line.w < w {
                line = area.cut_top(26.0);
            }
            let at = line.cut_left(w);
            ui.chip(at.x, at.y, &label, GREY);
        }
    }
    let rest: Vec<GiftId> = a
        .guide
        .wants
        .iter()
        .map(|w| w.gift)
        .filter(|g| !must.contains(g))
        .collect();
    let others: Vec<GiftId> = a
        .progress
        .owned
        .iter()
        .filter(|g| !must.contains(g) && !rest.contains(g))
        .copied()
        .collect();
    for (label, list) in [
        ("꼭 얻을 기프트", &must),
        ("있으면 좋은 기프트", &rest),
        ("공략 밖에서 얻은 것", &others),
    ] {
        if !list.is_empty() {
            section(ui, area, &format!("{label}  {}/{}", have(list), list.len()));
            gift_grid(ui, &a, area, list);
        }
    }
    hint(ui, area);
}

fn log(ui: &mut Ui, s: &State, area: &mut Rect) {
    let runs = s.runs();
    if runs.is_empty() {
        ui.para(
            area,
            "끝난 등반 없음. 새 등반을 시작하면 지난 것이 여기 남음.",
            BODY,
            DIM,
        );
    }
    for line in runs.iter().take(100) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [when, guide, floor, packs, gifts] = cells[..] else {
            continue;
        };
        let mut r = card(ui, area, 72.0);
        let badge = r.cut_left(46.0);
        let at = Rect::new(badge.x, r.y + 14.0, 46.0, 44.0);
        ui.badge_wide(at, &format!("{floor}층"));
        r.cut_left(14.0);
        let time = r.cut_right(126.0);
        ui.pen.text(
            Rect::new(time.x, r.y + 14.0, time.w, 20.0),
            when.get(..16).unwrap_or(when),
            SMALL,
            Align::Right,
            DIM,
        );
        let guide = if guide.is_empty() {
            "공략 없이"
        } else {
            guide
        };
        ui.text(Rect::new(r.x, r.y + 14.0, r.w, 20.0), guide, HEAD, TEXT);
        let n = gifts.split(';').filter(|g| !g.is_empty()).count();
        let mut under = format!("기프트 {n}개");
        if !packs.is_empty() {
            under += &format!(" · {}", packs.replace(';', " → "));
        }
        let w = r.w + 126.0;
        ui.text(Rect::new(r.x, r.y + 37.0, w, 18.0), &under, SMALL, DIM);
    }
}

fn settings(ui: &mut Ui, s: &State, area: &mut Rect) {
    // 이름과 설명을 쓰고, 오른쪽에 단추를 놓을 자리를 돌려준다.
    let row = |ui: &Ui, area: &mut Rect, name: &str, text: &str, w: f32| {
        let mut r = card(ui, area, 62.0);
        let right = r.cut_right(w);
        r.cut_right(12.0);
        ui.text(Rect::new(r.x, r.y + 11.0, r.w, 20.0), name, STRONG, TEXT);
        ui.text(Rect::new(r.x, r.y + 31.0, r.w, 18.0), text, SMALL, DIM);
        Rect::new(right.x, r.y + 15.0, right.w, 32.0)
    };
    let on_off = |r: Rect| Rect::new(r.right() - 46.0, r.y + 3.0, 46.0, 26.0);

    if s.status == Status::NoReader {
        let text = "Windows 설정 → 시간 및 언어 → 언어 및 지역에서 한국어의 '기본 입력' 또는 \
                    'OCR' 설치 후 앱 재시작 필요.";
        let h = ui.pen.measure(text, BODY, area.w - 32.0).1 + 28.0;
        let r = card(ui, area, h);
        let mut text_area = Rect::new(r.x, r.y + 14.0, r.w, r.h);
        ui.para(&mut text_area, text, BODY, YELLOW);
    }
    section(ui, area, "오버레이");
    let text = "카드·테마팩·선택지에 등급과 이유 붙임";
    let r = row(ui, area, "선택지 표시", text, 60.0);
    ui.switch(on_off(r), s.settings.marks, Act::ShowMarks);
    let text = "층과 다음 할 일 표시. 끌어서 이동 가능";
    let r = row(ui, area, "안내 띠", text, 60.0);
    ui.switch(on_off(r), s.settings.panel, Act::ShowPanel);
    let text = "켜면 유리 뒤 배경은 창을 옮길 때만 갱신됨";
    let r = row(ui, area, "스크린샷에 본 창 표시", text, 60.0);
    ui.switch(on_off(r), s.settings.capture, Act::ShowCapture);
    if s.settings.moved != (0.0, 0.0) {
        let r = row(ui, area, "안내 띠 자리", "옮긴 자리 저장됨", 100.0);
        ui.button(r, "되돌리기", Act::ResetPlace, Style::Quiet);
    }
    let key = s.settings.hotkey.label();
    let (label, style) = if s.capturing {
        ("새 단축키 입력", Style::Main)
    } else {
        (key.as_str(), Style::Quiet)
    };
    let text = "게임 중 안내 띠 숨김/표시";
    let r = row(ui, area, "단축키", text, 170.0);
    ui.button(r, label, Act::ChangeKey, style);

    section(ui, area, "공략 데이터와 앱");
    let r = row(
        ui,
        area,
        &format!("데이터 {}", s.data().version),
        &s.news,
        100.0,
    );
    ui.button(r, "다시 확인", Act::Update, Style::Quiet);
    let (text, label, style) = match &s.new_version {
        Some(v) => (format!("새 버전 {v} 나옴"), "받으러 가기", Style::Main),
        None => (
            "설치 없이 실행 파일 하나로 동작함".into(),
            "다운로드",
            Style::Quiet,
        ),
    };
    let r = row(ui, area, &format!("앱 버전 {VERSION}"), &text, 120.0);
    ui.button(r, label, Act::OpenReleases, style);
    let text = "진행·설정·등반 기록·잘못 읽은 그림. 이 PC에만 저장함";
    let r = row(ui, area, "저장 폴더", text, 100.0);
    ui.button(r, "열기", Act::OpenFolder, Style::Quiet);
    let text = if s.settings.stay {
        "창을 닫아도 오버레이 유지. 작업 표시줄 오른쪽 아이콘으로 다시 엶"
    } else {
        "끄면 창을 닫을 때 오버레이까지 같이 꺼짐"
    };
    let r = row(ui, area, "창 닫아도 트레이에 유지", text, 60.0);
    ui.switch(on_off(r), s.settings.stay, Act::Stay);
    let text = "본 창과 오버레이 모두 끔";
    let r = row(ui, area, "앱 끝내기", text, 100.0);
    ui.button(r, "끝내기", Act::Quit, Style::Danger);

    area.cut_top(6.0);
    let text = "팬이 만든 무료 앱. Project Moon과 관계없음. 게임 화면만 읽고 게임은 건드리지 않음. \
                코드는 MIT 라이선스. 게임 그림의 권리는 Project Moon, 기프트·테마팩 자료 출처는 \
                나무위키(CC BY-NC-SA 2.0 KR).";
    ui.para(area, text, SMALL, DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_ranges_read_naturally() {
        assert_eq!(floors(&[3]), "3층");
        assert_eq!(floors(&[1, 2, 3]), "1~3층");
        assert_eq!(floors(&[1, 3]), "1·3층");
    }

    #[test]
    fn short_pages_do_not_scroll() {
        assert_eq!(deepest(SIZE, 100.0), 0.0);
        assert!(deepest(SIZE, 2000.0) > 1000.0);
    }
}
