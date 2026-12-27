//! 눌리는 판. 평소에는 게임 위쪽 빈자리에 얇은 띠로 있고, 누르면 펼쳐진다.
//! 편성 화면에서는 아래쪽 빈자리에 공략 후보를 가로로 늘어놓는다.

use guide::advise::{Advisor, Fit};
use guide::data::{Data, GiftId, PackId, Stop};
use guide::progress::Progress;
use guide::shop::Goal;
use platform::paint::{Align, Color, Font, Rect, Weight};
use vision::layout::{HEIGHT, WIDTH};
use vision::screen::{Kind, What};

use crate::card;
use crate::marks::{Look, Tips, lines};
use crate::state::{Fix, what_name, with};
use crate::ui::*;

const BAR: f32 = 60.0;
const OPEN: f32 = 340.0;
const PAD: f32 = 12.0;
/// 띠가 이보다 길면 위쪽 단추들과 부딪친다.
const LONGEST: f32 = 780.0;

/// 패널이 보여 줄 것.
pub struct View<'a> {
    pub data: &'a Data,
    pub progress: &'a Progress,
    pub fits: &'a [Fit],
    pub kind: Kind,
    pub tips: Option<&'a Tips>,
    /// 화면에 나와 있는 팩.
    pub packs: &'a [PackId],
    /// 이 화면에서 이미 고른 기프트.
    pub picked: &'a [GiftId],
    pub tab: Tab,
    pub open: bool,
    /// 잘못 읽은 것을 고치는 중.
    pub fix: Option<&'a Fix>,
    /// 잠깐 보여 줄 알림.
    pub notice: Option<&'a str>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Bar,
    Open,
    Tray,
}

impl View<'_> {
    pub fn shape(&self) -> Shape {
        if self.open {
            Shape::Open
        } else if match self.kind {
            // 앱이 정한 덱이면 편성 화면에서 바꿀 수 있게 후보를 같이 보여 준다.
            Kind::Formation => {
                self.progress.guide.is_none() || !self.progress.by_hand && self.progress.floor == 0
            }
            Kind::StartKeyword | Kind::Observe => self.progress.guide.is_none(),
            _ => false,
        } {
            Shape::Tray
        } else {
            Shape::Bar
        }
    }

    fn advisor(&self) -> Option<Advisor<'_>> {
        Some(Advisor {
            data: self.data,
            guide: self.data.guides.get(self.progress.guide?)?,
            progress: self.progress,
        })
    }

    /// 게임 창(픽셀) 안에서 이 판이 놓일 자리. 화면마다 비어 있는 곳이 다르다.
    pub fn place(&self, game: (i32, i32), size: (i32, i32)) -> (i32, i32) {
        let (w, h) = (game.0 as f32, game.1 as f32);
        let k = w / WIDTH;
        // 게임 UI는 가운데에 붙으므로 창이 높으면 위아래로 여백이 생긴다.
        let top = (h - HEIGHT * k) / 2.0;
        // 가로로 긴 창에서는 위아래가 잘려 맨 위 빈자리가 없어진다.
        let tight = top < -60.0 * k;
        let (x, y) = match (self.kind, self.shape()) {
            (Kind::Formation, Shape::Tray) => (w / 2.0 - size.0 as f32 / 2.0, top + 1100.0 * k),
            (_, Shape::Tray) => (w / 2.0 - size.0 as f32 / 2.0, top + 1244.0 * k),
            // 지도 위쪽에는 죄악 자원이 있다. 대신 왼쪽 층 이름 밑이 비어 있다.
            (Kind::Map, _) => (80.0 * k, 312.0 * k),
            // 펼치면 카드를 덮는다. 카드 왼쪽이 비어 있다.
            (Kind::Cards, Shape::Open) => (60.0 * k, top + 200.0 * k),
            // 카드 위의 좁은 틈은 카드마다 붙는 판이 쓴다. 카드 아래 왼쪽이 비어 있다.
            (Kind::Cards, _) if tight => (60.0 * k, h - size.1 as f32 - 44.0 * k),
            // 글씨뿐인 "상점" 간판 위.
            (Kind::Shop, Shape::Bar) if tight => (500.0 * k - size.0 as f32 / 2.0, 20.0 * k),
            (Kind::Packs, Shape::Bar) if tight => (720.0 * k - size.0 as f32 / 2.0, 20.0 * k),
            // 가운데에서 조금 왼쪽. 오른쪽 위에는 새로고침과 코스트가 있다.
            _ => (
                1060.0 * k - size.0 as f32 / 2.0,
                26.0 * k + top.max(0.0) * 0.5,
            ),
        };
        let fit = |v: f32, room: i32, size: i32| (v as i32).clamp(4, (room - size - 4).max(4));
        (fit(x, game.0, size.0), fit(y, game.1, size.1))
    }
}

