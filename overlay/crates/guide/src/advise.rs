//! 지금 보이는 선택지 중 무엇을 고르면 좋은지 정한다.
//!
//! 순서는 피하기 > 필수 > 필수 합성 재료 > 합성 재료 > 노릴 기프트다. 공략에 있는 것이 하나도
//! 안 보일 때만 키워드와 등급으로 공략 밖의 것을 권한다.

use crate::data::{Answer, Craft, Data, GiftId, Guide, PackId, PackKind, Stop};
use crate::odds::{self, Harm, Team};
use crate::progress::Progress;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rank {
    /// 고르면 손해다.
    Avoid,
    /// 공략 추천.
    Pick,
    /// 공략에는 없지만 이 중에서는 낫다.
    Extra,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Advice {
    pub rank: Rank,
    /// 클수록 먼저. 같은 화면 안에서만 비교한다.
    pub score: i32,
    /// 이걸 고르면 얻는 (또는 만들 수 있는) 기프트.
    pub gifts: Vec<GiftId>,
    pub why: String,
}

/// 추천의 무게. 필수 S, 합성 재료나 가야 할 팩 A, 있으면 좋은 것 B.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    S,
    A,
    B,
}

impl Advice {
    pub fn tier(&self) -> Tier {
        match self.score {
            MUST.. => Tier::S,
            PART_GOAL.. => Tier::A,
            _ => Tier::B,
        }
    }
}

const MUST: i32 = 1000;
/// 여기까지가 상점에서 사는 층이다. 11층부터는 익스트림이라 클리어해야 준다.
const LAST_SHOP: u8 = 10;
/// 이 층까지는 공략에 적힌 팩을 다 들른다.
const LAST_ROUTE: u8 = 14;
/// 마지막 층은 어려워서 공략에 적힌 쉬운 팩 말고는 가면 안 된다.
const LAST: u8 = 15;
const MUST_PART: i32 = 800;
const PART: i32 = 550;
/// 공략에 따로 없는 덱 키워드 4단계의 재료와 완성품.
pub(crate) const PART_GOAL: i32 = 500;
pub(crate) const KEY_GOAL: i32 = 540;
const WANT: i32 = 400;
/// 덱 키워드이기만 한 것.
pub(crate) const KEY: i32 = 300;

/// 이 층에서 꼭 떠야 하는 것.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Quarry {
    /// 이 중 하나로 가야 한다. 비어 있으면 어느 팩이든 `gifts` 중 하나가 클리어 보너스에 있으면 된다.
    pub packs: Vec<PackId>,
    pub gifts: Vec<GiftId>,
}

/// 꼭 떠야 하는 기프트를 찾는 층에서 지금 할 일.
#[derive(Clone, PartialEq, Debug)]
pub enum Hunt {
    /// 떴다. 클리어 보너스에서 본 것들이고, 정해진 팩만 떴으면 비어 있다.
    Found(Vec<GiftId>),
    Refresh,
    /// 새로고침을 다 썼다. 던전을 나갔다 다시 들어온다.
    Reset,
}

pub struct Advisor<'a> {
    pub data: &'a Data,
    pub guide: &'a Guide,
    pub progress: &'a Progress,
}

