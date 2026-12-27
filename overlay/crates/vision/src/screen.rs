//! 화면 한 장을 읽어 무슨 화면이고 무엇이 어디 있는지 알아낸다.

use std::sync::Arc;

use guide::data::{Data, GiftId, PackId, SINNERS};
use guide::names::{Index, Key, Match, contained, similarity};
use guide::trial::Trial;

use crate::card::Cards;
use crate::frame::{Area, Frame, Line};
use crate::icon::{self, Icons};
use crate::layout::{self, Layout, Slot};
use crate::title::{Guess, Titles};

/// 글자를 읽는 도구. 실제로는 Windows OCR이고 시험에서는 가짜를 넣는다.
pub trait Reader {
    fn read(&mut self, picture: &Frame) -> Vec<Line>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Kind {
    Formation,
    StartKeyword,
    Observe,
    Packs,
    PackObserve,
    Cards,
    Acquired,
    Map,
    GiftList,
    Event,
    Shop,
    Buy,
    Fuse,
    Upgrade,
    Sell,
    Keyword,
    SkillSwap,
    BattleReward,
    /// 전투, 로딩, 확인 창처럼 도울 것이 없는 화면.
    #[default]
    Other,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Formation => "편성",
            Self::StartKeyword => "시작키워드",
            Self::Observe => "관측",
            Self::Packs => "테마팩",
            Self::PackObserve => "팩관측",
            Self::Cards => "카드",
            Self::Acquired => "획득",
            Self::Map => "지도",
            Self::GiftList => "기프트목록",
            Self::Event => "이벤트",
            Self::Shop => "상점",
            Self::Buy => "구매",
            Self::Fuse => "합성",
            Self::Upgrade => "강화",
            Self::Sell => "판매",
            Self::Keyword => "키워드",
            Self::SkillSwap => "스킬교체",
            Self::BattleReward => "전투보상",
            Self::Other => "없음",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Gift(GiftId),
    Pack {
        id: PackId,
        /// 클리어 보너스로 보이는 기프트.
        bonus: Vec<GiftId>,
    },
    Identity(u16),
    /// `KEYWORDS`의 몇 번째인지.
    Keyword(u8),
    Choice {
        event: u16,
        choice: u16,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// 표시를 그릴 자리 (창 픽셀).
    pub area: Area,
    pub what: What,
    pub sure: bool,
    /// 실제로 읽힌 글. 아이콘으로 찾았으면 비어 있다.
    pub read: String,
}

/// 「E.G.O 기프트」 창의 탭.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GiftTab {
    /// 보유
    Owned,
    /// 클리어 보상
    Reward,
    /// 현재 팩 한정
    Pack,
    /// 등장 가능
    Any,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Screen {
    pub kind: Kind,
    pub floor: Option<u8>,
    pub items: Vec<Item>,
    /// 확인을 누르면 얻을 기프트. 관측에서 고른 것과 시작 키워드가 주는 것.
    /// 상점에서는 "구매 완료"가 뜬 것.
    pub picked: Vec<GiftId>,
    /// 남은 테마팩 새로고침 횟수와 그 단추의 자리.
    pub refresh: Option<(u8, Area)>,
    /// 던전에 들어가기 전의 편성 화면.
    pub entry: bool,
    /// 이벤트 화면에 보이는 수감자별 정신력.
    pub sanity: [Option<i8>; 12],
    /// 스킬 교체 화면의 수감자와 가진 스킬 개수.
    pub skills: Option<(Option<u8>, Option<[u8; 3]>)>,
    /// 스킬 교체 화면의 제목을 읽은 그대로. 이름을 못 알아봤을 때 후보와 견준다.
    pub swap_title: String,
    /// 상점에 나온 스킬 교체: 누구 것이고 어디 있는지. 산 것은 뺀다.
    pub swaps: Vec<(u8, Area)>,
    /// 카드마다 같이 붙는 고난. 붙어 있는데 못 읽은 것은 `None`이고, 없는 화면이면 비어 있다.
    pub trials: Vec<Option<Trial>>,
    /// 기프트 창에서 고른 탭.
    pub tab: Option<GiftTab>,
    /// 게임이 「보유 중」이라고 적었거나 적지 않은 기프트.
    pub marked: Vec<(GiftId, bool)>,
    /// 가진 기프트 가운데 테마팩 한정인 것 전부. 다 보일 때만.
    pub limited: Option<Vec<GiftId>>,
    /// 읽은 그림의 크기.
    pub size: (u32, u32),
}

/// 시작 키워드. 게임에 나오는 순서다.
pub const KEYWORDS: [&str; 10] = [
    "화상", "출혈", "진동", "파열", "침잠", "호흡", "충전", "참격", "관통", "타격",
];

/// 화면을 읽는 데 필요한 것을 켤 때 한 번 준비해 둔다.
pub struct Seer {
    gifts: Index,
    /// 기프트 등급.
    grades: Vec<u8>,
    packs: Index,
    cards: Cards,
    /// 팩마다 이름 뒤에 「BokGak」이 더 붙은 짝.
    bokgak: Vec<Option<PackId>>,
    identities: Vec<(u8, Key)>,
    events: Vec<EventKeys>,
    icons: Arc<Icons>,
    titles: Titles,
}

struct EventKeys {
    first_line: Key,
    choices: Vec<(u8, Key)>,
}

/// 팩 이름의 「BokGak」. 글자 몇 개는 틀리게 읽힌다.
fn has_bokgak(text: &str) -> bool {
    let text: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            '0' => 'o',
            'å' | 'ä' | 'á' | 'à' => 'a',
            c => c,
        })
        .collect();
    ["bokg", "okga", "kgak"].iter().any(|p| text.contains(p))
}

/// 이만큼 비슷하면 그 선택지로 본다.
const SURE_CHOICE: f32 = 0.7;

/// 화면에서 읽은 선택지 제목.
struct Title {
    y: i32,
    /// 여러 번 읽은 것.
    reads: Vec<String>,
}

/// 제목들에 가장 잘 맞는 이벤트.
struct EventMatch {
    event: u16,
    /// 그 단계에 있는 선택지의 수.
    options: usize,
    /// 제목마다 (선택지, 비슷한 정도)
    hits: Vec<(u16, f32)>,
}

impl EventMatch {
    /// 그 단계의 선택지를 모두 알아봤는지.
    fn whole(&self) -> bool {
        self.hits.len() == self.options && self.hits.iter().all(|h| h.1 >= SURE_CHOICE)
    }
}

/// 읽기 전에 글자만 도드라지게 바꾸는 방법.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    /// 가장 센 색만 보고 키운다. 새빨갛거나 새파란 글자는 그대로 두면 어둡게만 보인다.
    Vivid,
    /// 살짝 흐리게.
    Soft,
    /// 그대로.
    Plain,
    /// 가장 밝은 곳이 하얘지게 키운다.
    Bright,
    /// 파란빛만 보고 키운다. 주황 바탕의 흰 글자.
    Blue,
    /// 빨간빛만 보고 키운다. 청록 바탕에 비치는 갈색 글자.
    Red,
    /// 노란 정도만 남긴다. 그림 위의 샛노란 글자.
    Yellow,
    /// 진한 빨간 글자에 가까운 것만 남긴다. 불꽃과 영문 로고가 겹친 헬스 치킨.
    Ruby,
    /// 새빨간 짧은 글만 남겨 글자 높이의 이만큼(%) 띄워 세 번 늘어놓는다. 검붉은 영문 로고와 겹친 교본.
    /// 앞의 값이 참이면 새빨간 글 대신 보라색 글이다. 로고와 겹친 5호선.
    Thrice(bool, usize),
    /// 인격 이름의 글자색에 가까운 것만 남기고, 넓적한 글꼴이라 세로로 이만큼(%) 늘린다.
    Name(u16),
}

/// 제목이 나오는 자리. 자리마다 따로 읽어야 옆의 큰 숫자나 무늬에 방해받지 않는다.
struct Place {
    area: Area,
    /// 창 맨 위에 붙는 자리인지. 아니면 가운데에 붙는다.
    pinned: bool,
    ink: Ink,
    zoom: f32,
    titles: &'static [(&'static str, Kind)],
}

const CENTRE: &[(&str, Kind)] = &[
    ("E.G.O 기프트 합성", Kind::Fuse),
    ("E.G.O 기프트 강화", Kind::Upgrade),
    ("E.G.O 기프트 판매", Kind::Sell),
    ("E.G.O 기프트", Kind::GiftList),
    ("층 테마팩 선택", Kind::Packs),
    ("층 선택", Kind::Packs),
];

const PLACES: [Place; 17] = [
    // 가운데 제목은 바탕 무늬 때문에 끝 글자가 잘 깨진다. 크기를 바꿔 세 번 읽고 가장 잘 맞는 것을 쓴다.
    Place {
        area: Area::new(960, 140, 660, 116),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.7,
        titles: CENTRE,
    },
    Place {
        area: Area::new(980, 150, 640, 100),
        pinned: false,
        ink: Ink::Bright,
        zoom: 1.0,
        titles: CENTRE,
    },
    Place {
        area: Area::new(900, 130, 780, 130),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.5,
        titles: CENTRE,
    },
    Place {
        area: Area::new(740, 150, 680, 104),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[
            ("전투 보상 카드 선택", Kind::BattleReward),
            ("상점 - 키워드 새로고침", Kind::Keyword),
            ("층 테마팩 관측", Kind::PackObserve),
        ],
    },
    Place {
        area: Area::new(440, 200, 700, 80),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[("스킬 교체", Kind::SkillSwap)],
    },
    Place {
        area: Area::new(440, 285, 1220, 90),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.7,
        titles: &[("E.G.O 기프트를 획득했습니다", Kind::Acquired)],
    },
    Place {
        area: Area::new(860, 266, 480, 70),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.9,
        titles: &[
            ("E.G.O 기프트 구매", Kind::Buy),
            ("층 테마팩 관측", Kind::PackObserve),
        ],
    },
    Place {
        area: Area::new(640, 185, 380, 72),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[("층 테마팩 관측", Kind::PackObserve)],
    },
    Place {
        area: Area::new(1310, 246, 350, 44),
        pinned: false,
        ink: Ink::Bright,
        zoom: 1.2,
        titles: &[("특별한 상점 등장 확률", Kind::Shop)],
    },
    Place {
        area: Area::new(1390, 172, 260, 100),
        pinned: false,
        ink: Ink::Blue,
        zoom: 0.8,
        titles: &[("선택지", Kind::Event)],
    },
    Place {
        area: Area::new(1405, 180, 220, 80),
        pinned: false,
        ink: Ink::Blue,
        zoom: 1.2,
        titles: &[("선택지", Kind::Event)],
    },
    Place {
        area: Area::new(1350, 165, 340, 110),
        pinned: false,
        ink: Ink::Blue,
        zoom: 0.55,
        titles: &[("선택지", Kind::Event)],
    },
    Place {
        area: Area::new(1560, 245, 440, 84),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[("선택한 E.G.O 기프트", Kind::StartKeyword)],
    },
    Place {
        area: Area::new(2140, 206, 150, 52),
        pinned: false,
        ink: Ink::Bright,
        zoom: 1.2,
        titles: &[("SIN COST", Kind::Formation)],
    },
    Place {
        area: Area::new(280, 40, 440, 100),
        pinned: false,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[("E.G.O 기프트 관측", Kind::Observe)],
    },
    // 와이드 화면에서는 이 제목만 창 맨 위에 붙는다.
    Place {
        area: Area::new(280, 40, 440, 100),
        pinned: true,
        ink: Ink::Bright,
        zoom: 0.8,
        titles: &[("E.G.O 기프트 관측", Kind::Observe)],
    },
    Place {
        area: Area::new(70, 160, 340, 90),
        pinned: true,
        ink: Ink::Red,
        zoom: 0.8,
        titles: &[("층 탐사 중", Kind::Map)],
    },
];