/// 그리고, 차지한 크기를 돌려준다. `size`를 모르는 첫 번째는 재기만 하는 것이다.
pub fn paint(ui: &mut Ui, v: &View, size: Option<(f32, f32)>) -> (f32, f32) {
    match v.shape() {
        Shape::Bar => bar(ui, v),
        Shape::Tray => tray(ui, v),
        Shape::Open => {
            let height = size.map_or(BAR, |s| s.1);
            ui.plate(Rect::new(0.0, 0.0, OPEN, height), GREY);
            (OPEN, open(ui, v))
        }
    }
}

/// 지금 화면에서 한 줄로 알려 줄 것과 같이 보여 줄 기프트들.
fn summary(v: &View, a: &Advisor) -> (String, Vec<GiftId>) {
    let best = v.tips.and_then(Tips::best);
    let floor = a.progress.floor;
    let stops = |floor: u8| -> String {
        let mut names: Vec<&str> = Vec::new();
        for s in a.stops(floor).filter(|s| !s.spare) {
            names.push(s.name(v.data));
        }
        match names.len() {
            0 => String::new(),
            1 | 2 => names.join(", "),
            n => format!("{} 외 {}개", names[..2].join(", "), n - 2),
        }
    };
    if let Some(say) = v.tips.and_then(|t| t.say.clone()) {
        let gifts = match v.kind {
            Kind::Observe => a.observed().to_vec(),
            Kind::Shop => {
                let list = v.tips.map_or(&[][..], |t| &t.list).iter();
                list.filter(|t| matches!(t.look, Look::Pick { .. }))
                    .filter_map(|t| v.data.gift_id(&t.name))
                    .collect()
            }
            Kind::Keyword => v
                .tips
                .and_then(|t| t.seek.as_ref())
                .map_or(Vec::new(), |s| s.gifts.clone()),
            Kind::Packs | Kind::PackObserve => {
                a.quarry(floor.max(1)).map_or(Vec::new(), |q| q.gifts)
            }
            _ => Vec::new(),
        };
        return (say, gifts);
    }
    let ready = || a.ready().into_iter().next();
    match v.kind {
        Kind::Observe => (
            format!("관측: {}", a.names(a.observed())),
            a.observed().to_vec(),
        ),
        Kind::StartKeyword | Kind::Formation => (
            format!("시작 키워드 {}", a.guide.start_keyword),
            a.guide.start_gifts.clone(),
        ),
        Kind::Packs | Kind::PackObserve => {
            let names = stops(floor.max(1));
            if names.is_empty() {
                ("이 층은 정해진 팩 없음".into(), Vec::new())
            } else {
                (format!("노리는 팩: {names}"), Vec::new())
            }
        }
        Kind::Fuse => match ready() {
            Some(c) => (
                format!("{} 합성 가능", v.data.gift(c).name),
                v.data.gift(c).recipe.clone(),
            ),
            None => ("지금 가능한 공략 합성 없음".into(), Vec::new()),
        },
        Kind::Sell => match v.tips.map_or(0, |t| t.list.len()) {
            0 => ("지킬 기프트 안 보임".into(), Vec::new()),
            n => (format!("공략에 쓰는 기프트 {n}개. 판매 금지"), Vec::new()),
        },
        // 이유는 표시에 붙어 있다. 되풀이하지 않는다.
        _ if let Some(t) = best => (format!("추천: {}", t.name), Vec::new()),
        _ => match ready() {
            Some(c) => (format!("상점에서 {} 합성", v.data.gift(c).name), vec![c]),
            None => match stops(floor + 1) {
                n if n.is_empty() => ("이 화면은 추천 없음".into(), Vec::new()),
                n => (format!("다음 층: {n}"), Vec::new()),
            },
        },
    }
}

pub fn floor_label(p: &Progress) -> String {
    match p.floor {
        0 => "시작".into(),
        n => format!("{n}층"),
    }
}