impl Advisor<'_> {
    /// 기프트 하나. 이미 있거나 공략에 없으면 `None`.
    pub fn gift(&self, id: GiftId) -> Option<Advice> {
        self.worth(id)
            .filter(|a| a.rank == Rank::Avoid || !self.progress.owned.contains(&id))
    }

    /// 가졌는지는 따지지 않고 본다. 팔거나 강화할 것을 고를 때 쓴다.
    pub fn worth(&self, id: GiftId) -> Option<Advice> {
        if let Some((_, why)) = self.guide.avoid_gifts.iter().find(|(g, _)| *g == id) {
            return Some(avoid(why));
        }
        let grade = i32::from(self.data.gift(id).grade) * 10;
        let pick = |score: i32, why: String| {
            Some(Advice {
                rank: Rank::Pick,
                score: score + grade,
                gifts: Vec::new(),
                why,
            })
        };
        let want = self.guide.wants.iter().find(|w| w.gift == id);
        let craft = self
            .guide
            .crafts
            .iter()
            .find(|c| c.to == id && self.plan_ok(c.plan));
        // 공략에 적힌 이유가 없으면 무엇을 하는 기프트인지라도 보여 준다.
        let effect = self.data.gift(id).effect.as_str();
        let says = |why: &str, or: &str| {
            let first = [why, effect, or].into_iter().find(|t| !t.is_empty());
            first.unwrap_or_default().to_owned()
        };
        if let Some(w) = want.filter(|w| w.must) {
            return pick(MUST, says(&w.why, "필수 기프트"));
        }
        if let Some(c) = craft.filter(|c| c.must) {
            return pick(MUST, says(&c.why, "합성 목표 기프트"));
        }
        if self.observed().contains(&id) {
            return pick(MUST, "관측으로 노리는 기프트".into());
        }
        // 공략이 층마다 먹으라고 한 것은 전부 필수다.
        let floor_must = self.is_must(id) && !self.spent(id);
        if let Some((to, must)) = self.part_of(id) {
            let name = &self.data.gift(to).name;
            let score = match (floor_must, must) {
                (true, _) => MUST,
                (false, true) => MUST_PART,
                (false, false) => PART,
            };
            return pick(score, format!("{name} 재료")).map(|a| Advice {
                gifts: vec![to],
                ..a
            });
        }
        let want_score = if floor_must { MUST } else { WANT };
        if let Some(w) = want {
            return pick(want_score, says(&w.why, "있으면 좋은 기프트"));
        }
        if let Some(c) = craft {
            return pick(want_score, says(&c.why, "합성 목표 기프트"));
        }
        let stop = self
            .stops(self.progress.floor)
            .chain(self.stop_here())
            .find(|s| s.gifts.contains(&id));
        match stop {
            Some(s) => pick(want_score, says(&s.why, "이 층에서 노리는 기프트")),
            None if floor_must => pick(MUST, says("", "공략 층별 필수")),
            None => None,
        }
    }

    /// 여러 기프트 중 고르기. 공략 것이 하나도 없으면 공략 밖에서 하나 권한다.
    pub fn gifts(&self, ids: &[GiftId]) -> Vec<Option<Advice>> {
        let mut out: Vec<_> = ids
            .iter()
            .map(|g| match self.gift(*g) {
                Some(a) if a.rank == Rank::Avoid || a.score > PART => Some(a),
                other => self.earner(*g).or(other),
            })
            .collect();
        if !out.iter().flatten().any(|a| a.rank == Rank::Pick) {
            let best = (0..ids.len())
                .filter(|&i| out[i].is_none() && !self.progress.owned.contains(&ids[i]))
                .max_by_key(|&i| self.extra(ids[i]));
            if let Some(i) = best {
                let gift = self.data.gift(ids[i]);
                let fits = self.guide.keywords.contains(&gift.keyword);
                out[i] = Some(Advice {
                    rank: Rank::Extra,
                    score: self.extra(ids[i]),
                    gifts: Vec::new(),
                    why: if fits {
                        format!("공략 외. {} 덱에 맞음", gift.keyword)
                    } else {
                        "공략 외. 등급 높음".into()
                    },
                });
            }
        }
        out
    }

    /// 1층에서 「뜬 팩이면 아무거나」로 찾던 코스트 기프트. 일찍 얻을수록 이득이라 5층까지만 권한다.
    fn earner(&self, id: GiftId) -> Option<Advice> {
        let floors = 0..=5;
        let mut any = self.guide.stops.iter().filter(|s| s.any);
        (floors.contains(&self.progress.floor)
            && !self.progress.owned.contains(&id)
            && any.any(|s| s.gifts.contains(&id)))
        .then(|| Advice {
            rank: Rank::Pick,
            score: PART,
            gifts: Vec::new(),
            why: "코스트 기프트. 일찍 얻을수록 이득".into(),
        })
    }

    fn extra(&self, id: GiftId) -> i32 {
        let gift = self.data.gift(id);
        let keyword = match self.guide.keywords.iter().position(|k| *k == gift.keyword) {
            Some(i) => 60 - 5 * i as i32,
            None if gift.keyword == "범용" => 25,
            None => 0,
        };
        keyword + i32::from(gift.grade) * 10
    }

    pub(crate) fn plan_ok(&self, plan: Option<u8>) -> bool {
        plan.is_none() || self.progress.plan.is_none() || plan == self.progress.plan
    }

    /// 지금 안에 맞고 아직 못 만든 합성.
    pub fn crafts(&self) -> impl Iterator<Item = &Craft> {
        self.guide
            .crafts
            .iter()
            .filter(|c| self.plan_ok(c.plan) && !self.progress.owned.contains(&c.to))
    }

    /// 관측으로 노리는 기프트. 안을 안 골랐으면 첫째 안을 따른다.
    pub fn observed(&self) -> &[GiftId] {
        let plan = usize::from(self.progress.plan.unwrap_or(0));
        self.guide.plans.get(plan).map_or(&[], |p| &p.observe)
    }

    /// 아직 필요한 재료면 (무엇의 재료인지, 필수인지).
    pub(crate) fn part_of(&self, id: GiftId) -> Option<(GiftId, bool)> {
        let wanted = self
            .guide
            .wants
            .iter()
            .filter(|w| !self.progress.owned.contains(&w.gift))
            .map(|w| (w.gift, w.must));
        let mut best = None;
        for (to, must) in self.crafts().map(|c| (c.to, c.must)).chain(wanted) {
            if best.is_some_and(|(_, m)| m) {
                break;
            }
            if (must || best.is_none()) && self.needs(to, id, 0) {
                best = Some((to, must));
            }
        }
        best
    }

    /// `to`를 만들려면 `part`가 있어야 하는지. 중간 재료를 이미 만들었으면 그 아래는 안 본다.
    fn needs(&self, to: GiftId, part: GiftId, depth: u8) -> bool {
        depth < 6
            && self.data.gift(to).recipe.iter().any(|&r| {
                r == part || !self.progress.owned.contains(&r) && self.needs(r, part, depth + 1)
            })
    }

    /// 합성 화면에서: 지금 가진 것으로 만들 수 있는 것과, 재료가 하나 모자란 것.
    pub fn craftable(&self) -> Vec<(&Craft, Vec<GiftId>)> {
        let mut out: Vec<(&Craft, Vec<GiftId>)> = self
            .crafts()
            .map(|c| {
                let missing = self
                    .data
                    .gift(c.to)
                    .recipe
                    .iter()
                    .filter(|r| !self.progress.owned.contains(r))
                    .copied()
                    .collect();
                (c, missing)
            })
            .collect();
        out.sort_by_key(|(c, missing)| (missing.len(), !c.must));
        out
    }

    /// 이 층에 들를 만한 칸들.
    pub fn stops(&self, floor: u8) -> impl Iterator<Item = &Stop> {
        self.guide
            .stops
            .iter()
            .filter(move |s| s.floors.contains(&floor) && self.plan_ok(s.plan))
            .filter(|s| s.pack.is_none_or(|p| !self.progress.has_visited(p)))
    }

    /// 이 층에서 꼭 떠야 하는 것. 이미 얻었거나 그런 층이 아니면 `None`.
    pub fn quarry(&self, floor: u8) -> Option<Quarry> {
        let has = |g: &GiftId| self.progress.owned.contains(g);
        let plan = self.progress.plan.unwrap_or(0);
        let stops = || {
            let mine = move |s: &&Stop| s.plan.is_none_or(|p| p == plan);
            self.guide.stops.iter().filter(mine)
        };
        let here = |s: &&Stop| s.floors.contains(&floor);
        if let Some(s) = stops()
            .filter(here)
            .find(|s| !s.need.is_empty() && !s.need.iter().any(has))
        {
            return Some(Quarry {
                packs: Vec::new(),
                gifts: s.need.clone(),
            });
        }
        // 다른 팩 칸에도 재료로 적혀 있을 수 있다. 정말 그 팩에서 나와야 한다.
        let drops = |s: &Stop, g: GiftId| {
            let from = &self.data.gift(g).packs;
            s.gifts.contains(&g) && s.pack.is_some_and(|p| from.contains(&p))
        };
        // 테마팩에서만 나오는 필수 기프트인데 공략에서 이 층이 마지막 기회다.
        let last = |g: &GiftId| {
            let later = |s: &Stop| drops(s, *g) && s.floors.iter().any(|f| *f > floor);
            self.is_key(*g)
                && !self.data.gift(*g).packs.is_empty()
                && !has(g)
                && !self.spent(*g)
                && !stops().any(later)
        };
        let mut found = Quarry::default();
        for s in stops().filter(here).filter(|s| !s.spare) {
            let Some(pack) = s.pack.filter(|p| !self.been(*p)) else {
                continue;
            };
            let gifts: Vec<GiftId> = s
                .gifts
                .iter()
                .filter(|g| drops(s, **g) && last(g))
                .copied()
                .collect();
            if !gifts.is_empty() {
                found.packs.push(pack);
                found.gifts.extend(gifts);
            }
        }
        (!found.packs.is_empty())
            .then_some(found)
            .or_else(|| self.route(floor))
    }

    /// 들렀던 팩인지. 들어가는 것을 못 봤어도 거기서만 나오는 기프트가 있으면 들른 것이다.
    fn been(&self, pack: PackId) -> bool {
        let only = |g: &&GiftId| self.data.gift(**g).packs[..] == [pack];
        let mut from = self.progress.owned.iter().filter(only);
        self.progress.has_visited(pack) || from.any(|g| !self.observed().contains(g))
    }

    /// 14층까지 공략에 적힌 팩은 다 들러야 한다. 10층까지와 그 뒤는 나오는 팩이 달라 따로 센다.
    /// 15층은 공략에 적힌 것 중 아무거나 된다.
    ///
    /// 어느 층까지 갈 팩이 남은 층만큼 있으면 그것이
    /// 먼저다. 예: 3·4층에만 나오는 오픈런과 탄환이 찍은 마침표. 그런 것이 없으면 이 층에 나오는
    /// 남은 팩 아무거나.
    fn route(&self, floor: u8) -> Option<Quarry> {
        let until = match floor {
            1..=LAST_SHOP => LAST_SHOP,
            ..=LAST_ROUTE => LAST_ROUTE,
            _ => {
                let mut stops: Vec<&Stop> = self.stops(floor).collect();
                stops.sort_by_key(|s| s.spare);
                let packs: Vec<PackId> = stops.iter().filter_map(|s| s.pack).collect();
                return (!packs.is_empty()).then(|| Quarry {
                    packs,
                    gifts: Vec::new(),
                });
            }
        };
        let plan = self.progress.plan.unwrap_or(0);
        let mut left: Vec<(u8, PackId, &Stop)> = self
            .guide
            .stops
            .iter()
            .filter(|s| !s.spare && s.plan.is_none_or(|p| p == plan))
            .filter_map(|s| {
                // 공략이 "3~4층"이라 적었어도 4층에만 나오는 팩이 있다.
                let pack = s.pack?;
                let real = s.floors.iter().filter(|f| self.data.pack(pack).comes(**f));
                Some((*real.max()?, pack, s))
            })
            .filter(|(last, pack, s)| {
                (floor..=until).contains(last) && !self.been(*pack) && !self.is_done(s)
            })
            .collect();
        // 이 층에 가라고 적힌 것부터.
        left.sort_by_key(|(_, _, s)| s.best.abs_diff(floor));
        // 끝까지 봐도 빠듯하지 않으면 남은 것 전부를 본다.
        let ends = (floor..=until).map(|end| (end, usize::from(end - floor + 1)));
        ends.chain([(until, 0)]).find_map(|(end, floors)| {
            let due = left.iter().filter(|(last, ..)| *last <= end);
            if due.clone().count() < floors {
                return None;
            }
            let mut found = Quarry::default();
            for (_, pack, s) in
                due.filter(|(_, p, s)| s.floors.contains(&floor) && self.data.pack(*p).comes(floor))
            {
                found.packs.push(*pack);
                let new = |g: &&GiftId| !self.progress.owned.contains(g);
                found.gifts.extend(s.gifts.iter().filter(new));
            }
            (!found.packs.is_empty()).then_some(found)
        })
    }

    /// 그 팩에서 먹을 것을 이미 다 얻었는지.
    pub(crate) fn is_done(&self, s: &Stop) -> bool {
        let got = |g: &GiftId| self.progress.owned.contains(g) || self.spent(*g);
        !s.gifts.is_empty() && s.gifts.iter().all(got)
    }

    /// 꼭 떠야 하는 것의 이름. 팩이면 "낙화 (생강꽃 가지)", 여럿이면 "오픈런·탄환이 찍은 마침표".
    pub fn quarry_name(&self, q: &Quarry) -> String {
        if q.packs.is_empty() {
            return self.names(&q.gifts);
        }
        let packs: Vec<&str> = q
            .packs
            .iter()
            .map(|p| self.data.pack(*p).name.as_str())
            .collect();
        if packs.len() > 3 {
            return format!("{} 외 {}개", packs[..2].join("·"), packs.len() - 2);
        }
        if packs.len() > 1 || q.gifts.is_empty() || q.gifts.len() > 2 {
            return packs.join("·");
        }
        format!("{} ({})", packs.join("·"), self.names(&q.gifts))
    }

    /// 보이는 팩을 다 봤을 때 무엇을 할지. `left`는 남은 새로고침이고 모르면 `None`.
    pub fn hunt(&self, floor: u8, seen: &[(PackId, &[GiftId])], left: Option<u8>) -> Option<Hunt> {
        let quarry = self.quarry(floor)?;
        // 팩이 정해져 있으면 다른 팩의 보너스에 있어도 소용없다.
        let packs = seen
            .iter()
            .filter(|(p, _)| quarry.packs.is_empty() || quarry.packs.contains(p));
        let bonus: Vec<GiftId> = packs.clone().flat_map(|(_, b)| b.iter().copied()).collect();
        let found: Vec<GiftId> = quarry
            .gifts
            .iter()
            .filter(|g| bonus.contains(g))
            .copied()
            .collect();
        let there = !quarry.packs.is_empty() && packs.count() > 0;
        Some(match left {
            _ if there || !found.is_empty() => Hunt::Found(found),
            Some(0) => Hunt::Reset,
            _ => Hunt::Refresh,
        })
    }

    /// 11층부터의 공략 팩에 붙일 까닭. 언제까지 가야 하고 무엇을 주는지.
    fn climb(&self, s: &Stop, floor: u8, gifts: &[GiftId]) -> String {
        if floor >= LAST {
            return match s.spare {
                true => s.why.clone(),
                false => format!("15층은 여기. {}", s.why),
            };
        }
        let end = s.floors.iter().copied().max().unwrap_or(floor);
        let when = match end {
            _ if end <= floor => "필수. 이 층이 마지막".to_owned(),
            LAST_ROUTE => "필수".to_owned(),
            _ => format!("필수. {end}층까지만"),
        };
        match gifts {
            [] => format!("{when}. {}", s.why),
            _ => format!("{when}. 클리어하면 {}", self.names(gifts)),
        }
    }

    /// 꼭 떠야 하는 것을 찾는 중의 팩 하나. 나머지 코스트 기프트는 차선일 뿐이다.
    fn hunted(&self, q: &Quarry, id: PackId, floor: u8, bonus: &[GiftId]) -> Option<Advice> {
        if !q.packs.is_empty() {
            let only = &self.data.pack(id).gifts;
            let gifts: Vec<GiftId> = q
                .gifts
                .iter()
                .filter(|g| only.contains(g))
                .copied()
                .collect();
            if !q.packs.contains(&id) {
                return None;
            }
            let must: Vec<GiftId> = gifts.iter().filter(|g| self.is_key(**g)).copied().collect();
            let stop = self.stops(floor).find(|s| s.pack == Some(id));
            let why = if floor > LAST_SHOP {
                stop.map_or(String::new(), |s| self.climb(s, floor, &gifts))
            } else if must.is_empty() {
                let end = stop.and_then(|s| s.floors.iter().max()).copied();
                let end = match end {
                    // 아직 여러 층이 남았으면 급하지 않다.
                    Some(end) if end > floor + 1 => "필수 팩".into(),
                    Some(end) if end > floor => format!("필수 팩. {end}층까지만 나옴"),
                    _ => "필수 팩. 이 층이 마지막".to_owned(),
                };
                match stop.map(|s| s.why.as_str()) {
                    Some(why) if !why.is_empty() => format!("{end}. {why}"),
                    _ => end,
                }
            } else if must.iter().any(|g| bonus.contains(g)) {
                format!("{} 필수. 클리어 보너스로 나옴", self.names(&must))
            } else {
                format!("{} 필수. 클리어 보너스엔 없음, 상점에서", self.names(&must))
            };
            // 여럿 떴으면 보너스로 먹을 것이 보이는 팩부터, 그다음은 공략 차례대로.
            // 못 고른 쪽은 다음 층에 간다.
            let first = stop.is_some_and(|s| s.best == floor);
            let sure = q.gifts.iter().filter(|g| bonus.contains(g)).count() as i32;
            let turn = q.packs.iter().position(|p| *p == id).unwrap_or(0) as i32;
            // 15층에서 대신 갈 팩은 제일 쉬운 것이 없을 때만.
            let first_choice = MUST + 100;
            let base = match stop {
                Some(s) if s.spare => PART_GOAL + 100,
                _ => first_choice,
            };
            return Some(Advice {
                rank: Rank::Pick,
                score: base + i32::from(first) * 50 + sure * 20 - turn,
                why,
                gifts,
            });
        }
        let pick = |list: &[GiftId]| -> Vec<GiftId> {
            let here = |g: &&GiftId| bonus.contains(g);
            list.iter().filter(here).copied().collect()
        };
        let hits = pick(&q.gifts);
        if !hits.is_empty() {
            return Some(Advice {
                rank: Rank::Pick,
                score: MUST + 100 * hits.len() as i32 + bonus.len() as i32,
                why: format!("{} 떴음", self.names(&hits)),
                gifts: hits,
            });
        }
        let next: Vec<GiftId> = self
            .stops(floor)
            .filter(|s| s.any)
            .flat_map(|s| pick(&s.gifts))
            .collect();
        (!next.is_empty()).then(|| Advice {
            rank: Rank::Extra,
            score: next.len() as i32,
            why: format!("차선. {}만 있음", self.names(&next)),
            gifts: next,
        })
    }

    /// 테마팩 하나. `bonus`는 클리어 보너스로 보이는 기프트.
    fn pack(&self, id: PackId, floor: u8, bonus: &[GiftId]) -> Option<Advice> {
        let hit = |list: &[u8]| list.is_empty() || list.contains(&floor);
        if let Some(a) = self
            .guide
            .avoid_packs
            .iter()
            .find(|a| a.pack == id && hit(&a.floors))
        {
            return Some(avoid(&a.why));
        }
        if let Some(q) = self.quarry(floor) {
            let only = q.packs.first().filter(|_| floor >= LAST);
            return self.hunted(&q, id, floor, bonus).or_else(|| {
                let best = &self.data.pack(*only?).name;
                Some(avoid(&format!("15층은 너무 어려움. {best} 권장")))
            });
        }
        let mut good: Vec<(i32, GiftId)> = bonus
            .iter()
            .filter_map(|g| self.gift(*g).map(|a| (a, *g)))
            .filter(|(a, _)| a.rank == Rank::Pick)
            .map(|(a, g)| (a.score, g))
            .collect();
        good.sort_by_key(|g| -g.0);
        let mut extra: i32 = good.iter().map(|(s, _)| s / 5).sum();
        // 필수 기프트를 확정으로 주는 팩은 그것만으로도 갈 만하다.
        if good.first().is_some_and(|g| g.0 >= MUST) {
            extra += 300;
        }

        let stop = self
            .stops(floor)
            .filter(|s| s.pack == Some(id))
            .filter(|s| {
                // 노리던 것을 다 얻었으면 다른 팩이 낫다. 정해진 층이면 그대로 간다.
                s.best == floor
                    || s.gifts.is_empty()
                    || s.gifts.iter().any(|g| !self.progress.owned.contains(g))
            })
            .max_by_key(|s| (!s.spare, s.best == floor));
        if let Some(s) = stop {
            let base = match (s.spare, i32::from(s.best.abs_diff(floor))) {
                (true, _) => 300,
                (false, 0) => 1000,
                (false, far) => 800 - far * 20,
            };
            let left: Vec<GiftId> = s
                .gifts
                .iter()
                .filter(|g| !self.progress.owned.contains(g))
                .copied()
                .collect();
            return Some(Advice {
                rank: Rank::Pick,
                score: base + extra,
                why: match (s.why.is_empty(), s.best == floor || s.spare) {
                    (false, _) => s.why.clone(),
                    (true, true) => self.names(&left),
                    (true, false) => format!("{}층 팩 · {}", s.best, self.names(&left)),
                },
                gifts: left,
            });
        }
        let bonus: Vec<GiftId> = good.iter().map(|g| g.1).collect();
        // "이 기프트가 뜬 팩이면 아무거나"인 층.
        let any = self.stops(floor).filter(|s| s.any);
        let hits: Vec<GiftId> = any
            .flat_map(|s| &s.gifts)
            .filter(|g| bonus.contains(g))
            .copied()
            .collect();
        if !hits.is_empty() {
            return Some(Advice {
                rank: Rank::Pick,
                score: 600 + extra,
                why: format!("이 층에서 노리는 {}", self.names(&hits)),
                gifts: hits,
            });
        }
        (!bonus.is_empty()).then(|| Advice {
            rank: Rank::Pick,
            score: extra,
            why: format!("클리어하면 {}", self.names(&bonus)),
            gifts: bonus,
        })
    }

    pub fn packs(&self, floor: u8, seen: &[(PackId, &[GiftId])]) -> Vec<Option<Advice>> {
        let mut out: Vec<_> = seen
            .iter()
            .map(|(p, bonus)| self.pack(*p, floor, bonus))
            .collect();
        let hunting = self.quarry(floor).is_some();
        if !hunting && !out.iter().flatten().any(|a| a.rank == Rank::Pick) {
            let wanted = |p: PackId| {
                self.data
                    .pack(p)
                    .gifts
                    .iter()
                    .filter(|g| self.gift(**g).is_some_and(|a| a.rank == Rank::Pick))
                    .count() as i32
            };
            let best = (0..seen.len())
                .filter(|&i| out[i].is_none() && !self.progress.has_visited(seen[i].0))
                .max_by_key(|&i| wanted(seen[i].0));
            if let Some(i) = best {
                let count = wanted(seen[i].0);
                out[i] = Some(Advice {
                    rank: Rank::Extra,
                    score: count,
                    gifts: Vec::new(),
                    why: if count > 0 {
                        format!("노릴 한정 기프트 {count}개")
                    } else if self.stops(floor).any(|s| s.any) {
                        "정해진 팩 없음. 덱에 맞는 팩 권장".into()
                    } else {
                        "공략 팩 안 보임. 새로고침 권장".into()
                    },
                });
            }
        }
        out
    }

    /// 판정에 나갈 수 있는 인격들. 편성을 아직 못 봤으면 공략의 편성으로 본다.
    /// `sanity`는 화면에서 읽은 수감자별 정신력.
    pub fn team(&self, sanity: &[Option<i8>; 12]) -> Team {
        let seen = &self.progress.lineup;
        let planned = || self.guide.members.iter().map(|m| m.identity).collect();
        let who: Vec<u16> = if seen.is_empty() {
            planned()
        } else {
            seen.clone()
        };
        let sinner = |i: u16| usize::from(self.data.identities[usize::from(i)].sinner);
        let members = who.into_iter().map(|i| (i, sanity[sinner(i)]));
        Team {
            members: members.collect(),
        }
    }

    /// 이벤트 선택지. `shown`은 화면에 보이는 선택지 번호.
    pub fn choices(&self, event: u16, shown: &[u16], team: &Team) -> Vec<Option<Advice>> {
        let mut out: Vec<Option<Advice>> = shown
            .iter()
            .map(|c| self.choice(event, *c, team, 0))
            .collect();
        if !out.iter().flatten().any(|a| a.rank == Rank::Pick) {
            let worth: Vec<i32> = shown
                .iter()
                .map(|c| self.chance_worth(event, *c, team, 0))
                .collect();
            let best = (0..shown.len())
                .filter(|&i| out[i].is_none())
                .max_by_key(|&i| (worth[i], std::cmp::Reverse(i)));
            // 다 똑같으면 권할 것이 없다.
            if let Some(i) = best.filter(|_| worth.iter().any(|w| *w != worth[0])) {
                let c = &self.data.events[usize::from(event)].choices[usize::from(shown[i])];
                out[i] = Some(Advice {
                    rank: Rank::Extra,
                    score: worth[i],
                    gifts: c.gifts.clone(),
                    why: if c.gifts.is_empty() {
                        "공략 외. 이 중 나음".into()
                    } else {
                        "공략 외. 받을 만함".into()
                    },
                });
            }
        }
        out
    }

    /// 공략에 없는 선택지를 골랐을 때 얻고 잃는 것을 이길 확률로 어림한 값.
    fn chance_worth(&self, event: u16, index: u16, team: &Team, depth: u8) -> i32 {
        let all = &self.data.events[usize::from(event)].choices;
        let c = &all[usize::from(index)];
        let side = |gifts: &[GiftId], text: &str| {
            let new = gifts.iter().filter(|g| !self.progress.owned.contains(g));
            let good = ["회복", "코스트", "증가", "+"];
            let bonus = good.iter().any(|w| text.contains(w)) && !text.contains("소멸");
            let harm = match odds::harm(self.data, team, text) {
                Harm::None => 0,
                Harm::Small => 10,
                Harm::Fight => 25,
                Harm::Hurt => 30,
                Harm::Death => 300,
            };
            new.map(|g| self.extra(*g)).sum::<i32>() + i32::from(bonus) * 15 - harm
        };
        let mut worth = side(&c.gifts, &c.result);
        if let Some(check) = &c.check {
            let win = odds::best(self.data, team, check).map_or(50, |o| o.middle());
            worth = (worth * win + side(&c.fail_gifts, &c.fail) * (100 - win)) / 100;
        }
        if c.more && depth < 3 {
            let next = (0..all.len())
                .filter(|&i| all[i].step == c.step + 1)
                .map(|i| self.chance_worth(event, i as u16, team, depth + 1))
                .max();
            worth += next.unwrap_or(0).max(0) * 9 / 10;
        }
        worth
    }

    fn choice(&self, event: u16, index: u16, team: &Team, depth: u8) -> Option<Advice> {
        let all = &self.data.events[usize::from(event)].choices;
        let c = &all[usize::from(index)];
        // 공략이 정해 준 답. 받을 것을 이미 다 가졌으면 따를 이유가 없다.
        let done = |a: &Answer| {
            let gifts = &all[usize::from(a.choice)].gifts;
            !gifts.is_empty() && gifts.iter().all(|g| self.progress.owned.contains(g))
        };
        let answers = || {
            let here = move |a: &&Answer| a.event == event && !done(a);
            self.guide.answers.iter().filter(here)
        };
        if let Some(a) = answers().find(|a| a.choice == index) {
            return Some(Advice {
                rank: Rank::Pick,
                score: 2000,
                gifts: c.gifts.clone(),
                why: a.why.clone(),
            });
        }
        // 공략이 이 단계에서 다른 것을 고르라고 했으면 기프트가 좋아 보여도 권하지 않는다.
        if answers().any(|a| a.step == c.step) {
            return None;
        }
        let best = |list: &[GiftId]| {
            list.iter()
                .filter_map(|g| Some((self.gift(*g)?, *g)))
                .max_by_key(|(a, _)| match a.rank {
                    Rank::Avoid => 5000,
                    _ => a.score,
                })
        };
        let win = best(&c.gifts);
        let lose = best(&c.fail_gifts);
        if let Some((a, g)) = win.iter().chain(&lose).find(|(a, _)| a.rank == Rank::Avoid) {
            return Some(avoid(&format!("{}: {}", self.data.gift(*g).name, a.why)));
        }
        let mut found = match (&win, &lose) {
            (Some((a, g)), lose) => {
                let odds = c.check.as_ref().map(|k| {
                    let best = odds::best(self.data, team, k);
                    best.map_or(0, |o| o.middle())
                });
                // 판정에 져도 쓸 만한 것을 받거나 판정이 없으면 언제나 받는다.
                let sure = match (odds, lose) {
                    (None, _) => 100,
                    (Some(1..), Some(_)) => 100,
                    (Some(win), _) => win,
                };
                Some(Advice {
                    rank: Rank::Pick,
                    // 받을 확률이 높거나 여러 개를 주면 조금 먼저.
                    score: a.score + sure * 30 / 100 + c.gifts.len() as i32,
                    gifts: vec![*g],
                    why: a.why.clone(),
                })
            }
            (None, Some((a, g))) => Some(Advice {
                rank: Rank::Pick,
                score: a.score / 2,
                gifts: vec![*g],
                why: format!("판정 실패 시 획득. {}", a.why),
            }),
            (None, None) => None,
        };
        // 다음 선택지가 있으면 거기서 받을 것도 조금 깎아서 셈에 넣는다.
        if c.more && depth < 3 {
            let next = (0..all.len())
                .filter(|&i| all[i].step == c.step + 1)
                .filter_map(|i| self.choice(event, i as u16, team, depth + 1))
                .filter(|a| a.rank == Rank::Pick)
                .max_by_key(|a| a.score);
            if let Some(n) = next {
                let score = n.score * 9 / 10;
                if found.as_ref().is_none_or(|f| f.score < score) {
                    found = Some(Advice {
                        rank: Rank::Pick,
                        score,
                        why: format!("다음 선택에서 {}", n.why),
                        gifts: n.gifts,
                    });
                }
            }
        }
        found
    }

    /// "ㄱ·ㄴ 외 2개"
    pub fn names(&self, gifts: &[GiftId]) -> String {
        let shown: Vec<&str> = gifts
            .iter()
            .take(2)
            .map(|g| self.data.gift(*g).name.as_str())
            .collect();
        match gifts.len() {
            0..=2 => shown.join("·"),
            n => format!("{} 외 {}개", shown.join("·"), n - 2),
        }
    }
}