/// 합성·강화·판매 화면의 아래쪽 단추. 제목 끝이 안 읽혔을 때 이걸로 가린다.
const BUTTON: Area = Area::new(1470, 1096, 260, 80);

/// 카드마다 위에 붙은 작은 글씨가 있는 줄.
const CARD_LABELS: Area = Area::new(440, 262, 1880, 50);

impl Seer {
    pub fn new(data: &Data, icons: Arc<Icons>) -> Self {
        Self {
            gifts: Index::new(data.gifts.iter().map(|g| g.name.as_str())),
            grades: data.gifts.iter().map(|g| g.grade).collect(),
            packs: Index::new(data.packs.iter().map(|p| p.name.as_str())),
            cards: Cards::built_in(|name| {
                let at = data.packs.iter().position(|p| p.name == name)?;
                Some(at as PackId)
            }),
            bokgak: (0..data.packs.len())
                .map(|i| data.bokgak(i as PackId))
                .collect(),
            identities: data
                .identities
                .iter()
                .map(|i| (i.sinner, Key::new(&i.title)))
                .collect(),
            events: data
                .events
                .iter()
                .map(|e| EventKeys {
                    first_line: Key::new(&e.first_line),
                    choices: e
                        .choices
                        .iter()
                        .map(|c| (c.step, Key::new(&c.text)))
                        .collect(),
                })
                .collect(),
            icons,
            titles: Titles::built_in(),
        }
    }

    /// 글자를 읽지 않고 화면 종류만 본다. 아주 싸다. 확실하지 않으면 `None`.
    pub fn glance(&self, frame: &Frame) -> Option<Kind> {
        let mut look = Look {
            seer: self,
            frame,
            layout: Layout::new(frame.width, frame.height),
            reader: &mut Blind,
        };
        look.kind()
    }

    /// 선택지가 모두 가장 잘 맞는 이벤트와 단계를 고른다. 같은 문장을 쓰는 이벤트가 있어 왼쪽
    /// 이야기도 조금 본다.
    fn match_event(&self, titles: &[Title], story: &Key) -> Option<EventMatch> {
        if titles.is_empty() {
            return None;
        }
        let keys: Vec<Vec<Key>> = titles
            .iter()
            .map(|t| t.reads.iter().map(|r| Key::new(r)).collect())
            .collect();
        let mut best: Option<(f32, EventMatch, Vec<u16>)> = None;
        for (e, event) in self.events.iter().enumerate() {
            let last = event.choices.iter().map(|c| c.0).max().unwrap_or(0);
            for step in 1..=last {
                let options: Vec<(u16, &Key)> = event
                    .choices
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.0 == step)
                    .map(|(i, c)| (i as u16, &c.1))
                    .collect();
                let score = |reads: &[Key], o: &Key| {
                    let all = reads.iter().map(|k| similarity(k, o));
                    all.fold(0.0, f32::max)
                };
                let hits: Vec<(u16, f32)> = keys
                    .iter()
                    .map(|reads| {
                        options
                            .iter()
                            .map(|(i, o)| (*i, score(reads, o)))
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                            .unwrap_or((0, 0.0))
                    })
                    .collect();
                let mut total = hits.iter().map(|h| h.1).sum::<f32>() / hits.len() as f32;
                total += 0.1 * contained(&event.first_line, story);
                if best.as_ref().is_none_or(|b| total > b.0) {
                    let found = EventMatch {
                        event: e as u16,
                        options: options.len(),
                        hits,
                    };
                    best = Some((total, found, options.iter().map(|o| o.0).collect()));
                }
            }
        }
        let (_, mut found, options) = best?;
        // 선택지는 늘 같은 차례로 나온다. 수가 맞고 알아본 것들이 제자리면 나머지도 정해진다.
        let sure = |h: &(u16, f32)| h.1 >= SURE_CHOICE;
        let in_place = found.hits.iter().zip(&options).filter(|(h, _)| sure(h));
        let in_place: Vec<bool> = in_place.map(|(h, o)| h.0 == *o).collect();
        if found.hits.len() == options.len()
            && !in_place.is_empty()
            && in_place.into_iter().all(|ok| ok)
        {
            for (h, o) in found.hits.iter_mut().zip(options) {
                *h = (o, h.1.max(SURE_CHOICE));
            }
        }
        Some(found)
    }

    pub fn see(&self, frame: &Frame, reader: &mut dyn Reader) -> Screen {
        let layout = Layout::new(frame.width, frame.height);
        let mut look = Look {
            seer: self,
            frame,
            layout,
            reader,
        };
        let (kind, floor) = look.classify();
        let items = match kind {
            Kind::Formation => look.formation(),
            Kind::Packs => look.packs(),
            Kind::PackObserve => look.hung_packs(),
            Kind::Cards => look.cards(),
            Kind::Map => look.here(),
            Kind::StartKeyword => look.keywords(),
            Kind::Keyword => (0..)
                .zip(layout::refresh_keywords())
                .map(|(k, area)| Item {
                    area: look.layout.area(area),
                    what: What::Keyword(k),
                    sure: true,
                    read: String::new(),
                })
                .collect(),
            Kind::Shop => look.gifts(layout::shop().collect(), 2.0),
            Kind::Acquired => look.acquired(),
            Kind::Event => look.event(),
            Kind::GiftList => look.grid(&layout::LIST_COLUMNS, 470, 980, 152.0),
            // 조합식 창이 위에 뜨면 가지지 않은 것도 보인다. 그때는 뒤의 단추가 어두워진다.
            Kind::Fuse
                if look.share(layout::RECIPES, |[b, g, r]| r > 200 && g > 170 && b > 120)
                    < 0.025 =>
            {
                Vec::new()
            }
            Kind::Fuse => look.fusing(),
            Kind::Sell | Kind::Upgrade => look.grid(&layout::GRID_COLUMNS, 330, 952, 152.0),
            Kind::Observe => look.grid(&layout::OBSERVE_COLUMNS, 440, 1186, 145.0),
            _ => Vec::new(),
        };
        let picked = match kind {
            Kind::Observe => look.picked(&layout::OBSERVE_PICKS),
            Kind::StartKeyword => look.start_gifts(),
            Kind::Shop => look.bought(&items),
            _ => Vec::new(),
        };
        let tab = (kind == Kind::GiftList).then(|| look.tab()).flatten();
        let marked = match kind {
            Kind::Cards => look.marked_cards(&items),
            Kind::Packs => look.marked_bonuses(&items),
            _ => Vec::new(),
        };
        let limited = (tab == Some(GiftTab::Owned)).then(|| look.limited(&items));
        let trials = match kind {
            Kind::Cards => look.trials(&items),
            _ => Vec::new(),
        };
        let skills = (kind == Kind::SkillSwap).then(|| look.skills());
        let swaps = match kind {
            Kind::Shop => look.swaps(&items),
            _ => Vec::new(),
        };
        Screen {
            kind,
            floor,
            items,
            picked,
            refresh: (kind == Kind::Packs).then(|| look.refresh()).flatten(),
            entry: kind == Kind::Formation && look.entry(),
            sanity: match kind {
                Kind::Event => look.sanity(),
                _ => [None; 12],
            },
            skills: skills.as_ref().map(|s| (s.0, s.1)),
            swap_title: skills.map_or(String::new(), |s| s.2),
            swaps,
            trials,
            tab,
            marked,
            limited: limited.flatten(),
            size: (frame.width, frame.height),
        }
    }
}

impl Screen {
    /// 읽힌 글자나 자리가 조금 다른 것은 빼고, 뜻이 같은지 본다.
    pub fn agrees(&self, other: &Self) -> bool {
        let near = |a: Area, b: Area| (a.x - b.x).abs() < 6 && (a.y - b.y).abs() < 6;
        (self.kind, self.floor, self.entry, self.size)
            == (other.kind, other.floor, other.entry, other.size)
            && self.picked == other.picked
            && self.sanity == other.sanity
            && self.skills == other.skills
            && self.swaps == other.swaps
            && self.trials == other.trials
            && self.tab == other.tab
            && self.marked == other.marked
            && self.limited == other.limited
            && self.refresh.map(|r| r.0) == other.refresh.map(|r| r.0)
            && self.items.len() == other.items.len()
            && self
                .items
                .iter()
                .zip(&other.items)
                .all(|(a, b)| a.what == b.what && a.sure == b.sure && near(a.area, b.area))
    }

    /// 얼마나 많이 알아봤는지.
    pub fn known(&self) -> usize {
        let of = |i: &Item| match &i.what {
            What::Pack { bonus, .. } => 1 + bonus.len(),
            _ => 1,
        };
        let items: usize = self.items.iter().filter(|i| i.sure).map(of).sum();
        items
            + self.skills.map_or(0, |s| {
                usize::from(s.0.is_some()) + usize::from(s.1.is_some())
            })
            + self.swaps.len()
            + self.trials.iter().flatten().count()
    }
}

