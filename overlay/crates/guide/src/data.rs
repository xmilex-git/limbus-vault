//! 앱이 쓰는 데이터의 모양. 앱은 [`crate::db`]로 읽는다.
//!
//! 묶는 도구는 보관함의 표를 한 줄에 한 기록인 글로 모아 [`Data::parse`]로 검사한다. 칸은 탭,
//! 목록은 `;`로 나누고 첫 글자가 기록의 종류다. 이름은 여기서 번호로 바꿔 두어 추천할 때 글자를
//! 비교하지 않는다.

use std::collections::HashMap;

/// 앱이 읽을 수 있는 묶음 형식. 앱보다 큰 번호면 앱을 새로 받아야 한다.
pub const FORMAT: u32 = 4;
/// 앱의 옛 이름. 이미 나간 앱이 새 묶음을 알아보게 그대로 둔다.
const MAGIC: &str = "geodeon";

pub type GiftId = u16;
pub type PackId = u16;

pub struct Gift {
    pub name: String,
    /// 1~5, EX는 6.
    pub grade: u8,
    pub keyword: String,
    pub packs: Vec<PackId>,
    pub recipe: Vec<GiftId>,
    /// 노트의 한 줄 효과. 없으면 빈 글.
    pub effect: String,
    /// 상점에 나온다.
    pub sold: bool,
    /// 11층부터만 나온다.
    pub extreme: bool,
}

pub struct Pack {
    pub name: String,
    pub kind: PackKind,
    /// 하드에서 나오는 층 (1~5). 익스트림 팩은 비어 있다.
    pub floors: Vec<u8>,
    pub gifts: Vec<GiftId>,
}

impl Pack {
    /// 이 층에 나올 수 있는지. 6층부터는 하드 팩이 다 섞여 나온다.
    pub fn comes(&self, floor: u8) -> bool {
        match floor {
            0..=5 => self.floors.contains(&floor),
            6..=10 => self.kind != PackKind::Extreme,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackKind {
    Normal,
    Hidden,
    Extreme,
}

impl PackKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "일반",
            Self::Hidden => "히든",
            Self::Extreme => "익스트림",
        }
    }
    pub fn from_name(name: &str) -> Self {
        match name {
            "히든" => Self::Hidden,
            "익스트림" => Self::Extreme,
            _ => Self::Normal,
        }
    }
}

/// 죄악 속성.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sin {
    Wrath,
    Lust,
    Sloth,
    Gluttony,
    Gloom,
    Pride,
    Envy,
}

