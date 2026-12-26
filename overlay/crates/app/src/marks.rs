//! 화면에서 읽은 것에 추천을 붙이고, 게임 위에 그릴 표시로 바꾼다.

use guide::advise::{Advice, Advisor, Hunt, Rank, Tier};
use guide::data::{Data, GiftId, PackId};
use guide::odds::{self, Case, Safety, Team};
use guide::shop::{Goal, Recipe, Reroll, SWAPS, swaps};
use guide::trial::Trial;
use platform::Area;
use platform::paint::{Align, Color, Rect};
use vision::layout::{self, Layout};
use vision::screen::{Item, KEYWORDS, Kind, Screen, What};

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
    /// 다음에 누를 단추.
    Press,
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
            Self::Press => MINT,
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
            Self::Press => "!",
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
    /// 고르라고 권하는 것. 유리 고리를 두른다.
    pub fn is_wanted(self) -> bool {
        matches!(self, Self::Pick { .. } | Self::Press)
    }
    /// 이것 때문에 이 화면에 온 것이다. 멀리서도 보이게 그린다.
    fn vital(self) -> bool {
        matches!(
            self,
            Self::Pick {
                tier: Tier::S | Tier::A,
                ..
            }
        )
    }
}

/// 띠를 어디에 붙일지.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// 화면마다 정해진 빈자리.
    Usual,
    /// 가리키는 단추의 바로 위나 아래.
    Above,
    Below,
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
    pub spot: Spot,
    /// 이벤트 선택지를 골라도 괜찮은지.
    pub safety: Option<Safety>,
    /// 받을 기프트를 이미 가졌다는 표시.
    pub have: Option<String>,
}

fn safety_color(s: Safety) -> Color {
    match s {
        Safety::Safe | Safety::Likely => MINT,
        Safety::Fight => GREY,
        Safety::Care | Safety::Loss => YELLOW,
        Safety::Danger => RED,
    }
}

/// 한 사람의 스킬을 어디까지 어떤 순서로 바꿀지.
#[derive(Clone, PartialEq, Debug)]
pub struct SkillPlan {
    pub name: &'static str,
    /// 못 읽었으면 `None`.
    pub now: Option<[u8; 3]>,
    /// 공략에 없으면 `None`.
    pub goal: Option<[u8; 3]>,
    /// 고를 카드([`SWAPS`]의 번호)와 횟수. 먼저 할 것부터.
    pub steps: Vec<(usize, u8)>,
    pub cost: u32,
}

impl SkillPlan {
    fn read(screen: &Screen, advisor: &Advisor) -> Option<Self> {
        let (sinner, now) = screen.skills?;
        let sinner = sinner?;
        let goal = advisor.skill_goal(sinner);
        let need = now.zip(goal).map_or([0; 3], |(n, g)| swaps(n, g));
        // 한 번에 3스킬로 가는 것부터.
        let order = [2, 1, 0].into_iter();
        Some(Self {
            name: guide::data::SINNERS[usize::from(sinner)],
            now,
            goal,
            steps: order
                .filter(|i| need[*i] > 0)
                .map(|i| (i, need[i]))
                .collect(),
            cost: price(need),
        })
    }

    fn total(&self) -> u8 {
        self.steps.iter().map(|s| s.1).sum()
    }

    /// 할 일 한 줄.
    fn todo(&self) -> String {
        let Some(goal) = self.goal else {
            return "공략에 스킬 구성 없음".into();
        };
        match self.now {
            None => "지금 개수 못 읽음".into(),
            Some(now) if now == goal => "완성. 교체 필요 없음".into(),
            Some(_) if self.steps.is_empty() => "목표보다 높음. 교체 필요 없음".into(),
            Some(_) => {
                let steps: Vec<String> = self
                    .steps
                    .iter()
                    .map(|(i, n)| format!("{}→{} {n}번", SWAPS[*i].from, SWAPS[*i].to))
                    .collect();
                steps.join(", ")
            }
        }
    }
}

/// 키워드로 새로고침해서 찾을 것.
#[derive(Clone, PartialEq, Debug)]
pub struct Seek {
    pub title: String,
    pub gifts: Vec<GiftId>,
}

/// 교체 횟수마다 드는 코스트의 합.
fn price(n: [u8; 3]) -> u32 {
    let each = SWAP_PRICES.iter().zip(n);
    each.map(|(p, n)| p * u32::from(n)).sum()
}

const SWAP_PRICES: [u32; 3] = [45, 75, 120];

/// 화면 하나에 대한 의견들. 추천이 좋은 것부터, 그다음 나머지.
#[derive(Clone, PartialEq, Debug)]
pub struct Tips {
    pub kind: Kind,
    pub list: Vec<Tip>,
    /// 지금 할 일 한 줄.
    pub say: Option<String>,
    /// 상점에 같이 띄울, 아직 없는 4단계 기프트. 바로 사는 것만이고, 합성하는 것은 합성창에서 보여 준다.
    pub goals: Vec<Goal>,
    /// 합성창에 같이 띄울 조합법.
    pub recipes: Vec<Recipe>,
    /// 만들면 안 되는데 재료가 거의 모인 것.
    pub banned: Vec<GiftId>,
    /// 지금 있는 테마팩.
    pub pack: Option<PackId>,
    /// 스킬 교체 화면에 같이 띄울 목표.
    pub skill: Option<SkillPlan>,
    /// 키워드 새로고침 화면에 같이 띄울, 찾을 기프트.
    pub seek: Option<Seek>,
    /// 추천이 돋보이게 어둡게 덮을 자리. 고르지 않을 키워드들이다.
    pub shade: Vec<Area>,
}

impl Tips {
    /// `left`는 남은 테마팩 새로고침(모르면 `None`), `shelf`는 상점에 진열돼 있던 안 산 기프트.
    pub fn read(screen: &Screen, advisor: &Advisor, left: Option<u8>, shelf: &[GiftId]) -> Self {
        let data = advisor.data;
        let team = advisor.team(&screen.sanity);
        let advice = advise(screen, advisor, &team);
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
        // 상점에서는 돈이 되는 만큼 다 산다.
        let every = screen.kind == Kind::Shop;
        let fusing = screen.kind == Kind::Fuse;
        let banded = matches!(screen.kind, Kind::Cards | Kind::Packs | Kind::Event);

        let floor = screen.floor.unwrap_or(advisor.progress.floor);
        let quarry = (screen.kind == Kind::Packs).then(|| advisor.quarry(floor));
        let plain = match quarry.flatten() {
            Some(q) if q.packs.is_empty() => "코스트 기프트 없음",
            Some(_) => "꼭 가야 할 팩 아님",
            None => "공략에 없음",
        };

        // 고난이 붙은 카드는 둘을 골라야 한다. 기프트와 고난을 합쳐 덜 불리한 것부터 늘어놓는다.
        let costs = trial_costs(screen, &advice);
        if let Some(costs) = &costs {
            order.sort_by(|a, b| costs[*a].total_cmp(&costs[*b]));
        }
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
                            // 합성 재료는 이 층 한정만 다른 색이다.
                            best: single && (n == 0 || every) || fusing && a.tier() != Tier::S,
                        },
                    };
                    (look, a.why.clone(), own.or(a.gifts.first().copied()))
                }
                None if !item.sure && (banded || screen.kind == Kind::Shop) => {
                    (Look::Doubt, "인식 불확실".to_owned(), None)
                }
                // 합성창에는 가진 것만 나온다.
                None if fusing => continue,
                None if own.is_some_and(|g| advisor.progress.owned.contains(&g)) => {
                    (Look::Plain, "이미 있음".to_owned(), own)
                }
                None if banded => (Look::Plain, plain.to_owned(), own),
                None if every => (Look::Plain, unwanted(advisor, own), None),
                None => continue,
            };
            let mut tip = Tip {
                area: item.area,
                look,
                name,
                why,
                gift,
                spot: Spot::Usual,
                safety: None,
                have: None,
            };
            if let Some(trial) = screen.trials.get(i) {
                let line = trial.as_ref().map(Trial::line);
                tip.why += &format!("\n{}", line.as_deref().unwrap_or("고난 못 읽음"));
            }
            if costs.is_some() && item.sure {
                tip.look = weighed(tip.look, n < TRIALS);
            }
            if let What::Choice { event, choice } = item.what
                && item.sure
            {
                outcome(&mut tip, advisor, &team, (event, choice));
            }
            list.push(tip);
        }
        let skill = SkillPlan::read(screen, advisor);
        let mut seek = None;
        let (press, say) = match screen.kind {
            Kind::Observe => observe(screen, advisor),
            Kind::PackObserve => (None, observe_pack(screen, advisor)),
            Kind::Packs => {
                let (tips, say) = hunt(screen, advisor, left);
                list.extend(tips);
                (None, say)
            }
            Kind::Shop => {
                let drawn = draw(screen, advisor, shelf);
                let gift = drawn.as_ref().and_then(|(t, _)| t.gift);
                let say = shopping(&list, advisor, gift);
                let (press, say) = match drawn {
                    Some((tip, first)) => {
                        // 이것부터 뽑는다. 나머지는 돈이 남으면 산다.
                        for t in &mut list {
                            if let Look::Pick { best, .. } = &mut t.look {
                                *best = false;
                            }
                        }
                        let say = say.map_or(first.clone(), |s| format!("{first} · {s}"));
                        (Some(tip), Some(say))
                    }
                    None => (None, say),
                };
                list.extend(screen.swaps.iter().map(|s| swap_offer(*s, advisor)));
                (press, say)
            }
            Kind::SkillSwap => {
                let (tips, say) = exchange(screen, skill.as_ref());
                list.extend(tips);
                (None, Some(say))
            }
            Kind::Cards if costs.is_some() => {
                let names: Vec<&str> = list.iter().take(TRIALS).map(|t| t.name.as_str()).collect();
                (
                    None,
                    Some(format!("둘 고르기. 합 덜 불리: {}", names.join(", "))),
                )
            }
            Kind::Keyword => {
                let (tips, found, say) = reroll(screen, advisor, shelf);
                list = tips;
                seek = found;
                (None, Some(say))
            }
            _ => (None, None),
        };
        list.extend(press);
        let wanted = |a: &Area| list.iter().any(|t| t.area == *a);
        let shade = if matches!(screen.kind, Kind::StartKeyword | Kind::Keyword) && !list.is_empty()
        {
            let areas = screen.items.iter().map(|i| i.area);
            areas.filter(|a| !wanted(a)).collect()
        } else {
            Vec::new()
        };
        Self {
            kind: screen.kind,
            list,
            say,
            goals: if every {
                let goals = advisor.goals().into_iter();
                goals.filter(|g| g.parts.is_empty()).collect()
            } else {
                Vec::new()
            },
            recipes: if fusing {
                advisor.recipes()
            } else {
                Vec::new()
            },
            banned: if fusing { advisor.banned() } else { Vec::new() },
            pack: advisor.here().filter(|_| fusing),
            skill,
            seek,
            shade,
        }
    }

    /// 합성창에서 그 재료를 몇 번째 조합에 넣는지와 그 색.
    fn number(&self, part: GiftId) -> Option<(usize, Color)> {
        let ready = self.recipes.iter().filter(|r| r.ready());
        let mut mine = ready.filter(|r| r.parts.iter().any(|p| p.0 == part));
        let r = mine.next()?;
        Some((r.number?, if r.local { TIER_S } else { MINT }))
    }

    pub fn best(&self) -> Option<&Tip> {
        self.list
            .first()
            .filter(|t| matches!(t.look, Look::Pick { .. } | Look::Extra))
    }
}