/// "12층 테마팩 선택" → 12. "층"이 "증"으로 읽히는 일이 잦다.
fn floor_of(text: &str) -> Option<u8> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let end = compact.find(['층', '증', '즈', '츰', '충'])?;
    let digits: String = compact[..end]
        .chars()
        .rev()
        .map_while(|c| match c {
            'I' | 'l' | '|' | 'i' => Some('1'),
            'O' | 'o' => Some('0'),
            c => c.is_ascii_digit().then_some(c),
        })
        .collect();
    let floor: u8 = digits.chars().rev().collect::<String>().parse().ok()?;
    (1..=15).contains(&floor).then_some(floor)
}

/// "6송", "6용" → 6. 글자가 하나 따라붙은 숫자만 보고, 읽을 때마다 다르면 믿지 않는다.
fn leading_floor(texts: &[String]) -> Option<u8> {
    let mut floors = texts.iter().filter_map(|t| {
        let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        let end = compact.find(|c: char| !c.is_ascii_digit())?;
        let next = compact[end..].chars().next()?;
        let floor: u8 = compact[..end].parse().ok()?;
        (('가'..='힣').contains(&next) && (1..=15).contains(&floor)).then_some(floor)
    });
    let first = floors.next()?;
    let mut again = 0;
    floors
        .all(|f| {
            again += 1;
            f == first
        })
        .then_some(first)
        .filter(|_| again > 0)
}

/// "새로고침 4/5" → (4, 5). 이 글꼴의 4는 위가 트여 있어 9로 읽힌다.
fn count_of(text: &str) -> Option<(u8, u8)> {
    let (left, total) = text.rsplit_once('/')?;
    let digit = |c: Option<char>| match c? {
        'O' | 'o' => Some(0),
        c => c.to_digit(10).map(|d| d as u8),
    };
    let total = digit(total.trim_start().chars().next())?;
    let left = match digit(left.trim_end().chars().last())? {
        9 if total < 9 => 4,
        n => n,
    };
    (left <= total && total > 0).then_some((left, total))
}

struct Look<'a> {
    seer: &'a Seer,
    frame: &'a Frame,
    layout: Layout,
    reader: &'a mut dyn Reader,
}

/// 제목이 `kind`인 자리들.
fn places_of(kind: Kind) -> impl Iterator<Item = &'static Place> {
    PLACES
        .iter()
        .filter(move |p| p.titles.iter().any(|(_, k)| *k == kind))
}

/// 글자를 안 읽는 읽기 도구.
struct Blind;

impl Reader for Blind {
    fn read(&mut self, _: &Frame) -> Vec<Line> {
        Vec::new()
    }
}

