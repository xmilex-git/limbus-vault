//! 앱이 아는 것과, 화면·사용자의 입력에 따라 그것이 바뀌는 규칙. 창과는 상관없어서 시험할 수 있다.

use guide::advise::{Advisor, Fit, suggest};
use guide::data::{Data, GiftId, PackId};
use guide::names::Index;
use guide::progress::Progress;
use guide::store::Store;
use platform::{Area, Frame, image};
use vision::screen::{GiftTab, Kind, Screen, What, nearest_sinner};

use crate::marks::Tips;
use crate::panel::View;
use crate::settings::Settings;
use crate::supply::Supply;
use crate::ui::{Act, Page, Tab};

const PROGRESS: &str = "진행";
const SETTINGS: &str = "설정";
const MISTAKES: &str = "잘못 읽음";
/// 편성에서 이만큼은 읽혀야 믿는다.
const ENOUGH: usize = 5;
/// 별의 가호가 다 있을 때의 테마팩 새로고침 횟수.
const REFRESHES: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    /// 게임이 안 켜져 있다.
    Waiting,
    Watching,
    /// 한국어 글자 읽기가 설치돼 있지 않다.
    NoReader,
}

/// 잘못 읽은 것을 고치는 중. 그 순간의 화면을 들고 있다.
pub struct Fix {
    frame: Frame,
    pub screen: Screen,
    pub wrong: Option<usize>,
    /// 맞는 답의 보기. 무엇의 번호인지는 고른 칸의 종류를 따른다.
    pub options: Vec<u16>,
}

pub struct State {
    pub supply: Supply,
    pub progress: Progress,
    pub settings: Settings,
    store: Box<dyn Store>,
    clock: fn() -> String,
    pub status: Status,
    /// 마지막으로 읽은 화면.
    pub screen: Option<Screen>,
    /// 바로 앞의 다른 화면. 합성에서 얻은 것인지 가린다.
    before: Kind,
    /// 상점에서 마지막으로 본 스킬 교체가 누구 것인지. 교체 화면에서 이름을 못 읽으면 쓴다.
    offered: Vec<u8>,
    /// 그중 방금 누른 것.
    asked: Option<u8>,
    /// 상점에서 마지막으로 본, 안 산 기프트. 키워드 새로고침 창에서는 가려진다.
    shelf: Vec<GiftId>,
    /// 고를 때 본 팩마다의 클리어 보너스.
    bonuses: Vec<(PackId, Vec<GiftId>)>,
    /// 이상한 층을 한 번 봤다. 또 보이면 믿는다.
    odd: Option<u8>,
    pub tips: Option<Tips>,
    pub fits: Vec<Fit>,
    packs: Vec<PackId>,
    /// 시작 키워드가 주는 기프트와 관측에서 고른 기프트. 다음 화면으로 넘어가면 얻은 것이 된다.
    /// 획득 창은 하나씩 빨리 넘겨서 놓칠 때가 많다.
    coming: [Vec<GiftId>; 2],
    /// 마지막으로 본 팩들과, 이 층에서 팩이 바뀐 횟수. 새로고침 횟수가 안 읽힐 때 쓴다.
    rolled: (Vec<PackId>, u8),
    /// 공략을 이번 등반에서 골랐다. 새 등반으로 넘어가도 남긴다.
    fresh: bool,
    pub tab: Tab,
    pub open: bool,
    pub fix: Option<Fix>,
    pub notice: Option<String>,
    pub page: Page,
    /// 본 창에서 펼쳐 본 공략.
    pub looking: Option<usize>,
    /// 정리한 것 대신 원본 글을 보는 중.
    pub reading: bool,
    /// 크게 보고 있는 그림.
    pub zoom: Option<u16>,
    /// 새 단축키를 기다리는 중.
    pub capturing: bool,
    /// 데이터 상태 한 줄.
    pub news: String,
    pub new_version: Option<String>,
}

impl State {
    pub fn new(store: Box<dyn Store>, supply: Supply, clock: fn() -> String) -> Self {
        let load = |name| store.load(name).ok().flatten().unwrap_or_default();
        let progress = Progress::from_text(&load(PROGRESS), &supply.data);
        let settings = Settings::from_text(&load(SETTINGS));
        let mut s = Self {
            supply,
            progress,
            settings,
            store,
            clock,
            status: Status::Waiting,
            screen: None,
            before: Kind::Other,
            offered: Vec::new(),
            asked: None,
            shelf: Vec::new(),
            bonuses: Vec::new(),
            odd: None,
            tips: None,
            fits: Vec::new(),
            packs: Vec::new(),
            coming: Default::default(),
            rolled: Default::default(),
            fresh: false,
            tab: Tab::Now,
            open: false,
            fix: None,
            notice: None,
            page: Page::Guides,
            looking: None,
            reading: false,
            zoom: None,
            capturing: false,
            news: "새 데이터 확인 중".into(),
            new_version: None,
        };
        s.fits = suggest(&s.supply.data, &s.progress.lineup);
        s.recognise();
        s
    }

    pub fn kind(&self) -> Kind {
        self.screen.as_ref().map_or(Kind::Other, |s| s.kind)
    }

    pub fn data(&self) -> &Data {
        &self.supply.data
    }