fn bar(ui: &mut Ui, v: &View) -> (f32, f32) {
    let (title, under, gifts) = match v.advisor() {
        Some(a) => {
            let (under, gifts) = summary(v, &a);
            (a.guide.deck.clone(), under, gifts)
        }
        None => (
            "공략 선택 필요".into(),
            "편성 화면을 열면 자동 선택. 눌러서 직접 선택".into(),
            Vec::new(),
        ),
    };
    let under = v.notice.map_or(under, str::to_owned);
    // 상점에서는 살 것을 하나도 빼지 않는다.
    let most = if v.kind == Kind::Shop { 8 } else { 4 };
    let shown = gifts.len().min(most) as f32;
    let fixed = 12.0 + 38.0 + 11.0 + shown * 34.0 + 12.0 + 26.0 + 14.0;
    let text = ui
        .pen
        .measure(&under, SMALL, 2000.0)
        .0
        .max(ui.pen.measure(&title, NAME, 2000.0).0)
        .clamp(120.0, LONGEST - fixed);
    let area = Rect::new(0.0, 0.0, fixed + text, BAR);
    let over = ui.touch(area, Act::Fold);
    ui.plate(area, if over { WHITE } else { GREY });

    ui.badge_wide(Rect::new(12.0, 11.0, 38.0, 38.0), &floor_label(v.progress));
    let x = 61.0;
    ui.text(Rect::new(x, 11.0, text, 20.0), &title, NAME, TEXT);
    let ink = if v.notice.is_some() { YELLOW } else { DIM };
    ui.text(Rect::new(x, 31.0, text, 17.0), &under, SMALL, ink);
    for (i, g) in gifts.iter().take(most).enumerate() {
        let r = Rect::new(x + text + 12.0 + i as f32 * 34.0, 15.0, 30.0, 30.0);
        let have = v.progress.owned.contains(g) || v.picked.contains(g);
        ui.gift(r, *g, have && v.kind != Kind::Fuse);
    }
    let r = Rect::new(area.w - 38.0, 0.0, 26.0, BAR);
    ui.pen.text(r, sign::DOWN, SYMBOL, Align::Centre, DIM);
    (area.w, BAR)
}

fn tray(ui: &mut Ui, v: &View) -> (f32, f32) {
    let (w, gap) = (300.0, 10.0);
    let fits: Vec<&Fit> = v.fits.iter().take(3).collect();
    for (i, fit) in fits.iter().enumerate() {
        let g = &v.data.guides[fit.guide];
        let area = Rect::new(i as f32 * (w + gap), 0.0, w, BAR);
        let over = ui.touch(area, Act::Choose(fit.guide));
        let (letter, color) = grade(fit);
        ui.plate(area, if over { WHITE } else { color });
        ui.badge(
            Rect::new(area.right() - 46.0, 13.0, 34.0, 34.0),
            letter,
            color,
        );
        let x = area.x + 16.0;
        let name = ui.pen.measure(&g.deck, NAME, 170.0).0.min(170.0);
        ui.text(Rect::new(x, 11.0, name, 20.0), &g.deck, NAME, TEXT);
        if v.progress.guide == Some(fit.guide) {
            ui.pill(x + name + 7.0, 21.5, "자동 선택", MINT);
        }
        let under = fit_text(ui, v.data, v.progress, fit, w - 76.0);
        ui.text(Rect::new(x, 31.0, w - 76.0, 17.0), &under, SMALL, DIM);
    }
    let n = fits.len().max(1) as f32;
    (n * w + (n - 1.0) * gap, BAR)
}

/// 편성이 얼마나 맞는지.
pub fn grade(fit: &Fit) -> (&'static str, Color) {
    if !fit.crowded() {
        ("B", TIER_B)
    } else if fit.core.0 == fit.core.1 {
        ("S", TIER_S)
    } else if fit.core.0 * 2 >= fit.core.1 && fit.core.0 > 0 {
        ("A", TIER_A)
    } else {
        ("B", TIER_B)
    }
}

/// "핵심 다 있음 · 7/12명". 없는 핵심이 한 명이고 자리가 되면 누구인지까지.
pub fn fit_text(ui: &Ui, data: &Data, progress: &Progress, fit: &Fit, room: f32) -> String {
    let absent: Vec<String> = data.guides[fit.guide]
        .members
        .iter()
        .filter(|m| m.core && !progress.lineup.contains(&m.identity))
        .map(|m| data.identities[usize::from(m.identity)].name())
        .collect();
    let all = format!("{}/{}명", fit.all.0, fit.all.1);
    if let Some((start, need)) = &data.guides[fit.guide].crowd
        && !fit.crowded()
    {
        return format!("{start} 인격 {}/{need}명", fit.crowd.0);
    }
    if let [one] = &absent[..] {
        let text = format!("없음: {one}");
        if ui.pen.measure(&text, SMALL, 2000.0).0 <= room {
            return text;
        }
    }
    match absent.len() {
        0 => format!("핵심 다 있음 · {all}"),
        n => format!("{all} · 핵심 {n}명 없음"),
    }
}

