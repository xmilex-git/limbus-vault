//! 상점에서 무엇을 살지, 아직 없는 4단계 기프트가 무엇인지, 스킬을 어떻게 바꿀지.
//!
//! 이 층 테마팩에서만 나오는 기프트가 먼저다. 그것을 다 얻었거나 없는 층이면 덱 키워드 기프트를
//! 모으고, 그중에서도 4단계의 재료를 앞에 둔다.

use std::cmp::Reverse;

use crate::advise::{Advice, Advisor, KEY, KEY_GOAL, PART_GOAL, Rank};
use crate::data::{GiftId, PackId, Stop};

/// 아직 없는 4단계 기프트 하나.
#[derive(Clone, PartialEq, Debug)]
pub struct Goal {
    pub gift: GiftId,
    pub name: String,
    /// 남은 재료나 얻는 길.
    pub note: String,
    /// 재료와 가졌는지. 합성으로 만드는 재료는 그 재료로 풀어 놓는다. 비어 있으면 합성이 아니다.
    pub parts: Vec<(GiftId, bool)>,
    /// 이 층의 테마팩에서만 나온다.
    pub local: bool,
    /// 공략이 꼭 만들라고 한 것.
    pub must: bool,
}

impl Goal {
    pub fn have(&self) -> usize {
        self.parts.iter().filter(|p| p.1).count()
    }

    /// 재료가 다 모였다.
    pub fn ready(&self) -> bool {
        !self.parts.is_empty() && self.have() == self.parts.len()
    }
}

/// 합성창에 보여 줄 조합법 하나.
#[derive(Clone, PartialEq, Debug)]
pub struct Recipe {
    /// 만들어지는 것.
    pub gift: GiftId,
    /// 게임에서 넣는 재료 그대로와, 지금 쓸 수 있는지.
    pub parts: Vec<(GiftId, bool)>,
    /// 이것이 중간 재료면 무엇의 재료인지.
    pub whole: Option<GiftId>,
    /// 지금 있는 테마팩에서만 나오는 것이 들어간다.
    pub local: bool,
    /// 지금 합성할 수 있으면 할 차례. 1부터.
    pub number: Option<usize>,
    /// 없는 재료를 얻는 길.
    pub how: String,
}

impl Recipe {
    pub fn missing(&self) -> usize {
        self.parts.iter().filter(|p| !p.1).count()
    }

    pub fn ready(&self) -> bool {
        self.missing() == 0
    }
}

/// 상점을 그 키워드로 새로고침할 까닭.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Reroll {
    pub keyword: String,
    /// 이 층 테마팩에서만 나오는데 아직 없는 것.
    pub local: Vec<GiftId>,
    /// 이 키워드 재료가 모자라 못 만든 4단계.
    pub fuse: Vec<GiftId>,
    /// 그 모자란 재료.
    pub parts: Vec<GiftId>,
    /// 합성 없이 바로 살 수 있는, 없는 4단계.
    pub whole: Vec<GiftId>,
    /// 그 밖에 살 것.
    pub rest: Vec<GiftId>,
}

impl Reroll {
    /// 새로고침해서 찾을 기프트. 급한 까닭 하나만 본다.
    pub fn seek(&self) -> &[GiftId] {
        [&self.local, &self.parts, &self.whole, &self.rest]
            .into_iter()
            .find(|v| !v.is_empty())
            .map_or(&[], Vec::as_slice)
    }
}

/// 스킬 교체 하나. 번호는 1~3.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swap {
    pub from: u8,
    pub to: u8,
}

/// 교체 화면에 놓이는 차례. 값도 이 차례로 비싸다.
pub const SWAPS: [Swap; 3] = [
    Swap { from: 1, to: 2 },
    Swap { from: 2, to: 3 },
    Swap { from: 1, to: 3 },
];

impl Swap {
    pub fn after(self, mut now: [u8; 3]) -> [u8; 3] {
        now[usize::from(self.from - 1)] -= 1;
        now[usize::from(self.to - 1)] += 1;
        now
    }
}

/// `now`에서 `goal`까지 가는 데 쓸 교체 횟수. [`SWAPS`] 차례다.
pub fn swaps(now: [u8; 3], goal: [u8; 3]) -> [u8; 3] {
    let more = |i: usize| now[i].saturating_sub(goal[i]);
    let less = |i: usize| goal[i].saturating_sub(now[i]);
    let to_two = more(0).min(less(1));
    let far = (more(0) - to_two).min(less(2));
    let near = more(1).min(less(2) - far);
    [to_two, near, far]
}

