//! 이번 등반에서 어디까지 왔고 무엇을 얻었는지. 화면에서 본 대로 채우고, 틀리면 사용자가 고친다.

use std::fmt::Write;

use crate::data::{Data, GiftId, PackId};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Progress {
    /// 고른 공략 번호.
    pub guide: Option<usize>,
    /// 사용자가 직접 골랐다. 아니면 편성을 보고 앱이 정한 것이다.
    pub by_hand: bool,
    /// 고른 관측 세트 번호.
    pub plan: Option<u8>,
    /// 0이면 아직 시작 전.
    pub floor: u8,
    /// 층마다 고른 팩.
    pub visited: Vec<(u8, PackId)>,
    /// 지금 층의 팩을 고를 때 본 클리어 보너스. 못 봤으면 비어 있다.
    pub bonus: Vec<GiftId>,
    /// 이 층의 팩을 고르는 화면에 있던 것. 못 봤으면 비어 있다. 저장하지 않는다.
    pub offered: Vec<PackId>,
    pub owned: Vec<GiftId>,
    /// 편성에서 읽은 인격.
    pub lineup: Vec<u16>,
    /// 교체 화면에서 본 수감자별 스킬 개수.
    pub skills: Vec<(u8, [u8; 3])>,
    /// 4단계를 전부 합성할지. 사용자가 공략과 다르게 정했을 때만 있다.
    pub fuse_all: Option<bool>,
}

impl Progress {
    /// 이미 등반 중인지. 던전 입장 화면이 나왔는데 이러면 옛 등반의 기록이다.
    pub fn started(&self) -> bool {
        self.floor > 0 || !self.owned.is_empty() || !self.visited.is_empty()
    }

    pub fn has_visited(&self, pack: PackId) -> bool {
        self.visited
            .iter()
            .any(|(f, p)| *p == pack && *f < self.floor)
    }

    /// 화면에서 층 번호를 봤다. 한 층 넘게 건너뛰거나 되돌아가는 것은 대개 잘못 읽은 것이라 무시한다.
    pub fn at_floor(&mut self, floor: u8) {
        if !self.is_odd(floor) {
            self.go(floor);
        }
    }

    /// `at_floor`가 그대로 받아들이지 않을 층인지. 이런 층은 한 번 더 보고 `jump`한다.
    pub fn is_odd(&self, floor: u8) -> bool {
        self.floor != 0 && floor != self.floor && floor != self.floor + 1
    }

    /// 두 번 봐도 이 층이다. 1층이면 새 등반이다.
    pub fn jump(&mut self, floor: u8) {
        if floor == 1 && self.floor > 1 {
            self.restart();
        }
        self.go(floor);
    }

    /// 층을 잘못 알고 있었다. 새 등반이 아니니 그 뒤 층에 적은 것만 지운다.
    pub fn back_to(&mut self, floor: u8) {
        self.visited.retain(|(f, _)| *f <= floor);
        self.go(floor);
    }

    fn go(&mut self, floor: u8) {
        if floor != self.floor {
            self.bonus.clear();
            self.offered.clear();
        }
        self.floor = floor;
    }

    /// 새 등반을 시작한다. 편성만 이어서 쓴다.
    pub fn restart(&mut self) {
        *self = Progress {
            lineup: std::mem::take(&mut self.lineup),
            ..Progress::default()
        };
    }

    pub fn picked(&mut self, pack: PackId) {
        let floor = self.floor;
        self.visited.retain(|(f, _)| *f != floor);
        self.visited.push((floor, pack));
    }

    pub fn has(&mut self, gift: GiftId) -> bool {
        let fresh = !self.owned.contains(&gift);
        if fresh {
            self.owned.push(gift);
        }
        fresh
    }

    /// 새로 얻었다. 합성으로 얻은 것이면 재료는 없어진다.
    pub fn gained(&mut self, data: &Data, gift: GiftId, by_fusing: bool) -> bool {
        if by_fusing {
            let recipe = &data.gift(gift).recipe;
            self.owned.retain(|g| !recipe.contains(g));
        }
        self.has(gift)
    }

    pub fn has_skills(&mut self, sinner: u8, counts: [u8; 3]) {
        self.skills.retain(|s| s.0 != sinner);
        self.skills.push((sinner, counts));
    }

    pub fn toggle(&mut self, gift: GiftId) {
        if !self.has(gift) {
            self.owned.retain(|g| *g != gift);
        }
    }

    /// 데이터가 바뀌면 번호도 바뀌므로 이름으로 적는다.
    pub fn to_text(&self, data: &Data) -> String {
        let mut out = String::new();
        if let Some(g) = self.guide.and_then(|g| data.guides.get(g)) {
            let _ = writeln!(out, "공략\t{}\t{}", g.deck, g.level);
        }
        if self.by_hand {
            out.push_str("직접\n");
        }
        if let Some(p) = self.plan {
            let _ = writeln!(out, "안\t{p}");
        }
        let _ = writeln!(out, "층\t{}", self.floor);
        for (floor, pack) in &self.visited {
            let _ = writeln!(out, "팩\t{floor}\t{}", data.pack(*pack).name);
        }
        for gift in &self.bonus {
            let _ = writeln!(out, "보너스\t{}", data.gift(*gift).name);
        }
        for gift in &self.owned {
            let _ = writeln!(out, "기프트\t{}", data.gift(*gift).name);
        }
        for id in &self.lineup {
            let i = &data.identities[usize::from(*id)];
            let _ = writeln!(out, "인격\t{}\t{}", i.title, i.sinner);
        }
        for (sinner, [a, b, c]) in &self.skills {
            let _ = writeln!(out, "스킬\t{sinner}\t{a}\t{b}\t{c}");
        }
        if let Some(all) = self.fuse_all {
            let _ = writeln!(out, "합성\t{}", u8::from(all));
        }
        out
    }

    /// 없어진 이름은 조용히 뺀다.
    pub fn from_text(text: &str, data: &Data) -> Self {
        let mut p = Self::default();
        for line in text.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            match cells[..] {
                ["공략", deck, level] => {
                    p.guide = data
                        .guides
                        .iter()
                        .position(|g| g.deck == deck && g.level == level);
                }
                ["직접"] => p.by_hand = true,
                ["안", n] => p.plan = n.parse().ok(),
                ["층", n] => p.floor = n.parse().unwrap_or(0),
                ["팩", floor, name] => {
                    if let (Ok(f), Some(id)) = (floor.parse(), data.pack_id(name)) {
                        p.visited.push((f, id));
                    }
                }
                ["보너스", name] => p.bonus.extend(data.gift_id(name)),
                ["기프트", name] => p.owned.extend(data.gift_id(name)),
                ["인격", title, sinner] => p.lineup.extend(
                    data.identities
                        .iter()
                        .position(|i| i.title == title && i.sinner.to_string() == sinner)
                        .map(|i| i as u16),
                ),
                ["스킬", sinner, a, b, c] => {
                    let n = |t: &str| t.parse::<u8>().ok();
                    if let (Some(s), Some(a), Some(b), Some(c)) = (n(sinner), n(a), n(b), n(c)) {
                        p.has_skills(s, [a, b, c]);
                    }
                }
                ["합성", all] => p.fuse_all = Some(all == "1"),
                _ => {}
            }
        }
        if p.guide.is_none() {
            p.plan = None;
            p.by_hand = false;
        }
        p
    }
}