impl Sin {
    pub const ALL: [Self; 7] = [
        Self::Wrath,
        Self::Lust,
        Self::Sloth,
        Self::Gluttony,
        Self::Gloom,
        Self::Pride,
        Self::Envy,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Wrath => "분노",
            Self::Lust => "색욕",
            Self::Sloth => "나태",
            Self::Gluttony => "탐식",
            Self::Gloom => "우울",
            Self::Pride => "오만",
            Self::Envy => "질투",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// 선택지 판정. 고른 인격이 스킬 하나의 코인을 던져 목표치 이상이면 이긴다.
#[derive(Clone, PartialEq, Debug)]
pub struct Check {
    /// 유리한 속성.
    pub sins: Vec<Sin>,
    /// 유리한 속성 스킬의 목표치.
    pub need: u8,
    /// 그 밖의 스킬의 목표치.
    pub other: u8,
    /// 특정 인격만 받는 보정. (인격 번호, 더하는 값)
    pub bonus: Vec<(u16, i8)>,
}

impl Check {
    /// `분노/오만 16`이나 `색욕 14(18)`. 괄호가 없으면 다른 속성의 목표치는 두 배다.
    fn parse(text: &str) -> Option<Self> {
        let (sins, need) = text.split_once(' ')?;
        let (need, other) = match need.split_once('(') {
            Some((n, o)) => (n.parse().ok()?, o.strip_suffix(')')?.parse().ok()?),
            None => (need.parse().ok()?, need.parse::<u8>().ok()?.checked_mul(2)?),
        };
        Some(Self {
            sins: sins.split('/').map(Sin::from_name).collect::<Option<_>>()?,
            need,
            other,
            bonus: Vec::new(),
        })
    }
}

/// `나태·탐식 12 이상`
impl std::fmt::Display for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, s) in self.sins.iter().enumerate() {
            write!(f, "{}{}", if i > 0 { "·" } else { "" }, s.name())?;
        }
        write!(f, " {}", self.need)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Coins {
    pub base: u8,
    pub coin: i8,
    pub count: u8,
}

impl Coins {
    /// `4+7x1`
    fn parse(text: &str) -> Option<Self> {
        let sign = text.find(['+', '-'])?;
        let (coin, count) = text[sign..].split_once('x')?;
        Some(Self {
            base: text[..sign].parse().ok()?,
            coin: coin.parse().ok()?,
            count: count.parse().ok()?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Skill {
    pub sin: Sin,
    /// 4동기화와 3동기화.
    pub coins: [Coins; 2],
}

impl Skill {
    /// `우울 4+7x1|3+7x1`. 두 동기화가 같으면 하나만 적는다.
    fn parse(text: &str) -> Option<Self> {
        let (sin, coins) = text.split_once(' ')?;
        let (four, three) = coins.split_once('|').unwrap_or((coins, coins));
        Some(Self {
            sin: Sin::from_name(sin)?,
            coins: [Coins::parse(four)?, Coins::parse(three)?],
        })
    }
}

pub struct Event {
    pub name: String,
    pub packs: Vec<PackId>,
    pub first_line: String,
    pub choices: Vec<Choice>,
}

pub struct Choice {
    pub step: u8,
    pub text: String,
    pub check: Option<Check>,
    pub gifts: Vec<GiftId>,
    pub result: String,
    pub fail_gifts: Vec<GiftId>,
    pub fail: String,
    /// 고르면 선택지가 한 번 더 나온다.
    pub more: bool,
}

pub struct Identity {
    /// 화면에 보이는 이름 (수감자 이름 제외).
    pub title: String,
    pub sinner: u8,
    /// 공격 스킬 1~3.
    pub skills: Vec<Skill>,
}

impl Identity {
    /// 줄이지 않은 공식명. 파일 이름에 못 쓰는 글자라 바꿔 둔 쌍점은 되돌린다.
    pub fn name(&self) -> String {
        let sinner = SINNERS.get(usize::from(self.sinner)).copied();
        format!("{} {}", self.shown_title(), sinner.unwrap_or(""))
    }

    /// 수감자 이름을 뺀 앞부분.
    pub fn shown_title(&self) -> String {
        self.title.replace('：', ":")
    }
}

/// 편성 화면에 놓이는 차례.
pub const SINNERS: [&str; 12] = [
    "이상",
    "파우스트",
    "돈키호테",
    "료슈",
    "뫼르소",
    "홍루",
    "히스클리프",
    "이스마엘",
    "로쟈",
    "싱클레어",
    "오티스",
    "그레고르",
];

pub struct Guide {
    pub deck: String,
    pub level: String,
    pub keywords: Vec<String>,
    pub start_keyword: String,
    pub start_gifts: Vec<GiftId>,
    pub notes: Vec<String>,
    pub members: Vec<Member>,
    pub plans: Vec<Plan>,
    pub stops: Vec<Stop>,
    pub avoid_packs: Vec<AvoidPack>,
    pub wants: Vec<Want>,
    pub crafts: Vec<Craft>,
    pub avoid_gifts: Vec<(GiftId, String)>,
    pub avoid_crafts: Vec<Craft>,
    pub answers: Vec<Answer>,
    /// 덱 키워드 4단계를 다 합성하는 덱인지. 아니면 공략에 적힌 것만 만든다.
    pub fuse_all: bool,
    /// 덱 키워드 기프트를 보이는 대로 사는 덱인지.
    pub buy_all: bool,
    /// 이 말로 시작하는 인격이 편성에 이만큼 있어야 이 덱이다. 핵심 한 명은 다른 덱에도 자주
    /// 끼는 덱에 쓴다.
    pub crowd: Option<(String, u8)>,
}

pub struct Member {
    pub identity: u16,
    pub skill: String,
    pub bench: bool,
    pub core: bool,
}

impl Member {
    /// `1-0-5` → 스킬마다의 개수. 언제나 여섯 개다.
    pub fn goal(&self) -> Option<[u8; 3]> {
        let mut cells = self.skill.split('-').map(|c| c.trim().parse().ok());
        let goal = [cells.next()??, cells.next()??, cells.next()??];
        (cells.next().is_none() && goal.iter().sum::<u8>() == 6).then_some(goal)
    }
}

/// 관측 세트 하나. 1안·2안처럼 갈리면 여러 개다.
pub struct Plan {
    pub name: String,
    pub observe: Vec<GiftId>,
    pub why: String,
}

/// 공략이 들르는 테마팩 한 칸.
pub struct Stop {
    pub floors: Vec<u8>,
    pub best: u8,
    pub pack: Option<PackId>,
    /// 아무 팩이나 되는 칸.
    pub any: bool,
    /// 대신 갈 수 있는 팩.
    pub spare: bool,
    pub plan: Option<u8>,
    pub gifts: Vec<GiftId>,
    pub why: String,
    /// 이 중 하나는 떠야 한다. 안 뜨면 새로고침하고, 다 써도 없으면 던전에 다시 들어간다.
    pub need: Vec<GiftId>,
}

impl Stop {
    pub fn name<'a>(&self, data: &'a Data) -> &'a str {
        match self.pack {
            Some(p) => &data.pack(p).name,
            None if self.need.is_empty() => "덱에 맞는 팩",
            None => "코스트 기프트가 뜬 팩",
        }
    }
}

pub struct AvoidPack {
    pub pack: PackId,
    pub floors: Vec<u8>,
    pub why: String,
}

pub struct Want {
    pub gift: GiftId,
    pub must: bool,
    pub why: String,
}

pub struct Craft {
    pub to: GiftId,
    pub must: bool,
    pub plan: Option<u8>,
    pub why: String,
}

pub struct Answer {
    pub event: u16,
    pub step: u8,
    pub choice: u16,
    pub why: String,
}

pub struct Data {
    pub version: String,
    pub icons: String,
    pub notes: String,
    pub gifts: Vec<Gift>,
    pub packs: Vec<Pack>,
    pub events: Vec<Event>,
    pub identities: Vec<Identity>,
    pub guides: Vec<Guide>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    /// 앱이 모르는 새 형식.
    Newer,
    Broken(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Newer => f.write_str("앱보다 새로운 데이터 형식"),
            Self::Broken(why) => f.write_str(why),
        }
    }
}

/// FNV-1a. 내용이 바뀌었거나 덜 받았는지만 보면 되므로 이걸로 충분하다.
pub fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

/// 첫 줄. 이것만 봐도 새 데이터인지 안다.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Header<'a> {
    pub format: u32,
    pub version: &'a str,
    /// 아이콘 묶음과 공략 글 묶음의 버전.
    pub icons: &'a str,
    pub notes: &'a str,
}

pub fn header(text: &str) -> Option<Header<'_>> {
    let mut cells = text.lines().next()?.split('\t');
    (cells.next()? == MAGIC).then_some(())?;
    Some(Header {
        format: cells.next()?.parse().ok()?,
        version: cells.next()?,
        icons: cells.next()?,
        notes: cells.next()?,
    })
}