    pub fn advisor(&self) -> Option<Advisor<'_>> {
        Some(Advisor {
            data: &self.supply.data,
            guide: self.supply.data.guides.get(self.progress.guide?)?,
            progress: &self.progress,
        })
    }

    pub fn view(&self) -> View<'_> {
        View {
            data: &self.supply.data,
            progress: &self.progress,
            fits: &self.fits,
            kind: self.kind(),
            tips: self.tips.as_ref(),
            packs: &self.packs,
            picked: self.screen.as_ref().map_or(&[], |s| &s.picked),
            tab: self.tab,
            open: self.open,
            fix: self.fix.as_ref(),
            notice: self.notice.as_deref(),
        }
    }

    pub fn saved(&self) -> &dyn Store {
        self.store.as_ref()
    }

    pub fn store(&mut self) -> &mut dyn Store {
        self.store.as_mut()
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some(text.into());
    }

    fn keep(&mut self, before: &Progress) {
        if self.progress != *before {
            let text = self.progress.to_text(&self.supply.data);
            if self.store.save(PROGRESS, &text).is_err() {
                self.say("진행 저장 실패");
            }
        }
    }

    fn keep_settings(&mut self) {
        if self.store.save(SETTINGS, &self.settings.to_text()).is_err() {
            self.say("설정 저장 실패");
        }
    }

    pub fn change_settings(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.settings);
        self.keep_settings();
    }

    /// 옛 등반을 비운다. 지난 등반은 남기지 않는다. 이번에 새로 고른 공략만 이어서 쓴다.
    fn start_over(&mut self) {
        let chosen = self
            .fresh
            .then_some((self.progress.guide, self.progress.plan));
        self.progress.restart();
        if let Some((guide, plan)) = chosen {
            (self.progress.guide, self.progress.plan) = (guide, plan);
            self.progress.by_hand = true;
        }
        self.recognise();
        self.coming = Default::default();
        self.rolled = Default::default();
        self.bonuses.clear();
        self.say("새 등반 시작함");
    }

    /// 편성과 제일 많이 겹치는 덱을 고른다. 사용자가 직접 골랐으면 그대로 두고, 이미 오르는 중이면
    /// 고른 것이 없을 때만 한다.
    fn recognise(&mut self) {
        let p = &self.progress;
        if p.by_hand || p.guide.is_some() && p.floor > 0 || p.lineup.is_empty() {
            return;
        }
        let best = self.fits.first().filter(|f| f.is_deck()).map(|f| f.guide);
        if best != p.guide {
            self.follow(best);
        }
    }

    fn follow(&mut self, guide: Option<usize>) {
        let plans = |g: usize| !self.data().guides[g].plans.is_empty();
        let plan = guide.filter(|g| plans(*g)).map(|_| 0);
        self.progress.guide = guide;
        self.progress.fuse_all = None;
        self.progress.plan = plan;
    }

    /// 화면을 읽었다. 믿기 어려운 층이라 한 번 더 봐야 하면 참을 돌려준다.
    pub fn seen(&mut self, mut screen: Screen) -> bool {
        if screen.kind == Kind::Shop && !screen.swaps.is_empty() {
            self.offered = screen.swaps.iter().map(|s| s.0).collect();
        }
        if screen.kind == Kind::Shop {
            let gift = |i: &vision::screen::Item| match i.what {
                What::Gift(g) if i.sure && !screen.picked.contains(&g) => Some(g),
                _ => None,
            };
            self.shelf = screen.items.iter().filter_map(gift).collect();
        }
        if screen.kind == Kind::Map {
            for i in &mut screen.items {
                if let What::Pack { id, .. } = &mut i.what {
                    *id = self.chosen(*id);
                    // 흐린 글씨라 조금 틀리게 읽혀도, 방금 고르는 화면에 있던 팩이면 맞다.
                    i.sure |= self.bonuses.iter().any(|(p, _)| p == id);
                }
            }
        }
        if let Some((who, _)) = &mut screen.skills {
            let near = || nearest_sinner(&screen.swap_title, &self.offered);
            *who = who.or(self.asked).or_else(near);
        }
        let start = self.progress.clone();
        let kind = screen.kind;
        let old_kind = self.kind();
        if kind != old_kind {
            self.open = false;
            if old_kind != Kind::Other {
                self.before = old_kind;
            }
        }
        // 등반을 시작하는 화면이 나왔는데 이미 몇 층에 있다고 알고 있으면 새 등반이다.
        let floor = match kind {
            Kind::StartKeyword | Kind::Observe if self.progress.floor > 0 => Some(0),
            Kind::Formation if screen.entry && self.progress.started() => Some(0),
            _ => screen.floor,
        };
        // 지도의 길 선이 "1층" 앞을 지나가면 "11층"으로 읽힌다. 팩이 그대로면 층도 그대로다.
        let floor = match kind {
            Kind::Map if self.stays(&screen) => Some(self.progress.floor),
            _ => floor,
        };
        let deduced = floor.is_none().then(|| self.deduce(&screen)).flatten();
        let floor = floor.or(deduced.map(|d| d.0));
        let mut again = false;
        // 다음 층으로 가면 아까 층이 어디였는지 알 길이 없어진다.
        if floor.is_some_and(|f| f > self.progress.floor) {
            self.settle();
        }
        if let Some(f) = floor {
            if f == 0 || self.progress.is_odd(f) || deduced.is_some() {
                if self.odd.take() == Some(f) {
                    let back = f == 1 && self.began_in(&screen);
                    if f == 0 || f == 1 && self.progress.floor > 1 && !back {
                        self.start_over();
                    }
                    if back {
                        self.progress.back_to(f);
                    } else if f > 0 {
                        self.progress.jump(f);
                    }
                    if let Some((_, pack)) = deduced {
                        self.entered(pack);
                    }
                } else {
                    self.odd = Some(f);
                    again = true;
                }
            } else {
                self.odd = None;
                self.progress.at_floor(f);
            }
        }
        if self.progress.floor > 0 {
            self.fresh = false;
        }
        self.learn(&screen, again);
        // 합성 재료로 써 버리기 전에 적어 둔다. 보유 목록은 언제 얻은 것인지 몰라서 뺀다.
        let bought = matches!(kind, Kind::Acquired | Kind::Shop);
        if bought && self.progress.owned.len() > start.owned.len() {
            self.settle();
        }
        self.keep(&start);
        self.screen = Some(screen);
        self.refresh();
        again
    }

    /// 화면에 나온 것을 진행에 더한다.
    fn learn(&mut self, screen: &Screen, doubtful: bool) {
        let data = self.supply.data.clone();
        let sure = || screen.items.iter().filter(|i| i.sure).map(|i| &i.what);
        self.packs.clear();
        let [start, observed] = &mut self.coming;
        let got = match screen.kind {
            Kind::Other | Kind::Formation => Vec::new(),
            Kind::StartKeyword => {
                start.clone_from(&screen.picked);
                Vec::new()
            }
            Kind::Observe => {
                observed.clone_from(&screen.picked);
                std::mem::take(start)
            }
            _ => [std::mem::take(start), std::mem::take(observed)].concat(),
        };
        for g in got {
            self.progress.has(g);
        }
        match screen.kind {
            Kind::Formation => {
                // 가려져서 흐리게 읽힌 이름이라도 아까 본 인격 그대로면 빼지 않는다.
                let lineup: Vec<u16> = screen
                    .items
                    .iter()
                    .filter_map(|item| match item.what {
                        What::Identity(i) if item.sure || self.progress.lineup.contains(&i) => {
                            Some(i)
                        }
                        _ => None,
                    })
                    .collect();
                if lineup.len() >= ENOUGH && lineup != self.progress.lineup {
                    self.progress.lineup = lineup;
                    self.fits = suggest(&data, &self.progress.lineup);
                }
                self.recognise();
            }
            Kind::Map if !doubtful && self.progress.floor > 0 => {
                for w in sure() {
                    if let What::Pack { id, .. } = w {
                        self.entered(*id);
                    }
                }
            }
            Kind::Packs => {
                for w in sure() {
                    if let What::Pack { id, bonus } = w {
                        self.packs.push(*id);
                        self.bonuses.retain(|(p, _)| p != id);
                        self.bonuses.push((*id, bonus.clone()));
                    }
                }
                self.roll();
                self.progress.offered.clone_from(&self.packs);
            }
            // 클리어 보상이나 등장 가능 탭에 보이는 것은 가진 것이 아니다.
            Kind::GiftList if screen.tab != Some(GiftTab::Owned) => {
                let gift = |i: &vision::screen::Item| match i.what {
                    What::Gift(g) if i.sure => Some(g),
                    _ => None,
                };
                let all: Option<Vec<GiftId>> = screen.items.iter().map(gift).collect();
                if let Some(all) = all.filter(|a| !a.is_empty())
                    && screen.tab == Some(GiftTab::Reward)
                {
                    self.progress.bonus = all;
                }
            }
            Kind::Acquired | Kind::GiftList | Kind::Fuse | Kind::Upgrade | Kind::Sell => {
                let got = screen.kind == Kind::Acquired;
                let seen: Vec<GiftId> = sure()
                    .filter_map(|w| match w {
                        What::Gift(g) => Some(*g),
                        _ => None,
                    })
                    .collect();
                for &g in &seen {
                    // 합성창을 못 봤어도, 상점에서 안 파는 것이 재료를 다 가졌을 때 생겼으면 합성한 것이다.
                    // 목록에서 처음 본 것도 그렇다.
                    let made = data.gift(g);
                    let owned = |r: &GiftId| self.progress.owned.contains(r);
                    let missed = !owned(&g)
                        && (!got || self.before == Kind::Shop)
                        && !made.sold
                        && !made.recipe.is_empty()
                        && made.recipe.iter().all(owned);
                    let fused = got && self.before == Kind::Fuse || missed;
                    self.progress.gained(&data, g, fused);
                }
                // 같은 목록에 재료도 보이면 남아 있는 것이다.
                for &g in &seen {
                    self.progress.has(g);
                }
            }
            Kind::Shop => {
                for g in &screen.picked {
                    // 사자마자 합성에 썼을 수 있다.
                    let used = |o: &GiftId| data.gift(*o).recipe.contains(g);
                    if !self.progress.owned.iter().any(used) {
                        self.progress.has(*g);
                    }
                }
            }
            Kind::SkillSwap => {
                if let Some((Some(sinner), Some(counts))) = screen.skills {
                    self.progress.has_skills(sinner, counts);
                }
            }
            _ => {}
        }
        self.correct(&data, screen);
    }

    /// 게임이 가졌다, 안 가졌다고 보여 주는 대로 바로잡는다.
    fn correct(&mut self, data: &Data, screen: &Screen) {
        // 막 얻은 뒤에 아까의 카드가 잠깐 다시 보이면 꼬리표가 옛것이다.
        let old = screen.kind == Kind::Cards && self.before == Kind::Acquired;
        // 테마팩 화면이 어둡게 나타나는 동안에는 꼬리표가 있어도 안 보인다. 그때는 층이나 팩 이름도 흐리다.
        let faint = screen.kind == Kind::Packs
            && (screen.floor.is_none() || screen.items.iter().any(|i| !i.sure));
        let stale = old || faint;
        for (gift, have) in &screen.marked {
            if *have {
                self.progress.has(*gift);
            } else if !stale {
                self.progress.owned.retain(|g| g != gift);
            }
        }
        if let Some(limited) = &screen.limited {
            // 합성으로 만드는 것은 어느 구획에 들어가는지 몰라서 그대로 둔다.
            let gone = |g: &GiftId| {
                let gift = data.gift(*g);
                !gift.packs.is_empty() && gift.recipe.is_empty() && !limited.contains(g)
            };
            self.progress.owned.retain(|g| !gone(g));
        }
    }

    /// 지도에 적힌 팩이 이 층에서 들어간 팩이거나, 이 층에서 고를 수 있던 팩인지.
    fn stays(&self, screen: &Screen) -> bool {
        let p = &self.progress;
        // 고르는 화면에서 층을 못 읽었으면 그 팩들은 다음 층의 것일 수 있다. 지도가 다음 층이라고 하면 그 말을 믿는다.
        let next = screen.floor.is_some_and(|f| !p.is_odd(f));
        let mut here = mapped(screen);
        let known = |id: PackId| p.visited.contains(&(p.floor, id));
        p.floor > 0 && here.any(|id| known(id) || !next && p.offered.contains(&id))
    }

    /// 지도에 적힌 팩이 1층에서 들어간 그 팩인지. 그러면 새 등반이 아니라 층을 잘못 알고 있던 것이다.
    fn began_in(&self, screen: &Screen) -> bool {
        mapped(screen).any(|id| self.progress.visited.contains(&(1, id)))
    }

    /// 층 번호를 못 읽었을 때, 지금 있는 테마팩으로 짐작한 층과 그 팩.
    /// 지도에는 팩 이름이 적혀 있고, 상점에는 그 팩에서만 나오는 기프트가 있다.
    fn deduce(&self, screen: &Screen) -> Option<(u8, PackId)> {
        let p = &self.progress;
        if p.floor == 0 {
            return None;
        }
        let data = self.data();
        let now = p.visited.iter().find(|(f, _)| *f == p.floor).map(|v| v.1);
        let mut signs =
            screen
                .items
                .iter()
                .filter(|i| i.sure)
                .filter_map(|i| match (screen.kind, &i.what) {
                    (Kind::Map, What::Pack { id, .. }) => Some(*id),
                    (Kind::Shop, What::Gift(g)) => match data.gift(*g).packs[..] {
                        [only] => Some(only),
                        _ => None,
                    },
                    _ => None,
                });
        let new = |id: &PackId| p.visited.iter().all(|(_, v)| v != id);
        // 지금 팩의 것이 하나라도 있으면 아직 그 층이다.
        let first = signs.next()?;
        if !new(&first) || !signs.all(|s| s == first) {
            return None;
        }
        let floor = if now.is_none() { p.floor } else { p.floor + 1 };
        data.pack(first).comes(floor).then_some((floor, first))
    }

    /// 지도에서는 이름 뒤의 「BokGak」을 놓칠 수 있다. 고르는 화면에 그 짝만 있었으면 그것이다.
    fn chosen(&self, pack: PackId) -> PackId {
        let offered = |id: PackId| self.bonuses.iter().any(|(p, _)| *p == id);
        let long = self.data().bokgak(pack).filter(|l| offered(*l));
        long.filter(|_| !offered(pack)).unwrap_or(pack)
    }

    /// 지금 층의 팩을 알았다. 고를 때 본 클리어 보너스도 같이 적는다.
    fn entered(&mut self, pack: PackId) {
        self.progress.picked(pack);
        if let Some((_, bonus)) = self.bonuses.iter().find(|(p, _)| *p == pack) {
            self.progress.bonus.clone_from(bonus);
        }
    }

    /// 이 층에 들어가는 것을 못 봤으면 얻은 기프트로 알아낸 팩을 적는다.
    fn settle(&mut self) {
        let floor = self.progress.floor;
        if self.progress.visited.iter().any(|v| v.0 == floor) {
            return;
        }
        if let Some(pack) = self.advisor().and_then(|a| a.traced()) {
            self.entered(pack);
        }
    }

    /// 같은 층에서 팩이 여럿 바뀌었으면 새로고침한 것이다.
    fn roll(&mut self) {
        // 하나쯤은 잘못 읽어서 달라진 것일 수 있다.
        if self.packs.len() < 3 {
            return;
        }
        let (last, count) = &mut self.rolled;
        let kept = self.packs.iter().filter(|p| last.contains(p)).count();
        if !last.is_empty() && kept + 1 < self.packs.len() {
            *count += 1;
        }
        last.clone_from(&self.packs);
    }

    /// 남은 테마팩 새로고침. 화면에서 못 읽었으면 센 것으로 다 썼는지만 안다.
    fn refreshes_left(&self) -> Option<u8> {
        let read = self.screen.as_ref().and_then(|s| s.refresh);
        read.map(|r| r.0)
            .or((self.rolled.1 >= REFRESHES).then_some(0))
    }

    /// 진행이나 공략이 바뀌었으니 의견을 다시 낸다.
    pub fn refresh(&mut self) {
        let left = self.refreshes_left();
        let tips = self
            .screen
            .as_ref()
            .zip(self.advisor())
            .map(|(screen, advisor)| Tips::read(screen, &advisor, left, &self.shelf));
        self.tips = tips;
    }

    /// 게임이 꺼졌다.
    pub fn rest(&mut self) {
        self.screen = None;
        self.tips = None;
        self.open = false;
        self.fix = None;
        self.odd = None;
        self.packs.clear();
        if self.status == Status::Watching {
            self.status = Status::Waiting;
        }
    }

    /// 게임 화면의 `(x, y)`를 눌렀다. 누르면 다른 창이 뜨는 추천이면 참. 표시를 바로 치워도 된다.
    pub fn pressed(&mut self, x: i32, y: i32) -> bool {
        let Some(screen) = &self.screen else {
            return false;
        };
        let shop = screen.kind == Kind::Shop;
        // 진열대는 그림 아래의 값과 이름판을 눌러도 된다.
        let hit = |a: &Area| {
            let (wide, tall) = if shop {
                (a.width / 3, a.height * 2 / 3)
            } else {
                (0, 0)
            };
            (a.x - wide..a.x + a.width + wide).contains(&x)
                && (a.y..a.y + a.height + tall).contains(&y)
        };
        if shop {
            self.asked = screen.swaps.iter().find(|s| hit(&s.1)).map(|s| s.0);
        }
        self.tips.as_ref().is_some_and(|t| {
            t.list.iter().any(|t| {
                let leaves = shop || t.look == crate::marks::Look::Press;
                leaves && t.look != crate::marks::Look::Plain && hit(&t.area)
            })
        })
    }

    /// 누른 것을 처리한다. 창이나 인터넷이 필요한 일은 그대로 돌려준다.
    pub fn act(&mut self, act: Act) -> Option<Act> {
        let start = self.progress.clone();
        match act {
            Act::Choose(g) => {
                if self.progress.guide != Some(g) {
                    self.follow(Some(g));
                }
                self.progress.by_hand = true;
                self.fresh = self.progress.floor == 0;
                self.open = false;
                self.tab = Tab::Now;
            }
            Act::Look(g) => {
                self.looking = Some(g);
                self.reading = false;
            }
            Act::Read(g) => {
                self.page = Page::Guides;
                self.looking = Some(g);
                self.reading = true;
            }
            Act::Digest => self.reading = false,
            Act::Zoom(n) => self.zoom = Some(n),
            Act::Unzoom => self.zoom = None,
            Act::Plan(p) => self.progress.plan = Some(p),
            Act::FuseAll(all) => self.progress.fuse_all = Some(all),
            Act::FloorDown => self.progress.floor = self.progress.floor.saturating_sub(1),
            Act::FloorUp => self.progress.floor = (self.progress.floor + 1).min(15),
            Act::Toggle(g) => self.progress.toggle(g),
            Act::Tab(t) => self.tab = t,
            Act::Fold => {
                self.open = !self.open;
                self.fix = None;
            }
            Act::Page(p) => {
                self.page = p;
                self.looking = None;
                self.zoom = None;
                self.capturing = false;
            }
            Act::NewRun => {
                self.fresh = false;
                self.start_over();
            }
            Act::Wrong(i) => self.wrong(usize::from(i)),
            Act::Answer(id) => self.answer(Some(id)),
            Act::NoAnswer => self.answer(None),
            Act::CancelFix => self.fix = None,
            Act::ShowMarks => self.change_settings(|s| s.marks = !s.marks),
            Act::ShowPanel => self.change_settings(|s| s.panel = !s.panel),
            Act::ShowCapture => self.change_settings(|s| s.capture = !s.capture),
            Act::Stay => self.change_settings(|s| s.stay = !s.stay),
            Act::Pin => {
                self.change_settings(|s| s.pinned = !s.pinned);
                let on = if self.settings.pinned { "켬" } else { "끔" };
                self.say(format!("항상 위에 표시 {on}"));
            }
            Act::ResetPlace => {
                self.change_settings(|s| s.moved = (0.0, 0.0));
                self.say("안내 띠 자리 되돌림");
            }
            _ => return Some(act),
        }
        self.keep(&start);
        self.refresh();
        None
    }

    /// 잘못 읽었다고 한 순간의 화면이 왔다.
    pub fn start_fix(&mut self, frame: Frame) {
        let Some(screen) = self.screen.clone() else {
            return;
        };
        self.fix = Some(Fix {
            frame,
            screen,
            wrong: None,
            options: Vec::new(),
        });
        self.open = true;
    }

    fn wrong(&mut self, i: usize) {
        const OPTIONS: usize = 6;
        let data = self.supply.data.clone();
        let icons = self.supply.icons.clone();
        let Some(fix) = &mut self.fix else { return };
        let Some(item) = fix.screen.items.get(i) else {
            return;
        };
        let a = item.area;
        let mut options = match item.what {
            What::Gift(_) if item.read.is_empty() => {
                let centre = (
                    a.x as f32 + a.width as f32 / 2.0,
                    a.y as f32 + a.height as f32 / 2.0,
                );
                icons.nearest(&fix.frame, centre, a.width as f32 * 0.72, OPTIONS + 1)
            }
            What::Gift(_) => Index::new(data.gifts.iter().map(|g| g.name.as_str()))
                .nearest(&item.read, OPTIONS + 1),
            What::Pack { .. } => Index::new(data.packs.iter().map(|p| p.name.as_str()))
                .nearest(&item.read, OPTIONS + 1),
            What::Identity(_) => Index::new(data.identities.iter().map(|p| p.title.as_str()))
                .nearest(&item.read, OPTIONS + 1),
            What::Choice { event, .. } => {
                (0..data.events[usize::from(event)].choices.len() as u16).collect()
            }
            What::Keyword(_) => (0..10).collect(),
        };
        let now = number(&item.what);
        options.retain(|o| *o != now);
        fix.options = options;
        fix.wrong = Some(i);
    }

    /// 답을 이 PC에 남기고, 고친 대로 다시 추천한다.
    fn answer(&mut self, answer: Option<u16>) {
        let Some(fix) = self.fix.take() else { return };
        let when = (self.clock)();
        let item = fix.wrong.and_then(|i| fix.screen.items.get(i));
        let picture = item.map_or(
            Area::new(0, 0, fix.frame.width as i32, fix.frame.height as i32),
            |i| {
                let (x, y) = (i.area.width / 4, i.area.height / 4);
                Area::new(
                    i.area.x - x,
                    i.area.y - y,
                    i.area.width + 2 * x,
                    i.area.height + 2 * y,
                )
            },
        );
        let file = format!("{MISTAKES} {}.png", when.replace(':', "-"));
        let data = &self.supply.data;
        let line = [
            when,
            file.clone(),
            fix.screen.kind.label().into(),
            format!("{}x{}", fix.frame.width, fix.frame.height),
            item.map_or(String::new(), |i| i.read.clone()),
            item.map_or(String::new(), |i| what_name(data, &i.what)),
            item.zip(answer)
                .map_or(String::new(), |(i, a)| what_name(data, &with(&i.what, a))),
        ]
        .map(|c| c.replace(['\t', '\n', '\r'], " "))
        .join("\t");
        let saved = image::png(fix.frame.crop(picture, 1.0))
            .map_err(std::io::Error::other)
            .and_then(|png| self.store.put(&file, &png))
            .and_then(|()| self.store.append(MISTAKES, &line));
        match saved {
            Ok(()) => self.say("이 PC에 저장함"),
            Err(_) => self.say("저장 실패"),
        }

        let (Some(i), Some(answer)) = (fix.wrong, answer) else {
            return;
        };
        let owned = matches!(
            fix.screen.kind,
            Kind::Acquired | Kind::GiftList | Kind::Fuse | Kind::Upgrade | Kind::Sell
        ) && fix.screen.tab.is_none_or(|t| t == GiftTab::Owned);
        if let What::Gift(wrong) = fix.screen.items[i].what
            && owned
        {
            self.progress.owned.retain(|g| *g != wrong);
            self.progress.has(answer);
        }
        // 그 사이 화면이 바뀌었으면 지금 화면은 건드리지 않는다.
        if let Some(now) = self.screen.as_mut().filter(|s| **s == fix.screen) {
            let item = &mut now.items[i];
            item.what = with(&item.what, answer);
            item.sure = true;
        }
    }

    /// 새 데이터로 바꾼다. 번호가 달라질 수 있어 이름으로 옮긴다.
    pub fn swap(&mut self, supply: Supply) {
        let text = self.progress.to_text(&self.supply.data);
        self.progress = Progress::from_text(&text, &supply.data);
        self.supply = supply;
        self.fits = suggest(&self.supply.data, &self.progress.lineup);
        self.recognise();
        self.looking = None;
        // 화면에서 읽은 번호도 옛 데이터의 것이다. 곧 다시 읽는다.
        self.rest();
    }
}