/// 고난이 붙은 카드에서 고르는 수. 안 고르면 고난만 둘이 무작위로 붙는다.
const TRIALS: usize = 2;

/// 카드마다 고난의 손해에서 기프트의 값을 뺀 것 (합 위력으로 친 값). 하나라도 못 읽었으면 `None`.
fn trial_costs(screen: &Screen, advice: &[Option<Advice>]) -> Option<Vec<f32>> {
    if screen.trials.len() != advice.len() || screen.trials.is_empty() {
        return None;
    }
    let cards = screen.trials.iter().zip(advice);
    cards
        .map(|(trial, a)| {
            let gain = match a {
                Some(a) if a.rank == Rank::Avoid => -3.0,
                Some(a) if a.rank == Rank::Extra => 0.1,
                Some(a) => match a.tier() {
                    Tier::S => 10.0,
                    Tier::A => 1.0,
                    Tier::B => 0.4,
                },
                None => 0.0,
            };
            Some(trial.as_ref()?.burden() - gain)
        })
        .collect()
}

/// 고난까지 따진 뒤의 모양. 고르라는 둘에만 고리를 두른다.
fn weighed(look: Look, chosen: bool) -> Look {
    match (look, chosen) {
        (Look::Pick { tier, .. }, true) => Look::Pick { tier, best: true },
        (Look::Pick { .. }, false) => Look::Extra,
        (_, true) => Look::Pick {
            tier: Tier::B,
            best: true,
        },
        (look, false) => look,
    }
}

/// 안 사도 되는 까닭.
fn unwanted(advisor: &Advisor, gift: Option<GiftId>) -> String {
    let Some(id) = gift else {
        return String::new();
    };
    if advisor.progress.owned.contains(&id) {
        return "이미 있음".into();
    }
    let keyword = &advisor.data.gift(id).keyword;
    if keyword == "범용" || advisor.guide.keywords.contains(keyword) {
        format!("{keyword}. 공략에 없음")
    } else {
        format!("{keyword}. 덱과 무관")
    }
}