fn avoid(why: &str) -> Advice {
    Advice {
        rank: Rank::Avoid,
        score: -1,
        gifts: Vec::new(),
        why: if why.is_empty() {
            "공략에서 피하라고 함".into()
        } else {
            why.to_owned()
        },
    }
}

/// 편성에 맞는 공략 후보.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fit {
    pub guide: usize,
    /// (맞은 핵심 인격, 전체 핵심 인격)
    pub core: (u8, u8),
    /// (맞은 인격, 전체 인격)
    pub all: (u8, u8),
    /// (무리에 드는 인격, 필요한 수). 그런 조건이 없는 덱은 둘 다 0이다.
    pub crowd: (u8, u8),
}

impl Fit {
    /// 이 덱이라고 봐도 되는지. 핵심이 반은 있고 무리도 찼다.
    pub fn is_deck(&self) -> bool {
        self.crowded() && self.core.0 > 0 && self.core.0 * 2 >= self.core.1
    }
    pub fn crowded(&self) -> bool {
        self.crowd.0 >= self.crowd.1
    }
}

/// 편성 12명과 겹치는 순서로 공략 셋. 핵심 인격이 먼저다.
pub fn suggest(data: &Data, lineup: &[u16]) -> Vec<Fit> {
    let mut fits: Vec<Fit> = data
        .guides
        .iter()
        .enumerate()
        .map(|(guide, g)| {
            let count = |core_only: bool| {
                let mut hit = (0, 0);
                for m in g.members.iter().filter(|m| m.core || !core_only) {
                    hit.1 += 1;
                    hit.0 += u8::from(lineup.contains(&m.identity));
                }
                hit
            };
            Fit {
                guide,
                core: count(true),
                all: count(false),
                crowd: g.crowd.as_ref().map_or((0, 0), |(start, need)| {
                    let title = |i: &&u16| &data.identities[usize::from(**i)].title;
                    let hit = lineup.iter().filter(|i| title(i).starts_with(start));
                    (hit.count() as u8, *need)
                }),
            }
        })
        .collect();
    // 무리가 안 찬 덱은 맨 뒤. 핵심이 다 있는 공략이 맨 앞, 그다음 핵심 비율, 그다음 겹치는 수.
    fits.sort_by_key(|f| {
        let ratio = u32::from(f.core.0) * 100 / u32::from(f.core.1.max(1));
        std::cmp::Reverse((f.crowded(), ratio, f.all.0))
    });
    fits.truncate(3);
    fits
}

/// 11층부터는 익스트림 팩만, 그 전에는 일반 팩만 나온다. 이름이 비슷할 때 거르는 데 쓴다.
pub fn appears(data: &Data, pack: PackId, floor: u8) -> bool {
    (data.pack(pack).kind == PackKind::Extreme) == (floor > 10)
}