impl Look<'_> {
    /// 제목 자리들을 읽어 화면 종류와 층을 정한다. 둘 이상 맞으면 위에 뜬 창이 이긴다.
    fn classify(&mut self) -> (Kind, Option<u8>) {
        let Some(kind) = self.kind() else {
            return self.classify_by_reading();
        };
        if !matches!(kind, Kind::Packs | Kind::PackObserve | Kind::Map) {
            return (kind, None);
        }
        let places: Vec<&Place> = places_of(kind).collect();
        let cells: Vec<(Area, f32)> = places.iter().map(|p| (self.spot(p), p.zoom)).collect();
        let texts = self.read_sheet(&cells, |i| places[i].ink);
        let mut floor = texts.iter().find_map(|t| floor_of(t));
        if kind == Kind::Packs && floor.is_none() && self.layout.top < 0.0 {
            // 제목 위가 잘리면 "층"이 "송"이나 "용"으로 읽힌다. 숫자는 그대로다.
            let place = self.spot(places[0]);
            let half = Area {
                width: place.width / 2,
                ..place
            };
            let cells = [0.5, 0.7, 0.8, 1.0].map(|zoom| (half, zoom));
            floor = leading_floor(&self.read_sheet(&cells, |_| Ink::Bright));
        }
        if kind == Kind::Map {
            floor = floor.or_else(|| self.map_floor());
        }
        (kind, floor)
    }

    /// 지도 글자는 비쳐 보여서 뒤 그림에 따라 읽히는 크기가 다르다. 크기를 바꿔 다시 읽는다.
    fn map_floor(&mut self) -> Option<u8> {
        let spot = self.spot(places_of(Kind::Map).next()?);
        [1.3, 2.0, 0.6, 1.0].into_iter().find_map(|zoom| {
            let text = self.read_sheet(&[(spot, zoom)], |_| Ink::Red);
            floor_of(&text[0])
        })
    }

    /// 제목 무늬만으로 본 화면 종류.
    fn kind(&mut self) -> Option<Kind> {
        match self.seer.titles.find(self.frame, &self.layout) {
            Guess::Nothing => Some(Kind::Other),
            // 확인 창이 뜨면 뒤 화면의 제목은 그대로 보이지만 어두워진다.
            Guess::Sure(kind)
                if places_of(kind)
                    .find(|p| self.spot(p).height > 0)
                    .is_some_and(|p| kind != Kind::Map && self.dimmed(p)) =>
            {
                Some(Kind::Other)
            }
            Guess::Sure(kind) => Some(kind),
            Guess::Unclear => None,
        }
    }

    fn spot(&self, place: &Place) -> Area {
        let mut area = self.layout.area(place.area);
        if place.pinned {
            area.y -= self.layout.top.round() as i32;
        } else if self.layout.top < 0.0 {
            // 와이드 화면 위쪽의 까만 띠가 끼면 글자가 안 읽힌다.
            let dark = crate::title::dark_above(self.frame, area).max(area.y);
            area.height -= dark - area.y;
            area.y = dark;
        }
        area
    }

    fn dimmed(&self, place: &Place) -> bool {
        // 와이드 화면에서는 제목이 맨 위로 밀려 가장자리의 어둠에 물든다. 합성창이 118, 그 위에 창이 뜨면 60이다.
        let least = if self.layout.top < 0.0 { 90 } else { 120 };
        brightness(&self.frame.crop(self.spot(place), 1.0)) < least
    }

    fn classify_by_reading(&mut self) -> (Kind, Option<u8>) {
        let cells: Vec<(Area, f32)> = PLACES
            .iter()
            .map(|p| (self.spot(p), p.zoom))
            .chain([
                (self.layout.area(BUTTON), 0.9),
                (self.layout.area(CARD_LABELS), 1.2),
                (self.layout.area(CARD_LABELS), 0.8),
            ])
            .collect();
        let texts = self.read_sheet(&cells, |i| PLACES.get(i).map_or(Ink::Bright, |p| p.ink));
        let mut best = (0.0f32, Kind::Other, 0);
        for (i, (place, text)) in PLACES.iter().zip(&texts).enumerate() {
            // 이 글꼴의 E와 O는 자주 "티"와 "0"으로 읽힌다.
            let key = Key::new(
                &text
                    .replace("티I", "테")
                    .replace("티l", "테")
                    .replace("티G", "EG")
                    .replace('0', "O"),
            );
            // 한 자리에서는 들어맞는 제목 중 가장 긴 것을 고른다. "E.G.O 기프트"는 "합성"에도 들어 있다.
            let Some((title, score, kind)) = place
                .titles
                .iter()
                .map(|(t, kind)| {
                    let title = Key::new(t);
                    let score = contained(&title, &key);
                    (title, score, *kind)
                })
                .max_by(|a, b| {
                    let s = |t: &(Key, f32, Kind)| t.1 + 0.035 * t.0.len() as f32;
                    s(a).total_cmp(&s(b))
                })
            else {
                continue;
            };
            let enough = match kind {
                // 지도 글자는 흐려서 층 번호만 읽히면 된다.
                Kind::Map if floor_of(text).is_some() => 0.0,
                Kind::Packs if floor_of(text).is_none() => 2.0,
                _ if title.len() < 12 => 0.72,
                _ => 0.64,
            };
            if score < enough {
                continue;
            }
            // 상점과 편성 위에 확인 창이 뜨면 제목은 그대로 보이지만 어두워진다.
            if kind != Kind::Map && self.dimmed(place) {
                continue;
            }
            // 지도 위에 창이 뜨면 창이 이긴다.
            if score > best.0 + 0.05 || best.1 == Kind::Other {
                best = (score, kind, i);
            }
        }
        if best.1 == Kind::GiftList {
            let button = Key::new(&texts[PLACES.len()]);
            for (name, kind) in [
                ("합성", Kind::Fuse),
                ("강화", Kind::Upgrade),
                ("판매", Kind::Sell),
            ] {
                if contained(&Key::new(name), &button) > 0.8 {
                    best.1 = kind;
                }
            }
        }
        if best.1 == Kind::Other
            && texts[PLACES.len() + 1..]
                .iter()
                .any(|t| contained(&Key::new("획득 E.G.O 기프트"), &Key::new(t)) > 0.65)
        {
            best.1 = Kind::Cards;
        }
        let floor = matches!(best.1, Kind::Packs | Kind::PackObserve | Kind::Map)
            .then(|| floor_of(&texts[best.2]))
            .flatten()
            .or_else(|| (best.1 == Kind::Map).then(|| self.map_floor()).flatten());
        (best.1, floor)
    }

    /// 여러 칸을 한 장에 세로로 이어 붙여 한 번에 읽는다. 칸마다 읽는 것보다 훨씬 빠르고,
    /// 옆 칸 글자와 한 줄로 붙는 일도 없다.
    fn read_cells(&mut self, cells: &[Area], zoom: f32, ink: Ink) -> Vec<String> {
        let cells: Vec<(Area, f32)> = cells.iter().map(|c| (self.layout.area(*c), zoom)).collect();
        self.read_sheet(&cells, |_| ink)
    }

    /// 칸은 창 픽셀, 배율은 기준 화면에 대한 값.
    /// `ink`는 칸마다 글자를 도드라지게 할 방법을 준다.
    fn read_sheet(&mut self, cells: &[(Area, f32)], ink: impl Fn(usize) -> Ink) -> Vec<String> {
        const GAP: usize = 28;
        let pieces: Vec<Frame> = cells
            .iter()
            .enumerate()
            .map(|(i, (area, zoom))| {
                let ink = ink(i);
                let mut piece = if ink == Ink::Soft {
                    // 줄였다가 다시 키우면 흐려진다.
                    const SMALL: f32 = 0.6;
                    let small = self.frame.crop(*area, SMALL / self.layout.scale);
                    let all = Area::new(0, 0, small.width as i32, small.height as i32);
                    small.crop(all, zoom / SMALL)
                } else {
                    self.frame.crop(*area, zoom / self.layout.scale)
                };
                apply(ink, &mut piece);
                match ink {
                    Ink::Name(percent) => taller(&piece, percent),
                    Ink::Thrice(_, gap) => thrice(&piece, gap).unwrap_or(piece),
                    _ => piece,
                }
            })
            .collect();
        let width = pieces.iter().map(|p| p.width).max().unwrap_or(0) as usize + GAP * 2;
        let height: usize = pieces
            .iter()
            .map(|p| p.height as usize + GAP)
            .sum::<usize>()
            + GAP;
        let mut sheet = Frame {
            width: width as u32,
            height: height as u32,
            pixels: vec![0; width * height * 4],
        };
        let mut tops = Vec::with_capacity(pieces.len());
        let mut y = GAP;
        for p in &pieces {
            tops.push(y as f32);
            if p.width > 0 {
                for (row, line) in p.pixels.chunks_exact(p.width as usize * 4).enumerate() {
                    let at = ((y + row) * width + GAP) * 4;
                    sheet.pixels[at..at + line.len()].copy_from_slice(line);
                }
            }
            y += p.height as usize + GAP;
        }
        let mut lines = self.reader.read(&sheet);
        lines.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut texts = vec![String::new(); cells.len()];
        for l in lines {
            let middle = l.y + l.height / 2.0;
            let i = tops.partition_point(|t| *t <= middle).saturating_sub(1);
            if let Some(text) = texts.get_mut(i) {
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(&l.text);
            }
        }
        texts
    }

    /// 이름을 읽어 목록에서 찾는다. 확실하지 않은 칸만 크기나 색을 바꿔
    /// 다시 읽는다. `views`는 해 볼 (배율, 색) 차례.
    fn names(
        &mut self,
        slots: &[Slot],
        views: &[(f32, Ink)],
        find: impl Fn(usize, &str) -> Option<Match>,
    ) -> Vec<Option<(Match, String)>> {
        let mut found: Vec<Option<(Match, String)>> = vec![None; slots.len()];
        for &(zoom, ink) in views {
            let left: Vec<usize> = (0..slots.len())
                .filter(|&i| !found[i].as_ref().is_some_and(|(m, _)| m.sure()))
                .collect();
            if left.is_empty() {
                break;
            }
            // 짧은 글 한 줄만 있으면 글자로 안 볼 때가 많다. 색으로 볼 때는 다 읽은 칸까지 두 번 늘어놓는다.
            let rows: Vec<usize> = match ink {
                Ink::Vivid => (0..slots.len()).chain(0..slots.len()).collect(),
                _ => left,
            };
            let cells: Vec<Area> = rows.iter().map(|&i| slots[i].name).collect();
            for (&i, text) in rows.iter().zip(self.read_cells(&cells, zoom, ink)) {
                if let Some(m) = find(i, &text)
                    && found[i].as_ref().is_none_or(|(old, _)| m.score > old.score)
                {
                    found[i] = Some((m, text));
                }
            }
        }
        found
    }

    fn gifts(&mut self, slots: Vec<Slot>, zoom: f32) -> Vec<Item> {
        let seer = self.seer;
        let found = self.names(
            &slots,
            &[
                (zoom, Ink::Plain),
                (zoom * 1.4, Ink::Plain),
                (zoom * 0.8, Ink::Bright),
                (zoom * 0.6, Ink::Vivid),
                (zoom * 0.375, Ink::Vivid),
                // 또렷하면 획 사이 틈 때문에 오히려 못 읽는 이름이 있다.
                (zoom, Ink::Soft),
                (zoom * 0.8, Ink::Soft),
            ],
            |_, t| {
                // "프레스티지 카드++"처럼 강화 표시가 붙는다.
                let m = seer.gifts.find(t.trim_end_matches(['+', ' ']))?;
                // 새빨간 이름은 "酋= =련"처럼 깨져서 짧은 이름과 우연히 닮는다.
                let broken = t.chars().any(|c| ('一'..='鿿').contains(&c));
                (!broken || m.score >= 0.8).then_some(m)
            },
        );
        slots
            .iter()
            .zip(found)
            .filter_map(|(slot, hit)| {
                let (m, read) = hit.filter(|(m, t)| m.plausible() && !is_skill_swap(t))?;
                Some(Item {
                    area: self.layout.area(slot.frame),
                    what: What::Gift(m.id),
                    sure: m.sure(),
                    read,
                })
            })
            .collect()
    }

    /// 이 칸에 "구매 완료"가 떠 있는지. 진한 노랑 글자가 칸을 채운다.
    fn is_sold(&self, slot: &Slot) -> bool {
        let piece = self.frame.crop(self.layout.area(layout::sold(slot)), 1.0);
        let pixels = piece.pixels.as_chunks::<4>().0;
        let lit = pixels.iter().filter(|[b, g, r, _]| {
            let (b, g, r) = (i32::from(*b), i32::from(*g), i32::from(*r));
            r > 200 && (90..215).contains(&g) && b < 90
        });
        lit.count() * 4 > pixels.len()
    }

    /// 진열대에서 이미 산 기프트.
    fn bought(&self, items: &[Item]) -> Vec<GiftId> {
        layout::shop()
            .filter(|slot| self.is_sold(slot))
            .filter_map(|slot| {
                let area = self.layout.area(slot.frame);
                let item = items.iter().find(|i| i.sure && i.area == area)?;
                match item.what {
                    What::Gift(id) => Some(id),
                    _ => None,
                }
            })
            .collect()
    }

    /// 윗줄의 "히스클리프 스킬 교체". 특별한 상점에는 둘씩 나온다.
    fn swaps(&mut self, items: &[Item]) -> Vec<(u8, Area)> {
        let mut out = Vec::new();
        let mut left: Vec<Slot> = layout::shop()
            .take(4)
            .filter(|slot| {
                let area = self.layout.area(slot.frame);
                !items.iter().any(|i| i.sure && i.area == area) && !self.is_sold(slot)
            })
            .collect();
        for (zoom, ink) in [(2.0, Ink::Plain), (1.6, Ink::Bright)] {
            if left.is_empty() {
                break;
            }
            let cells: Vec<Area> = left.iter().map(|s| s.name).collect();
            let mut texts = self.read_cells(&cells, zoom, ink).into_iter();
            left.retain(|slot| {
                let text = texts.next().unwrap_or_default();
                let sinner = is_skill_swap(&text).then(|| sinner_of(&text)).flatten();
                out.extend(sinner.map(|s| (s, self.layout.area(slot.frame))));
                sinner.is_none()
            });
        }
        out.sort_by_key(|(_, area)| area.x);
        out
    }

    /// 누구의 스킬을 바꾸는지와 지금 개수. 못 읽은 쪽은 비운다.
    fn skills(&mut self) -> (Option<u8>, Option<[u8; 3]>, String) {
        let views = [
            (0.8, Ink::Bright),
            (1.2, Ink::Bright),
            (0.6, Ink::Bright),
            (1.0, Ink::Plain),
            (0.8, Ink::Soft),
            (1.6, Ink::Bright),
        ];
        let mut read = Vec::new();
        let sinner = views.into_iter().find_map(|(zoom, ink)| {
            let text = self.read_cells(&[layout::SWAP_TITLE], zoom, ink).remove(0);
            let sinner = sinner_of(&text);
            read.push(text);
            sinner
        });
        let zoom = 2.0 / self.layout.scale;
        let counts = layout::SWAP_COUNTS.map(|a| self.frame.crop(self.layout.area(a), zoom));
        (sinner, crate::digits::six(&counts), read.join(" "))
    }

    fn cards(&mut self) -> Vec<Item> {
        // 카드가 홀수 장이면 가운데에 한 장이 온다. 먼저 홀수 자리를 보고, 안 맞으면 짝수 자리를 본다.
        let odd = self.gifts(layout::cards(false).collect(), 1.6);
        if odd.iter().filter(|i| i.sure).count() >= 2 {
            return odd;
        }
        let even = self.gifts(layout::cards(true).collect(), 1.6);
        let sure = |v: &[Item]| v.iter().filter(|i| i.sure).count();
        if sure(&even) >= sure(&odd) { even } else { odd }
    }

    /// 기준 좌표의 `area`에서 `is`인 점의 비율. 점은 파랑, 초록, 빨강이다.
    fn share(&self, area: Area, is: impl Fn([u8; 3]) -> bool) -> f32 {
        let piece = self.frame.crop(self.layout.area(area), 1.0);
        let pixels = piece.pixels.as_chunks::<4>().0;
        let hits = pixels.iter().filter(|p| is([p[0], p[1], p[2]])).count();
        hits as f32 / pixels.len().max(1) as f32
    }

    /// 기프트 창에서 주황 테두리를 두른 탭. 가진 것은 첫 탭에만 있다.
    fn tab(&self) -> Option<GiftTab> {
        let orange = |[b, g, r]: [u8; 3]| r > 210 && (100..190).contains(&g) && b < 90;
        let mut on = layout::TABS
            .into_iter()
            .zip([GiftTab::Owned, GiftTab::Reward, GiftTab::Pack, GiftTab::Any])
            .filter(|(area, _)| self.share(*area, orange) > 0.045);
        let first = on.next()?;
        on.next().is_none().then_some(first.1)
    }

    /// 붉은 「보유 중」 꼬리표가 있는지. 나타나는 중이면 모른다.
    /// `red`는 꼬리표 바탕이 적어도 이만큼은 붉다는 값.
    fn tagged(&self, area: Area, red: u8) -> Option<bool> {
        match self.share(area, |[b, g, r]| r > red && g < 40 && b < 40) {
            n if n > 0.2 => Some(true),
            n if n < 0.01 => Some(false),
            _ => None,
        }
    }

    fn marked_cards(&self, items: &[Item]) -> Vec<(GiftId, bool)> {
        let slots = || layout::cards(false).chain(layout::cards(true));
        let of = |i: &Item| {
            let What::Gift(id) = i.what else { return None };
            let slot = slots().find(|s| self.layout.area(s.frame) == i.area)?;
            Some((id, self.tagged(layout::card_tag(&slot), 90)?))
        };
        items.iter().filter(|i| i.sure).filter_map(of).collect()
    }

    fn marked_bonuses(&self, items: &[Item]) -> Vec<(GiftId, bool)> {
        let slots = || layout::packs(false).chain(layout::packs(true));
        let mut out: Vec<(GiftId, bool)> = Vec::new();
        for item in items {
            let Some(slot) = slots().find(|s| self.layout.area(s.frame) == item.area) else {
                continue;
            };
            for place in layout::pack_bonus(&slot) {
                // 하드 층은 화면 가장자리가 어두워진다. 꼬리표는 84, 빈자리는 48쯤이다.
                let tag = self.tagged(layout::bonus_tag(place), 66);
                if let (Some(id), Some(tag)) = (self.bonus_at(place), tag) {
                    out.push((id, tag));
                }
            }
        }
        // 같은 것이 팩마다 다르게 보이면 믿지 않는다.
        let all = out.clone();
        out.retain(|(id, tag)| all.iter().all(|(i, t)| i != id || t == tag));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// 보유 탭의 첫 구획 「테마 팩 한정」. 구획의 처음과 끝이 다 보일 때만 준다.
    fn limited(&self, items: &[Item]) -> Option<Vec<GiftId>> {
        let long = |n: i32| (n as f32 * self.layout.scale) as i32;
        let first = items.first()?.area;
        let top = ((first.y - self.layout.area(Area::new(0, 0, 0, 0)).y) as f32 / self.layout.scale)
            .round() as i32;
        let tan = |[b, g, r]: [u8; 3]| {
            (130..175).contains(&r) && (90..130).contains(&g) && (35..80).contains(&b)
        };
        if self.share(Area::new(1270, top - 83, 250, 44), tan) < 0.25 {
            return None;
        }
        // 다음 구획의 이름이 끼면 줄 사이가 넓어진다.
        let mut last = first.y;
        let mut out = Vec::new();
        for i in items {
            if i.area.y - last > long(210) {
                return Some(out);
            }
            last = i.area.y;
            match i.what {
                What::Gift(id) if i.sure => out.push(id),
                _ => return None,
            }
        }
        None
    }

    /// 카드마다 아래에 붙은 고난.
    fn trials(&mut self, items: &[Item]) -> Vec<Option<Trial>> {
        let cards: Vec<[Area; 3]> = [false, true]
            .into_iter()
            .flat_map(layout::cards)
            .filter(|s| items.iter().any(|i| i.area == self.layout.area(s.frame)))
            .map(|s| layout::trial(s.frame))
            .collect();
        let red = |c: &[Area; 3]| {
            let piece = self.frame.crop(self.layout.area(c[0]), 0.5);
            let pixels = piece.pixels.as_chunks::<4>().0;
            let red = pixels
                .iter()
                .filter(|[b, g, r, _]| *r > 70 && *g < *r / 2 && *b < *r / 2);
            red.count() * 2 > pixels.len()
        };
        if cards.is_empty() || !cards.iter().all(red) {
            return Vec::new();
        }
        let mut found: Vec<Option<Trial>> = vec![None; cards.len()];
        let mut levels: Vec<Option<u8>> = cards
            .iter()
            .map(|c| crate::digits::plus(self.frame.crop(self.layout.area(c[1]), 1.0)))
            .map(|n| n.and_then(|n| u8::try_from(n).ok()))
            .collect();
        for (zoom, ink) in [
            (1.4, Ink::Plain),
            (1.0, Ink::Plain),
            (0.8, Ink::Bright),
            (1.2, Ink::Plain),
        ] {
            let left: Vec<usize> = (0..cards.len()).filter(|i| found[*i].is_none()).collect();
            if left.is_empty() {
                break;
            }
            let cells: Vec<Area> = left
                .iter()
                .flat_map(|i| [cards[*i][1], cards[*i][2]])
                .collect();
            let texts = self.read_cells(&cells, zoom, ink);
            for (&i, [level, text]) in left.iter().zip(texts.as_chunks::<2>().0) {
                let plus = || level.rsplit_once('+')?.1.trim().parse().ok();
                levels[i] = levels[i].or_else(plus);
                found[i] = levels[i].and_then(|l| Trial::parse(l, text));
            }
        }
        found
    }

    /// 이름 끝에 「BokGak」이 붙은 카드면 그 앞의 한글만 남긴 자리. `slot`의 이름 줄은 가운데가 `y`이고,
    /// 카드는 고르는 화면의 `size`배다.
    fn before_bokgak(&self, slot: &Slot, y: i32, size: f32) -> Option<Area> {
        let long = |n: i32| (n as f32 * size).round() as i32;
        let middle = slot.name.x + slot.name.width / 2;
        let (width, height) = crate::tail::SIZE;
        let place = Area::new(
            middle - long(crate::tail::BEFORE),
            y - long(height / 2),
            long(width),
            long(height),
        );
        let zoom = 1.0 / (size * self.layout.scale);
        let start = crate::tail::find(&self.frame.crop(self.layout.area(place), zoom))?;
        let left = middle - long(168);
        let width = middle + long(start - 3) - left;
        Some(Area::new(left, y - long(25), width, long(48)))
    }

    /// 새빨갛거나 보라색인 짧은 이름. 그런 글이 없으면 읽지 않는다.
    fn short_pack(
        &mut self,
        slot: &Slot,
        y: i32,
        size: f32,
        purple: bool,
    ) -> Option<(Match, String)> {
        let long = |n: i32| (n as f32 * size).round() as i32;
        let middle = slot.name.x + slot.name.width / 2;
        let line = Area::new(middle - long(180), y - long(33), long(360), long(68));
        let zoom = 1.0 / (size * self.layout.scale);
        let mut piece = self.frame.crop(self.layout.area(line), zoom);
        apply(Ink::Thrice(purple, 0), &mut piece);
        thrice(&piece, 0)?;
        // 어느 하나로는 못 읽는 때가 있어도 여럿이면 그중에는 읽힌다.
        let views = [20, 40, 30, 10].into_iter().flat_map(|gap| {
            [1.4, 1.0, 2.0, 0.7].map(|zoom| (zoom / size, Ink::Thrice(purple, gap)))
        });
        views.into_iter().find_map(|(zoom, ink)| {
            let text = self.read_cells(&[line], zoom, ink).join(" ");
            Some((agreed(&text, &self.seer.packs)?, text))
        })
    }

    /// 카드 그림으로 먼저 알아보고, 그림으로 모르는 것만 이름을 읽는다.
    /// 「BokGak」이 붙은 카드는 꼬리를 떼고 읽어 짝이 있는 이름 중에서만 찾는다.
    /// 영문 꼬리와 같이 읽으면 한글까지 흐려진다.
    fn pack_names(
        &mut self,
        mut slots: Vec<Slot>,
        views: &[(f32, Ink)],
        y: impl Fn(&Slot) -> i32,
        size: f32,
    ) -> Vec<Option<(Match, String)>> {
        let seer = self.seer;
        // 이름을 읽어야 하는 카드마다 그림이 닮은 팩들.
        let mut families: Vec<Option<Vec<u16>>> = Vec::new();
        let red: Vec<Option<(Match, String)>> = slots
            .iter_mut()
            .map(|slot| {
                let top = Area::new(slot.frame.x + slot.frame.width / 2, slot.frame.y, 0, 0);
                let hook = self.layout.area(top);
                let hook = (hook.x as f32, hook.y as f32);
                let alike = seer.cards.find(self.frame, hook, size * self.layout.scale);
                if let Some(id) = alike.sure() {
                    let (score, next) = (alike.ranked[0].0, alike.ranked[1].0);
                    let margin = score - next;
                    return Some((Match { id, score, margin }, String::new()));
                }
                if alike.extreme {
                    slot.name.y += (layout::EXTREME_NAME as f32 * size) as i32;
                }
                let y = y(slot);
                let family = alike.family();
                let short = match family {
                    Some(_) => None,
                    None => self
                        .short_pack(slot, y, size, false)
                        .or_else(|| self.short_pack(slot, y, size, true)),
                };
                if short.is_none() {
                    families.push(family);
                }
                short
            })
            .collect();
        let mut known = red.iter().map(Option::is_some);
        slots.retain(|_| !known.next().unwrap());
        let mut tailed = vec![false; slots.len()];
        for (slot, tailed) in slots.iter_mut().zip(&mut tailed) {
            if let Some(head) = self.before_bokgak(slot, y(slot), size) {
                slot.name = head;
                *tailed = true;
            }
        }
        let twin = |id: u16| seer.bokgak[usize::from(id)];
        let find = |i: usize, t: &str| match (&families[i], tailed[i]) {
            (Some(family), _) => seer.packs.find_in(t, |id| family.contains(&id)),
            (None, false) => seer.packs.find(t),
            (None, true) => {
                let m = seer.packs.find_in(t, |id| twin(id).is_some())?;
                Some(Match {
                    id: twin(m.id)?,
                    ..m
                })
            }
        };
        let mut rest = self.names(&slots, views, find).into_iter();
        red.into_iter()
            .map(|r| r.or_else(|| rest.next().flatten()))
            .collect()
    }

    /// 지도에서는 영문 꼬리 「BokGak」이 자주 빠진다. 짝이 있는 이름이면 꼬리만 다시 읽어
    /// 어느 쪽인지 가린다. `area`는 창 픽셀로 잰 이름 자리.
    fn full_pack(&mut self, id: PackId, read: &str, area: Area) -> PackId {
        let Some(long) = self.seer.bokgak[usize::from(id)] else {
            return id;
        };
        let cut = area.width * 2 / 5;
        let tail = Area::new(area.x + cut, area.y, area.width - cut, area.height);
        let views = [
            (1.5, Ink::Plain),
            (1.5, Ink::Yellow),
            (2.0, Ink::Bright),
            (1.0, Ink::Plain),
        ];
        let found = has_bokgak(read)
            || views.into_iter().any(|(zoom, ink)| {
                let texts = self.read_sheet(&[(tail, zoom), (area, zoom)], |_| ink);
                texts.iter().any(|t| has_bokgak(t))
            });
        if found { long } else { id }
    }

    fn packs(&mut self) -> Vec<Item> {
        let seer = self.seer;
        let mut best: Vec<Item> = Vec::new();
        for even in [false, true] {
            let slots: Vec<Slot> = layout::packs(even).collect();
            let mut found = self.pack_names(
                slots.clone(),
                &[
                    (1.5, Ink::Plain),
                    (2.1, Ink::Plain),
                    (1.2, Ink::Bright),
                    (1.0, Ink::Plain),
                    (1.5, Ink::Ruby),
                    (1.0, Ink::Ruby),
                    // 오픈런의 어두운 파란 글자와 우.미.다의 연두 글자.
                    (1.5, Ink::Blue),
                    (1.0, Ink::Blue),
                    (1.5, Ink::Yellow),
                    (1.0, Ink::Yellow),
                ],
                layout::pack_middle,
                1.0,
            );
            // 이름 위의 영문 장식까지 읽혀 흐려진 것은 이름 줄만 좁혀서 다시 읽는다.
            for (slot, hit) in slots.iter().zip(&mut found) {
                let line = [layout::pack_line(slot)];
                let vague = |m: &Match| m.plausible() && !m.sure();
                for (zoom, ink) in [(2.0, Ink::Soft), (1.5, Ink::Plain), (1.2, Ink::Bright)] {
                    let Some(old) = hit.as_ref().map(|h| h.0).filter(vague) else {
                        break;
                    };
                    let text = self.read_cells(&line, zoom, ink).join(" ");
                    if let Some(m) = seer.packs.find(&text).filter(|m| m.score > old.score) {
                        *hit = Some((m, text));
                    }
                }
            }
            let items: Vec<Item> = slots
                .iter()
                .zip(found)
                .filter_map(|(slot, hit)| {
                    let (m, read) = hit.filter(|(m, _)| m.plausible())?;
                    Some(Item {
                        area: self.layout.area(slot.frame),
                        what: What::Pack {
                            id: m.id,
                            bonus: self.bonus(slot),
                        },
                        sure: m.sure(),
                        read,
                    })
                })
                .collect();
            let sure = |v: &[Item]| v.iter().filter(|i| i.sure).count();
            if sure(&items) > sure(&best) || best.is_empty() {
                best = items;
            }
            if sure(&best) >= 3 {
                break;
            }
        }
        best
    }

    /// 테마팩 관측 창에 걸린 팩들. 창을 내리면 선반도 따라 움직인다.
    fn hung_packs(&mut self) -> Vec<Item> {
        const PITCH: i32 = 427;
        let (top, bottom) = layout::RAIL_ROOM;
        let blue = |y: i32| {
            let [b, _, r] = self.pixel(layout::RAIL_X, y).map(i32::from);
            b > 70 && b - r > 40
        };
        // 선반의 두께만큼 이어지는 파란색의 위 끝.
        let rail = (top..bottom - 24).find(|y| (1..24).step_by(3).all(|d| blue(y + d)));
        let Some(rail) = rail else {
            return Vec::new();
        };
        let slots: Vec<Slot> = [rail - PITCH, rail, rail + PITCH]
            .into_iter()
            .flat_map(layout::hung_packs)
            .filter(|s| s.name.y >= top && s.name.y + s.name.height <= bottom)
            .collect();
        let views = [(2.0, Ink::Plain), (2.6, Ink::Plain), (2.0, Ink::Bright)];
        let y = |s: &Slot| s.name.y + s.name.height / 2;
        let found = self.pack_names(slots.clone(), &views, y, layout::HUNG);
        let mut items = Vec::new();
        for (slot, hit) in slots.iter().zip(found) {
            let Some((m, read)) = hit.filter(|(m, _)| m.sure()) else {
                continue;
            };
            let mut frame = slot.frame;
            let end = frame.y + frame.height;
            frame.y = frame.y.max(top);
            frame.height = end.min(bottom) - frame.y;
            items.push(Item {
                area: self.layout.area(frame),
                what: What::Pack {
                    id: m.id,
                    bonus: Vec::new(),
                },
                sure: true,
                read,
            });
        }
        items
    }

    fn bonus(&self, slot: &Slot) -> Vec<GiftId> {
        layout::pack_bonus(slot)
            .into_iter()
            .filter_map(|a| self.bonus_at(a))
            .collect()
    }

    fn bonus_at(&self, a: Area) -> Option<GiftId> {
        let (cx, cy) = (a.x + a.width / 2, a.y + a.height / 2);
        // 여기는 테두리가 없지만 등급 숫자의 자리는 격자와 같은 비율이다.
        let k = 0.57;
        let grade = self.grade(cx, cy - 16, k);
        self.icon((cx as f32, cy as f32), 70.0, grade)
            .filter(icon::sure)
            .map(|m| m.id)
    }

    /// 가운데 `(x, y)`에 있는 한 변 `size`짜리 아이콘 (기준 좌표).
    fn icon(&self, (x, y): (f32, f32), size: f32, grade: Option<u8>) -> Option<Match> {
        let a = self.layout.area(Area::new(x as i32, y as i32, 0, 0));
        let grades = &self.seer.grades;
        self.seer.icons.find(
            self.frame,
            (a.x as f32, a.y as f32),
            size * self.layout.scale,
            |id| grade.is_none_or(|g| grades[usize::from(id)] == g),
        )
    }

    /// 획이 굵고 줄이 바짝 붙어 있어 통째로는 못 읽는 이름이 있다. 한 줄씩 따로 읽고, 시도마다 잘
    /// 읽힌 줄이 다르니 줄끼리 골라 맞춘다.
    fn names_by_line(
        &mut self,
        slots: &[Slot],
        found: &mut [Option<(Match, String)>],
        find: impl Fn(usize, &str) -> Option<Match>,
    ) {
        let mut reads: Vec<[Vec<String>; 3]> = vec![Default::default(); slots.len()];
        for (zoom, percent) in [(1.2, 130), (1.5, 150), (0.7, 115), (1.2, 150)] {
            let left: Vec<usize> = (0..slots.len())
                .filter(|&i| !found[i].as_ref().is_some_and(|(m, _)| m.sure()))
                .collect();
            if left.is_empty() {
                break;
            }
            let lines: Vec<Area> = left
                .iter()
                .flat_map(|&i| layout::name_lines(&slots[i]))
                .collect();
            let texts = self.read_cells(&lines, zoom, Ink::Name(percent));
            for (&i, text) in left.iter().zip(texts.as_chunks::<3>().0) {
                for (all, t) in reads[i].iter_mut().zip(text) {
                    all.push(t.clone());
                }
                let [top, middle, bottom] = &reads[i];
                for a in top {
                    for b in middle {
                        for c in bottom {
                            let text = [a.as_str(), b, c].join(" ");
                            if let Some(m) = find(i, &text)
                                && found[i].as_ref().is_none_or(|(old, _)| m.score > old.score)
                            {
                                found[i] = Some((m, text));
                            }
                        }
                    }
                }
            }
        }
    }

    fn formation(&mut self) -> Vec<Item> {
        let seer = self.seer;
        let slots: Vec<Slot> = layout::formation().collect();
        let find = |sinner: usize, text: &str| {
            let key = Key::new(text);
            let mut scores: Vec<(f32, u16)> = seer
                .identities
                .iter()
                .enumerate()
                .filter(|(_, (s, _))| usize::from(*s) == sinner)
                .map(|(i, (_, name))| {
                    (
                        similarity(name, &key).max(contained(name, &key) - 0.08),
                        i as u16,
                    )
                })
                .collect();
            scores.sort_by(|a, b| b.0.total_cmp(&a.0));
            Some(Match {
                id: scores.first()?.1,
                score: scores[0].0,
                margin: scores[0].0 - scores.get(1).map_or(0.0, |s| s.0),
            })
        };
        let mut found = self.names(
            &slots,
            &[
                (1.6, Ink::Yellow),
                (1.3, Ink::Plain),
                (1.0, Ink::Yellow),
                (1.0, Ink::Bright),
                (2.2, Ink::Yellow),
                (2.0, Ink::Plain),
                (0.8, Ink::Yellow),
            ],
            find,
        );
        self.names_by_line(&slots, &mut found, find);
        slots
            .iter()
            .zip(found)
            .filter_map(|(slot, hit)| {
                let (m, read) = hit.filter(|(m, _)| m.plausible())?;
                Some(Item {
                    area: self.layout.area(slot.frame),
                    what: What::Identity(m.id),
                    sure: m.sure(),
                    read,
                })
            })
            .collect()
    }

    /// "획득했습니다" 창. 이름은 아이콘 아래 색 상자에 있다.
    /// 지도에 적힌, 지금 있는 테마팩.
    fn here(&mut self) -> Vec<Item> {
        let seer = self.seer;
        let area = self.layout.pinned(layout::MAP_PACK);
        let slot = Slot {
            name: area,
            frame: area,
        };
        let mut best: Option<(Match, String)> = None;
        for (zoom, ink) in [(1.6, Ink::Red), (2.2, Ink::Red), (1.6, Ink::Bright)] {
            let text = self.read_sheet(&[(slot.name, zoom)], |_| ink).join(" ");
            if let Some(m) = seer.packs.find(&text)
                && best.as_ref().is_none_or(|(b, _)| m.score > b.score)
            {
                best = Some((m, text));
            }
            if best.as_ref().is_some_and(|(m, _)| m.sure()) {
                break;
            }
        }
        best.into_iter()
            .filter(|(m, _)| m.plausible())
            .map(|(m, read)| Item {
                area: slot.frame,
                what: What::Pack {
                    id: self.full_pack(m.id, &read, area),
                    bonus: Vec::new(),
                },
                sure: m.sure(),
                read,
            })
            .collect()
    }

    fn keywords(&mut self) -> Vec<Item> {
        let known = Index::new(KEYWORDS);
        let slots: Vec<Slot> = layout::keywords().collect();
        let views = [(1.4, Ink::Plain), (2.0, Ink::Bright)];
        let found = self.names(&slots, &views, |_, t| known.find(t));
        // 순서가 정해져 있으니 몇 칸만 읽혀도 나머지를 안다. 내려 봤으면 첫 칸이 화상이 아니다.
        let mut votes = [0u8; KEYWORDS.len()];
        for (i, hit) in found.iter().enumerate() {
            if let Some((m, _)) = hit.as_ref().filter(|(m, _)| m.sure())
                && let Some(first) = usize::from(m.id).checked_sub(i)
            {
                votes[first] += 1;
            }
        }
        let Some((first, 3..)) = (0..).zip(votes).max_by_key(|v| v.1) else {
            return Vec::new();
        };
        slots
            .iter()
            .zip(found)
            .zip(first..KEYWORDS.len() as u8)
            .map(|((slot, hit), keyword)| Item {
                area: self.layout.area(slot.frame),
                what: What::Keyword(keyword),
                sure: true,
                read: hit.map_or(String::new(), |h| h.1),
            })
            .collect()
    }

    /// 이름만 적힌 자리들의 기프트. 확실한 것만.
    fn picked(&mut self, names: &[Area]) -> Vec<GiftId> {
        let slots = names.iter().map(|a| Slot {
            name: *a,
            frame: *a,
        });
        self.gifts(slots.collect(), 1.6)
            .into_iter()
            .filter(|i| i.sure)
            .filter_map(|i| match i.what {
                What::Gift(id) => Some(id),
                _ => None,
            })
            .collect()
    }

    /// 셋 다 고를 수 있으면(별의 가호) 보여 주는 셋이 다 내 것이 된다. 덜 고르는 판이면 무엇을
    /// 골랐는지 모르므로 획득 창에 맡긴다.
    fn start_gifts(&mut self) -> Vec<GiftId> {
        let count = self.read_cells(&[layout::START_COUNT], 1.0, Ink::Bright);
        match count_of(&count[0]) {
            Some((_, 3..)) => self.picked(&layout::START_GIFTS),
            _ => Vec::new(),
        }
    }

    fn refresh(&mut self) -> Option<(u8, Area)> {
        let a = layout::REFRESH;
        let text = Area::new(a.x + 66, a.y + 12, a.width - 72, a.height - 24);
        // 위쪽 막대가 창 위에 붙는지 가운데 배치를 따라가는지는 창 비율에 따라 다르다.
        let l = self.layout;
        let places = [(l.area(text), l.area(a)), (l.pinned(text), l.pinned(a))];
        let places = &places[..if l.top.abs() < 4.0 { 1 } else { 2 }];
        for zoom in [0.6, 1.0, 1.4] {
            for (text, whole) in places {
                let read = self.read_sheet(&[(*text, zoom)], |_| Ink::Bright);
                if let Some((left, _)) = count_of(&read[0]) {
                    return Some((left, *whole));
                }
            }
        }
        None
    }

    fn entry(&mut self) -> bool {
        let known = Key::new("보너스");
        [2.0, 1.0].into_iter().any(|zoom| {
            let text = self.read_cells(&[layout::STARLIGHT], zoom, Ink::Bright);
            contained(&known, &Key::new(&text[0])) > 0.8
        })
    }

    fn acquired(&mut self) -> Vec<Item> {
        let slot = Slot {
            name: Area::new(640, 805, 360, 100),
            frame: Area::new(640, 440, 360, 470),
        };
        self.gifts(vec![slot], 1.3)
    }

    fn event(&mut self) -> Vec<Item> {
        let story = {
            let area = Area::new(140, 610, 1100, 360);
            let picture = self
                .frame
                .crop(self.layout.area(area), 1.0 / self.layout.scale);
            let lines = self.reader.read(&picture).into_iter();
            Key::new(&lines.map(|l| l.text).collect::<Vec<_>>().join(" "))
        };
        // 배율에 따라 못 읽는 글자가 다르다. 다 알아볼 때까지만 다시 읽는다.
        let mut titles: Vec<Title> = Vec::new();
        let mut best = None;
        for zoom in [1.0, 0.7, 1.4] {
            self.read_titles(&mut titles, zoom);
            best = self.seer.match_event(&titles, &story);
            if best.as_ref().is_some_and(EventMatch::whole) {
                break;
            }
        }
        let Some(best) = best else {
            return Vec::new();
        };
        let hits = best.hits.into_iter().zip(titles);
        hits.filter(|(h, _)| h.1 >= 0.45)
            .map(|((choice, score), t)| Item {
                area: self.layout.area(Area::new(1376, t.y - 64, 956, 212)),
                what: What::Choice {
                    event: best.event,
                    choice,
                },
                sure: score >= SURE_CHOICE,
                read: t.reads.join(" | "),
            })
            .collect()
    }

    /// 선택지 제목을 읽어 `titles`에 보탠다. 제목은 굵고 큰 글씨, 그 아래 설명은 작은 글씨다.
    fn read_titles(&mut self, titles: &mut Vec<Title>, zoom: f32) {
        let area = Area::new(1440, 340, 1000, 660);
        let picture = self
            .frame
            .crop(self.layout.area(area), zoom / self.layout.scale);
        let mut lines: Vec<(i32, String)> = self
            .reader
            .read(&picture)
            .into_iter()
            .filter(|l| l.height / zoom >= 32.0 && l.x / zoom < 120.0)
            .map(|l| (area.y + (l.y / zoom) as i32, l.text))
            .collect();
        lines.sort_by_key(|l| l.0);
        // 긴 제목은 두 줄이 된다. 선택지끼리는 훨씬 멀다.
        let mut fresh: Vec<Title> = Vec::new();
        let mut last = i32::MIN / 2;
        for (y, text) in lines {
            match fresh.last_mut() {
                Some(t) if y - last < 80 => {
                    t.reads[0].push(' ');
                    t.reads[0] += &text;
                }
                _ => fresh.push(Title {
                    y,
                    reads: vec![text],
                }),
            }
            last = y;
        }
        for t in fresh {
            match titles.iter_mut().find(|o| (o.y - t.y).abs() < 80) {
                Some(old) => old.reads.extend(t.reads),
                None => titles.push(t),
            }
        }
        titles.sort_by_key(|t| t.y);
    }

    /// 아래에 늘어선 수감자들의 정신력. 숫자 바탕이 회색이면 0, 파랑이면 그보다 높다.
    fn sanity(&self) -> [Option<i8>; 12] {
        let mut out = [None; 12];
        for (i, slot) in out.iter_mut().enumerate() {
            let (cx, cy) = (185 + (i as f32 * 138.4) as i32, 1285);
            // 숫자 위아래의 바탕.
            let ground = [(-7, -17), (0, -18), (7, -17), (-7, 17), (0, 18), (7, 17)];
            let mut tint: Vec<i32> = Vec::new();
            for (dx, dy) in ground {
                let [b, g, r] = self.pixel(cx + dx, cy + dy).map(i32::from);
                if b.max(g).max(r) > 60 {
                    tint.push(b - r);
                }
            }
            tint.sort_unstable();
            *slot = match tint.get(tint.len() / 2) {
                _ if tint.len() < 4 => None,
                Some(-20..=20) => Some(0),
                Some(50..) => {
                    let area = self.layout.area(Area::new(cx - 15, cy - 15, 31, 30));
                    let picture = self.frame.crop(area, 2.0 / self.layout.scale);
                    let value = crate::digits::read(&picture);
                    value.filter(|v| (1..=45).contains(v)).map(|v| v as i8)
                }
                _ => None,
            };
        }
        out
    }

    /// 이름 없이 아이콘만 있는 격자. `cell`은 테두리까지의 칸 한 변(기준 좌표).
    /// 합성창의 보유 목록. 지금 만들 수 있는 것이 있으면 게임이 노란 「합성 가능」 아래에 그 그림자를
    /// 먼저 늘어놓는다. 가진 것은 갈색 「보유 E.G.O 기프트」 아래부터다.
    fn fusing(&mut self) -> Vec<Item> {
        let (top, bottom) = (380, 952);
        let run = |banner: fn([u8; 3]) -> bool| {
            let mut long = 0;
            (top..=bottom).step_by(2).find(|y| {
                long = if banner(self.pixel(1274, *y)) {
                    long + 1
                } else {
                    0
                };
                long >= 8
            })
        };
        let brown = run(|[b, g, r]| {
            (110..215).contains(&r) && r > b.saturating_add(55) && (70..125).contains(&g)
        });
        let yellow = run(|[b, g, r]| r > 190 && g > 145 && b < 60);
        let from = match (brown, yellow) {
            (Some(y), _) => y,
            (None, Some(_)) => return Vec::new(),
            (None, None) => 420,
        };
        self.grid(&layout::FUSE_COLUMNS, from.max(420), bottom, 152.0)
    }

    fn grid(&mut self, columns: &[i32], top: i32, bottom: i32, cell: f32) -> Vec<Item> {
        let mut items = Vec::new();
        for cx in columns {
            for (cy, grade) in self.cells(*cx, top, bottom, cell) {
                // 스크롤 때문에 아래가 잘린 칸은 다른 아이콘처럼 보인다.
                if cy + (cell * 0.3) as i32 > bottom {
                    continue;
                }
                let half = (cell / 2.0) as i32;
                let area = Area::new(cx - half, cy - half, half * 2, half * 2);
                let Some(m) = self.icon((*cx as f32, cy as f32 - 3.0), cell * 0.74, grade) else {
                    continue;
                };
                items.push(Item {
                    area: self.layout.area(area),
                    what: What::Gift(m.id),
                    sure: icon::sure(&m),
                    read: String::new(),
                });
            }
        }
        items.sort_by_key(|i| (i.area.y / 20, i.area.x));
        items
    }

    /// 한 열을 내려가며 칸을 찾는다. 줄 높이는 스크롤에 따라 달라지지만, 칸마다 왼쪽 위에
    /// 샛노란 등급 숫자가 있다. 흐려진 칸에서도 숫자는 밝다. 칸 가운데 높이와 등급을 준다.
    fn cells(&self, cx: i32, top: i32, bottom: i32, cell: f32) -> Vec<(i32, Option<u8>)> {
        let k = cell / 152.0;
        let at = |v: f32| (v * k).round() as i32;
        let lit = |y: i32| {
            (at(-64.0)..=at(-44.0))
                .step_by(2)
                .any(|dx| self.yellow(cx + dx, y))
        };
        let mut found = Vec::new();
        let mut start = None;
        for y in (top..=bottom).step_by(2) {
            match (start, lit(y)) {
                (None, true) => start = Some(y),
                (Some(from), false) => {
                    if (at(36.0)..=at(54.0)).contains(&(y - from)) {
                        found.push((y + at(26.0), self.grade(cx, y, k)));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        found
    }

    /// 등급 숫자의 세로줄을 센다. `bottom`은 숫자의 아래 끝. IV와 V는 비스듬해서 세지 못한다.
    fn grade(&self, cx: i32, bottom: i32, k: f32) -> Option<u8> {
        let count = |up: f32| {
            let y = bottom - (up * k) as i32;
            let mut bars = 0;
            let mut inside = false;
            for x in (cx - (68.0 * k) as i32)..(cx - (20.0 * k) as i32) {
                let now = self.yellow(x, y);
                bars += u8::from(now && !inside);
                inside = now;
            }
            bars
        };
        let bars = count(20.0);
        ((1..=3).contains(&bars) && count(10.0) == bars && count(30.0) == bars).then_some(bars)
    }

    fn yellow(&self, x: i32, y: i32) -> bool {
        let [b, g, r] = self.pixel(x, y);
        r > 200 && (130..225).contains(&g) && b < 90
    }

    /// 기준 좌표의 점 하나 (파랑, 초록, 빨강). 창 밖이면 검정.
    fn pixel(&self, x: i32, y: i32) -> [u8; 3] {
        let a = self.layout.area(Area::new(x, y, 0, 0));
        let (w, h) = (self.frame.width as i32, self.frame.height as i32);
        if a.x < 0 || a.y < 0 || a.x >= w || a.y >= h {
            return [0; 3];
        }
        let at = (a.y as usize * w as usize + a.x as usize) * 4;
        [0, 1, 2].map(|c| self.frame.pixels[at + c])
    }
}

/// 가장 밝은 1%의 밝기 (0~255). 확인 창 뒤로 물러난 화면은 어둡게 깔린다.
fn brightness(piece: &Frame) -> u8 {
    let mut counts = [0u32; 256];
    for p in piece.pixels.as_chunks::<4>().0 {
        counts[usize::from(p[0].max(p[1]).max(p[2]))] += 1;
    }
    let mut left = piece.width * piece.height / 100;
    for (value, count) in counts.iter().enumerate().rev() {
        if *count > left {
            return value as u8;
        }
        left -= count;
    }
    0
}

/// 세로로만 `percent`%로 늘린다.
fn taller(piece: &Frame, percent: u16) -> Frame {
    let line = piece.width as usize * 4;
    let rows = piece.height as usize;
    let height = rows * usize::from(percent) / 100;
    let mut pixels = Vec::with_capacity(line * height);
    for y in 0..height {
        let at = (y as f32 + 0.5) * 100.0 / f32::from(percent) - 0.5;
        let at = at.clamp(0.0, rows as f32 - 1.0);
        let (above, part) = (at as usize, at.fract());
        let below = (above + 1).min(rows - 1);
        for x in 0..line {
            let of = |row: usize| f32::from(piece.pixels[row * line + x]);
            pixels.push((of(above) * (1.0 - part) + of(below) * part) as u8);
        }
    }
    Frame {
        width: piece.width,
        height: height as u32,
        pixels,
    }
}

/// 가운데의 짧은 글을 세 번 늘어놓은 그림. 두 글자뿐인 줄은 글자 읽기가 글로 보지 않는다.
/// 글이 없거나 길면 `None`.
fn thrice(piece: &Frame, gap: usize) -> Option<Frame> {
    let (w, h) = (piece.width as usize, piece.height as usize);
    let lit = |x: usize, y: usize| piece.pixels[(y * w + x) * 4 + 2] > 128;
    let column = |x: &usize| (0..h).filter(|y| lit(*x, *y)).count() * 16 > h;
    let row = |y: &usize| (0..w).filter(|x| lit(*x, *y)).count() * 16 > h;
    let (left, right) = ((0..w).find(column)?, (0..w).rfind(column)? + 1);
    let (top, bottom) = ((0..h).find(row)?, (0..h).rfind(row)? + 1);
    let (wide, tall) = (right - left, bottom - top);
    if wide < tall || wide > tall * 4 {
        return None;
    }
    let gap = tall * gap / 100;
    let (width, height) = ((wide + gap) * 3 + gap, tall + gap * 2);
    let mut pixels = vec![0; width * height * 4];
    for i in 0..3 * tall {
        let (n, y) = (i / tall, i % tall);
        let from = ((top + y) * w + left) * 4;
        let to = ((gap + y) * width + gap + n * (wide + gap)) * 4;
        pixels[to..to + wide * 4].copy_from_slice(&piece.pixels[from..from + wide * 4]);
    }
    Some(Frame {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

/// 세 번 늘어놓은 글을 읽은 것에서 이름 하나. 둘 이상이 같은 이름이어야 한다.
fn agreed(text: &str, names: &Index) -> Option<Match> {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
    if letters.len() < 6 || !letters.len().is_multiple_of(3) {
        return None;
    }
    let found: Vec<Match> = letters
        .chunks_exact(letters.len() / 3)
        .filter_map(|c| names.find(&c.iter().collect::<String>()))
        .filter(Match::sure)
        .collect();
    let same = |m: &&Match| found.iter().filter(|o| o.id == m.id).count() >= 2;
    found.iter().find(same).copied()
}

fn apply(ink: Ink, piece: &mut Frame) {
    if let Ink::Thrice(purple, _) = ink {
        for p in piece.pixels.as_chunks_mut::<4>().0 {
            let v = match purple {
                true => p[2].min(p[0]).saturating_sub(p[1]).saturating_sub(40),
                false => p[2].saturating_sub(p[0].max(p[1])).saturating_sub(80),
            };
            p[..3].fill(v.saturating_mul(if purple { 6 } else { 3 }));
        }
        return;
    }
    let grey: Option<fn(&[u8]) -> u8> = match ink {
        Ink::Plain | Ink::Soft | Ink::Thrice(..) => return,
        Ink::Bright => None,
        Ink::Vivid => Some(|p| p[0].max(p[1]).max(p[2])),
        Ink::Blue => Some(|p| p[0]),
        Ink::Red => Some(|p| p[2]),
        Ink::Name(_) => Some(|p| {
            // 글자는 거의 한 색이고, 테두리 장식은 더 밝거나 어둡다.
            let off = p[0]
                .abs_diff(1)
                .max(p[1].abs_diff(198))
                .max(p[2].abs_diff(252));
            255u8.saturating_sub(off.saturating_mul(3))
        }),
        Ink::Ruby => Some(|p| {
            let off = p[0]
                .abs_diff(33)
                .max(p[1].abs_diff(45))
                .max(p[2].abs_diff(197));
            255u8.saturating_sub(off.saturating_mul(4))
        }),
        Ink::Yellow => Some(|p| p[1].min(p[2]).saturating_sub(p[0]).saturating_sub(40)),
    };
    if let Some(grey) = grey {
        for p in piece.pixels.as_chunks_mut::<4>().0 {
            let v = grey(p);
            p[..3].fill(v);
        }
    }
    // 글자가 없는 어두운 칸까지 키우면 잡음이 글자로 읽힌다.
    let top = u32::from(brightness(piece));
    if !(40..230).contains(&top) {
        return;
    }
    for v in &mut piece.pixels {
        *v = (u32::from(*v) * 250 / top).min(255) as u8;
    }
}

/// "히스클리프 스킬 교체" → 6.
fn sinner_of(text: &str) -> Option<u8> {
    let key = Key::new(text);
    let score = |i: &usize| contained(&Key::new(SINNERS[*i]), &key);
    let best = (0..SINNERS.len()).max_by(|a, b| score(a).total_cmp(&score(b)))?;
    // 두 글자 이름은 자모 하나만 틀려도 다른 이름이 된다.
    let enough = if SINNERS[best].chars().count() < 3 {
        0.99
    } else {
        0.75
    };
    (score(&best) >= enough).then_some(best as u8)
}

/// 흐리게 읽힌 제목이 `among` 중 누구 이름에 제일 가까운지. 비슷비슷하면 모른다.
pub fn nearest_sinner(text: &str, among: &[u8]) -> Option<u8> {
    let key = Key::new(text);
    let mut near: Vec<(f32, u8)> = among
        .iter()
        .map(|s| (contained(&Key::new(SINNERS[usize::from(*s)]), &key), *s))
        .collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    match near[..] {
        [] => None,
        [(_, only)] => Some(only),
        [(first, who), (second, _), ..] => (first >= 0.4 && first - second >= 0.15).then_some(who),
    }
}

/// 상점의 "히스클리프 스킬 교체" 칸. 기프트가 아니다.
fn is_skill_swap(text: &str) -> bool {
    let key = Key::new(text);
    contained(&Key::new("스킬 교체"), &key) > 0.6
        || SINNERS.iter().any(|s| {
            let name = Key::new(s);
            name.len() > 5 && contained(&name, &key) > 0.8
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_written_three_times_must_agree() {
        let names = Index::new(["교본", "낙화", "오픈런"]);
        let id = |t: &str| agreed(t, &names).map(|m| m.id);
        assert_eq!(id("교본 교본 교본"), Some(0));
        // 받침이 뭉개져도 다른 팩과 헷갈릴 이름은 아니다.
        assert_eq!(id("교보교보교보"), Some(0));
        assert_eq!(id("오픈런오픈런오픈런"), Some(2));
        for bad in ["교본", "교본 결혼 일최", "", "111"] {
            assert_eq!(id(bad), None, "{bad}");
        }
    }

    #[test]
    fn refreshes_left_survive_common_misreads() {
        assert_eq!(count_of("새로고침 4/5"), Some((4, 5)));
        assert_eq!(count_of("세로고참 9/5Jl"), Some((4, 5)));
        assert_eq!(count_of("O / 5"), Some((0, 5)));
        assert_eq!(count_of("새로고침 k/5"), None);
        assert_eq!(count_of("3452 1150"), None);
    }

    #[test]
    fn a_cut_title_still_gives_its_number() {
        let read = |t: &[&str]| leading_floor(&t.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert_eq!(read(&["6송", "6중", "", "6 용"]), Some(6));
        assert_eq!(read(&["12송", "12용"]), Some(12));
        assert_eq!(read(&["6송", "8송"]), None);
        assert_eq!(read(&["6송", ""]), None);
        assert_eq!(read(&["6", "99송", "송"]), None);
    }

    #[test]
    fn floor_survives_common_misreads() {
        assert_eq!(floor_of("1증 테마팩 선택"), Some(1));
        assert_eq!(floor_of("I2층 테마팩 선택"), Some(12));
        assert_eq!(floor_of("층 탐사 중"), None);
        assert_eq!(floor_of("99층"), None);
    }
}
