//! 화면에서 읽은 것에 추천을 붙이고, 게임 위에 그릴 표시로 바꾼다.

use guide::advise::{Advice, Advisor, Rank, Tier};
use guide::data::{Data, GiftId};
use platform::Area;
use platform::paint::{Color, Rect};
use vision::screen::{KEYWORDS, Kind, Screen, What};

use crate::ui::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// 추천. `best`는 이 화면에서 제일 나은 하나다.
    Pick {
        tier: Tier,
        best: bool,
    },
    /// 공략에는 없지만 이 중에서는 낫다.
    Extra,
    Avoid,
    /// 무엇인지 확실하지 않다.
    Doubt,
    /// 공략과 상관없다. 다른 선택지와 줄을 맞추려고 띠만 붙인다.
    Plain,
}

impl Look {
    pub fn color(self) -> Color {
        match self {
            Self::Pick { tier: Tier::S, .. } => TIER_S,
            Self::Pick { tier: Tier::A, .. } => TIER_A,
            Self::Pick { tier: Tier::B, .. } => TIER_B,
            Self::Extra | Self::Plain => GREY,
            Self::Avoid => RED,
            Self::Doubt => YELLOW,
        }
    }
    pub fn letter(self) -> &'static str {
        match self {
            Self::Pick { tier: Tier::S, .. } => "S",
            Self::Pick { tier: Tier::A, .. } => "A",
            Self::Pick { tier: Tier::B, .. } => "B",
            Self::Extra => "C",
            Self::Avoid => "✕",
            Self::Doubt => "?",
            Self::Plain => "–",
        }
    }
    /// 이름 옆 알약.
    pub fn pill(self) -> Option<(&'static str, Color)> {
        match self {
            Self::Pick { best: true, .. } => Some(("추천", MINT)),
            Self::Avoid => Some(("피하기", RED)),
            _ => None,
        }
    }
}

/// 화면에 보이는 것 하나에 대한 의견. 표시와 패널이 같이 쓴다.
#[derive(Clone, PartialEq, Debug)]
pub struct Tip {
    pub area: Area,
    pub look: Look,
    pub name: String,
    pub why: String,
    /// 앞에 보여 줄 그림. 고르면 얻는 것이 먼저다.
    pub gift: Option<GiftId>,
}

/// 화면 하나에 대한 의견들. 추천이 좋은 것부터, 그다음 나머지.
#[derive(Clone, PartialEq, Debug)]
pub struct Tips {
    pub kind: Kind,
    pub list: Vec<Tip>,
}

impl Tips {
    pub fn read(screen: &Screen, advisor: &Advisor) -> Self {
        let data = advisor.data;
        let advice = advise(screen, advisor);
        let mut order: Vec<usize> = (0..advice.len()).collect();
        let score = |i: &usize| match &advice[*i] {
            Some(a) if a.rank == Rank::Pick => 10_000 + a.score,
            Some(a) if a.rank == Rank::Extra => 5000,
            Some(_) => 100,
            None => 0,
        };
        order.sort_by_key(|i| std::cmp::Reverse(score(i)));
        // 판매와 합성은 하나만 고르는 화면이 아니다.
        let single = !matches!(screen.kind, Kind::Fuse | Kind::Observe);
        let banded = matches!(screen.kind, Kind::Cards | Kind::Packs);

        let mut list = Vec::new();
        for (n, i) in order.into_iter().enumerate() {
            let item = &screen.items[i];
            let (name, own) = name(data, &item.what);
            let (look, why, gift) = match &advice[i] {
                Some(a) => {
                    let look = match a.rank {
                        Rank::Avoid => Look::Avoid,
                        Rank::Extra => Look::Extra,
                        Rank::Pick => Look::Pick {
                            tier: a.tier(),
                            best: n == 0 && single,
                        },
                    };
                    (look, a.why.clone(), own.or(a.gifts.first().copied()))
                }
                None if !item.sure && (banded || screen.kind == Kind::Shop) => {
                    (Look::Doubt, "인식 불확실".to_owned(), None)
                }
                None if banded => (Look::Plain, "공략에 없음".to_owned(), own),
                None => continue,
            };
            // 이벤트 문장은 화면에 이미 있다. 무엇을 받는지가 더 쓸모 있다.
            let name = match (&item.what, gift) {
                (What::Choice { .. }, Some(g)) => data.gift(g).name.clone(),
                (What::Choice { .. }, None) => "이 선택지".to_owned(),
                _ => name,
            };
            list.push(Tip {
                area: item.area,
                look,
                name,
                why,
                gift,
            });
        }
        Self {
            kind: screen.kind,
            list,
        }
    }