/// 펼친 판. 차지한 높이를 돌려준다.
fn open(ui: &mut Ui, v: &View) -> f32 {
    let mut area = Rect::new(PAD, 0.0, OPEN - 2.0 * PAD, 3000.0);
    header(ui, v, area.cut_top(56.0));
    if let Some(fix) = v.fix {
        mend(ui, v, fix, &mut area);
        return area.y + PAD;
    }
    if let Some(advisor) = v.advisor() {
        tabs(ui, v, area.cut_top(32.0));
        area.cut_top(10.0);
        match v.tab {
            Tab::Now => now(ui, v, &advisor, &mut area),
            Tab::Gifts => gifts(ui, &advisor, &mut area),
            Tab::Crafts => crafts(ui, &advisor, &mut area),
        }
    } else {
        choose(ui, v, &mut area);
    }
    area.cut_top(4.0);
    let mut foot = area.cut_top(28.0);
    ui.button(foot.cut_left(88.0), "잘못 읽음", Act::Misread, Style::Quiet);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(80.0), "앱 열기", Act::OpenHome, Style::Quiet);
    if let Some(n) = v.notice {
        foot.cut_left(10.0);
        ui.text(foot, n, SMALL, YELLOW);
    }
    area.y + PAD
}

fn header(ui: &mut Ui, v: &View, mut area: Rect) {
    let fold = area.cut_right(28.0);
    ui.round(Rect::new(fold.x, 14.0, 28.0, 28.0), sign::UP, Act::Fold);
    area.cut_right(8.0);
    if v.progress.guide.is_some() {
        let step = |x: f32| Rect::new(area.x + x, 16.0, 24.0, 24.0);
        ui.round(step(0.0), sign::MINUS, Act::FloorDown);
        ui.round(step(70.0), sign::PLUS, Act::FloorUp);
        let label = Rect::new(area.x + 24.0, 0.0, 46.0, area.h);
        ui.pen
            .text(label, &floor_label(v.progress), STRONG, Align::Centre, MINT);
        area.cut_left(106.0);
    }
    let name = v
        .advisor()
        .map_or("공략 선택 필요", |a| a.guide.deck.as_str());
    ui.text(area, name, NAME, TEXT);
}

fn tabs(ui: &mut Ui, v: &View, area: Rect) {
    ui.pen.fill(area, 10.0, WHITE.fade(0.05));
    let w = area.w / 3.0;
    let all = [
        (Tab::Now, "지금"),
        (Tab::Gifts, "기프트"),
        (Tab::Crafts, "합성"),
    ];
    for (i, (tab, label)) in all.into_iter().enumerate() {
        let r = Rect::new(area.x + w * i as f32, area.y, w, area.h).inset(3.0);
        let over = ui.touch(r, Act::Tab(tab));
        let on = tab == v.tab;
        if on || over {
            ui.pen
                .fill(r, 8.0, WHITE.fade(if on { 0.14 } else { 0.07 }));
        }
        let ink = if on { TEXT } else { DIM };
        ui.pen.text(r, label, STRONG, Align::Centre, ink);
    }
}

fn head(ui: &Ui, area: &mut Rect, text: &str) {
    ui.text(area.cut_top(20.0), text, TINY, DIM);
}

/// 그림, 이름, 이유, 등급이 있는 한 줄. 띠와 같은 모양이다.
struct Line<'a> {
    gift: Option<GiftId>,
    name: &'a str,
    why: &'a str,
    letter: &'a str,
    color: Color,
}

/// 이름과 이유가 길면 그만큼 키가 커진다.
fn line(ui: &Ui, area: &mut Rect, l: &Line) {
    let icon = if l.gift.is_some() { 40.0 } else { 0.0 };
    let badge = if l.letter.is_empty() { 0.0 } else { 34.0 };
    let room = area.w - 16.0 - icon - badge;
    let name = ui.pen.measure(l.name, STRONG, room).1;
    let why = if l.why.is_empty() {
        0.0
    } else {
        // 넉 줄이 넘는 것은 앱에서 본다.
        ui.pen.measure(l.why, SMALL, room).1.min(64.0) + 2.0
    };
    let tall = (name + why + 14.0).max(44.0);
    let mut r = area.cut_top(tall);
    ui.pen.fill(r, 11.0, l.color.fade(0.07));
    r = Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h);
    if let Some(g) = l.gift {
        let icon = r.cut_left(30.0);
        let y = r.y + (tall - 30.0) / 2.0;
        ui.gift(Rect::new(icon.x, y, 30.0, 30.0), g, false);
        r.cut_left(10.0);
    }
    if !l.letter.is_empty() {
        let b = r.cut_right(26.0);
        let y = r.y + (tall - 26.0) / 2.0;
        ui.badge(Rect::new(b.x, y, 26.0, 26.0), l.letter, l.color);
        r.cut_right(8.0);
    }
    let y = r.y + (tall - name - why) / 2.0;
    ui.text(Rect::new(r.x, y, r.w, name + 1.0), l.name, STRONG, TEXT);
    if why > 0.0 {
        let at = Rect::new(r.x, y + name + 2.0, r.w, why - 1.0);
        ui.text(at, l.why, SMALL, DIM);
    }
    area.cut_top(5.0);
}