/// 살 것을 빠짐없이 한 줄로.
fn shopping(list: &[Tip], advisor: &Advisor, drawn: Option<GiftId>) -> Option<String> {
    let buy: Vec<&str> = list
        .iter()
        .filter(|t| matches!(t.look, Look::Pick { .. }))
        .map(|t| t.name.as_str())
        .collect();
    let mut parts = Vec::new();
    if !buy.is_empty() {
        parts.push(format!("살 것 {}개: {}", buy.len(), buy.join(", ")));
    }
    let mut left = advisor.local_left();
    // 새로고침으로 뽑으라고 이미 말한 것.
    let free = |g: GiftId| !KEYWORDS.contains(&advisor.data.gift(g).keyword.as_str());
    left.retain(|g| drawn.is_none_or(|d| *g != d && (free(*g) || free(d))));
    if !left.is_empty() {
        parts.push(format!("이 층 한정 먼저: {}", advisor.names(&left)));
    }
    if parts.is_empty() && drawn.is_none() {
        parts.push("살 것 없음".into());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// 꼭 뽑아야 하는 이 층 한정 기프트가 진열돼 있지 않으면 누를 새로고침 단추와 그 말.
/// 키워드가 없는 기프트는 키워드 새로고침으로 나오지 않는다.
fn draw(screen: &Screen, advisor: &Advisor, shelf: &[GiftId]) -> Option<(Tip, String)> {
    let must = advisor.must_draw();
    let left = match must.is_empty() {
        true => advisor.local_left(),
        false => must,
    };
    // 공략이 콕 집은 것이 남았으면 그것부터.
    let key: Vec<GiftId> = left
        .iter()
        .filter(|g| advisor.is_key(**g))
        .copied()
        .collect();
    let left = if key.is_empty() { left } else { key };
    // 새로고침하면 진열된 것이 사라진다. 있는 것부터 산다.
    if left.iter().any(|g| shelf.contains(g)) {
        return None;
    }
    // 필수인데 키워드가 없는 것만 일반 새로고침이 먼저다.
    let keyed = |g: &GiftId| KEYWORDS.contains(&advisor.data.gift(*g).keyword.as_str());
    let free = left.iter().find(|g| !keyed(g)).copied();
    if !free.is_some_and(|g| advisor.is_key(g)) && left.iter().any(keyed) {
        return Some(draw_keyword(screen, advisor, shelf));
    }
    let first = free?;
    let gift = advisor.data.gift(first);
    let layout = Layout::new(screen.size.0, screen.size.1);
    let tip = Tip {
        area: layout.area(layout::SHOP_REFRESH),
        look: Look::Press,
        name: "일반 새로고침 권장".into(),
        why: format!("{} 뽑기. 키워드 없는 기프트", gift.name),
        gift: Some(first),
        spot: Spot::Above,
        safety: None,
        have: None,
    };
    Some((tip, format!("{} 먼저. 일반 새로고침 권장", gift.name)))
}

/// 필수는 아니어도 이 층에서만 나오는 노릴 기프트를 키워드 새로고침으로 뽑는다. 많은 키워드부터.
fn draw_keyword(screen: &Screen, advisor: &Advisor, shelf: &[GiftId]) -> (Tip, String) {
    let all = advisor.rerolls(shelf);
    let keyed = |r: &&Reroll| !r.local.is_empty() && KEYWORDS.contains(&r.keyword.as_str());
    let local: Vec<&Reroll> = all.iter().filter(keyed).collect();
    let lines: Vec<String> = local
        .iter()
        .map(|r| format!("{}: {}", r.keyword, advisor.names(&r.local)))
        .collect();
    let keys: Vec<&str> = local.iter().map(|r| r.keyword.as_str()).collect();
    let tip = Tip {
        area: Layout::new(screen.size.0, screen.size.1).area(layout::SHOP_KEYWORD),
        look: Look::Press,
        name: format!("{} 새로고침 권장", keys.join("·")),
        why: lines.join("\n"),
        gift: local.first().and_then(|r| r.local.first().copied()),
        spot: Spot::Above,
        safety: None,
        have: None,
    };
    let say = format!("이 층 한정은 키워드 새로고침 {}", keys.join(" 또는 "));
    (tip, say)
}

/// 상점 키워드 새로고침: 어느 키워드로 할지.
fn reroll(
    screen: &Screen,
    advisor: &Advisor,
    shelf: &[GiftId],
) -> (Vec<Tip>, Option<Seek>, String) {
    let all = advisor.rerolls(shelf);
    let spot = |r: &Reroll| {
        let at =
            |i: &&Item| matches!(i.what, What::Keyword(k) if KEYWORDS[usize::from(k)] == r.keyword);
        screen.items.iter().find(at)
    };
    let able: Vec<(&Reroll, &Item)> = all.iter().filter_map(|r| Some((r, spot(r)?))).collect();
    let mut tips = Vec::new();
    // 덱과 상관없는 키워드에 한두 개 있는 것까지 늘어놓지는 않는다.
    let useful = |r: &Reroll| {
        let named = [&r.local, &r.parts, &r.whole];
        named.iter().any(|v| !v.is_empty()) || advisor.guide.keywords.contains(&r.keyword)
    };
    let able: Vec<(&Reroll, &Item)> = match able.first() {
        Some(first) if !useful(first.0) => vec![*first],
        _ => able.into_iter().filter(|a| useful(a.0)).collect(),
    };
    for (n, (r, item)) in able.iter().enumerate() {
        let tier = match (n, r.local.is_empty(), r.fuse.is_empty()) {
            (0, ..) => Some(Tier::S),
            (_, false, _) => Some(Tier::A),
            (_, true, false) => Some(Tier::B),
            _ => None,
        };
        tips.push(Tip {
            area: item.area,
            look: tier.map_or(Look::Extra, |tier| Look::Pick { tier, best: n == 0 }),
            name: r.keyword.clone(),
            why: cause(r),
            gift: None,
            spot: Spot::Usual,
            safety: None,
            have: None,
        });
    }
    let first = able.first().map(|a| a.0);
    let seek = first.map(|r| Seek {
        title: format!("{} 새로고침으로 찾을 것", r.keyword),
        gifts: r.seek().to_vec(),
    });
    let mut say = match first {
        None => "키워드 새로고침 필요 없음".into(),
        Some(r) if !r.local.is_empty() => {
            format!("{}. 이 층 한정 {}", r.keyword, advisor.names(&r.local))
        }
        Some(r) if !r.fuse.is_empty() => {
            format!("{}. 못 만든 {}", r.keyword, advisor.names(&r.fuse))
        }
        Some(r) => format!("{}. 살 것 {}", r.keyword, advisor.names(r.seek())),
    };
    let free = |id: &&GiftId| !KEYWORDS.contains(&advisor.data.gift(**id).keyword.as_str());
    let must = advisor.must_draw();
    if let Some(id) = must
        .iter()
        .find(free)
        .filter(|_| !must.iter().any(|g| shelf.contains(g)))
    {
        let name = &advisor.data.gift(*id).name;
        say = format!("{name} 먼저. 키워드 없어서 일반 새로고침 권장 · {say}");
    }
    // 새로고침하면 진열된 것이 사라진다.
    let buy: Vec<GiftId> = shelf
        .iter()
        .zip(advisor.shop(shelf))
        .filter(|(_, a)| a.as_ref().is_some_and(|a| a.rank == Rank::Pick))
        .map(|(id, _)| *id)
        .collect();
    if !buy.is_empty() {
        say = format!("먼저 살 것 {} · {say}", advisor.names(&buy));
    }
    (tips, seek, say)
}

/// 그 키워드로 새로고침할 까닭 한 줄.
fn cause(r: &Reroll) -> String {
    if !r.local.is_empty() {
        format!("이 층 한정 {}개", r.local.len())
    } else if !r.fuse.is_empty() {
        format!("못 만든 4단계 {}개", r.fuse.len())
    } else if !r.whole.is_empty() {
        format!("살 4단계 {}개", r.whole.len())
    } else {
        format!("살 것 {}개", r.rest.len())
    }
}

fn counts(n: [u8; 3]) -> String {
    format!("{}-{}-{}", n[0], n[1], n[2])
}

/// 상점에 나온 스킬 교체가 필요한 사람 것인지.
fn swap_offer((sinner, area): (u8, Area), advisor: &Advisor) -> Tip {
    let name = guide::data::SINNERS[usize::from(sinner)];
    let known = advisor.progress.skills.iter().find(|s| s.0 == sinner);
    let (look, why) = match advisor.skill_goal(sinner) {
        None => (Look::Plain, "공략에 스킬 구성 없음".to_owned()),
        Some(goal) if known.is_some_and(|k| swaps(k.1, goal) == [0; 3]) => {
            (Look::Plain, format!("{} 완성", counts(goal)))
        }
        Some(goal) => {
            let look = Look::Pick {
                tier: Tier::A,
                best: true,
            };
            let now = known.map_or(String::new(), |k| format!("{} → ", counts(k.1)));
            (look, format!("스킬 {now}{}", counts(goal)))
        }
    };
    Tip {
        area,
        look,
        name: format!("{name} 스킬 교체"),
        why,
        gift: None,
        spot: Spot::Usual,
        safety: None,
        have: None,
    }
}

/// 스킬 교체 화면: 카드 셋 중 무엇을 고를지.
fn exchange(screen: &Screen, plan: Option<&SkillPlan>) -> (Vec<Tip>, String) {
    let Some(plan) = plan else {
        return (Vec::new(), "누구 스킬인지 확인 중".into());
    };
    let name = plan.name;
    let Some(goal) = plan.goal else {
        return (Vec::new(), format!("{name}: {}", plan.todo()));
    };
    let Some(now) = plan.now else {
        let say = format!("{name} 목표 {}. {}", counts(goal), plan.todo());
        return (Vec::new(), say);
    };
    let need = swaps(now, goal);
    let layout = Layout::new(screen.size.0, screen.size.1);
    let first = plan.steps.first().map(|s| s.0);
    let mut tips = Vec::new();
    for (i, swap) in SWAPS.into_iter().enumerate() {
        let after = (now[usize::from(swap.from) - 1] > 0).then(|| swap.after(now));
        // 돌아가도 드는 코스트가 같으면 손해가 아니다.
        let same = after.is_some_and(|after| {
            let left = swaps(after, goal);
            let mut end = after;
            for (s, n) in SWAPS.into_iter().zip(left) {
                (0..n).for_each(|_| end = s.after(end));
            }
            end == goal && price(left) + SWAP_PRICES[i] == price(need)
        });
        let after = after.map_or(String::new(), |a| {
            format!("{} → {}", counts(now), counts(a))
        });
        let (look, why) = if first == Some(i) {
            let look = Look::Pick {
                tier: Tier::S,
                best: true,
            };
            (look, format!("먼저 {}번. {after}", need[i]))
        } else if need[i] > 0 {
            let look = Look::Pick {
                tier: Tier::A,
                best: false,
            };
            (look, format!("그다음 {}번. {after}", need[i]))
        } else if same {
            (Look::Extra, format!("{after}. 코스트 모자랄 때 나눠서"))
        } else {
            (Look::Plain, format!("목표 {}에 필요 없음", counts(goal)))
        };
        tips.push(Tip {
            area: layout.area(layout::SWAP_CARDS[i]),
            look,
            name: format!("{}스킬 → {}스킬", swap.from, swap.to),
            why,
            gift: None,
            spot: Spot::Usual,
            safety: None,
            have: None,
        });
    }
    let say = format!("{name} 목표 {}. {}", counts(goal), plan.todo());
    tips.sort_by_key(|t| match t.look {
        Look::Pick { best: true, .. } => 0,
        Look::Pick { .. } => 1,
        Look::Extra => 2,
        _ => 3,
    });
    (tips, say)
}

/// 선택지 문장은 화면에 이미 있다. 대신 무엇을 받고, 어떤 판정이고, 골라도 괜찮은지를 적는다.
fn outcome(tip: &mut Tip, advisor: &Advisor, team: &Team, (event, choice): (u16, u16)) {
    let data = advisor.data;
    let choice = &data.events[usize::from(event)].choices[usize::from(choice)];
    let case = Case::read(data, team, choice);
    let mut lines = Vec::new();
    if let Some(mut line) = odds::line(data, team, choice, &case) {
        if advisor.progress.lineup.is_empty() {
            line += " (공략 편성 기준)";
        }
        lines.push(line);
    } else {
        lines.push("판정 없음".into());
    }
    // 공략에 없는 선택지는 등급 칸만 봐도 안다.
    if tip.look != Look::Plain {
        lines.push(std::mem::take(&mut tip.why));
    }
    tip.why = lines.join("\n");
    tip.gift = tip.gift.or(choice.gifts.first().copied());
    let owned = &advisor.progress.owned;
    let had = choice.gifts.iter().filter(|g| owned.contains(g)).count();
    tip.have = match (had, choice.gifts.len()) {
        (0, _) => None,
        (n, all) if n == all => Some("보유 중".into()),
        (n, all) => Some(format!("보유 {n}/{all}")),
    };
    tip.safety = Some(case.safety);
    tip.name = case.win;
}

/// 관측에서 다음에 누를 키워드 칸. 덱 키워드부터 보고 범용은 마지막이다.
fn observe(screen: &Screen, advisor: &Advisor) -> (Option<Tip>, Option<String>) {
    let data = advisor.data;
    let layout = Layout::new(screen.size.0, screen.size.1);
    let left = to_observe(screen, advisor);
    if left.is_empty() {
        let done = !advisor.observed().is_empty();
        let tip = done.then(|| Tip {
            area: layout.area(layout::OBSERVE_DONE),
            look: Look::Press,
            name: "관측 다 고름".into(),
            why: "선택 누르기".into(),
            gift: None,
            spot: Spot::Below,
            safety: None,
            have: None,
        });
        return (tip, done.then(|| "관측 다 고름. 선택 누르기".into()));
    }
    let tab_of = |g: GiftId| {
        let keyword = data.gift(g).keyword.as_str();
        let at = KEYWORDS.iter().position(|k| *k == keyword);
        at.unwrap_or(KEYWORDS.len())
    };
    let mut tabs: Vec<usize> = left.iter().map(|g| tab_of(*g)).collect();
    tabs.sort_by_key(|t| {
        let mine = |k: &String| KEYWORDS.get(*t) == Some(&k.as_str());
        let own = advisor.guide.keywords.iter().position(mine);
        (*t == KEYWORDS.len(), own.unwrap_or(99), *t)
    });
    tabs.dedup();
    let tab = tabs[0];
    let here: Vec<GiftId> = left
        .iter()
        .filter(|g| tab_of(**g) == tab)
        .copied()
        .collect();
    let label = KEYWORDS.get(tab).copied().unwrap_or("범용");

    // 지금 열린 칸은 보이는 기프트들의 키워드로 안다.
    let mut votes = [0u8; KEYWORDS.len() + 1];
    let shown: Vec<GiftId> = sure_gifts(screen).collect();
    shown.iter().for_each(|g| votes[tab_of(*g)] += 1);
    let open = (0..votes.len()).max_by_key(|t| votes[*t]) == Some(tab) && !shown.is_empty();
    let why = if !open {
        format!("{label} 칸 누르고 선택")
    } else if here.iter().all(|g| shown.contains(g)) {
        "아래 표시된 것 선택".into()
    } else {
        "아래로 내리면 있음".into()
    };
    let steps: Vec<String> = tabs
        .iter()
        .map(|t| {
            let of: Vec<GiftId> = left.iter().filter(|g| tab_of(**g) == *t).copied().collect();
            let label = KEYWORDS.get(*t).copied().unwrap_or("범용");
            format!("{label}에서 {}", advisor.names(&of))
        })
        .collect();
    let tip = Tip {
        area: layout.area(layout::observe_tab(tab)),
        look: Look::Press,
        name: advisor.names(&here),
        why,
        gift: here.first().copied(),
        spot: Spot::Above,
        safety: None,
        have: None,
    };
    (Some(tip), Some(steps.join(" → ")))
}

/// 관측할 것 중 아직 안 고른 것.
fn to_observe(screen: &Screen, advisor: &Advisor) -> Vec<GiftId> {
    let done = |g: &GiftId| screen.picked.contains(g) || advisor.progress.owned.contains(g);
    let all = advisor.observed().iter();
    all.filter(|g| !done(g)).copied().collect()
}

fn sure_gifts(screen: &Screen) -> impl Iterator<Item = GiftId> {
    screen.items.iter().filter_map(|i| match i.what {
        What::Gift(id) if i.sure => Some(id),
        _ => None,
    })
}

fn sure_packs(screen: &Screen) -> Vec<(PackId, &[GiftId])> {
    let packs = screen.items.iter().filter_map(|i| match &i.what {
        What::Pack { id, bonus } if i.sure => Some((*id, bonus.as_slice())),
        _ => None,
    });
    packs.collect()
}

/// 이 층까지는 필수 팩을 놓쳤을 때 다시 시작하는 것도 권한다.
const LAST_RESET: u8 = 5;

/// 테마팩 관측 창: 꼭 가야 할 팩이 보이는지.
fn observe_pack(screen: &Screen, advisor: &Advisor) -> Option<String> {
    let floor = screen.floor.unwrap_or(advisor.progress.floor);
    let quarry = advisor.quarry(floor).filter(|q| !q.packs.is_empty())?;
    let name = advisor.quarry_name(&quarry);
    let seen = |i: &Item| matches!(i.what, What::Pack { id, .. } if quarry.packs.contains(&id));
    Some(match screen.items.iter().any(seen) {
        true => format!("{name} 고르고 확인"),
        false => format!("{name} 안 보임. 내려서 찾기"),
    })
}

/// 꼭 떠야 하는 코스트 기프트나 팩이 떴는지, 안 떴으면 새로고침할지 다시 들어갈지.
fn hunt(screen: &Screen, advisor: &Advisor, left: Option<u8>) -> (Vec<Tip>, Option<String>) {
    let floor = screen.floor.unwrap_or(advisor.progress.floor);
    let packs = sure_packs(screen);
    let quarry = advisor.quarry(floor);
    let Some((state, quarry)) = advisor.hunt(floor, &packs, left).zip(quarry) else {
        return (Vec::new(), None);
    };
    let layout = Layout::new(screen.size.0, screen.size.1);
    let press = |name: &str, why: String| Tip {
        area: screen
            .refresh
            .map_or_else(|| layout.area(layout::REFRESH), |r| r.1),
        look: Look::Press,
        name: name.into(),
        why,
        gift: quarry.gifts.first().copied(),
        spot: Spot::Below,
        safety: None,
        have: None,
    };
    let needed = advisor.quarry_name(&quarry);
    let in_sight = |p: &PackId| packs.iter().any(|s| s.0 == *p);
    match state {
        Hunt::Found(g) if quarry.packs.is_empty() => {
            (Vec::new(), Some(format!("{} 떴음", advisor.names(&g))))
        }
        Hunt::Found(_) => {
            let names: Vec<&str> = quarry
                .packs
                .iter()
                .filter(|p| in_sight(p))
                .map(|p| advisor.data.pack(*p).name.as_str())
                .collect();
            (Vec::new(), Some(format!("{} 떴음", names.join("·"))))
        }
        _ if !all_read(screen) => {
            let say = format!("못 읽은 팩 있음. {needed} 없으면 새로고침 권장");
            (Vec::new(), Some(say))
        }
        Hunt::Refresh => {
            let count = left.map_or(String::new(), |n| format!(". {n}번 남음"));
            let tip = press("새로고침 권장", format!("{needed} 안 뜸{count}"));
            (vec![tip], Some(format!("{needed} 안 뜸. 새로고침 권장")))
        }
        Hunt::Reset => {
            let again = press("리세 권장", "새로고침 다 씀. 던전 나갔다 재입장".into());
            if quarry.packs.is_empty() {
                return (vec![again], Some("리세 권장. 던전 나갔다 재입장".into()));
            }
            // 팩은 별빛을 써서 바로 고를 수 있다. 많이 올라왔으면 다시 시작하는 것은 손해다.
            let observe = Tip {
                area: layout.area(layout::OBSERVE_PACK),
                name: "테마팩 관측 권장".into(),
                why: format!("{needed} 고르기. 별빛 씀"),
                ..again.clone()
            };
            let mut tips = vec![observe];
            let mut say = format!("{needed} 안 뜸. 관측으로 고르기");
            if floor <= LAST_RESET {
                tips.push(Tip {
                    name: "아니면 리세".into(),
                    ..again
                });
                say += "나 리세";
            }
            (tips, Some(say))
        }
    }
}

/// 나온 팩을 빠짐없이 읽었는지. 팩은 같은 간격으로 가운데에 모여 있으므로 빈칸이 있으면 안다.
fn all_read(screen: &Screen) -> bool {
    let mut at: Vec<i32> = screen
        .items
        .iter()
        .filter(|i| i.sure)
        .map(|i| i.area.x + i.area.width / 2)
        .collect();
    at.sort_unstable();
    let (Some(first), Some(last)) = (at.first(), at.last()) else {
        return false;
    };
    // 팩 사이는 너비의 약 6분의 1이다.
    let step = screen.size.0 as i32 * 420 / 2560;
    let centred = (first + last - screen.size.0 as i32).abs() < step / 2;
    centred && at.len() == screen.items.len() && at.windows(2).all(|p| p[1] - p[0] < step * 3 / 2)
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
fn advise(screen: &Screen, advisor: &Advisor, team: &Team) -> Vec<Option<Advice>> {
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
            for (i, a) in sure.iter().zip(advisor.packs(floor, &sure_packs(screen))) {
                out[*i] = a;
            }
        }
        Kind::PackObserve => {
            // 별빛이 드는 일이라 꼭 가야 할 팩만 말한다.
            let floor = screen.floor.unwrap_or(advisor.progress.floor);
            if advisor.quarry(floor).is_some_and(|q| !q.packs.is_empty()) {
                for (i, a) in sure.iter().zip(advisor.packs(floor, &sure_packs(screen))) {
                    out[*i] = a.filter(|a| a.rank == Rank::Pick).map(|a| Advice {
                        why: advisor.names(&a.gifts),
                        ..a
                    });
                }
            }
        }
        Kind::Shop => {
            for ((i, _), a) in gifts.iter().zip(advisor.shop(&ids)) {
                out[*i] = a;
            }
        }
        Kind::Cards => {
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
            let left = to_observe(screen, advisor);
            for (i, id) in &gifts {
                if left.contains(id) {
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
                for ((i, ..), a) in picks.iter().zip(advisor.choices(*event, &shown, team)) {
                    out[*i] = a;
                }
            }
        }
        Kind::Fuse => {
            // 재료가 다 모인 합성만. 이 층 한정이 먼저다.
            for r in advisor.recipes().into_iter().filter(Recipe::ready) {
                for (i, part) in &gifts {
                    if r.parts.iter().any(|p| p.0 == *part) {
                        out[*i] = Some(Advice {
                            rank: Rank::Pick,
                            score: if r.local { 1500 } else { 550 } - r.number.unwrap_or(0) as i32,
                            gifts: vec![r.gift],
                            why: format!("{} 만들 재료", advisor.data.gift(r.gift).name),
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
                    .or_else(|| advisor.treasure(*id))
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
/// 상점 이름판 아래의 한 줄.
const TAG: f32 = 25.0;
/// 이유가 길면 한 줄마다 이만큼 커진다.
const LINE: f32 = 16.0;
/// 단추를 가리키는 띠의 너비.
const POINTER: f32 = 316.0;

/// 배율 `s`로 나눈 좌표의 사각형.
fn rect(a: Area, s: f32) -> Rect {
    Rect::new(
        a.x as f32 / s,
        a.y as f32 / s,
        a.width as f32 / s,
        a.height as f32 / s,
    )
}

/// 띠 안에서 글이 쓸 수 있는 너비.
fn text_width(band: f32, gift: bool) -> f32 {
    band - 24.0 - 34.0 - 10.0 - if gift { 38.0 + 11.0 } else { 0.0 }
}

/// `SMALL` 글이 몇 줄이 될지 어림한다. 넘치면 어차피 줄임표로 끝난다.
fn rows(text: &str, width: f32) -> usize {
    let rows = text.lines().map(|line| {
        let long: f32 = line
            .chars()
            .map(|c| match c {
                ' ' | '.' | ',' | '·' | '(' | ')' => 4.0,
                c if c.is_ascii() => 6.8,
                _ => 11.2,
            })
            .sum();
        // 낱말 단위로 줄이 바뀌어 줄 끝이 조금씩 빈다.
        ((long / (width * 0.94)).ceil() as usize).max(1)
    });
    rows.sum::<usize>().clamp(1, 3)
}

/// 띠를 놓을 자리. 화면마다 비어 있는 곳이 정해져 있다. 칸이 촘촘한 화면이면 `None`.
/// `tall`은 이유를 다 적을 때의 높이다.
fn band(kind: Kind, spot: Spot, item: Rect, game: Rect, tall: f32) -> Option<Rect> {
    let pointer = HEIGHT.max(tall);
    let beside = |y: f32| {
        let x = (item.x + item.w / 2.0 - POINTER / 2.0).clamp(6.0, game.w - POINTER - 6.0);
        Some(Rect::new(x, y, POINTER, pointer))
    };
    match spot {
        Spot::Above => return beside((item.y - pointer - 12.0).max(2.0)),
        Spot::Below => return beside(item.bottom() + 12.0),
        Spot::Usual => {}
    }
    let r = match kind {
        // 그 사이로 유리 고리가 지나간다.
        // 가로로 긴 창에서는 카드 위가 좁다. 카드에 바짝 붙여서라도 기프트 이름을 안 가리게 한다.
        Kind::Cards => {
            let roomy = item.y - tall - 26.0;
            let y = if roomy < 2.0 {
                (item.y - tall - 2.0).min(2.0)
            } else {
                roomy
            };
            Rect::new(item.x, y, item.w, tall)
        }
        // 바로 밑의 클리어 보너스 줄 아래.
        Kind::Packs => Rect::new(item.x, item.y + item.h * 1.235, item.w, tall),
        // 선택지 글 바로 아래부터 다음 선택지의 글 위까지.
        Kind::Event => {
            let h = tall.min(item.h * 0.5);
            Rect::new(item.x + 10.0, item.y + item.h * 0.765, item.w - 20.0, h)
        }
        // 이름판 아래와 다음 줄 사이.
        Kind::Shop => {
            let w = item.w * 1.64;
            let x = item.x + (item.w - w) / 2.0;
            // 21:9에서는 아랫줄 이름판 밑까지 수감자와 「나가기」가 올라온다. 그림 칸과 가격 사이로 옮긴다.
            let y = if game.h < game.w * 0.45 {
                item.bottom() - TAG * 0.3
            } else {
                item.y + item.h * 1.8
            };
            return Some(Rect::new(x, y, w, TAG));
        }
        // 칸 아래 테두리 위. 줄 사이가 좁다.
        Kind::Keyword => {
            let w = item.w * 1.3;
            let x = item.x + (item.w - w) / 2.0;
            return Some(Rect::new(x, item.bottom() - TAG * 0.6, w, TAG));
        }
        // 두 스킬 사이의 화살표 자리.
        Kind::SkillSwap => {
            let y = item.y + item.h * 0.51 - HEIGHT / 2.0;
            return Some(Rect::new(item.x + 14.0, y, item.w - 28.0, HEIGHT));
        }
        _ => return None,
    };
    // 가로로 긴 창에서는 자리가 창 밖으로 나간다. 그때는 카드 안쪽에 붙인다.
    let y = if r.y < 2.0 {
        item.y + 6.0
    } else if r.bottom() > game.h - 2.0 {
        (item.bottom().min(game.h) - r.h - 6.0).max(2.0)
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
    /// 없는 4단계 목록.
    board: Option<Rect>,
    /// 스킬 교체 목표나 새로고침해서 찾을 것.
    goal: Option<Rect>,
    /// 합성창의 조합법이 쓸 수 있는 자리.
    recipes: Option<Rect>,
}

/// 무엇을 어디에 그릴지 정한다. 그릴 것이 없으면 `None`.
pub fn plan(tips: &Tips, game: (i32, i32)) -> Option<Plan> {
    let s = scale(game.0);
    let whole = Rect::new(0.0, 0.0, game.0 as f32 / s, game.1 as f32 / s);
    // 한 화면의 띠는 높이를 맞춘다.
    let tall = |usual: bool| {
        let tips = tips
            .list
            .iter()
            .filter(|t| (t.spot == Spot::Usual) == usual);
        let rows = tips.map(|t| {
            let w = if usual { rect(t.area, s).w } else { POINTER };
            rows(&t.why, text_width(w, t.gift.is_some()))
        });
        HEIGHT + LINE * (rows.max().unwrap_or(1) - 1) as f32
    };
    let tall = [tall(false), tall(true)];
    let bands: Vec<Option<Rect>> = tips
        .list
        .iter()
        .map(|t| {
            let tall = tall[usize::from(t.spot == Spot::Usual)];
            band(tips.kind, t.spot, rect(t.area, s), whole, tall)
        })
        .collect();
    // 테두리를 두르는 것은 그 자리까지, 띠만 있는 것은 띠만.
    let boxes = tips.list.iter().zip(&bands).flat_map(|(t, b)| {
        let ring = b.is_none() || framed(tips.kind, t);
        let glass = t.look.is_wanted().then(|| {
            let r = around(tips.kind, t, s);
            r.inset(-reach(shape(r).0))
        });
        [ring.then(|| rect(t.area, s)), *b, glass]
    });
    let board = (!tips.goals.is_empty()).then(|| {
        let whole = Layout::new(game.0 as u32, game.1 as u32).area(layout::SHOP_PICTURE);
        let r = rect(whole, s);
        let h = BOARD_HEAD + board_rows(&tips.goals, r.h) as f32 * BOARD_CELL + 6.0;
        Rect { h, ..r }
    });
    let recipes = (!tips.recipes.is_empty() || !tips.banned.is_empty()).then(|| {
        let layout = Layout::new(game.0 as u32, game.1 as u32);
        let r = rect(layout.area(layout::FUSE_SPARE), s);
        // 가로로 긴 창에서는 위쪽 단추가 화면 높이를 따라간다.
        let top = if layout.top < 0.0 { 0.185 } else { 0.118 };
        let y = r.y.max(whole.h * top);
        let h = r.bottom().min(whole.h - 8.0) - y;
        let x = r.x.max(6.0);
        Rect::new(x, y, (r.right() - x).max(RECIPE_WIDTH), h)
    });
    let spare = |area| rect(Layout::new(game.0 as u32, game.1 as u32).area(area), s);
    let goal = tips.skill.as_ref().map(|_| spare(layout::SWAP_SPARE));
    let goal = goal.or(tips.seek.as_ref().map(|_| spare(layout::REFRESH_SPARE)));
    let bounds = boxes
        .chain([board, goal, recipes])
        .flatten()
        .map(|r| r.inset(-14.0))
        .chain(tips.shade.iter().map(|a| rect(*a, s)))
        .reduce(|a, b| {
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
        board,
        goal,
        recipes,
    })
}

/// 유리 고리가 지나는 자리 (점). 글씨를 안 가리게 비켜 간다.
fn around(kind: Kind, tip: &Tip, s: f32) -> Rect {
    let r = rect(tip.area, s);
    let up = match kind {
        _ if tip.look == Look::Press => return r.inset(-3.0),
        // 카드 위쪽 가장자리에 걸친 "획득 E.G.O 기프트".
        Kind::Cards => r.h * 0.02,
        // 카드 위쪽 가장자리에 걸친 제목.
        Kind::SkillSwap => r.h * 0.075,
        _ => 0.0,
    };
    // 스킬 교체 카드는 오른쪽 끝까지 값이 적혀 있다.
    let out = if kind == Kind::SkillSwap {
        r.w * 0.012
    } else {
        0.0
    };
    Rect::new(r.x - out, r.y - up, r.w + out * 2.0, r.h + up)
}

/// 고리의 관 반지름과 모서리 반지름. 작은 칸일수록 얇다.
fn shape(r: Rect) -> (f32, f32) {
    let small = r.w.min(r.h);
    (
        (small * 0.044).clamp(3.0, 11.0),
        (small * 0.07).clamp(8.0, 18.0),
    )
}

/// 고리 한가운데에서 번지는 빛의 끝까지.
fn reach(tube: f32) -> f32 {
    tube * 2.6 + 3.0
}

/// 유리 고리의 창 자리와, 그 안에서 고리가 지나는 네모, 모서리 반지름, 관의 반지름 (픽셀).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hoop {
    pub area: Area,
    pub ring: Rect,
    pub radius: f32,
    pub tube: f32,
}

/// 추천마다 두를 고리.
pub fn hoops(tips: &Tips, game: (i32, i32)) -> Vec<Hoop> {
    let s = scale(game.0);
    let wanted = tips.list.iter().filter(|t| t.look.is_wanted());
    let hoops = wanted.map(|t| {
        let r = around(tips.kind, t, s);
        let (tube, curve) = shape(r);
        // 유리에 비칠 둘레까지 넉넉히.
        let room = tube * s * 2.0 + 2.0;
        let (x, y) = ((r.x * s - room).floor(), (r.y * s - room).floor());
        let size = |v: f32| (v * s + 2.0 * room).ceil() as i32 + 1;
        Hoop {
            area: Area::new(x as i32, y as i32, size(r.w), size(r.h)),
            ring: Rect::new(r.x * s - x, r.y * s - y, r.w * s, r.h * s),
            radius: curve * s,
            tube: tube * s,
        }
    });
    hoops.collect()
}

impl Plan {
    pub fn scale(&self) -> f32 {
        self.s
    }

    pub fn paint(&self, ui: &Ui, tips: &Tips, data: &Data) {
        let s = self.s;
        let (dx, dy) = (-(self.area.x as f32) / s, -(self.area.y as f32) / s);
        let sought = tips.list.iter().any(|t| t.look.vital());
        for a in &tips.shade {
            let r = rect(*a, s).moved(dx, dy);
            ui.pen.fill(r, 14.0, Color(0, 0.6));
        }
        for (tip, band) in tips.list.iter().zip(&self.bands) {
            let area = rect(tip.area, s).moved(dx, dy);
            if tips.kind == Kind::Packs && tip.spot == Spot::Usual {
                pack(ui, area, tip, sought);
            }
            if tip.look.is_wanted() {
                halo(ui, around(tips.kind, tip, s).moved(dx, dy), tip.look);
            }
            if matches!(tips.kind, Kind::Shop | Kind::Keyword) && tip.look != Look::Press {
                if tips.kind == Kind::Keyword {
                    label(ui, area, tip);
                } else if tip.look != Look::Plain {
                    corner(ui, area, tip);
                }
                if let Some(r) = band {
                    tag(ui, r.moved(dx, dy), tip);
                }
                continue;
            }
            if tips.kind == Kind::StartKeyword && tip.look.is_wanted() {
                banner(ui, area);
                continue;
            }
            if let Some((number, color)) = tip.gift.and_then(|g| tips.number(g)) {
                let d = 32.0;
                let r = Rect::new(area.right() - d + 9.0, area.y - 10.0, d, d);
                number_badge(ui, r, number, color);
                continue;
            }
            match band {
                Some(r) => strip(ui, r.moved(dx, dy), tip),
                None => corner(ui, area, tip),
            }
        }
        if let Some(r) = self.recipes {
            recipes(ui, r.moved(dx, dy), tips, data);
        }
        if let Some(r) = self.board {
            board(ui, r.moved(dx, dy), tips);
        }
        if let (Some(r), Some(plan)) = (self.goal, &tips.skill) {
            skill_goal(ui, r.moved(dx, dy), plan);
        }
        if let (Some(r), Some(seek)) = (self.goal, &tips.seek) {
            sought_gifts(ui, r.moved(dx, dy), seek);
        }
    }
}

/// 자리에 테두리도 두르는지.
fn framed(kind: Kind, tip: &Tip) -> bool {
    tip.look == Look::Press || matches!(kind, Kind::Packs | Kind::Shop | Kind::Keyword)
}

/// 번지는 빛이 있는 굵은 테두리.
fn ring(ui: &Ui, area: Rect, radius: f32, color: Color) {
    for (out, width, by) in [(6.0, 8.0, 0.12), (3.0, 5.0, 0.28)] {
        ui.pen
            .stroke(area.inset(-out), radius + out, width, color.fade(by));
    }
    ui.pen.stroke(area.inset(1.0), radius, 4.0, color);
}

/// 유리 고리 바깥으로 번지는 빛. 고리는 다른 창([`hoops`])에서 움직인다.
fn halo(ui: &Ui, area: Rect, look: Look) {
    let color = match look {
        Look::Pick { best: false, .. } => look.color(),
        _ => MINT,
    };
    let (tube, curve) = shape(area);
    let steps = (tube as usize).max(4);
    let step = (reach(tube) - tube) / steps as f32;
    for i in 0..steps {
        let out = tube + (i as f32 + 0.5) * step;
        let by = (1.0 - i as f32 / steps as f32).powi(2) * 0.55;
        // 겹치는 곳에 줄이 생기지 않게 조금 넓게 긋는다.
        ui.pen
            .stroke(area.inset(-out), curve + out, step + 0.4, color.fade(by));
    }
}

/// 시작 키워드 칸 위에 걸치는 이름표.
fn banner(ui: &Ui, area: Rect) {
    let w = ui.pen.measure("추천", TITLE, 200.0).0 + 34.0;
    let tag = Rect::new(area.x + (area.w - w) / 2.0, area.y - 25.0, w, 34.0);
    ui.pen.fill(tag, 17.0, MINT);
    ui.pen.text(tag, "추천", TITLE, Align::Centre, INK);
}

/// 테마팩 그림 위의 표시. 가야 할 팩은 빛나는 테두리와 이름표, 나머지는 어둡게.
fn pack(ui: &Ui, area: Rect, tip: &Tip, sought: bool) {
    let label = match tip.look {
        Look::Pick { tier: Tier::S, .. } => "꼭 가야 할 팩",
        Look::Pick { tier: Tier::A, .. } => "가야 할 팩",
        Look::Avoid => "피할 팩",
        _ => {
            if sought {
                ui.pen.fill(area, 12.0, INK.fade(0.55));
            }
            return;
        }
    };
    let best = matches!(tip.look, Look::Pick { best: true, .. });
    let color = if best { MINT } else { tip.look.color() };
    if tip.look == Look::Avoid {
        ui.pen.fill(area, 12.0, INK.fade(0.55));
    }
    if tip.look == Look::Avoid {
        ring(ui, area, 12.0, color);
    }
    let w = ui.pen.measure(label, TITLE, 400.0).0 + 32.0;
    let tag = Rect::new(area.x + (area.w - w) / 2.0, area.y + area.h * 0.30, w, 38.0);
    ui.pen.fill(tag, 19.0, color);
    ui.pen.text(tag, label, TITLE, Align::Centre, INK);
}

/// 선택지 하나에 붙는 띠: 그림, 이름과 알약, 한 줄 이유, 등급.
fn strip(ui: &Ui, area: Rect, tip: &Tip) {
    let color = tip.look.color();
    if tip.look == Look::Extra {
        ui.pen.fill(area, 16.0, BACK);
        ui.pen.dashed(area.inset(0.5), 16.0, 1.0, color.fade(0.6));
    } else {
        let best = matches!(tip.look, Look::Pick { best: true, .. } | Look::Press);
        ui.plate(area, if best { MINT } else { color });
        if best {
            ui.pen.stroke(area.inset(0.5), 16.0, 1.5, MINT.fade(0.55));
        }
    }
    let mut inner = Rect::new(area.x + 12.0, area.y, area.w - 24.0, area.h);
    let badge = inner.cut_right(34.0);
    let (d, icon_d) = (34.0, 38.0);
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
        inner.cut_left(11.0);
    }
    lines(ui, inner, tip);
}

/// 이름 줄과 그 아래 이유. 이유는 자리만큼 여러 줄이 된다.
pub fn lines(ui: &Ui, area: Rect, tip: &Tip) {
    let room = (area.h - 20.0 - 2.0 * 9.0).max(17.0);
    let need = ui.pen.measure(&tip.why, SMALL, area.w).1.min(room);
    let top = area.y + (area.h - 21.0 - need) / 2.0;
    title(ui, Rect::new(area.x, top, area.w, 20.0), tip);
    let under = Rect::new(area.x, top + 21.0, area.w, need + 1.0);
    ui.text(under, &tip.why, SMALL, DIM);
}

/// 이름과 알약.
fn title(ui: &Ui, top: Rect, tip: &Tip) {
    let faded = tip.look == Look::Plain && tip.safety.is_none();
    let mut room = if tip.look.pill().is_some() { 50.0 } else { 0.0 };
    room += if tip.safety.is_some() { 64.0 } else { 0.0 };
    room += if tip.have.is_some() { 62.0 } else { 0.0 };
    let w = ui.pen.measure(&tip.name, NAME, 2000.0).0;
    let w = w.min(top.w - room);
    ui.text(
        Rect { w, ..top },
        &tip.name,
        NAME,
        if faded { DIM } else { TEXT },
    );
    let mut x = top.x + w + 7.0;
    if let Some((label, color)) = tip.look.pill() {
        x += ui.pill(x, top.y + 10.5, label, color) + 5.0;
    }
    if let Some(s) = tip.safety {
        x += ui.chip(x, top.y + 0.5, s.name(), safety_color(s)) + 5.0;
    }
    if let Some(have) = &tip.have {
        ui.chip(x, top.y + 0.5, have, TIER_A);
    }
}

/// 상점 이름판 아래의 까닭 한 줄.
fn tag(ui: &Ui, area: Rect, tip: &Tip) {
    let color = tip.look.color();
    if tip.look == Look::Plain {
        let w = (ui.pen.measure(&tip.why, TINY, 2000.0).0 + 18.0).min(area.w);
        let r = Rect::new(area.x + (area.w - w) / 2.0, area.y + 2.0, w, 20.0);
        ui.pen.fill(r, 10.0, BACK);
        ui.pen
            .text(r.inset(1.0), &tip.why, TINY, Align::Centre, DIM);
        return;
    }
    ui.pen.fill(area, 8.0, BACK);
    ui.pen.stroke(area.inset(0.5), 8.0, 1.0, color.fade(0.55));
    let icon = tip.gift.filter(|_| tip.why.contains("재료"));
    let (w, tall) = ui.pen.measure(&tip.why, SMALL, 2000.0);
    let lead = if icon.is_some() { 24.0 } else { 0.0 };
    let w = (w + 1.0).min(area.w - 16.0 - lead);
    let x = area.x + (area.w - w - lead) / 2.0;
    if let Some(g) = icon {
        ui.gift(Rect::new(x, area.y + 3.0, 19.0, 19.0), g, false);
    }
    let y = area.y + (area.h - tall) / 2.0;
    ui.text(Rect::new(x + lead, y, w, tall + 1.0), &tip.why, SMALL, TEXT);
}

const BOARD_HEAD: f32 = 30.0;
/// 셋씩 늘어놓는다.
const BOARD_CELL: f32 = 34.0;

/// 몇 줄을 보여 줄지.
fn board_rows(goals: &[Goal], height: f32) -> usize {
    let room = ((height - BOARD_HEAD - 6.0) / BOARD_CELL) as usize;
    goals.len().div_ceil(3).min(room)
}

/// 아직 없는데 바로 살 수 있는 4단계의 이름과 속성.
fn board(ui: &Ui, area: Rect, tips: &Tips) {
    ui.plate(area, GREY);
    let mut left = Rect::new(area.x + 12.0, area.y, area.w - 24.0, area.h);
    let head = left.cut_top(BOARD_HEAD);
    let rows = board_rows(&tips.goals, area.h + 1.0);
    let mut text = format!("바로 살 수 있는 4단계 {}개", tips.goals.len());
    let hidden = tips.goals.len().saturating_sub(rows * 3);
    if hidden > 0 {
        text += &format!(". {hidden}개는 못 보여 줌");
    }
    let at = Rect::new(head.x, head.y + 7.0, head.w, 18.0);
    ui.text(at, &text, SMALL, DIM);
    for three in tips.goals.chunks(3).take(rows) {
        let mut row = left.cut_top(BOARD_CELL);
        let w = row.w / 3.0;
        for goal in three {
            let mut cell = row.cut_left(w);
            let icon = cell.cut_left(28.0);
            ui.gift(
                Rect::new(icon.x, cell.y + 1.0, 28.0, 28.0),
                goal.gift,
                false,
            );
            cell.cut_left(8.0);
            cell.cut_right(4.0);
            let name = Rect::new(cell.x, cell.y - 1.0, cell.w, 17.0);
            ui.text(name, &goal.name, SMALL, TEXT);
            let ink = if goal.local { YELLOW } else { DIM };
            let note = Rect::new(cell.x, cell.y + 15.0, cell.w, 15.0);
            ui.text(note, &goal.note, TINY, ink);
        }
    }
}

/// 키워드 새로고침으로 찾을 기프트들의 아이콘.
fn sought_gifts(ui: &Ui, area: Rect, seek: &Seek) {
    ui.plate(area, MINT);
    let mut left = Rect::new(area.x + 12.0, area.y + 8.0, area.w - 24.0, area.h - 14.0);
    let d = 32.0;
    // 창이 작으면 아이콘만 둔다.
    if left.h > d + 20.0 {
        ui.text(left.cut_top(24.0), &seek.title, STRONG, TEXT);
    }
    let y = left.y + (left.h - d) / 2.0;
    let fit = ((left.w + 6.0) / (d + 6.0)) as usize;
    let more = seek.gifts.len() > fit;
    let shown = seek.gifts.len().min(if more { fit - 1 } else { fit });
    for (i, g) in seek.gifts.iter().take(shown).enumerate() {
        let x = left.x + i as f32 * (d + 6.0);
        ui.gift(Rect::new(x, y, d, d), *g, false);
    }
    if more {
        let x = left.x + shown as f32 * (d + 6.0);
        let text = format!("+{}", seek.gifts.len() - shown);
        let at = Rect::new(x, y, d, d);
        ui.pen.text(at, &text, STRONG, Align::Centre, DIM);
    }
}

/// 스킬 교체 목표: 스킬마다 지금 몇 개고 몇 개까지 만들지, 어느 카드를 몇 번 고를지.
fn skill_goal(ui: &Ui, area: Rect, plan: &SkillPlan) {
    ui.plate(area, MINT);
    let mut left = Rect::new(area.x + 12.0, area.y + 6.0, area.w - 24.0, area.h - 12.0);
    let title = match plan.goal {
        Some(goal) => format!("{} 목표 {}", plan.name, counts(goal)),
        None => plan.name.to_owned(),
    };
    // 창이 작으면 제목 줄을 뺀다. 같은 내용이 위쪽 안내 띠에도 있다.
    if left.h > 62.0 {
        let mut head = left.cut_top(24.0);
        if !plan.steps.is_empty() {
            let cost = head.cut_right(112.0);
            let text = format!("{}번 · {}코스트", plan.total(), plan.cost);
            ui.pen.text(cost, &text, SMALL, Align::Right, DIM);
        }
        ui.text(head, &title, HEAD, TEXT);
    }
    let mut cells = left.cut_top(left.h - 20.0);
    let mut todo = left;
    if !plan.steps.is_empty() {
        let label = todo.cut_left(56.0);
        ui.text(label, "고를 순서", SMALL, DIM);
    }
    let ink = if plan.steps.is_empty() { DIM } else { MINT };
    ui.text(todo, &plan.todo(), STRONG, ink);
    let Some(goal) = plan.goal else { return };
    let w = cells.w / 3.0;
    for (i, goal) in goal.into_iter().enumerate() {
        let mut cell = cells.cut_left(w);
        let label = cell.cut_left(34.0);
        ui.text(label, &format!("{}스킬", i + 1), SMALL, DIM);
        let (text, ink) = match plan.now.map(|n| n[i]) {
            Some(now) if now != goal => (format!("{now} → {goal}"), TEXT),
            _ => (goal.to_string(), DIM),
        };
        ui.text(cell, &text, HEAD, ink);
    }
}

/// 조합법 판의 최소 너비.
const RECIPE_WIDTH: f32 = 262.0;
const RECIPE_ICON: f32 = 42.0;

/// 번호 칸. 조합법과 보유 목록에 같은 번호가 붙는다.
fn number_badge(ui: &Ui, area: Rect, number: usize, color: Color) {
    ui.pen
        .fill(area.inset(-2.0), area.h * 0.3 + 2.0, Color(BACK.0, 1.0));
    ui.pen.fill(area, area.h * 0.3, color);
    let font = if area.h > 28.0 { TITLE } else { HEAD };
    ui.pen
        .text(area, &number.to_string(), font, Align::Centre, INK);
}

/// 조합법 하나의 크기와 글.
struct Card<'a> {
    recipe: &'a Recipe,
    title: &'a str,
    names: String,
    note: String,
    /// 제목, 재료 이름, 안내의 높이.
    rows: [f32; 3],
}

impl<'a> Card<'a> {
    fn new(ui: &Ui, recipe: &'a Recipe, data: &'a Data, width: f32) -> Self {
        let name = |id: GiftId| data.gift(id).name.as_str();
        let title = name(recipe.gift);
        let parts: Vec<&str> = recipe.parts.iter().map(|p| name(p.0)).collect();
        // 이름 가운데에서는 줄을 안 바꾼다.
        let names = parts.join(" + ").replace(' ', "\u{a0}");
        let names = names.replace("+\u{a0}", "+ ");
        let mut notes = Vec::new();
        if let Some(whole) = recipe.whole {
            notes.push(format!("{} 재료", name(whole)));
        }
        let lost: Vec<&str> = recipe
            .parts
            .iter()
            .filter(|p| !p.1)
            .map(|p| name(p.0))
            .collect();
        if !lost.is_empty() {
            notes.push(format!("없음: {}", lost.join(", ")));
        }
        if !recipe.how.is_empty() {
            notes.push(recipe.how.clone());
        }
        let note = notes.join("\n");
        let w = width - 20.0;
        let tall = |text: &str, font, w| match text {
            "" => 0.0,
            _ => ui.pen.measure(text, font, w).1.ceil() + 1.0,
        };
        Self {
            rows: [
                tall(title, HEAD, w - 30.0).max(22.0),
                tall(&names, SMALL, w),
                tall(&note, SMALL, w),
            ],
            recipe,
            title,
            names,
            note,
        }
    }

    fn height(&self) -> f32 {
        16.0 + self.rows.iter().sum::<f32>() + RECIPE_ICON + 6.0
    }

    fn paint(&self, ui: &Ui, area: Rect) {
        let r = self.recipe;
        let color = match (r.ready(), r.local) {
            (false, _) => YELLOW,
            (_, true) => TIER_S,
            _ => MINT,
        };
        ui.pen.fill(area, 11.0, color.fade(0.09));
        ui.pen.stroke(area.inset(0.5), 11.0, 1.2, color.fade(0.55));
        let mut left = Rect::new(area.x + 10.0, area.y + 7.0, area.w - 20.0, area.h - 12.0);
        let mut head = left.cut_top(self.rows[0]);
        let mark = head.cut_right(30.0);
        let mark = Rect::new(mark.right() - 24.0, mark.y - 1.0, 24.0, 24.0);
        match r.number {
            Some(n) => number_badge(ui, mark, n, color),
            None => {
                let have = r.parts.len() - r.missing();
                let text = format!("{have}/{}", r.parts.len());
                ui.pen
                    .text(mark.inset(-6.0), &text, STRONG, Align::Right, color);
            }
        }
        ui.para(&mut head, self.title, HEAD, color);

        // 재료 + 재료 ▶ 완성.
        let icons = left.cut_top(RECIPE_ICON + 6.0);
        let d = RECIPE_ICON;
        let sign = 15.0;
        let mut x = icons.x;
        for (i, (part, have)) in r.parts.iter().enumerate() {
            if i > 0 {
                let at = Rect::new(x, icons.y + 2.0, sign, d);
                ui.pen.text(at, "+", HEAD, Align::Centre, DIM);
                x += sign;
            }
            let at = Rect::new(x, icons.y + 2.0, d, d);
            ui.gift(at, *part, false);
            if *have {
                ui.pen.stroke(at, d * 0.2, 1.0, WHITE.fade(0.25));
            } else {
                ui.pen.dashed(at, d * 0.2, 1.5, YELLOW);
            }
            x += d;
        }
        let at = Rect::new(x, icons.y + 2.0, sign + 7.0, d);
        ui.pen.text(at, "▶", SMALL, Align::Centre, color);
        let at = Rect::new(x + sign + 7.0, icons.y, d + 4.0, d + 4.0);
        ui.gift(at, r.gift, false);
        ui.pen.stroke(at, d * 0.2, 1.8, color);

        ui.text(left.cut_top(self.rows[1]), &self.names, SMALL, TEXT);
        if self.rows[2] > 0.0 {
            let ink = if r.ready() { DIM } else { YELLOW };
            ui.text(left.cut_top(self.rows[2]), &self.note, SMALL, ink);
        }
    }
}

const RECIPE_GAP: f32 = 7.0;
const RECIPE_HEAD: f32 = 26.0;

/// 합성창 왼쪽의 조합법. 이 층 한정은 맨 위에 다른 칸으로 떼어 강조한다.
fn recipes(ui: &Ui, area: Rect, tips: &Tips, data: &Data) {
    let inner = area.w - 20.0;
    let cards = |local: bool| -> Vec<Card> {
        let mine = tips.recipes.iter().filter(|r| r.local == local);
        mine.map(|r| Card::new(ui, r, data, inner)).collect()
    };
    let mut left = area;
    let special = cards(true);
    if !special.is_empty() {
        let head = 61.0;
        let (n, h) = fit(&special, left.h - head - 10.0);
        let plate = left.cut_top(head + h + 10.0);
        ring(ui, plate, 16.0, TIER_S);
        ui.pen.fill(plate, 16.0, Color(BACK.0, 0.95));
        ui.pen.stroke(plate.inset(1.0), 16.0, 2.5, TIER_S);
        let title = Rect::new(plate.x + 10.0, plate.y + 9.0, inner, 28.0);
        ui.pen.fill(title, 9.0, TIER_S);
        ui.pen
            .text(title, "이 층 한정 조합", TITLE, Align::Centre, INK);
        let pack = tips.pack.map_or("", |p| data.pack(p).name.as_str());
        let text = match special.len() - n {
            0 => pack.to_owned(),
            more => format!("{pack} · {more}개 더 있음"),
        };
        let mut r = Rect::new(plate.x + 10.0, title.bottom() + 3.0, inner, plate.h);
        let at = r.cut_top(21.0);
        ui.pen.text(at, &text, STRONG, Align::Centre, TIER_S);
        for c in &special[..n] {
            c.paint(ui, r.cut_top(c.height()));
            r.cut_top(RECIPE_GAP);
        }
        left.cut_top(12.0);
    }

    let usual = cards(false);
    let banned: Vec<&str> = tips
        .banned
        .iter()
        .map(|g| data.gift(*g).name.as_str())
        .collect();
    let banned = match banned[..] {
        [] => String::new(),
        _ => format!("제작 금지: {}", banned.join(", ")),
    };
    let foot = match banned.is_empty() {
        true => 0.0,
        false => ui.pen.measure(&banned, SMALL, inner).1.ceil() + 9.0,
    };
    let ready = usual.iter().filter(|c| c.recipe.ready()).count();
    let groups = [
        ("지금 합성 가능", &usual[..ready]),
        ("재료 모자람", &usual[ready..]),
    ];
    let mut shown = Vec::new();
    let mut h = 0.0;
    for (title, cards) in groups {
        let room = left.h - h - RECIPE_HEAD - foot - 14.0;
        // 모자란 것이 뒤에 있으면 몇 개인지 적을 줄은 남긴다.
        let first = cards.first().is_some_and(|c| c.recipe.ready());
        let later = first && usual.len() > ready;
        let (n, tall) = fit(cards, room - if later { RECIPE_HEAD } else { 0.0 });
        if !cards.is_empty() && room >= 0.0 {
            shown.push((title, cards, n));
            h += RECIPE_HEAD + tall;
        }
    }
    if h + foot == 0.0 {
        return;
    }
    let plate = left.cut_top(h + foot + 14.0);
    ui.pen.fill(plate, 16.0, Color(BACK.0, 0.95));
    ui.pen.stroke(plate.inset(0.5), 16.0, 1.0, GREY.fade(0.42));
    let mut r = Rect::new(plate.x + 10.0, plate.y + 6.0, inner, plate.h - 8.0);
    for (title, cards, n) in shown {
        let text = match cards.len() - n {
            0 => format!("{title} {n}개"),
            more if cards[0].recipe.ready() => {
                format!("{title} {}개 · {more}개는 이어서 나옴", cards.len())
            }
            more => format!("{title} {}개 · {more}개 생략", cards.len()),
        };
        ui.text(r.cut_top(RECIPE_HEAD - 3.0), &text, STRONG, DIM);
        for c in &cards[..n] {
            c.paint(ui, r.cut_top(c.height()));
            r.cut_top(RECIPE_GAP);
        }
        r.cut_top(3.0);
    }
    if foot > 0.0 {
        ui.text(r.cut_top(foot), &banned, SMALL, RED);
    }
}

/// `room` 안에 앞에서부터 몇 개가 들어가는지와 그 높이.
fn fit(cards: &[Card], room: f32) -> (usize, f32) {
    let mut h = 0.0;
    let mut n = 0;
    for c in cards {
        let next = h + c.height() + RECIPE_GAP;
        if next > room {
            break;
        }
        (h, n) = (next, n + 1);
    }
    (n, h)
}

/// 키워드 새로고침 칸의 표시. 줄 사이가 좁아 칸 안쪽 위에 둔다.
fn label(ui: &Ui, area: Rect, tip: &Tip) {
    let d = 24.0;
    let r = Rect::new(area.right() - d - 12.0, area.y + 12.0, d, d);
    ui.pen.fill(r, 7.0, Color(BACK.0, 1.0));
    ui.badge(r, tip.look.letter(), tip.look.color());
    if matches!(tip.look, Look::Pick { best: true, .. }) {
        ui.pill(area.x + 12.0, r.y + d / 2.0, "추천", MINT);
    }
}

/// 촘촘한 칸에 붙는 표시: 등급 색 테두리와 오른쪽 위 등급 칸.
fn corner(ui: &Ui, area: Rect, tip: &Tip) {
    let color = tip.look.color();
    if tip.look != Look::Doubt && !tip.look.is_wanted() {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tip(look: Look, area: Area) -> Tip {
        Tip {
            area,
            look,
            name: String::new(),
            why: String::new(),
            gift: None,
            spot: Spot::Usual,
            safety: None,
            have: None,
        }
    }

    /// 추천마다 고리를 두르고, 작은 칸은 얇게 두른다.
    /// 상점 아랫줄 설명은 화면 아래에 붙은 수감자 얼굴(기준 222 높이)에 안 닿는다.
    #[test]
    fn shop_tags_stay_above_the_sinners() {
        for (w, h) in [
            (2560, 1440),
            (2560, 1369),
            (3440, 1440),
            (3440, 1370),
            (2560, 1080),
        ] {
            let s = scale(w);
            let layout = Layout::new(w as u32, h as u32);
            let game = Rect::new(0.0, 0.0, w as f32 / s, h as f32 / s);
            let slot = layout::shop().last().unwrap();
            let item = rect(layout.area(slot.frame), s);
            let tag = band(Kind::Shop, Spot::Usual, item, game, HEIGHT).unwrap();
            let sinners = h as f32 - 222.0 * layout.scale;
            assert!(tag.bottom() * s < sinners, "{w}×{h}");
        }
    }

    #[test]
    fn every_pick_wears_a_ring_that_fits() {
        let pick = |tier, best| Look::Pick { tier, best };
        let (card, gift) = (
            Area::new(1000, 200, 490, 800),
            Area::new(300, 300, 130, 130),
        );
        let tips = Tips {
            kind: Kind::Shop,
            list: vec![
                tip(pick(Tier::S, true), card),
                tip(pick(Tier::B, false), gift),
                tip(Look::Press, gift),
                tip(Look::Avoid, card),
                tip(Look::Plain, card),
                tip(Look::Extra, card),
                tip(Look::Doubt, card),
            ],
            say: None,
            goals: Vec::new(),
            recipes: Vec::new(),
            banned: Vec::new(),
            pack: None,
            skill: None,
            seek: None,
            shade: Vec::new(),
        };
        let hoops = hoops(&tips, (2560, 1369));
        assert_eq!(hoops.len(), 3);
        assert!(hoops[0].tube > hoops[1].tube * 2.0, "{hoops:?}");
        // 번지는 빛까지 표시 창 안에 든다.
        let plan = plan(&tips, (2560, 1369)).unwrap();
        for h in &hoops {
            let a = h.area;
            assert!(plan.area.x <= a.x + 4 && plan.area.y <= a.y + 4);
        }
    }
}