struct Row<'a> {
    line: usize,
    cells: Vec<&'a str>,
}

impl<'a> Row<'a> {
    fn cell(&self, i: usize) -> &'a str {
        self.cells.get(i).copied().unwrap_or("")
    }
    fn text(&self, i: usize) -> String {
        self.cell(i).to_owned()
    }
    fn yes(&self, i: usize) -> bool {
        self.cell(i) == "1"
    }
    fn list(&self, i: usize) -> impl Iterator<Item = &'a str> + use<'a> {
        self.cell(i).split(';').filter(|s| !s.is_empty())
    }
    fn broken(&self, why: impl std::fmt::Display) -> LoadError {
        LoadError::Broken(format!("{}번째 줄: {why}", self.line))
    }
    fn number(&self, i: usize) -> Result<u8, LoadError> {
        self.cell(i)
            .parse()
            .map_err(|_| self.broken(format_args!("숫자 아님 「{}」", self.cell(i))))
    }
    fn numbers(&self, i: usize) -> Result<Vec<u8>, LoadError> {
        self.list(i)
            .map(|s| s.parse().map_err(|_| self.broken("층 번호 이상")))
            .collect()
    }
    fn find(&self, names: &HashMap<&str, u16>, name: &str) -> Result<u16, LoadError> {
        names
            .get(name)
            .copied()
            .ok_or_else(|| self.broken(format_args!("모르는 이름 「{name}」")))
    }
    fn ids(&self, names: &HashMap<&str, u16>, i: usize) -> Result<Vec<u16>, LoadError> {
        self.list(i).map(|n| self.find(names, n)).collect()
    }
}