fn now(ui: &mut Ui, v: &View, a: &Advisor, area: &mut Rect) {
    if matches!(v.kind, Kind::StartKeyword | Kind::Observe | Kind::Formation)
        || v.progress.floor == 0
    {
        start(ui, a, area);
    }
    if let Some(tips) = v.tips.filter(|t| t.kind != Kind::StartKeyword) {
        for tip in tips
            .list
            .iter()
            .filter(|t| t.look != Look::Plain || t.safety.is_some())
            .take(8)
        {
            let icon = if tip.gift.is_some() { 42.0 } else { 0.0 };
            let room = area.w - 16.0 - icon - 34.0;
            let why = ui.pen.measure(&tip.why, SMALL, room).1.min(64.0);
            let tall = (why + 40.0).max(56.0);
            let mut r = area.cut_top(tall);
            ui.pen.fill(r, 11.0, tip.look.color().fade(0.07));
            r = Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h);
            if let Some(g) = tip.gift {
                let icon = r.cut_left(32.0);
                ui.gift(
                    Rect::new(icon.x, r.y + (tall - 32.0) / 2.0, 32.0, 32.0),
                    g,
                    false,
                );
                r.cut_left(10.0);
            }
            let b = r.cut_right(26.0);
            ui.badge(
                Rect::new(b.x, r.y + (tall - 26.0) / 2.0, 26.0, 26.0),
                tip.look.letter(),
                tip.look.color(),
            );
            r.cut_right(8.0);
            lines(ui, r, tip);
            area.cut_top(5.0);
        }
    }
    if v.kind == Kind::Fuse {
        for c in &a.guide.avoid_crafts {
            let recipe = &a.data.gift(c.to).recipe;
            let have = |g: &&GiftId| v.progress.owned.contains(g);
            if !recipe.is_empty() && recipe.iter().filter(have).count() + 1 >= recipe.len() {
                let l = Line {
                    gift: Some(c.to),
                    name: &format!("{} 제작 금지", a.data.gift(c.to).name),
                    why: &c.why,
                    letter: "✕",
                    color: RED,
                };
                line(ui, area, &l);
            }
        }
    }
    here(ui, v, a, area);
    let choosing = matches!(v.kind, Kind::Packs | Kind::PackObserve);
    let floor = v.progress.floor + u8::from(!choosing);
    // 꼭 가야 할 팩이 있으면 다른 팩은 늘어놓지 않는다.
    let must = a.quarry(floor).map_or(Vec::new(), |q| q.packs);
    let fits = |s: &&Stop| must.is_empty() || s.pack.is_some_and(|p| must.contains(&p));
    // 다음 층 이야기니 지금 있는 팩은 뺀다.
    let now = a.here().filter(|_| !choosing);
    let new = |s: &&Stop| s.pack.is_none() || s.pack != now;
    let stops: Vec<&Stop> = a.stops(floor).filter(fits).filter(new).collect();
    if (1..=15).contains(&floor) && !stops.is_empty() {
        head(ui, area, &format!("{floor}층에서 갈 만한 팩"));
        for s in stops.iter().take(4) {
            let left: Vec<GiftId> = s
                .gifts
                .iter()
                .filter(|g| !v.progress.owned.contains(g))
                .copied()
                .collect();
            let why = if s.why.is_empty() {
                a.names(&left)
            } else {
                s.why.clone()
            };
            let here = s.pack.is_some_and(|p| v.packs.contains(&p));
            let (letter, color) = match (s.spare, here) {
                (_, true) => ("S", TIER_S),
                (true, _) => ("B", TIER_B),
                _ => ("A", TIER_A),
            };
            let l = Line {
                gift: left.first().copied(),
                name: s.name(v.data),
                why: &why,
                letter,
                color,
            };
            line(ui, area, &l);
        }
        if floor > 10 {
            shunned(ui, a, area, floor);
        }
    }
    limits(ui, v, a, area, floor);
}

