//! 지금 보이는 선택지 중 무엇을 고르면 좋은지 정한다.
//!
//! 순서는 피하기 > 필수 > 필수 합성 재료 > 합성 재료 > 노릴 기프트다. 공략에 있는 것이 하나도
//! 안 보일 때만 키워드와 등급으로 공략 밖의 것을 권한다.

use crate::data::{Answer, Craft, Data, GiftId, Guide, PackId, PackKind, Stop};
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
            PART.. => Tier::A,
            _ => Tier::B,
        }
    }
}

const MUST: i32 = 1000;
const MUST_PART: i32 = 800;
const PART: i32 = 500;
const WANT: i32 = 400;

/// 꼭 떠야 하는 기프트를 찾는 층에서 지금 할 일.
#[derive(Clone, PartialEq, Debug)]
pub enum Hunt {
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
        if let Some((to, must)) = self.part_of(id) {
            let name = &self.data.gift(to).name;
            let score = if must { MUST_PART } else { PART };
            return pick(score, format!("{name} 재료")).map(|a| Advice {
                gifts: vec![to],
                ..a
            });
        }
        if let Some(w) = want {
            return pick(WANT, says(&w.why, "있으면 좋은 기프트"));
        }
        if let Some(c) = craft {
            return pick(WANT, says(&c.why, "합성 목표 기프트"));
        }
        let stop = self
            .stops(self.progress.floor)
            .find(|s| s.gifts.contains(&id))?;
        pick(WANT, says(&stop.why, "이 층에서 노리는 기프트"))
    }

    /// 여러 기프트 중 고르기. 공략 것이 하나도 없으면 공략 밖에서 하나 권한다.
    pub fn gifts(&self, ids: &[GiftId]) -> Vec<Option<Advice>> {
        let mut out: Vec<_> = ids.iter().map(|g| self.gift(*g)).collect();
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

    fn extra(&self, id: GiftId) -> i32 {
        let gift = self.data.gift(id);
        let keyword = match self.guide.keywords.iter().position(|k| *k == gift.keyword) {
            Some(i) => 60 - 5 * i as i32,
            None if gift.keyword == "범용" => 25,
            None => 0,
        };
        keyword + i32::from(gift.grade) * 10
    }

    fn plan_ok(&self, plan: Option<u8>) -> bool {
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
    fn part_of(&self, id: GiftId) -> Option<(GiftId, bool)> {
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

    /// 이 층에서 하나는 떠야 하는 기프트들. 이미 얻었으면 비어 있다.
    pub fn needed(&self, floor: u8) -> &[GiftId] {
        let owned = &self.progress.owned;
        self.guide
            .stops
            .iter()
            .filter(|s| s.floors.contains(&floor) && self.plan_ok(s.plan))
            .map(|s| s.need.as_slice())
            .find(|n| !n.is_empty() && !n.iter().any(|g| owned.contains(g)))
            .unwrap_or_default()
    }

    /// 보이는 팩을 다 봤을 때 무엇을 할지. `left`는 남은 새로고침이고 모르면 `None`.
    pub fn hunt(&self, floor: u8, seen: &[(PackId, &[GiftId])], left: Option<u8>) -> Option<Hunt> {
        let needed = self.needed(floor);
        let found: Vec<GiftId> = needed
            .iter()
            .filter(|g| seen.iter().any(|(_, bonus)| bonus.contains(g)))
            .copied()
            .collect();
        match (needed, found.is_empty(), left) {
            ([], ..) => None,
            (_, false, _) => Some(Hunt::Found(found)),
            (_, _, Some(0)) => Some(Hunt::Reset),
            _ => Some(Hunt::Refresh),
        }
    }

    /// 꼭 떠야 하는 것을 찾는 중의 팩 하나. 나머지 코스트 기프트는 차선일 뿐이다.
    fn hunted(&self, floor: u8, bonus: &[GiftId]) -> Option<Advice> {
        let pick = |list: &[GiftId]| -> Vec<GiftId> {
            let here = |g: &&GiftId| bonus.contains(g);
            list.iter().filter(here).copied().collect()
        };
        let hits = pick(self.needed(floor));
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
        if !self.needed(floor).is_empty() {
            return self.hunted(floor, bonus);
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
        let hunting = !self.needed(floor).is_empty();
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

    /// 이벤트 선택지. `shown`은 화면에 보이는 선택지 번호.
    pub fn choices(&self, event: u16, shown: &[u16]) -> Vec<Option<Advice>> {
        let mut out: Vec<Option<Advice>> =
            shown.iter().map(|c| self.choice(event, *c, 0)).collect();
        if !out.iter().flatten().any(|a| a.rank == Rank::Pick) {
            let gifts = |c: u16| {
                let c = &self.data.events[usize::from(event)].choices[usize::from(c)];
                c.gifts
                    .iter()
                    .filter(|g| !self.progress.owned.contains(g))
                    .map(|g| self.extra(*g))
                    .max()
            };
            let best = (0..shown.len())
                .filter(|&i| out[i].is_none())
                .filter_map(|i| Some((gifts(shown[i])?, i)))
                .max();
            if let Some((score, i)) = best {
                let c = &self.data.events[usize::from(event)].choices[usize::from(shown[i])];
                out[i] = Some(Advice {
                    rank: Rank::Extra,
                    score,
                    gifts: c.gifts.clone(),
                    why: "공략 외. 받을 만함".into(),
                });
            }
        }
        out
    }

    fn choice(&self, event: u16, index: u16, depth: u8) -> Option<Advice> {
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
                let safe = c.check.is_empty() || lose.is_some();
                Some(Advice {
                    rank: Rank::Pick,
                    // 판정에 져도 받거나 판정이 없으면 조금 먼저. 여러 개를 주면 그것도 조금 먼저.
                    score: a.score + if safe { 30 } else { 0 } + c.gifts.len() as i32,
                    gifts: vec![*g],
                    why: if c.check.is_empty() {
                        "바로 획득".into()
                    } else if let Some((_, l)) = lose.as_ref().filter(|l| l.1 != *g) {
                        format!("{} 판정, 지면 {}", c.check, self.data.gift(*l).name)
                    } else if safe {
                        "판정 실패해도 획득".into()
                    } else {
                        format!("{} 판정", c.check)
                    },
                })
            }
            (None, Some((a, g))) => Some(Advice {
                rank: Rank::Pick,
                score: a.score / 2,
                gifts: vec![*g],
                why: "판정 실패 시 획득".into(),
            }),
            (None, None) => None,
        };
        // 다음 선택지가 있으면 거기서 받을 것도 조금 깎아서 셈에 넣는다.
        if c.more && depth < 3 {
            let next = (0..all.len())
                .filter(|&i| all[i].step == c.step + 1)
                .filter_map(|i| self.choice(event, i as u16, depth + 1))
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
            }
        })
        .collect();
    // 핵심이 다 있는 공략이 맨 앞, 그다음 핵심 비율, 그다음 겹치는 수.
    fits.sort_by_key(|f| {
        let ratio = u32::from(f.core.0) * 100 / u32::from(f.core.1.max(1));
        std::cmp::Reverse((ratio == 100, ratio, f.all.0))
    });
    fits.truncate(3);
    fits
}

/// 11층부터는 익스트림 팩만, 그 전에는 일반 팩만 나온다. 이름이 비슷할 때 거르는 데 쓴다.
pub fn appears(data: &Data, pack: PackId, floor: u8) -> bool {
    (data.pack(pack).kind == PackKind::Extreme) == (floor > 10)
}