/// 지도에서 확실히 읽은 팩.
fn mapped(screen: &Screen) -> impl Iterator<Item = PackId> {
    let sure = screen.items.iter().filter(|i| i.sure);
    sure.filter(|_| screen.kind == Kind::Map)
        .filter_map(|i| match i.what {
            What::Pack { id, .. } => Some(id),
            _ => None,
        })
}

fn number(what: &What) -> u16 {
    match what {
        What::Gift(id) | What::Identity(id) => *id,
        What::Pack { id, .. } => *id,
        What::Keyword(k) => (*k).into(),
        What::Choice { choice, .. } => *choice,
    }
}

/// 종류는 그대로 두고 번호만 바꾼다.
pub fn with(what: &What, n: u16) -> What {
    match what {
        What::Gift(_) => What::Gift(n),
        What::Identity(_) => What::Identity(n),
        What::Pack { bonus, .. } => What::Pack {
            id: n,
            bonus: bonus.clone(),
        },
        What::Keyword(_) => What::Keyword(n as u8),
        What::Choice { event, .. } => What::Choice {
            event: *event,
            choice: n,
        },
    }
}

pub fn what_name(data: &Data, what: &What) -> String {
    crate::marks::name(data, what).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use guide::store::Memory;
    use vision::screen::Item;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    fn state() -> State {
        State::new(Box::new(Memory::default()), Supply::built_in(), || {
            "2026-12-25 12:00:00".into()
        })
    }

    fn screen(kind: Kind, floor: Option<u8>, whats: &[What]) -> Screen {
        Screen {
            kind,
            floor,
            items: whats
                .iter()
                .map(|w| Item {
                    area: Area::new(10, 10, 40, 40),
                    what: w.clone(),
                    sure: true,
                    read: String::new(),
                })
                .collect(),
            ..Screen::default()
        }
    }

    fn gift(s: &State, name: &str) -> What {
        What::Gift(s.data().gift_id(name).unwrap())
    }

    /// 고난이 붙은 카드는 합에 덜 불리한 둘을 권하고, 필수 기프트가 있으면 그것이 먼저다.
    #[test]
    fn two_cards_are_chosen_by_what_they_do_to_clashes() {
        use guide::trial::Trial;
        let cards = |names: [&str; 4], floor: u8| {
            let mut s = state();
            s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
            s.progress.floor = floor;
            let gifts = names.map(|n| gift(&s, n));
            let trials = [
                (1, "공격 레벨 +3, 최대 체력 +5%"),
                (1, "합 위력 +1, 최대 체력 +7.5%"),
                (1, "최대 체력 +15%"),
                (2, "방어 레벨 +3, 최대 체력 +7.5%"),
            ];
            s.seen(Screen {
                trials: trials.map(|(l, t)| Trial::parse(l, t)).to_vec(),
                ..screen(Kind::Cards, None, &gifts)
            });
            let tips = s.tips.as_ref().unwrap();
            let rings = tips.list.iter().filter(|t| t.look.is_wanted());
            rings.map(|t| t.name.clone()).collect::<Vec<_>>()
        };
        let plain = ["흰 목화", "부적 묶음", "녹슨 입마개", "재에서 재로"];
        assert_eq!(cards(plain, 4), ["녹슨 입마개", "재에서 재로"]);
        let must = ["생강꽃 가지", "부적 묶음", "녹슨 입마개", "재에서 재로"];
        assert_eq!(cards(must, 4), ["생강꽃 가지", "녹슨 입마개"]);
        let coin = ["흰 목화", "황금색 항아리", "녹슨 입마개", "재에서 재로"];
        assert!(cards(coin, 2).contains(&"황금색 항아리".to_owned()));
    }

    /// 탄환이 찍은 마침표에 들어가는 것을 못 봤어도, 거기서만 나오는 노릴 기프트를 키워드로 뽑으라고 한다.
    #[test]
    fn local_gifts_are_drawn_by_keyword() {
        let mut s = state();
        s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
        s.progress.floor = 4;
        s.progress.visited = vec![(3, s.data().pack_id("오픈런").unwrap())];
        let shop = |s: &State, name: &str| Screen {
            size: (2560, 1369),
            ..screen(Kind::Shop, None, &[gift(s, name)])
        };
        let press = |s: &State| {
            let tips = s.tips.as_ref().unwrap();
            let tip = tips
                .list
                .iter()
                .find(|t| t.look == crate::marks::Look::Press);
            tip.map(|t| (t.name.clone(), t.why.clone()))
        };
        s.seen(shop(&s, "형광색 램프"));
        let (name, why) = press(&s).unwrap();
        assert_eq!(name, "호흡·관통 새로고침 권장");
        assert!(
            why.contains("관통: 흑염 파이프") && why.contains("근접 전술 교본"),
            "{why}"
        );
        // 진열돼 있으면 그것부터 산다.
        s.seen(shop(&s, "흑염 파이프"));
        assert_eq!(press(&s), None);
        // 키워드 고르는 화면에서도 같은 키워드다.
        s.seen(shop(&s, "형광색 램프"));
        let keys: Vec<What> = (0..10).map(What::Keyword).collect();
        s.seen(screen(Kind::Keyword, None, &keys));
        let tips = s.tips.as_ref().unwrap();
        assert_eq!(tips.list[0].name, "호흡");
        assert_eq!(tips.list[1].name, "관통");
    }

    /// 지도에서 「BokGak」을 놓쳐도 고르는 화면에서 본 팩으로 안다.
    #[test]
    fn a_missed_bokgak_is_known_from_the_offer() {
        let mut s = state();
        s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
        s.progress.floor = 6;
        let short = s.data().pack_id("시간살인시간").unwrap();
        let long = s.data().bokgak(short).unwrap();
        assert_eq!(s.data().bokgak(long), None);
        assert_eq!(s.chosen(short), short);
        s.bonuses.push((long, Vec::new()));
        assert_eq!(s.chosen(short), long);
        s.bonuses.push((short, Vec::new()));
        assert_eq!(s.chosen(short), short);
    }

    /// 교체 창에서 이름을 못 읽어도 상점에서 누른 칸이나 비슷한 글자로 누구인지 안다.
    #[test]
    fn a_swap_is_known_by_the_cell_that_was_pressed() {
        let begin = || {
            let mut s = state();
            s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
            let gift = gift(&s, "모조발전기");
            s.seen(Screen {
                size: (2560, 1369),
                swaps: vec![
                    (3, Area::new(1471, 420, 168, 148)),
                    (2, Area::new(1778, 420, 168, 148)),
                ],
                ..screen(Kind::Shop, None, &[gift])
            });
            s
        };
        let window = |title: &str| Screen {
            skills: Some((None, Some([3, 2, 1]))),
            swap_title: title.into(),
            size: (2560, 1369),
            ..screen(Kind::SkillSwap, None, &[])
        };
        let mut s = begin();
        assert!(!s.pressed(2000, 900), "추천이 없는 자리");
        assert!(s.pressed(1860, 640), "이름판을 눌러도 된다");
        s.seen(window(""));
        assert_eq!(s.progress.skills, [(2, [3, 2, 1])]);
        assert_eq!(s.tips.as_ref().unwrap().list.len(), 3);
        // 누른 것을 놓쳐도 후보 둘 중 가까운 쪽이다.
        let mut s = begin();
        s.seen(window("논키흐테 스 교체"));
        assert_eq!(s.progress.skills, [(2, [3, 2, 1])]);
        let mut s = begin();
        s.seen(window("스킬 교체"));
        assert!(s.progress.skills.is_empty(), "모르면 모른다고 한다");
    }

    /// 지도에서 층 번호를 못 읽어도 팩 이름이나 그 팩 한정 기프트로 층을 따라잡고,
    /// 클리어 보너스에 필수 기프트가 없으면 상점에서 일반 새로고침부터 권한다.
    #[test]
    fn a_missed_floor_is_worked_out_from_the_pack() {
        let begin = || {
            let mut s = state();
            s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
            let id = |s: &State, name: &str| s.data().pack_id(name).unwrap();
            let [first, fall] = ["둥지, 공방, 기술", "낙화"].map(|n| id(&s, n));
            let pack = |id, bonus| What::Pack { id, bonus };
            s.seen(screen(Kind::Map, Some(1), &[pack(first, Vec::new())]));
            (s, first, fall)
        };
        let pack = |id, bonus| What::Pack { id, bonus };
        let shop = |s: &State, name: &str| Screen {
            size: (2560, 1440),
            swaps: vec![(2, Area::new(1, 1, 9, 9)), (6, Area::new(20, 1, 9, 9))],
            ..screen(Kind::Shop, None, &[gift(s, name)])
        };

        let (mut s, first, fall) = begin();
        // 같은 팩이면 같은 층이다.
        assert!(!s.seen(screen(Kind::Map, None, &[pack(first, Vec::new())])));
        assert_eq!(s.progress.floor, 1);
        let mirror = s.data().gift_id("만화경").unwrap();
        s.bonuses.push((fall, vec![mirror]));
        let map = screen(Kind::Map, None, &[pack(fall, Vec::new())]);
        assert!(s.seen(map.clone()), "한 번 더 본다");
        assert_eq!(s.progress.floor, 1);
        s.seen(map);
        assert_eq!((s.progress.floor, s.progress.visited.len()), (2, 2));
        assert_eq!(s.progress.bonus, [mirror]);

        s.seen(shop(&s, "모조발전기"));
        let tips = s.tips.as_ref().unwrap();
        let named = |name: &str| tips.list.iter().find(|t| t.name == name);
        assert_eq!(
            named("일반 새로고침 권장").unwrap().look,
            crate::marks::Look::Press
        );
        assert!(named("돈키호테 스킬 교체").unwrap().look.pill().is_some());
        assert!(named("히스클리프 스킬 교체").unwrap().look.pill().is_none());
        let say = tips.say.as_ref().unwrap();
        assert!(say.starts_with("생강꽃 가지 먼저"), "{say}");
        // 진열돼 있으면 새로고침하지 않고 산다.
        s.seen(shop(&s, "생강꽃 가지"));
        let tips = s.tips.as_ref().unwrap();
        assert!(!tips.list.iter().any(|t| t.name.contains("새로고침")));
        assert_eq!(tips.best().unwrap().name, "생강꽃 가지");

        // 지도를 못 봤어도 낙화 한정이 진열돼 있으면 안다.
        let (mut s, _, fall) = begin();
        let only = shop(&s, "만화경");
        assert!(s.seen(only.clone()));
        s.seen(only);
        assert_eq!(s.progress.visited.last(), Some(&(2, fall)));
        // 클리어 보너스로 받으면 뽑을 까닭이 없다.
        s.progress.bonus = s.data().gift_id("생강꽃 가지").into_iter().collect();
        s.progress.has(mirror);
        s.seen(shop(&s, "모조발전기"));
        let tips = s.tips.as_ref().unwrap();
        assert!(!tips.list.iter().any(|t| t.name.contains("새로고침")));
        let text = s.progress.to_text(s.data());
        assert_eq!(Progress::from_text(&text, s.data()), s.progress);
    }

    /// 들어가는 것을 못 봤어도 그 팩에서만 나오는 기프트를 얻거나 다음 층으로 가면 어디였는지 적는다.
    #[test]
    fn an_unseen_pack_is_written_down_from_its_gifts() {
        let mut s = state();
        s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
        let faith = s.data().pack_id("보존의 신념").unwrap();
        s.progress.floor = 9;
        let shoes = gift(&s, "르누아르 메리 제인");
        s.seen(screen(Kind::Acquired, None, &[shoes]));
        assert_eq!(s.progress.visited, [(9, faith)]);
        // 앱을 껐다 켜서 기프트만 남은 때.
        s.progress.visited.clear();
        s.seen(screen(Kind::Map, Some(10), &[]));
        assert_eq!(
            (s.progress.floor, &s.progress.visited[..]),
            (10, &[(9, faith)][..])
        );
    }

    #[test]
    fn a_run_is_followed_from_the_screens() {
        let mut s = state();
        s.act(Act::Choose(0));
        assert!(!s.seen(screen(Kind::Packs, Some(1), &[])));
        assert_eq!(s.progress.floor, 1);
        let pack = What::Pack {
            id: 3,
            bonus: Vec::new(),
        };
        s.seen(screen(Kind::Map, Some(1), &[pack]));
        assert_eq!(s.progress.visited, [(1, 3)]);
        // 7층은 잘못 읽었을 수 있으니 두 번 봐야 믿는다.
        assert!(s.seen(screen(Kind::Map, Some(7), &[])));
        assert_eq!(s.progress.floor, 1);
        assert!(!s.seen(screen(Kind::Map, Some(7), &[])));
        assert_eq!(s.progress.floor, 7);
        // 시작 화면이 두 번 보이면 새 등반이고, 옛 등반은 남지 않는다.
        assert!(s.seen(screen(Kind::StartKeyword, None, &[])));
        assert!(!s.seen(screen(Kind::StartKeyword, None, &[])));
        assert_eq!(s.progress.floor, 0);
        assert_eq!(s.progress.guide, None);
        assert!(s.progress.visited.is_empty());
    }

    fn deck(s: &State, name: &str) -> usize {
        let all = &s.data().guides;
        all.iter().position(|g| g.deck.starts_with(name)).unwrap()
    }

    /// 덱 이름으로 시작하는 공략의 인격으로 채운 편성 화면.
    fn lineup(s: &State, deck_name: &str, take: usize) -> Vec<What> {
        let members = &s.data().guides[deck(s, deck_name)].members;
        let ids = members.iter().take(take).map(|m| m.identity);
        ids.map(What::Identity).collect()
    }

    #[test]
    fn the_deck_is_recognised_from_the_lineup() {
        let mut s = state();
        let see = |s: &mut State, items: &[What]| {
            s.seen(screen(Kind::Formation, None, items));
            s.progress.guide
        };
        for name in ["르루주", "중지덱", "네오", "르누아르", "정통"] {
            let items = lineup(&s, name, 12);
            assert_eq!(see(&mut s, &items), Some(deck(&s, name)), "{name}");
            assert!(s.progress.plan.is_some() && !s.progress.by_hand);
        }
        // 직접 고른 것은 편성이 달라져도 그대로다.
        s.act(Act::Choose(deck(&s, "중지덱")));
        let items = lineup(&s, "르루주", 12);
        assert_eq!(see(&mut s, &items), Some(deck(&s, "중지덱")));
        // 새 등반이면 다시 편성을 본다.
        s.progress.floor = 3;
        s.act(Act::NewRun);
        assert_eq!(s.progress.guide, Some(deck(&s, "르루주")));
        // 오르는 중에는 안 바꾼다.
        s.progress.floor = 1;
        let items = lineup(&s, "정통", 12);
        assert_eq!(see(&mut s, &items), Some(deck(&s, "르루주")));
    }

    #[test]
    fn one_famous_identity_is_not_a_whole_deck() {
        let mut s = state();
        let solo = Some(deck(&s, "거미집"));
        let data = s.supply.data.clone();
        // 거미집 인격을 수감자마다 한 명씩. 거미집의 검 료슈가 맨 앞이다.
        let mut web: Vec<u16> = vec![
            data.identities
                .iter()
                .position(|i| i.title == "거미집의 검")
                .unwrap() as u16,
        ];
        for (i, who) in data.identities.iter().enumerate() {
            let taken = |w: &u16| data.identities[usize::from(*w)].sinner == who.sinner;
            if who.title.starts_with("거미집") && !web.iter().any(taken) {
                web.push(i as u16);
            }
        }
        // 나머지 자리는 어느 공략에도 없는 인격으로 채운다.
        let used = |i: u16| {
            data.guides
                .iter()
                .any(|g| g.members.iter().any(|m| m.identity == i))
        };
        let rest: Vec<u16> = (0..data.identities.len() as u16)
            .filter(|i| !used(*i))
            .take(12)
            .collect();
        for (n, want) in [(1, false), (7, false), (8, true), (9, true)] {
            let ids = web.iter().take(n).chain(rest.iter().take(12 - n));
            let items: Vec<What> = ids.map(|i| What::Identity(*i)).collect();
            s.seen(screen(Kind::Formation, None, &items));
            assert_eq!(s.progress.guide == solo, want, "{n}명");
        }
        // 거미집의 검 료슈가 낀 르루주덱.
        let mut items = lineup(&s, "르루주", 6);
        items.push(What::Identity(web[0]));
        s.seen(screen(Kind::Formation, None, &items));
        assert_eq!(s.progress.guide, Some(deck(&s, "르루주")));
    }

    fn picking(s: &State, kind: Kind, names: &[&str]) -> Screen {
        let picked = names.iter().map(|n| s.data().gift_id(n).unwrap());
        Screen {
            picked: picked.collect(),
            ..screen(kind, None, &[])
        }
    }

    /// 시작 키워드는 하나만 고른다. 그 칸에 고리를 두르고 나머지는 어둡게 한다.
    #[test]
    fn the_start_keyword_stands_out() {
        let mut s = state();
        s.act(Act::Choose(deck(&s, "르루주")));
        let all = vision::screen::KEYWORDS;
        let whats: Vec<What> = (0..8).map(What::Keyword).collect();
        let mut seen = screen(Kind::StartKeyword, None, &whats);
        for (i, item) in seen.items.iter_mut().enumerate() {
            item.area = Area::new(100 + 300 * i as i32, 600, 280, 390);
        }
        let size = (2560, 1369);
        s.seen(seen);
        let tips = s.tips.as_ref().unwrap();
        let charge = all.iter().position(|k| *k == "충전").unwrap() as i32;
        let hoops = crate::marks::hoops(tips, size);
        let [hoop] = hoops[..] else {
            panic!("{hoops:?}")
        };
        assert_eq!(hoop.area.x + hoop.ring.x.round() as i32, 100 + 300 * charge);
        assert_eq!(tips.shade.len(), 7);
        // 스크롤해서 충전이 안 보이면 아무것도 덮지 않는다.
        s.seen(screen(Kind::StartKeyword, None, &whats[..4]));
        let tips = s.tips.as_ref().unwrap();
        assert!(tips.shade.is_empty() && crate::marks::hoops(tips, size).is_empty());
    }

    /// 시작 키워드 셋과 관측 셋. 획득 창은 하나만 봤다.
    #[test]
    fn starting_gifts_are_counted_without_every_window() {
        let mut s = state();
        s.act(Act::Choose(0));
        s.seen(picking(
            &s,
            Kind::StartKeyword,
            &["상처붙이", "작고 나쁠 인형", "경외심"],
        ));
        assert!(s.progress.owned.is_empty(), "아직 확인 전");
        s.seen(screen(Kind::Other, None, &[]));
        s.seen(picking(&s, Kind::Observe, &["프레스티지 카드"]));
        assert_eq!(s.progress.owned.len(), 3);
        s.seen(picking(
            &s,
            Kind::Observe,
            &["프레스티지 카드", "깨진 안경", "안식처"],
        ));
        let one = gift(&s, "깨진 안경");
        s.seen(screen(Kind::Acquired, None, &[one]));
        assert_eq!(s.progress.owned.len(), 6);
    }

    /// 1층에서 나갔다 다시 들어오면 공략과 기프트를 비운다.
    #[test]
    fn entering_the_dungeon_again_clears_the_old_run() {
        let mut s = state();
        s.act(Act::Choose(0));
        s.progress.has(3);
        s.seen(screen(Kind::Packs, Some(1), &[]));
        let entry = || Screen {
            entry: true,
            ..screen(Kind::Formation, None, &[])
        };
        // 던전 안의 편성 화면은 상관없다.
        assert!(!s.seen(screen(Kind::Formation, None, &[])));
        assert_eq!(s.progress.owned, [3]);
        assert!(s.seen(entry()));
        assert!(!s.seen(entry()));
        assert_eq!((s.progress.guide, s.progress.floor), (None, 0));
        assert!(s.progress.owned.is_empty());
        // 새로 고른 공략은 남는다.
        s.act(Act::Choose(1));
        assert!(!s.seen(entry()));
        s.seen(screen(Kind::StartKeyword, None, &[]));
        assert_eq!(s.progress.guide, Some(1));
    }

    /// 테마팩 화면이 나타나는 중이면 「보유 중」이 안 보여도 가진 것을 지우지 않는다.
    #[test]
    fn a_fading_pack_screen_does_not_take_gifts_away() {
        let mut s = state();
        s.act(Act::Choose(0));
        let packs = |floor| Screen {
            marked: vec![(3, false)],
            ..screen(Kind::Packs, floor, &[])
        };
        s.seen(screen(Kind::Packs, Some(3), &[]));
        s.progress.has(3);
        s.seen(packs(None));
        assert_eq!(s.progress.owned, [3]);
        s.seen(packs(Some(3)));
        assert!(s.progress.owned.is_empty(), "또렷하면 게임을 믿는다");
    }

    /// 고르는 화면에서 2층을 못 읽어도, 지도에 2층이라고 나오면 2층이다.
    #[test]
    fn the_map_tells_the_next_floor_when_the_pack_screen_did_not() {
        let pack = |id| What::Pack {
            id,
            bonus: Vec::new(),
        };
        let mut s = state();
        s.act(Act::Choose(0));
        s.seen(screen(Kind::Map, Some(1), &[pack(5)]));
        s.seen(screen(Kind::Packs, None, &[pack(6), pack(7)]));
        s.seen(screen(Kind::Map, Some(2), &[pack(6)]));
        assert_eq!(s.progress.floor, 2);
        assert_eq!(s.progress.visited, [(1, 5), (2, 6)]);
    }

    /// 길 선이 겹쳐 1층이 11층으로 읽혀도 층이 안 바뀌고, 이미 바뀌었어도 기록은 남는다.
    #[test]
    fn a_misread_floor_does_not_clear_the_run() {
        let pack = |id| What::Pack {
            id,
            bonus: Vec::new(),
        };
        let mut s = state();
        s.act(Act::Choose(0));
        s.progress.has(3);
        s.seen(screen(Kind::Packs, Some(1), &[pack(5), pack(6)]));
        for floor in [11, 11, 1, 1] {
            assert!(!s.seen(screen(Kind::Map, Some(floor), &[pack(5)])));
            assert_eq!(s.progress.floor, 1);
        }
        assert_eq!(s.progress.visited, [(1, 5)]);
        // 팩 이름까지 못 읽었다.
        s.seen(screen(Kind::Map, Some(11), &[]));
        s.seen(screen(Kind::Map, Some(11), &[]));
        assert_eq!(s.progress.floor, 11);
        s.seen(screen(Kind::Map, Some(1), &[pack(5)]));
        s.seen(screen(Kind::Map, Some(1), &[pack(5)]));
        assert_eq!((s.progress.floor, &s.progress.owned[..]), (1, &[3][..]));
        assert_eq!(s.progress.visited, [(1, 5)]);
        assert_eq!(s.progress.guide, Some(0));
        // 다른 팩으로 1층이면 새 등반이다.
        s.progress.floor = 4;
        s.seen(screen(Kind::Map, Some(1), &[pack(7)]));
        s.seen(screen(Kind::Map, Some(1), &[pack(7)]));
        assert!(s.progress.owned.is_empty());
    }

    #[test]
    fn a_covered_name_stays_in_the_lineup() {
        let mut s = state();
        let all: Vec<What> = (0..6).map(What::Identity).collect();
        s.seen(screen(Kind::Formation, None, &all));
        assert_eq!(s.progress.lineup.len(), 6);
        let mut covered = screen(Kind::Formation, None, &all);
        covered.items[5].sure = false;
        s.seen(covered);
        assert_eq!(s.progress.lineup.len(), 6);
        // 처음 보는 인격은 확실해야 넣는다.
        let mut other = screen(Kind::Formation, None, &all);
        other.items[5].what = What::Identity(9);
        other.items[5].sure = false;
        s.seen(other);
        assert_eq!(s.progress.lineup, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn five_new_sets_of_packs_mean_no_refreshes_left() {
        let mut s = state();
        s.act(Act::Choose(0));
        let packs = |from: u16| -> Vec<What> {
            let pack = |id| What::Pack {
                id,
                bonus: Vec::new(),
            };
            (from..from + 5).map(pack).collect()
        };
        for n in 0..5 {
            s.seen(screen(Kind::Packs, Some(1), &packs(n * 5)));
            s.seen(screen(Kind::Packs, Some(1), &packs(n * 5)));
            assert_eq!(s.refreshes_left(), None);
        }
        s.seen(screen(Kind::Packs, Some(1), &packs(25)));
        assert_eq!(s.refreshes_left(), Some(0));
    }

    /// 기프트 창은 탭이 넷이고 첫 탭만 가진 것이다. 잘못 적힌 것은 게임의 표시를 보고 지운다.
    #[test]
    fn only_what_the_game_says_is_owned() {
        let mut s = state();
        s.progress.floor = 8;
        let id = |s: &State, n: &str| s.data().gift_id(n).unwrap();
        let (doll, hat, rod) = (
            id(&s, "슬픈 봉제인형"),
            id(&s, "털방울 모자"),
            id(&s, "피뢰침"),
        );
        let all = [doll, hat, rod].map(What::Gift);
        for tab in [
            None,
            Some(GiftTab::Reward),
            Some(GiftTab::Pack),
            Some(GiftTab::Any),
        ] {
            s.seen(Screen {
                tab,
                ..screen(Kind::GiftList, None, &all)
            });
            assert!(s.progress.owned.is_empty(), "{tab:?}");
        }
        assert_eq!(s.progress.bonus, [doll, hat, rod], "클리어 보상 탭");

        // 전에 잘못 적힌 것. 보유 탭의 팩 한정 구획에는 모자뿐이다.
        s.progress.owned = vec![rod, doll, hat];
        s.seen(Screen {
            tab: Some(GiftTab::Owned),
            limited: Some(vec![hat]),
            ..screen(Kind::GiftList, None, &[What::Gift(hat)])
        });
        assert_eq!(s.progress.owned, [rod, hat]);

        s.progress.owned = vec![doll];
        let cards = Screen {
            marked: vec![(doll, false), (hat, true)],
            ..screen(Kind::Cards, None, &all)
        };
        s.seen(cards.clone());
        assert_eq!(s.progress.owned, [hat]);
        // 골라서 얻은 뒤 카드가 다시 비쳐도 얻은 것은 남는다.
        s.seen(screen(Kind::Acquired, None, &[What::Gift(doll)]));
        s.seen(cards);
        assert!(s.progress.owned.contains(&doll));
    }

    #[test]
    fn fusing_uses_up_the_ingredients() {
        let mut s = state();
        let made = s.data().gifts.iter().position(|g| !g.recipe.is_empty());
        let made = made.unwrap() as u16;
        let parts: Vec<What> = s
            .data()
            .gift(made)
            .recipe
            .iter()
            .map(|g| What::Gift(*g))
            .collect();
        s.seen(screen(Kind::Fuse, None, &parts));
        assert_eq!(s.progress.owned.len(), parts.len());
        s.seen(screen(Kind::Other, None, &[]));
        s.seen(screen(Kind::Acquired, None, &[What::Gift(made)]));
        assert_eq!(s.progress.owned, [made]);
    }

    /// 합성창을 못 읽고 지나갔어도 상점에서 안 파는 것이 생겼으면 재료를 쓴 것이다.
    #[test]
    fn a_missed_fusion_still_uses_up_the_ingredients() {
        let mut s = state();
        let id = |s: &State, n: &str| s.data().gift_id(n).unwrap();
        let made = id(&s, "연성진동");
        let parts = s.data().gift(made).recipe.clone();
        let spare = id(&s, "이력서");
        s.progress.owned = [&parts[..], &[spare]].concat();
        s.seen(screen(Kind::Shop, None, &[]));
        s.seen(screen(Kind::Other, None, &[]));
        s.seen(screen(Kind::Acquired, None, &[What::Gift(made)]));
        assert_eq!(s.progress.owned, [spare, made]);
        // 나중에 강화 목록에서 보고 알아도 마찬가지다. 같이 보이는 재료는 남은 것이다.
        s.progress.owned = [&parts[..], &[spare]].concat();
        let list = [What::Gift(made), What::Gift(parts[1])];
        s.seen(screen(Kind::Upgrade, None, &list));
        assert_eq!(s.progress.owned, [spare, made, parts[1]]);
        s.seen(screen(Kind::Other, None, &[]));
        // 재료가 모자라면 다른 길로 얻은 것이다.
        s.progress.owned = vec![parts[0]];
        s.seen(screen(Kind::Shop, None, &[]));
        s.seen(screen(Kind::Acquired, None, &[What::Gift(made)]));
        assert_eq!(s.progress.owned, [parts[0], made]);
    }

    #[test]
    fn a_shop_marks_every_gift_worth_buying() {
        let mut s = state();
        s.act(Act::Choose(deck(&s, "르누아르")));
        let sold = s.data().gift_id("극독성 외피").unwrap();
        let shelf: Vec<What> = ["모조발전기", "순찰용 손전등", "흔들리는 술통"]
            .iter()
            .map(|n| gift(&s, n))
            .collect();
        s.seen(Screen {
            picked: vec![sold],
            size: (2560, 1440),
            ..screen(Kind::Shop, None, &shelf)
        });
        assert_eq!(s.progress.owned, [sold], "산 것은 얻은 것이다");
        let tips = s.tips.as_ref().unwrap();
        let marked = tips.list.iter().filter(|t| t.look.pill().is_some());
        assert_eq!(marked.count(), 3);
        assert!(tips.say.as_ref().unwrap().starts_with("살 것 3개"));
        assert!(!tips.goals.is_empty());
        // 조합법은 합성창을 열어야 보여 준다.
        assert!(tips.goals.iter().all(|g| g.parts.is_empty()) && tips.recipes.is_empty());
        assert!(crate::marks::plan(tips, (2560, 1440)).is_some());
        let parts = ["진실의 종", "감합된 톱니바퀴", "닉시 다이버전스"].map(|n| gift(&s, n));
        s.seen(Screen {
            size: (3440, 1440),
            ..screen(Kind::Fuse, None, &parts)
        });
        let tips = s.tips.as_ref().unwrap();
        assert_eq!(tips.recipes.iter().filter(|r| r.ready()).count(), 1);
        assert!(tips.goals.is_empty() && tips.list.len() == 3);
        assert!(crate::marks::plan(tips, (3440, 1440)).is_some());

        // 키워드 새로고침: 하나만 추천하고, 진열된 살 것을 먼저 사라고 한다.
        s.act(Act::Choose(deck(&s, "르누아르 진동·충전덱")));
        let shelf = gift(&s, "모조발전기");
        s.seen(Screen {
            size: (2560, 1440),
            ..screen(Kind::Shop, None, &[shelf])
        });
        let keys: Vec<What> = (0..10).map(What::Keyword).collect();
        s.seen(Screen {
            size: (2560, 1440),
            ..screen(Kind::Keyword, None, &keys)
        });
        let tips = s.tips.as_ref().unwrap();
        let best = |t: &&crate::marks::Tip| t.look.pill().is_some_and(|p| p.0 == "추천");
        assert_eq!(tips.list.iter().filter(best).count(), 1);
        assert!(best(&&tips.list[0]) && tips.list.len() < 10);
        assert!(!tips.seek.as_ref().unwrap().gifts.is_empty());
        let say = tips.say.as_ref().unwrap();
        assert!(say.starts_with("먼저 살 것 모조발전기"), "{say}");

        s.act(Act::Choose(deck(&s, "중지덱")));
        s.seen(Screen {
            skills: Some((Some(6), Some([3, 2, 1]))),
            size: (2560, 1440),
            ..screen(Kind::SkillSwap, None, &[])
        });
        let tips = s.tips.as_ref().unwrap();
        assert_eq!(tips.list.len(), 3);
        assert_eq!(tips.list[0].name, "1스킬 → 3스킬");
        assert_eq!(s.progress.skills, [(6, [3, 2, 1])]);
        let plan = tips.skill.as_ref().unwrap();
        assert_eq!(plan.now, Some([3, 2, 1]));
        assert_eq!(plan.goal, s.advisor().unwrap().skill_goal(6));
        assert_eq!(plan.steps[0].0, 2, "3스킬로 바로 가는 것부터");
        // 이름을 못 읽으면 상점에서 본 이름으로 안다.
        s.offered = vec![6];
        s.seen(Screen {
            skills: Some((None, Some([2, 2, 2]))),
            size: (2560, 1440),
            ..screen(Kind::SkillSwap, None, &[])
        });
        assert_eq!(s.progress.skills, [(6, [2, 2, 2])]);
        let text = s.progress.to_text(s.data());
        assert_eq!(Progress::from_text(&text, s.data()), s.progress);
    }

    #[test]
    fn progress_and_settings_come_back() {
        let mut s = state();
        s.act(Act::Choose(1));
        s.act(Act::FloorUp);
        s.act(Act::ShowMarks);
        let (progress, supply) = (s.progress.clone(), s.supply.clone());
        let back = State::new(s.store, supply, String::new);
        assert_eq!(back.progress, progress);
        assert!(!back.settings.marks);
    }

    #[test]
    fn a_misreading_is_saved_and_corrected() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut s = state();
        let seen = gift(&s, "안식처");
        s.seen(Screen {
            tab: Some(GiftTab::Owned),
            ..screen(Kind::GiftList, None, &[seen])
        });
        s.start_fix(Frame {
            width: 64,
            height: 64,
            pixels: vec![90; 64 * 64 * 4],
        });
        s.act(Act::Wrong(0));
        let right = s.data().gift_id("찢어진 피주머니").unwrap();
        s.act(Act::Answer(right));
        assert_eq!(s.progress.owned, [right]);
        let line = &s.store.lines(MISTAKES).unwrap()[0];
        assert!(line.ends_with("안식처\t찢어진 피주머니"), "{line}");
        let file = line.split('\t').nth(1).unwrap();
        assert!(s.store.get(file).unwrap().unwrap().starts_with(b"\x89PNG"));
        assert!(s.fix.is_none());
    }

    #[test]
    fn window_work_is_handed_back() {
        let mut s = state();
        assert_eq!(s.act(Act::Close), Some(Act::Close));
        assert_eq!(s.act(Act::Fold), None);
        assert!(s.open);
    }
}