/// 11층부터는 가면 안 되는 팩도 알려 준다. 15층은 갈 팩 말고는 전부다.
fn shunned(ui: &mut Ui, a: &Advisor, area: &mut Rect, floor: u8) {
    let avoid = &a.guide.avoid_packs;
    let names: Vec<&str> = avoid
        .iter()
        .filter(|p| p.floors.contains(&floor))
        .map(|p| a.data.pack(p.pack).name.as_str())
        .collect();
    let (name, why) = match floor {
        15 => (
            "나머지 팩 전부 피하기",
            "15층은 너무 어려움. 안 뜨면 새로고침".to_owned(),
        ),
        _ if names.is_empty() => return,
        _ => ("피할 팩", names.join(" · ")),
    };
    let l = Line {
        gift: None,
        name,
        why: &why,
        letter: "✕",
        color: RED,
    };
    line(ui, area, &l);
}

/// 지금 있는 팩에서만 나오는 것 중 아직 못 얻은 것과 얻는 길.
fn here(ui: &mut Ui, v: &View, a: &Advisor, area: &mut Rect) {
    if matches!(v.kind, Kind::Packs | Kind::PackObserve | Kind::Formation) {
        return;
    }
    let Some(pack) = a.here() else {
        return;
    };
    let left = a.local_goals();
    if left.is_empty() {
        return;
    }
    let name = &a.data.pack(pack).name;
    head(ui, area, &format!("{name}에서 먹을 것 {}개", left.len()));
    for (id, how) in left.iter().take(6) {
        let must = a.is_must(*id);
        let l = Line {
            gift: Some(*id),
            name: &a.data.gift(*id).name,
            why: how,
            letter: if must { "S" } else { "A" },
            color: if must { TIER_S } else { TIER_A },
        };
        line(ui, area, &l);
    }
}

/// 11층부터 층에 들어갈 때 고르는 제약. 합에 덜 불리한 것부터.
fn limits(ui: &mut Ui, v: &View, a: &Advisor, area: &mut Rect, floor: u8) {
    // 제약을 고르는 화면은 아직 모른다. 막 들어온 층의 것을 보여 준다.
    let floor = match v.kind {
        Kind::Other => v.progress.floor,
        Kind::Packs | Kind::Cards => floor,
        _ => return,
    };
    let list = guide::trial::limits(&a.data.identities, &v.progress.lineup, floor);
    if list.is_empty() {
        return;
    }
    head(ui, area, &format!("{floor}층 제약. 합 덜 불리한 순"));
    for (l, cost) in list {
        let hit = match cost {
            0.0 => "합 그대로".to_owned(),
            c => format!("합 -{c:.1}"),
        };
        let (letter, color) = match cost {
            c if c < 0.05 => ("A", TIER_A),
            c if c < 1.05 => ("B", TIER_B),
            _ => ("✕", RED),
        };
        let l = Line {
            gift: None,
            name: &format!("{} {}점", l.name, l.points),
            why: &format!("{hit} · {}", l.note),
            letter,
            color,
        };
        line(ui, area, &l);
    }
}

fn start(ui: &mut Ui, a: &Advisor, area: &mut Rect) {
    let g = a.guide;
    if g.plans.len() > 1 {
        head(ui, area, "관측 세트");
        let mut row = area.cut_top(28.0);
        let n = g.plans.len() as f32;
        let w = (row.w - 6.0 * (n - 1.0)) / n;
        for (i, p) in g.plans.iter().enumerate() {
            let on = usize::from(a.progress.plan.unwrap_or(0)) == i;
            let style = if on { Style::Main } else { Style::Quiet };
            let r = row.cut_left(w);
            row.cut_left(6.0);
            ui.button(r, &p.name, Act::Plan(i as u8), style);
        }
        area.cut_top(8.0);
    }
    if !a.observed().is_empty() {
        head(ui, area, "시작할 때 관측");
        icons(ui, area, a, a.observed());
    }
    if !g.start_keyword.is_empty() {
        head(ui, area, &format!("시작 키워드 {}", g.start_keyword));
        icons(ui, area, a, &g.start_gifts);
    }
}

/// 이름이 붙은 기프트 그림 줄.
fn icons(ui: &mut Ui, area: &mut Rect, a: &Advisor, gifts: &[GiftId]) {
    for g in gifts {
        let mut row = area.cut_top(30.0);
        ui.gift(row.cut_left(28.0).inset(1.0), *g, false);
        row.cut_left(8.0);
        ui.text(row, &a.data.gift(*g).name, BODY, TEXT);
    }
    area.cut_top(6.0);
}

