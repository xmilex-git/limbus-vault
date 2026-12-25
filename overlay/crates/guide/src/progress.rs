//! 이번 등반에서 어디까지 왔고 무엇을 얻었는지. 화면에서 본 대로 채우고, 틀리면 사용자가 고친다.

use std::fmt::Write;

use crate::data::{Data, GiftId, PackId};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Progress {
    /// 고른 공략 번호.
    pub guide: Option<usize>,
    /// 고른 관측 세트 번호.
    pub plan: Option<u8>,
    /// 0이면 아직 시작 전.
    pub floor: u8,
    /// 층마다 고른 팩.
    pub visited: Vec<(u8, PackId)>,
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
            self.floor = floor;
        }
    }

    /// `at_floor`가 그대로 받아들이지 않을 층인지. 이런 층은 한 번 더 보고 `jump`한다.
    pub fn is_odd(&self, floor: u8) -> bool {
        self.floor != 0 && floor != self.floor && floor != self.floor + 1
    }

    /// 두 번 봐도 이 층이다. 1층이면 새 등반이라 옛 기록을 돌려준다.
    pub fn jump(&mut self, floor: u8) -> Option<Progress> {
        let old = (floor == 1 && self.floor > 1).then(|| self.restart());
        self.floor = floor;
        old
    }

    /// 새 등반을 시작한다. 편성만 이어서 쓴다.
    pub fn restart(&mut self) -> Progress {
        let fresh = Progress {
            lineup: self.lineup.clone(),
            ..Progress::default()
        };
        std::mem::replace(self, fresh)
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
        if let Some(p) = self.plan {
            let _ = writeln!(out, "안\t{p}");
        }
        let _ = writeln!(out, "층\t{}", self.floor);
        for (floor, pack) in &self.visited {
            let _ = writeln!(out, "팩\t{floor}\t{}", data.pack(*pack).name);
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
                ["안", n] => p.plan = n.parse().ok(),
                ["층", n] => p.floor = n.parse().unwrap_or(0),
                ["팩", floor, name] => {
                    if let (Ok(f), Some(id)) = (floor.parse(), data.pack_id(name)) {
                        p.visited.push((f, id));
                    }
                }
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
        }
        p
    }

    /// 등반 기록 한 줄: 시각, 공략, 도달한 층, 팩들, 기프트들.
    pub fn summary(&self, data: &Data, when: &str) -> String {
        let guide = self
            .guide
            .and_then(|g| data.guides.get(g))
            .map_or(String::new(), |g| format!("{} - {}", g.deck, g.level));
        let packs: Vec<&str> = self
            .visited
            .iter()
            .map(|(_, p)| data.pack(*p).name.as_str())
            .collect();
        let gifts: Vec<&str> = self
            .owned
            .iter()
            .map(|g| data.gift(*g).name.as_str())
            .collect();
        format!(
            "{when}\t{guide}\t{}\t{}\t{}",
            self.floor,
            packs.join(";"),
            gifts.join(";")
        )
    }
}