    pub fn best(&self) -> Option<&Tip> {
        self.list
            .first()
            .filter(|t| matches!(t.look, Look::Pick { .. } | Look::Extra))
    }
}

pub(crate) fn name(data: &Data, what: &What) -> (String, Option<GiftId>) {
    match what {
        What::Gift(id) => (data.gift(*id).name.clone(), Some(*id)),
        What::Pack { id, .. } => (data.pack(*id).name.clone(), None),
        What::Identity(id) => (data.identities[usize::from(*id)].name(), None),
        What::Keyword(k) => (KEYWORDS[usize::from(*k)].to_owned(), None),
        What::Choice { event, choice } => {
            let e = &data.events[usize::from(*event)];
            (e.choices[usize::from(*choice)].text.clone(), None)
        }
    }
}

/// 읽은 것마다 의견 하나. 확실히 읽은 것에만 붙인다.
fn advise(screen: &Screen, advisor: &Advisor) -> Vec<Option<Advice>> {
    let mut out: Vec<Option<Advice>> = vec![None; screen.items.len()];
    let sure: Vec<usize> = (0..out.len()).filter(|&i| screen.items[i].sure).collect();
    let gifts: Vec<(usize, GiftId)> = sure
        .iter()
        .filter_map(|&i| match screen.items[i].what {
            What::Gift(id) => Some((i, id)),
            _ => None,
        })
        .collect();
    let ids: Vec<GiftId> = gifts.iter().map(|g| g.1).collect();
    match screen.kind {
        Kind::Packs => {
            let floor = screen.floor.unwrap_or(advisor.progress.floor);
            let seen: Vec<_> = sure
                .iter()
                .filter_map(|&i| match &screen.items[i].what {
                    What::Pack { id, bonus } => Some((*id, bonus.as_slice())),
                    _ => None,
                })
                .collect();
            for (i, a) in sure.iter().zip(advisor.packs(floor, &seen)) {
                out[*i] = a;
            }
        }
        Kind::Cards | Kind::Shop => {
            // 못 읽은 것 중에 공략 것이 있을 수 있다. 다 읽었을 때만 공략 밖의 것을 권한다.
            let all_read = sure.len() == out.len();
            for ((i, _), a) in gifts.iter().zip(advisor.gifts(&ids)) {
                out[*i] = a.filter(|a| all_read || a.rank != Rank::Extra);
            }
        }
        Kind::StartKeyword => {
            for &i in &sure {
                let What::Keyword(k) = screen.items[i].what else {
                    continue;
                };
                if KEYWORDS[usize::from(k)] == advisor.guide.start_keyword {
                    out[i] = Some(Advice {
                        rank: Rank::Pick,
                        score: 1000,
                        gifts: advisor.guide.start_gifts.clone(),
                        why: advisor.names(&advisor.guide.start_gifts),
                    });
                }
            }
        }
        Kind::Observe => {
            for (i, id) in &gifts {
                if advisor.observed().contains(id) {
                    out[*i] = advisor.worth(*id);
                }
            }
        }
        Kind::Event => {
            let picks: Vec<(usize, u16, u16)> = sure
                .iter()
                .filter_map(|&i| match screen.items[i].what {
                    What::Choice { event, choice } => Some((i, event, choice)),
                    _ => None,
                })
                .collect();
            if let Some((_, event, _)) = picks.first() {
                let shown: Vec<u16> = picks.iter().map(|p| p.2).collect();
                for ((i, ..), a) in picks.iter().zip(advisor.choices(*event, &shown)) {
                    out[*i] = a;
                }
            }
        }
        Kind::Fuse => {
            // 재료가 다 모인 합성만. 먼저 만들 것의 재료가 앞 번호를 받는다.
            let ready = advisor
                .craftable()
                .into_iter()
                .filter(|(_, missing)| missing.is_empty());
            for (n, (craft, _)) in ready.enumerate() {
                let made = advisor.data.gift(craft.to);
                for (i, id) in &gifts {
                    if out[*i].is_none() && made.recipe.contains(id) {
                        out[*i] = Some(Advice {
                            rank: Rank::Pick,
                            score: if craft.must { 1000 } else { 500 } - n as i32,
                            gifts: vec![craft.to],
                            why: format!("{} 만들 재료", made.name),
                        });
                    }
                }
            }
        }
        Kind::Upgrade => {
            for (i, id) in &gifts {
                let must = |w: &&guide::data::Want| w.must && w.gift == *id;
                if let Some(w) = advisor.guide.wants.iter().find(must) {
                    out[*i] = Some(Advice {
                        rank: Rank::Pick,
                        score: 1000 + i32::from(advisor.data.gift(*id).grade),
                        gifts: Vec::new(),
                        why: w.why.clone(),
                    });
                }
            }
        }
        Kind::Sell => {
            for (i, id) in &gifts {
                out[*i] = advisor
                    .worth(*id)
                    .filter(|a| a.rank == Rank::Pick)
                    .map(|a| Advice {
                        rank: Rank::Avoid,
                        why: format!("판매 금지. {}", a.why),
                        ..a
                    });
            }
        }
        _ => {}
    }
    out
}