fn gifts(ui: &mut Ui, a: &Advisor, area: &mut Rect) {
    let owned = &a.progress.owned;
    let must: Vec<GiftId> = a
        .guide
        .wants
        .iter()
        .filter(|w| w.must)
        .map(|w| w.gift)
        .collect();
    // 층마다 먹을 것도 필수지만 다 늘어놓으면 길어서 이 층과 다음 층 것만 따로 보인다.
    // 이 층 팩에 이미 들어갔으면 이 층의 다른 팩은 못 간다.
    let inside = a.here().is_some();
    let mut here: Vec<GiftId> = a
        .stops(a.progress.floor.max(1))
        .filter(|_| !inside)
        .chain(a.stops(a.progress.floor + 1))
        .flat_map(|s| s.gifts.iter().copied())
        .filter(|g| !must.contains(g))
        .collect();
    here.sort_unstable();
    here.dedup();
    let now = a.stop_here().map_or(Vec::new(), |s| s.gifts.clone());
    here.retain(|g| !now.contains(g));
    let (due, here): (Vec<GiftId>, Vec<GiftId>) = here.into_iter().partition(|g| a.is_must(*g));
    let mut parts: Vec<GiftId> = a
        .crafts()
        .flat_map(|c| a.data.gift(c.to).recipe.iter().copied())
        .filter(|g| !must.contains(g) && !now.contains(g) && !due.contains(g) && !here.contains(g))
        .collect();
    parts.sort_unstable();
    parts.dedup();
    for (label, list) in [
        ("필수", &must),
        ("이 층 필수", &now),
        ("이 층과 다음 층에 갈 만한 팩의 필수", &due),
        ("이 층과 다음 층에서", &here),
        ("합성 재료", &parts),
    ] {
        if !list.is_empty() {
            let have = list.iter().filter(|g| owned.contains(g)).count();
            head(ui, area, &format!("{label} {have}/{}", list.len()));
            let most = 27.min(list.len());
            gift_grid(ui, a, area, &list[..most]);
        }
    }
    if let Some((g, _)) = ui.over {
        area.cut_top(6.0);
        card::gift(ui, a, g, area);
        area.cut_top(8.0);
    } else {
        let text = "얻은 것은 자동 표시. 눌러서 수정 가능";
        ui.text(area.cut_top(24.0), text, SMALL, DIM);
    }
}

/// 눌러서 얻음을 바꾸는 그림 표.
pub fn gift_grid(ui: &mut Ui, a: &Advisor, area: &mut Rect, list: &[GiftId]) {
    let per = ((area.w + 4.0) / 38.0).floor().max(1.0);
    let cell = (area.w + 4.0) / per;
    for row in list.chunks(per as usize) {
        let mut left = area.cut_top(38.0);
        for g in row {
            let r = left.cut_left(cell);
            let r = Rect::new(r.x, r.y, 34.0, 34.0);
            let over = ui.touch(r, Act::Toggle(*g));
            if ui.hovered(r) {
                ui.over = Some((*g, r));
            }
            let have = a.progress.owned.contains(g);
            ui.gift(r, *g, have);
            if over {
                ui.pen.stroke(r, 7.0, 1.5, WHITE.fade(0.7));
            }
            if have {
                ui.pen.stroke(r, 7.0, 1.5, MINT.fade(0.7));
                let font = Font(16, Weight::Symbol);
                ui.pen.text(r, sign::CHECK, font, Align::Centre, MINT);
            }
        }
    }
    area.cut_top(4.0);
}