impl Advisor<'_> {
    /// 이 층에 들어가는 것을 못 봤을 때, 기프트로 알아낸 팩. 한 팩에서만 나오는 기프트 중 가장 나중에
    /// 얻은 것을 본다. 그 팩에서 먹을 것을 다 먹었어도 아직 거기 있는 것이다.
    pub fn traced(&self) -> Option<PackId> {
        let only = |g: &GiftId| match self.data.gift(*g).packs[..] {
            [pack] if !self.observed().contains(g) => Some(pack),
            _ => None,
        };
        let last = self.progress.owned.iter().rev().find_map(only)?;
        let floor = self.progress.floor;
        let comes = |f: u8| self.data.pack(last).comes(f);
        // 바로 앞 층도 어디였는지 모르면 거기서 얻은 것일 수 있다. 먹을 것이 안 남은 팩이면 그렇게 본다.
        let blank = floor > 1 && self.progress.visited.iter().all(|v| v.0 != floor - 1);
        let mut stops = self.guide.stops.iter().filter(|s| s.pack == Some(last));
        let old = blank && comes(floor - 1) && stops.any(|s| self.is_done(s));
        (!old && !self.progress.has_visited(last) && comes(floor)).then_some(last)
    }

    /// 지금 있는 테마팩. 들어가는 것을 못 봤으면 얻은 기프트로 알아내고, 그것도 없으면 이 층에 꼭 가야 할 팩이 하나뿐일 때 거기로 갔다고 본다.
    /// 고르는 화면에 그 팩이 없었으면 다른 데로 간 것이라 모른다고 한다.
    pub fn here(&self) -> Option<PackId> {
        let floor = self.progress.floor;
        let mut seen = self.progress.visited.iter().rev();
        if let Some(v) = seen.find(|v| v.0 == floor) {
            return Some(v.1);
        }
        let offered = &self.progress.offered;
        self.traced()
            .or_else(|| match self.quarry(floor)?.packs[..] {
                [only] => Some(only).filter(|p| offered.is_empty() || offered.contains(p)),
                _ => None,
            })
    }

    fn has(&self, id: GiftId) -> bool {
        self.progress.owned.contains(&id)
    }

    /// 4단계를 전부 합성하는 덱인지. 사용자가 바꿨으면 그쪽을 따른다.
    pub fn fuses_all(&self) -> bool {
        self.progress.fuse_all.unwrap_or(self.guide.fuse_all)
    }

    /// 이 층에서 얻을 길이 있는지.
    fn obtainable(&self, id: GiftId, depth: u8) -> bool {
        let g = self.data.gift(id);
        if !g.recipe.is_empty() {
            let part = |r: &GiftId| self.has(*r) || self.obtainable(*r, depth + 1);
            return depth < 5 && g.recipe.iter().all(part);
        }
        if g.packs.is_empty() {
            return g.sold && (!g.extreme || self.progress.floor > 10);
        }
        self.here().is_some_and(|p| g.packs.contains(&p))
    }

    /// 재료를 끝까지 푼다.
    fn parts(&self, id: GiftId, depth: u8, out: &mut Vec<(GiftId, bool)>) {
        for &r in &self.data.gift(id).recipe {
            let have = self.has(r);
            if !have && depth < 5 && !self.data.gift(r).recipe.is_empty() {
                self.parts(r, depth + 1, out);
            } else {
                out.push((r, have));
            }
        }
    }

    /// 이미 만든 것의 재료로 쓰였다.
    pub(crate) fn spent(&self, id: GiftId) -> bool {
        let made = |g: &GiftId| self.data.gift(*g).recipe.contains(&id);
        self.progress.owned.iter().any(made) && self.part_of(id).is_none()
    }

    /// 아직 없는 4단계 중 이 층에서 노릴 수 있는 것. 다른 층에서만 나오는 것은 뺀다.
    pub fn goals(&self) -> Vec<Goal> {
        let plan = self.progress.plan.unwrap_or(0);
        let planned = |p: Option<u8>| p.is_none_or(|p| p == plan);
        let guide = self.guide;
        let craft = |id: GiftId| {
            let mine = |c: &&crate::data::Craft| c.to == id && planned(c.plan);
            guide.crafts.iter().find(mine)
        };
        let banned = |id: GiftId| {
            guide.avoid_gifts.iter().any(|g| g.0 == id)
                || guide
                    .avoid_crafts
                    .iter()
                    .any(|c| c.to == id && planned(c.plan))
        };
        // 공략이 만들라는 것에 들어갈 재료는 다른 데 쓰지 않는다.
        let mut taken = Vec::new();
        for c in guide.crafts.iter().filter(|c| planned(c.plan)) {
            if !self.has(c.to) {
                self.parts(c.to, 0, &mut taken);
            }
        }
        let mut goals = Vec::new();
        for (id, g) in self.data.gifts.iter().enumerate() {
            let id = id as GiftId;
            let mine = guide.keywords.contains(&g.keyword);
            let listed = craft(id);
            let wanted = guide.wants.iter().find(|w| w.gift == id);
            let fused = !g.recipe.is_empty();
            let fits = listed.is_some()
                || wanted.is_some()
                || mine
                    && if fused {
                        self.fuses_all()
                    } else {
                        guide.buy_all
                    };
            if g.grade != 4 || !fits || self.has(id) || banned(id) {
                continue;
            }
            if !self.obtainable(id, 0) || self.spent(id) {
                continue;
            }
            let mut parts = Vec::new();
            self.parts(id, 0, &mut parts);
            if listed.is_none() && parts.iter().any(|p| taken.iter().any(|t| t.0 == p.0)) {
                continue;
            }
            let only_here = |id: GiftId| !self.data.gift(id).packs.is_empty();
            let local = match fused {
                true => parts.iter().any(|p| !p.1 && only_here(p.0)),
                false => only_here(id),
            };
            let left: Vec<GiftId> = parts.iter().filter(|p| !p.1).map(|p| p.0).collect();
            let here = if local { ". 이 층 한정" } else { "" };
            goals.push(Goal {
                gift: id,
                name: g.name.clone(),
                note: match (fused, left.is_empty()) {
                    (true, true) => format!("{}. 지금 합성 가능", g.keyword),
                    (true, false) => {
                        let names: Vec<&str> = left
                            .iter()
                            .map(|l| self.data.gift(*l).name.as_str())
                            .collect();
                        format!("{}. 남은 재료 {}{here}", g.keyword, names.join(", "))
                    }
                    (false, _) => format!("{}{here}", g.keyword),
                },
                local,
                parts,
                must: listed.is_some_and(|c| c.must) || wanted.is_some_and(|w| w.must),
            });
        }
        // 합성하는 것 먼저. 그 안에서는 재료가 모인 것, 이 층에서만 되는 것, 공략 필수 차례.
        goals.sort_by_key(|g| {
            let left = g.parts.len() - g.have();
            (
                g.parts.is_empty(),
                g.have() == 0,
                !g.local,
                !g.must,
                left,
                g.gift,
            )
        });
        goals
    }

    /// 상점에서 뽑을 것이 있는 지금 팩. 11층부터는 팩의 기프트를 클리어하면 주니 상점에서 안 찾는다.
    fn shop_pack(&self) -> Option<PackId> {
        self.here().filter(|_| self.progress.floor <= 10)
    }

    /// 이 층 테마팩에서만 나오는데 아직 못 얻은, 상점에서 살 수 있는 기프트.
    pub fn local_left(&self) -> Vec<GiftId> {
        let Some(pack) = self.shop_pack() else {
            return Vec::new();
        };
        let left = |id: &GiftId| {
            let g = self.data.gift(*id);
            g.sold
                && g.packs.contains(&pack)
                && self.gift(*id).is_some_and(|a| a.rank == Rank::Pick)
                && !self.spent(*id)
                // 층을 깨면 받는다. 상점에서 찾을 까닭이 없다.
                && !self.progress.bonus.contains(id)
        };
        (0..self.data.gifts.len() as GiftId).filter(left).collect()
    }

    /// 지금 있는 테마팩에서만 나오는 노릴 기프트와 얻는 길. 상점에 안 나오는 것도 넣는다.
    pub fn local_goals(&self) -> Vec<(GiftId, String)> {
        let Some(pack) = self.here() else {
            return Vec::new();
        };
        let left = |id: &GiftId| {
            self.data.gift(*id).packs.contains(&pack)
                && self.gift(*id).is_some_and(|a| a.rank == Rank::Pick)
                && !self.spent(*id)
        };
        let mut out: Vec<GiftId> = (0..self.data.gifts.len() as GiftId).filter(left).collect();
        out.sort_by_key(|id| Reverse((self.is_must(*id), self.data.gift(*id).grade)));
        out.into_iter().map(|id| (id, self.ways(id))).collect()
    }

    /// 지금 있는 층에서 그 기프트를 얻는 길.
    fn ways(&self, id: GiftId) -> String {
        let pack = self.here();
        let g = self.data.gift(id);
        if self.progress.floor > 10 && !g.packs.is_empty() {
            let shop = if g.sold {
                ". 상점에 뜨면 구매"
            } else {
                ""
            };
            return format!("클리어하면 받음{shop}");
        }
        let mut ways = Vec::new();
        if self.progress.bonus.contains(&id) {
            ways.push("클리어 보너스로 나옴".to_owned());
        }
        for e in self
            .data
            .events
            .iter()
            .filter(|e| pack.is_some_and(|p| e.packs.contains(&p)))
        {
            if e.choices.iter().any(|c| c.gifts.contains(&id)) {
                ways.push(format!("이벤트 {}", e.name));
            }
        }
        if g.sold {
            ways.push(match g.keyword.as_str() {
                "범용" => "상점 일반 새로고침".into(),
                k => format!("상점 {k} 새로고침"),
            });
        }
        ways.join(" · ")
    }

    /// 이 팩을 꼭 가야 하는 까닭이 되는 기프트. 공략이 따로 필수라고 적은 것.
    pub fn is_key(&self, id: GiftId) -> bool {
        self.guide.wants.iter().any(|w| w.must && w.gift == id)
    }

    /// 필수 기프트. 공략이 층마다 갈 팩에서 먹으라고 한 것은 전부 들어간다.
    /// 팩을 안 정한 칸과 대신 갈 팩은 골라 먹는 것이라 뺀다.
    pub fn is_must(&self, id: GiftId) -> bool {
        let plan = |s: &Stop| s.plan.is_none_or(|p| p == self.progress.plan.unwrap_or(0));
        let on = |s: &Stop| s.pack.is_some() && !s.spare && plan(s) && s.gifts.contains(&id);
        self.is_key(id) || self.guide.stops.iter().any(on)
    }

    /// 공략에서 지금 있는 팩의 칸. 이미 들어간 팩이라 `stops`에는 안 나온다.
    pub fn stop_here(&self) -> Option<&Stop> {
        let here = self.here()?;
        let mut stops = self.guide.stops.iter();
        stops.find(|s| s.pack == Some(here) && self.plan_ok(s.plan))
    }

    /// 이 층 테마팩에서만 나오는 필수 기프트 중, 클리어 보너스에도 없어서 상점에서 뽑아야 하는 것.
    pub fn must_draw(&self) -> Vec<GiftId> {
        let mut out = self.local_left();
        out.retain(|id| self.is_must(*id));
        out
    }

    /// 어느 키워드로 새로고침할지. 나은 것부터. 이 층에서만 나오는 것이 남았으면 그것이 많은 키워드,
    /// 다 얻었으면 못 만든 4단계가 많은 키워드다. `shelf`는 지금 진열돼 있어 새로고침할 까닭이 안 되는 것.
    pub fn rerolls(&self, shelf: &[GiftId]) -> Vec<Reroll> {
        let here = self.shop_pack();
        let comes = |id: &GiftId| {
            let g = self.data.gift(*id);
            g.sold
                && !self.has(*id)
                && !shelf.contains(id)
                && (g.packs.is_empty() || here.is_some_and(|p| g.packs.contains(&p)))
                && (!g.extreme || self.progress.floor > 10)
        };
        let goals = self.goals();
        let mut out: Vec<Reroll> = Vec::new();
        for id in (0..self.data.gifts.len() as GiftId).filter(comes) {
            let g = self.data.gift(id);
            let part = goals.iter().any(|goal| goal.parts.contains(&(id, false)));
            let wanted = goals.iter().any(|goal| goal.gift == id)
                || self.gift(id).is_some_and(|a| a.rank == Rank::Pick) && !self.spent(id);
            if !part && !wanted {
                continue;
            }
            let known = out.iter().position(|r| r.keyword == g.keyword);
            let i = known.unwrap_or_else(|| {
                out.push(Reroll {
                    keyword: g.keyword.clone(),
                    ..Reroll::default()
                });
                out.len() - 1
            });
            let r = &mut out[i];
            let kind = match (g.packs.is_empty(), part, g.grade) {
                (false, ..) => &mut r.local,
                (true, true, _) => &mut r.parts,
                (true, false, 4) => &mut r.whole,
                (true, false, _) => &mut r.rest,
            };
            kind.push(id);
        }
        for r in &mut out {
            let short = |goal: &&Goal| r.parts.iter().any(|p| goal.parts.contains(&(*p, false)));
            r.fuse = goals.iter().filter(short).map(|goal| goal.gift).collect();
        }
        let must = |id: &GiftId| self.is_must(*id);
        out.sort_by_key(|r| {
            Reverse((
                r.local.iter().any(must),
                r.local.len(),
                r.fuse.len(),
                // 같으면 재료가 덜 남은 쪽.
                Reverse(r.parts.len()),
                r.whole.len(),
                r.rest.len(),
            ))
        });
        out
    }

    /// 진열된 기프트마다의 의견. 살 만한 것은 전부 말한다.
    pub fn shop(&self, ids: &[GiftId]) -> Vec<Option<Advice>> {
        let goals = self.goals();
        let wait = !self.local_left().is_empty();
        let one = |id: GiftId| {
            let g = self.data.gift(id);
            let base = self.gift(id);
            if self.has(id) || base.as_ref().is_some_and(|a| a.rank == Rank::Avoid) {
                return base;
            }
            let goal = goals
                .iter()
                .find(|goal| goal.parts.iter().any(|p| p.0 == id && !p.1));
            let grade = i32::from(g.grade);
            if let Some(goal) = goal {
                let name = &self.data.gift(goal.gift).name;
                let why = format!("{name} 재료 {}/{}", goal.have(), goal.parts.len());
                let score = PART_GOAL + goal.have() as i32 * 10 + grade;
                return Some(match base {
                    // 공략이 따로 적은 까닭이 있으면 같이 적는다.
                    Some(a) if a.gifts.is_empty() => Advice {
                        score: a.score.max(score),
                        gifts: vec![goal.gift],
                        why: format!("{why}. {}", a.why),
                        ..a
                    },
                    Some(a) if a.gifts.contains(&goal.gift) => Advice { why, ..a },
                    Some(a) => a,
                    None => Advice {
                        rank: if wait { Rank::Extra } else { Rank::Pick },
                        score,
                        gifts: vec![goal.gift],
                        why: if wait { later(&why) } else { why },
                    },
                });
            }
            if base.is_some() {
                return base;
            }
            if !self.guide.buy_all || !self.guide.keywords.contains(&g.keyword) || self.spent(id) {
                return None;
            }
            let (score, why) = match g.grade {
                4.. => (KEY_GOAL, format!("없는 {} 4단계", g.keyword)),
                _ => (KEY + grade, format!("{} 키워드", g.keyword)),
            };
            Some(Advice {
                rank: if wait { Rank::Extra } else { Rank::Pick },
                score,
                gifts: Vec::new(),
                why: if wait { later(&why) } else { why },
            })
        };
        ids.iter().map(|id| one(*id)).collect()
    }

    /// 공략의 목표에는 없지만 팔면 안 되는 것.
    pub fn treasure(&self, id: GiftId) -> Option<Advice> {
        let g = self.data.gift(id);
        let keep = |score, why| {
            Some(Advice {
                rank: Rank::Pick,
                score,
                gifts: Vec::new(),
                why,
            })
        };
        if g.grade == 4 && self.guide.keywords.contains(&g.keyword) {
            return keep(KEY_GOAL, format!("{} 4단계", g.keyword));
        }
        let goals = self.goals();
        let goal = goals
            .iter()
            .find(|goal| goal.parts.iter().any(|p| p.0 == id))?;
        keep(
            PART_GOAL,
            format!("{} 재료", self.data.gift(goal.gift).name),
        )
    }

    /// 재료가 다 모여 지금 합성할 수 있는 것. 중간 재료도 들어간다.
    pub fn ready(&self) -> Vec<GiftId> {
        let ready = self.recipes().into_iter().filter(Recipe::ready);
        ready.map(|r| r.gift).collect()
    }

    /// 합성창에 보여 줄 조합법. 이 층 한정이 먼저고, 그 안에서는 지금 되는 것, 모자란 것이 적은 것 차례다.
    pub fn recipes(&self) -> Vec<Recipe> {
        let here = self.here();
        let mut targets: Vec<(GiftId, bool)> = Vec::new();
        let crafts = self.craftable().into_iter();
        let crafts = crafts.filter(|(c, missing)| missing.is_empty() || self.obtainable(c.to, 0));
        let goals = self.goals().into_iter().filter(|g| !g.parts.is_empty());
        for (to, must) in crafts
            .map(|(c, _)| (c.to, c.must))
            .chain(goals.map(|g| (g.gift, g.must)))
        {
            if !targets.iter().any(|t| t.0 == to) {
                targets.push((to, must));
            }
        }
        let mut out: Vec<(Recipe, bool)> = Vec::new();
        for (to, must) in targets {
            let local = here.is_some_and(|p| self.belongs(to, p, 0));
            self.steps(to, None, local, 0, &mut |r| {
                if !out.iter().any(|o| o.0.gift == r.gift) {
                    out.push((r, must));
                }
            });
        }
        out.sort_by_key(|(r, must)| (!r.local, r.missing(), !must));

        // 하나뿐인 재료는 먼저 만들 것이 가져간다.
        let mut used: Vec<(GiftId, usize)> = Vec::new();
        let mut number = 0;
        for (r, _) in &mut out {
            for (part, have) in &mut r.parts {
                if let Some((_, by)) = used.iter().find(|u| u.0 == *part)
                    && *have
                {
                    *have = false;
                    r.how = format!("{}: {by}번에 사용", self.data.gift(*part).name);
                }
            }
            if r.ready() {
                number += 1;
                r.number = Some(number);
                used.extend(r.parts.iter().map(|p| (p.0, number)));
            }
        }
        out.sort_by_key(|(r, must)| (!r.local, r.missing(), !must));
        out.into_iter().map(|(r, _)| r).collect()
    }

    /// `pack`에서만 나오는 것이거나, 그런 재료로 만든다.
    fn belongs(&self, id: GiftId, pack: PackId, depth: u8) -> bool {
        let g = self.data.gift(id);
        g.packs.contains(&pack)
            || depth < 5 && g.recipe.iter().any(|r| self.belongs(*r, pack, depth + 1))
    }

    /// `to`를 만드는 조합법. 없는 재료도 합성해야 하면 그것부터.
    fn steps(
        &self,
        to: GiftId,
        whole: Option<GiftId>,
        local: bool,
        depth: u8,
        add: &mut impl FnMut(Recipe),
    ) {
        let parts: Vec<(GiftId, bool)> = self
            .data
            .gift(to)
            .recipe
            .iter()
            .map(|r| (*r, self.has(*r)))
            .collect();
        let mut ways: Vec<String> = Vec::new();
        for (part, _) in parts.iter().filter(|p| !p.1) {
            let made = !self.data.gift(*part).recipe.is_empty();
            let way = if made && depth < 5 {
                self.steps(*part, Some(to), local, depth + 1, add);
                format!("{} 먼저 합성", self.data.gift(*part).name)
            } else {
                self.ways(*part)
            };
            if !way.is_empty() && !ways.contains(&way) {
                ways.push(way);
            }
        }
        add(Recipe {
            gift: to,
            parts,
            whole,
            local,
            number: None,
            how: ways.join(" / "),
        });
    }

    /// 만들면 안 되는데 재료가 다 있거나 하나만 모자란 것.
    pub fn banned(&self) -> Vec<GiftId> {
        let near = |c: &&crate::data::Craft| {
            let recipe = &self.data.gift(c.to).recipe;
            let have = recipe.iter().filter(|r| self.has(**r)).count();
            self.plan_ok(c.plan) && !recipe.is_empty() && have + 1 >= recipe.len()
        };
        let crafts = self.guide.avoid_crafts.iter();
        crafts.filter(near).map(|c| c.to).collect()
    }

    /// 수감자의 목표 스킬 구성. 공략에 없는 인격이면 `None`.
    pub fn skill_goal(&self, sinner: u8) -> Option<[u8; 3]> {
        let of = |i: u16| self.data.identities[usize::from(i)].sinner == sinner;
        let member = self.guide.members.iter().find(|m| of(m.identity))?;
        let seen = self.progress.lineup.iter().find(|i| of(**i));
        if seen.is_some_and(|i| *i != member.identity) {
            return None;
        }
        member.goal()
    }
}

fn later(why: &str) -> String {
    format!("나중. {why}")
}