/// 창 너비에 맞춘 표시 크기. 너비 2560에서 띠와 카드의 비율이 참고한 화면과 같다.
pub fn scale(width: i32) -> f32 {
    (width as f32 / 2300.0).clamp(0.85, 2.0)
}

const HEIGHT: f32 = 60.0;
/// 이름만 쓰는 띠.
const SHORT: f32 = 34.0;

/// 배율 `s`로 나눈 좌표의 사각형.
fn rect(a: Area, s: f32) -> Rect {
    Rect::new(
        a.x as f32 / s,
        a.y as f32 / s,
        a.width as f32 / s,
        a.height as f32 / s,
    )
}

/// 띠를 놓을 자리. 화면마다 비어 있는 곳이 정해져 있다. 칸이 촘촘한 화면이면 `None`.
fn band(kind: Kind, item: Rect, game: Rect) -> Option<Rect> {
    let r = match kind {
        Kind::Cards => Rect::new(item.x, item.y - HEIGHT - 8.0, item.w, HEIGHT),
        // 바로 밑의 클리어 보너스 줄 아래.
        Kind::Packs => Rect::new(item.x, item.y + item.h * 1.235, item.w, HEIGHT),
        // 글씨가 없는 오른쪽 아래 모서리.
        Kind::Event => {
            let w = (item.w * 0.42).max(270.0);
            // 작은 창에서 두 줄이면 선택지 글을 가린다.
            let h = if game.w < 2000.0 { SHORT } else { HEIGHT };
            Rect::new(item.right() - w - 14.0, item.bottom() - h * 0.72, w, h)
        }
        _ => return None,
    };
    // 가로로 긴 창에서는 자리가 창 밖으로 나간다. 그때는 카드 안쪽에 붙인다.
    let y = if r.y < 2.0 {
        item.y + 6.0
    } else if r.bottom() > game.h - 2.0 {
        (item.bottom().min(game.h) - HEIGHT - 6.0).max(2.0)
    } else {
        r.y
    };
    Some(Rect { y, ..r })
}

/// 표시를 다 담는 창의 자리와 배율.
pub struct Plan {
    /// 게임 창 안에서의 자리 (픽셀).
    pub area: Area,
    s: f32,
    bands: Vec<Option<Rect>>,
}

/// 무엇을 어디에 그릴지 정한다. 그릴 것이 없으면 `None`.
pub fn plan(tips: &Tips, game: (i32, i32)) -> Option<Plan> {
    let s = scale(game.0);
    let whole = Rect::new(0.0, 0.0, game.0 as f32 / s, game.1 as f32 / s);
    let bands: Vec<Option<Rect>> = tips
        .list
        .iter()
        .map(|t| band(tips.kind, rect(t.area, s), whole))
        .collect();
    let boxes = tips
        .list
        .iter()
        .zip(&bands)
        .map(|(t, b)| b.unwrap_or_else(|| rect(t.area, s)));
    let bounds = boxes.map(|r| r.inset(-14.0)).reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Rect::new(
            x,
            y,
            a.right().max(b.right()) - x,
            a.bottom().max(b.bottom()) - y,
        )
    })?;
    let (x, y) = (
        ((bounds.x * s) as i32).clamp(0, game.0 - 1),
        ((bounds.y * s) as i32).clamp(0, game.1 - 1),
    );
    let right = ((bounds.right() * s).ceil() as i32).clamp(x + 1, game.0);
    let bottom = ((bounds.bottom() * s).ceil() as i32).clamp(y + 1, game.1);
    Some(Plan {
        area: Area::new(x, y, right - x, bottom - y),
        s,
        bands,
    })
}