fn crafts(ui: &mut Ui, a: &Advisor, area: &mut Rect) {
    head(ui, area, "덱 키워드 4단계 합성");
    let mut row = area.cut_top(28.0);
    let w = (row.w - 6.0) / 2.0;
    for (label, all) in [("전부 합성", true), ("공략 것만", false)] {
        let on = a.fuses_all() == all;
        let style = if on { Style::Main } else { Style::Quiet };
        let r = row.cut_left(w);
        row.cut_left(6.0);
        ui.button(r, label, Act::FuseAll(all), style);
    }
    area.cut_top(10.0);
    let all = a.craftable();
    if all.is_empty() {
        ui.para(area, "이 공략의 합성 전부 완료", BODY, DIM);
        area.cut_top(8.0);
    }
    for (craft, missing) in all.iter().take(5) {
        let made = a.data.gift(craft.to);
        let need = made.recipe.len();
        let (why, letter, color) = if missing.is_empty() {
            ("재료 다 있음".into(), "✓".to_owned(), MINT)
        } else {
            (
                format!("남은 재료: {}", a.names(missing)),
                format!("{}/{need}", need - missing.len()),
                if craft.must { TIER_S } else { TIER_B },
            )
        };
        let l = Line {
            gift: Some(craft.to),
            name: &made.name,
            why: &why,
            letter: &letter,
            color,
        };
        line(ui, area, &l);
    }
    if all.len() > 5 {
        let more = format!("외 {}개는 앱에서 확인", all.len() - 5);
        ui.text(area.cut_top(18.0), &more, SMALL, DIM);
    }
    let goals: Vec<Goal> = a
        .goals()
        .into_iter()
        .filter(|g| !all.iter().any(|(c, _)| c.to == g.gift))
        .collect();
    if !goals.is_empty() {
        head(ui, area, &format!("그 밖의 없는 4단계 {}개", goals.len()));
    }
    for g in goals.iter().take(6) {
        let letter = match (g.ready(), g.parts.len()) {
            (true, _) => "✓".to_owned(),
            (_, 0) => String::new(),
            (_, n) => format!("{}/{n}", g.have()),
        };
        let l = Line {
            gift: Some(g.gift),
            name: &g.name,
            why: &g.note,
            letter: &letter,
            color: if g.ready() { MINT } else { TIER_B },
        };
        line(ui, area, &l);
    }
}

/// 잘못 읽은 칸을 고르고, 맞는 답을 고른다.
fn mend(ui: &mut Ui, v: &View, fix: &Fix, area: &mut Rect) {
    let label = |what: &What| what_name(v.data, what);
    // 이름은 두 줄이 될 만큼 긴 것도 있어 한 줄에 하나씩 놓는다.
    let row = |ui: &mut Ui, area: &mut Rect, what: &What, act: Act| {
        let mut r = area.cut_top(32.0);
        let over = ui.touch(r, act);
        ui.pen
            .fill(r, 9.0, WHITE.fade(if over { 0.14 } else { 0.05 }));
        r = Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h);
        if let What::Gift(g) = what {
            let icon = r.cut_left(24.0);
            ui.gift(Rect::new(icon.x, r.y + 4.0, 24.0, 24.0), *g, false);
            r.cut_left(8.0);
        }
        ui.text(r, &label(what), BODY, TEXT);
        area.cut_top(4.0);
    };
    let last = match fix.wrong.and_then(|i| fix.screen.items.get(i)) {
        None => {
            head(ui, area, "잘못 읽은 것 선택");
            for (i, item) in fix.screen.items.iter().enumerate().take(14) {
                row(ui, area, &item.what, Act::Wrong(i as u8));
            }
            "화면 전체가 틀림"
        }
        Some(item) => {
            head(ui, area, &format!("{} → 맞는 것 선택", label(&item.what)));
            for n in fix.options.iter().take(12) {
                row(ui, area, &with(&item.what, *n), Act::Answer(*n));
            }
            "여기 없음"
        }
    };
    area.cut_top(6.0);
    let mut foot = area.cut_top(28.0);
    ui.button(foot.cut_right(60.0), "그만", Act::CancelFix, Style::Quiet);
    foot.cut_right(8.0);
    ui.button(foot, last, Act::NoAnswer, Style::Quiet);
    area.cut_top(6.0);
    let text = "그 부분 그림과 답은 이 PC에만 저장함";
    ui.text(area.cut_top(18.0), text, SMALL, DIM);
}

fn choose(ui: &mut Ui, v: &View, area: &mut Rect) {
    let known = !v.progress.lineup.is_empty();
    let label = if known {
        "내 편성과 맞는 공략"
    } else {
        "편성 화면을 열면 맞는 공략을 자동 선택함"
    };
    head(ui, area, label);
    let list: Vec<(usize, Option<&Fit>)> = if known {
        v.fits.iter().map(|f| (f.guide, Some(f))).collect()
    } else {
        (0..v.data.guides.len()).map(|g| (g, None)).collect()
    };
    for (id, fit) in list {
        let g = &v.data.guides[id];
        let top = area.y;
        let (letter, color) = fit.map_or(("", GREY), grade);
        let room = area.w - 110.0;
        let under = fit.map_or(g.keywords.join(" · "), |f| {
            fit_text(ui, v.data, v.progress, f, room)
        });
        let l = Line {
            gift: None,
            name: &g.deck,
            why: &under,
            letter,
            color,
        };
        line(ui, area, &l);
        let r = Rect::new(area.x, top, area.w, area.y - top - 5.0);
        if ui.touch(r, Act::Choose(id)) {
            ui.pen.stroke(r.inset(0.5), 11.0, 1.0, MINT.fade(0.8));
        }
    }
}