impl Data {
    pub fn parse(text: &str) -> Result<Self, LoadError> {
        let head =
            header(text).ok_or_else(|| LoadError::Broken("메피스토펠레스 데이터 아님".into()))?;
        if head.format > FORMAT {
            return Err(LoadError::Newer);
        }
        if text.lines().next_back() != Some("END") {
            return Err(LoadError::Broken("파일이 중간에 끊김".into()));
        }
        let rows: Vec<Row> = text
            .lines()
            .enumerate()
            .skip(1)
            .map(|(i, l)| Row {
                line: i + 1,
                cells: l.split('\t').collect(),
            })
            .collect();
        let index = |kind: &str| -> HashMap<&str, u16> {
            rows.iter()
                .filter(|r| r.cell(0) == kind)
                .enumerate()
                .map(|(i, r)| (r.cell(1), i as u16))
                .collect()
        };
        let (gift_ids, pack_ids, event_ids) = (index("G"), index("P"), index("E"));
        // 인격은 같은 이름이 여러 수감자에게 있어 「인격 수감자」로 찾는다.
        let full: Vec<String> = rows
            .iter()
            .filter(|r| r.cell(0) == "I")
            .map(|r| format!("{} {}", r.cell(1), r.cell(2)))
            .collect();
        let identity_ids: HashMap<&str, u16> = full
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), i as u16))
            .collect();

        let mut data = Data {
            version: head.version.to_owned(),
            icons: head.icons.to_owned(),
            notes: head.notes.to_owned(),
            gifts: Vec::with_capacity(gift_ids.len()),
            packs: Vec::with_capacity(pack_ids.len()),
            events: Vec::with_capacity(event_ids.len()),
            identities: Vec::with_capacity(full.len()),
            guides: Vec::new(),
        };
        for r in &rows {
            let last = data.guides.last_mut();
            let plan = |i: usize| -> Result<Option<u8>, LoadError> {
                (!r.cell(i).is_empty()).then(|| r.number(i)).transpose()
            };
            match (r.cell(0), last) {
                ("G", _) => data.gifts.push(Gift {
                    name: r.text(1),
                    grade: r.number(2)?,
                    keyword: r.text(3),
                    packs: r.ids(&pack_ids, 4)?,
                    recipe: r.ids(&gift_ids, 5)?,
                    effect: r.text(6),
                    sold: r.yes(7),
                    extreme: r.yes(8),
                }),
                ("P", _) => data.packs.push(Pack {
                    name: r.text(1),
                    kind: PackKind::from_name(r.cell(2)),
                    floors: r.numbers(3)?,
                    gifts: r.ids(&gift_ids, 4)?,
                }),
                ("E", _) => data.events.push(Event {
                    name: r.text(1),
                    packs: r.ids(&pack_ids, 2)?,
                    first_line: r.text(3),
                    choices: Vec::new(),
                }),
                ("C", _) => data
                    .events
                    .last_mut()
                    .ok_or_else(|| r.broken("이벤트 없는 선택지"))?
                    .choices
                    .push(Choice {
                        step: r.number(1)?,
                        text: r.text(2),
                        check: match r.cell(3) {
                            "" => None,
                            text => {
                                let bad = || r.broken(format_args!("이상한 판정 「{text}」"));
                                let mut check = Check::parse(text).ok_or_else(bad)?;
                                for b in r.list(9) {
                                    let (who, by) = b.rsplit_once(':').ok_or_else(bad)?;
                                    let by = by.parse().map_err(|_| bad())?;
                                    check.bonus.push((r.find(&identity_ids, who)?, by));
                                }
                                check.bonus.sort_unstable();
                                Some(check)
                            }
                        },
                        gifts: r.ids(&gift_ids, 4)?,
                        result: r.text(5),
                        fail_gifts: r.ids(&gift_ids, 6)?,
                        fail: r.text(7),
                        more: r.yes(8),
                    }),
                ("I", _) => data.identities.push(Identity {
                    title: r.text(1),
                    sinner: SINNERS
                        .iter()
                        .position(|s| *s == r.cell(2))
                        .ok_or_else(|| r.broken("모르는 수감자"))?
                        as u8,
                    skills: (3..6)
                        .map(|i| {
                            let bad = || r.broken(format_args!("이상한 스킬 「{}」", r.cell(i)));
                            Skill::parse(r.cell(i)).ok_or_else(bad)
                        })
                        .collect::<Result<_, _>>()?,
                }),
                ("D", _) => data.guides.push(Guide {
                    deck: r.text(1),
                    level: r.text(2),
                    keywords: r.list(3).map(str::to_owned).collect(),
                    start_keyword: r.text(4),
                    start_gifts: r.ids(&gift_ids, 5)?,
                    notes: Vec::new(),
                    members: Vec::new(),
                    plans: Vec::new(),
                    stops: Vec::new(),
                    avoid_packs: Vec::new(),
                    wants: Vec::new(),
                    crafts: Vec::new(),
                    avoid_gifts: Vec::new(),
                    avoid_crafts: Vec::new(),
                    answers: Vec::new(),
                    fuse_all: r.yes(6),
                    buy_all: r.yes(7),
                    crowd: match r.cell(8) {
                        "" => None,
                        name => Some((name.to_owned(), r.number(9)?)),
                    },
                }),
                ("END", _) => break,
                (kind, Some(g)) => match kind {
                    "N" => g.notes.push(r.text(1)),
                    "M" => g.members.push(Member {
                        identity: r.find(&identity_ids, r.cell(1))?,
                        skill: r.text(2),
                        bench: r.yes(3),
                        core: r.yes(4),
                    }),
                    "O" => g.plans.push(Plan {
                        name: r.text(1),
                        observe: r.ids(&gift_ids, 2)?,
                        why: r.text(3),
                    }),
                    "F" => g.stops.push(Stop {
                        floors: r.numbers(1)?,
                        best: r.number(2)?,
                        pack: r.ids(&pack_ids, 3)?.first().copied(),
                        any: r.yes(4),
                        spare: r.yes(5),
                        plan: plan(6)?,
                        gifts: r.ids(&gift_ids, 7)?,
                        why: r.text(8),
                        need: r.ids(&gift_ids, 9)?,
                    }),
                    "X" => g.avoid_packs.push(AvoidPack {
                        pack: r.find(&pack_ids, r.cell(1))?,
                        floors: r.numbers(2)?,
                        why: r.text(3),
                    }),
                    "W" => g.wants.push(Want {
                        gift: r.find(&gift_ids, r.cell(1))?,
                        must: r.yes(2),
                        why: r.text(3),
                    }),
                    "K" | "B" => {
                        let craft = Craft {
                            to: r.find(&gift_ids, r.cell(1))?,
                            must: r.yes(2),
                            plan: plan(3)?,
                            why: r.text(4),
                        };
                        if kind == "K" {
                            g.crafts.push(craft)
                        } else {
                            g.avoid_crafts.push(craft)
                        }
                    }
                    "A" => g
                        .avoid_gifts
                        .push((r.find(&gift_ids, r.cell(1))?, r.text(2))),
                    "S" => {
                        let event = r.find(&event_ids, r.cell(1))?;
                        let step = r.number(2)?;
                        let choice = data.events[event as usize]
                            .choices
                            .iter()
                            .position(|c| c.step == step && c.text == r.cell(3))
                            .ok_or_else(|| {
                                r.broken(format_args!("없는 선택지 「{}」", r.cell(3)))
                            })?;
                        g.answers.push(Answer {
                            event,
                            step,
                            choice: choice as u16,
                            why: r.text(4),
                        });
                    }
                    // 모르는 기록은 넘긴다. 형식 번호를 안 올리고도 새 기록을 더할 수 있다.
                    _ => {}
                },
                _ => {}
            }
        }
        data.sound()?;
        Ok(data)
    }

    /// 서로 가리키는 번호가 모두 있는지. 여기를 지나면 어디서도 없는 번호로 찾지 않는다.
    pub(crate) fn sound(&self) -> Result<(), LoadError> {
        let bad = |what: &str| Err(LoadError::Broken(format!("{what}: 없는 번호")));
        let gifts = |l: &[GiftId]| l.iter().all(|g| usize::from(*g) < self.gifts.len());
        let packs = |l: &[PackId]| l.iter().all(|p| usize::from(*p) < self.packs.len());
        let who = |i: u16| usize::from(i) < self.identities.len();
        if !self
            .gifts
            .iter()
            .all(|g| gifts(&g.recipe) && packs(&g.packs))
        {
            return bad("기프트");
        }
        if !self.packs.iter().all(|p| gifts(&p.gifts)) {
            return bad("테마팩");
        }
        for e in &self.events {
            let choice = |c: &Choice| {
                let bonus = c.check.iter().flat_map(|k| &k.bonus);
                gifts(&c.gifts) && gifts(&c.fail_gifts) && bonus.into_iter().all(|b| who(b.0))
            };
            if !packs(&e.packs) || !e.choices.iter().all(choice) {
                return bad(&e.name);
            }
        }
        for g in &self.guides {
            let crafts = || g.crafts.iter().chain(&g.avoid_crafts);
            let answer = |a: &Answer| {
                let event = self.events.get(usize::from(a.event));
                event.is_some_and(|e| usize::from(a.choice) < e.choices.len())
            };
            if !(gifts(&g.start_gifts)
                && g.members.iter().all(|m| who(m.identity))
                && g.plans.iter().all(|p| gifts(&p.observe))
                && g.stops
                    .iter()
                    .all(|s| gifts(&s.gifts) && gifts(&s.need) && packs(s.pack.as_slice()))
                && g.avoid_packs.iter().all(|a| packs(&[a.pack]))
                && g.wants.iter().all(|w| gifts(&[w.gift]))
                && crafts().all(|c| gifts(&[c.to]))
                && g.avoid_gifts.iter().all(|a| gifts(&[a.0]))
                && g.answers.iter().all(answer))
            {
                return bad(&g.deck);
            }
            let plans = g.plans.len() as u8;
            let used = g
                .stops
                .iter()
                .map(|s| s.plan)
                .chain(g.crafts.iter().map(|c| c.plan));
            if used.flatten().any(|p| p >= plans) {
                return Err(LoadError::Broken(format!("{}: 없는 관측 안", g.deck)));
            }
        }
        Ok(())
    }

    pub fn gift(&self, id: GiftId) -> &Gift {
        &self.gifts[id as usize]
    }
    pub fn pack(&self, id: PackId) -> &Pack {
        &self.packs[id as usize]
    }
    pub fn gift_id(&self, name: &str) -> Option<GiftId> {
        self.gifts
            .iter()
            .position(|g| g.name == name)
            .map(|i| i as GiftId)
    }
    /// 이름 뒤에 「BokGak」만 더 붙은 팩. 나오는 기프트가 다르니 헷갈리면 안 된다.
    pub fn bokgak(&self, pack: PackId) -> Option<PackId> {
        self.pack_id(&format!("{} BokGak", self.pack(pack).name))
    }

    pub fn pack_id(&self, name: &str) -> Option<PackId> {
        self.packs
            .iter()
            .position(|p| p.name == name)
            .map(|i| i as PackId)
    }
}