impl Plan {
    pub fn scale(&self) -> f32 {
        self.s
    }

    pub fn paint(&self, ui: &Ui, tips: &Tips) {
        let s = self.s;
        let (dx, dy) = (-(self.area.x as f32) / s, -(self.area.y as f32) / s);
        for (tip, band) in tips.list.iter().zip(&self.bands) {
            match band {
                Some(r) => strip(ui, r.moved(dx, dy), tip),
                None => corner(ui, rect(tip.area, s).moved(dx, dy), tip),
            }
        }
    }
}

/// 선택지 하나에 붙는 띠: 그림, 이름과 알약, 한 줄 이유, 등급.
fn strip(ui: &Ui, area: Rect, tip: &Tip) {
    let color = tip.look.color();
    if tip.look == Look::Extra {
        ui.pen.fill(area, 16.0, BACK);
        ui.pen.dashed(area.inset(0.5), 16.0, 1.0, color.fade(0.6));
    } else {
        let best = matches!(tip.look, Look::Pick { best: true, .. });
        ui.plate(area, if best { MINT } else { color });
        if best {
            ui.pen.stroke(area.inset(0.5), 16.0, 1.5, MINT.fade(0.55));
        }
    }
    let mut inner = Rect::new(area.x + 12.0, area.y, area.w - 24.0, area.h);
    let badge = inner.cut_right(34.0);
    let short = area.h < HEIGHT;
    let (d, icon_d) = if short { (24.0, 26.0) } else { (34.0, 38.0) };
    let middle = area.y + area.h / 2.0;
    ui.badge(
        Rect::new(badge.right() - d, middle - d / 2.0, d, d),
        tip.look.letter(),
        color,
    );
    inner.cut_right(10.0);
    if let Some(g) = tip.gift {
        let icon = inner.cut_left(icon_d);
        let icon = Rect::new(icon.x, middle - icon_d / 2.0, icon_d, icon_d);
        ui.gift(icon, g, false);
        inner.cut_left(if short { 7.0 } else { 11.0 });
    }
    if short {
        title(ui, Rect::new(inner.x, middle - 10.0, inner.w, 20.0), tip);
    } else {
        lines(ui, inner, tip);
    }
}

/// 이름 줄과 이유 줄.
pub fn lines(ui: &Ui, area: Rect, tip: &Tip) {
    let middle = area.y + area.h / 2.0;
    title(ui, Rect::new(area.x, middle - 19.0, area.w, 20.0), tip);
    let bottom = Rect::new(area.x, middle + 1.0, area.w, 17.0);
    ui.text(bottom, &tip.why, SMALL, DIM);
}

/// 이름과 알약.
fn title(ui: &Ui, top: Rect, tip: &Tip) {
    let faded = tip.look == Look::Plain;
    let room = if tip.look.pill().is_some() { 50.0 } else { 0.0 };
    let w = ui.pen.measure(&tip.name, NAME, 2000.0).0;
    let w = w.min(top.w - room);
    ui.text(
        Rect { w, ..top },
        &tip.name,
        NAME,
        if faded { DIM } else { TEXT },
    );
    if let Some((label, color)) = tip.look.pill() {
        ui.pill(top.x + w + 7.0, top.y + 10.5, label, color);
    }
}

/// 촘촘한 칸에 붙는 표시: 등급 색 테두리와 오른쪽 위 등급 칸.
fn corner(ui: &Ui, area: Rect, tip: &Tip) {
    let color = tip.look.color();
    if tip.look != Look::Doubt {
        ui.pen.stroke(area, 10.0, 4.0, INK.fade(0.5));
        ui.pen.stroke(area, 10.0, 2.0, color);
    }
    let d = 24.0;
    let r = Rect::new(area.right() - d + 6.0, area.y - 6.0, d, d);
    ui.pen.fill(r, 7.0, Color(BACK.0, 1.0));
    ui.badge(r, tip.look.letter(), color);
    if tip.look.pill().is_some_and(|(label, _)| label == "추천") {
        ui.pill(area.x - 5.0, area.y, "추천", MINT);
    }
}
