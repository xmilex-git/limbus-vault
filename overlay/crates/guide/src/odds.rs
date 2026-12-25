//! 선택지를 골라도 괜찮은지: 내 편성으로 판정을 이길 확률과, 고르면 잃는 것.
//!
//! 고른 인격이 스킬 하나의 코인을 던져 「기본 위력 + 앞면 수 × 코인 위력」이 목표치 이상이면 이긴다.
//! 스킬은 게임이 정한다: 목표치에 닿을 수 있는 것 중 확률이 가장 높은 것, 없으면 최대 위력이 가장
//! 높은 것. 인격 보정은 스킬을 정한 다음에 더한다. 앞면은 50% + 정신력만큼 나온다.

use crate::data::{Check, Choice, Coins, Data, Sin};

/// 정신력을 모를 때 보는 가장 낮은 값과 가장 높은 값.
const SANITY: [i8; 2] = [0, 45];

/// 지금 데리고 있는 인격들.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Team {
    /// (인격, 화면에서 읽은 정신력)
    pub members: Vec<(u16, Option<i8>)>,
}

/// 판정에 내보낼 인격과 이길 확률(%). 정신력을 모르면 `low`와 `high`가 다르다.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Odds {
    pub who: u16,
    pub low: u8,
    pub high: u8,
}

impl Odds {
    pub fn middle(self) -> i32 {
        (i32::from(self.low) + i32::from(self.high)) / 2
    }
}

/// `88%`나 `50~95%`
impl std::fmt::Display for Odds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.low == self.high {
            true => write!(f, "{}%", self.low),
            false => write!(f, "{}~{}%", self.low, self.high),
        }
    }
}

/// 고르면 잃는 것의 크기.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Harm {
    None,
    /// 코스트를 잃거나 다음 전투가 조금 불리하다.
    Small,
    Fight,
    Hurt,
    Death,
}

/// 골라도 안전한지. 뒤로 갈수록 나쁘다.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Safety {
    /// 손해 볼 일이 없다.
    Safe,
    /// 거의 이긴다.
    Likely,
    Fight,
    /// 질 수도 있고, 지면 손해다.
    Care,
    /// 이겨도 손해가 있다.
    Loss,
    /// 지면 인격이 죽거나, 이길 가망이 낮다.
    Danger,
}

impl Safety {
    pub fn name(self) -> &'static str {
        match self {
            Self::Safe => "안전",
            Self::Likely => "거의 안전",
            Self::Fight => "전투",
            Self::Care => "주의",
            Self::Loss => "손해 있음",
            Self::Danger => "위험",
        }
    }
}

/// 선택지 하나를 고르면 벌어지는 일.
#[derive(Clone, PartialEq, Debug)]
pub struct Case {
    pub win: String,
    /// 판정이 있을 때만.
    pub lose: Option<String>,
    pub odds: Option<Odds>,
    pub safety: Safety,
}

impl Case {
    pub fn read(data: &Data, team: &Team, choice: &Choice) -> Self {
        let next = |short: String| match (short.is_empty(), choice.more) {
            (true, true) => "다음 선택지로 이어짐".to_owned(),
            (true, false) => "결과 모름".to_owned(),
            (false, _) => short,
        };
        let (win, harm) = outcome(data, team, &choice.result);
        let mut safety = match harm {
            Harm::None => Safety::Safe,
            Harm::Fight => Safety::Fight,
            Harm::Small | Harm::Hurt => Safety::Loss,
            Harm::Death => Safety::Danger,
        };
        let Some(check) = &choice.check else {
            return Self {
                win: next(win),
                lose: None,
                odds: None,
                safety,
            };
        };
        let (lose, harm) = outcome(data, team, &choice.fail);
        let odds = best(data, team, check);
        let (low, high) = odds.map_or((0, 100), |o| (o.low, o.high));
        let risk = match harm {
            Harm::None => Safety::Safe,
            _ if low == 100 => Safety::Safe,
            Harm::Death if low < 95 => Safety::Danger,
            Harm::Hurt if high < 40 => Safety::Danger,
            Harm::Fight if high < 40 => Safety::Fight,
            _ if low >= 85 => Safety::Likely,
            _ => Safety::Care,
        };
        safety = safety.max(risk);
        Self {
            win: next(win),
            lose: Some(next(lose)),
            odds,
            safety,
        }
    }
}

/// 판정을 가장 잘 이기는 인격.
pub fn best(data: &Data, team: &Team, check: &Check) -> Option<Odds> {
    let odds = team.members.iter().map(|(who, sanity)| {
        let range = sanity.map_or(SANITY, |s| [s, s]);
        let [a, b] = range.map(|s| (chance(data, *who, check, s) * 100.0).round() as u8);
        Odds {
            who: *who,
            low: a.min(b),
            high: a.max(b),
        }
    });
    // 같으면 편성에서 앞선 인격.
    odds.rev()
        .max_by_key(|o| (u16::from(o.low) + u16::from(o.high), o.low))
}

/// 인격 하나가 이길 확률. 동기화를 모르므로 3동기화와 4동기화 중 낮은 쪽을 본다.
pub fn chance(data: &Data, who: u16, check: &Check, sanity: i8) -> f32 {
    let skills = &data.identities[usize::from(who)].skills;
    let bonus = check
        .bonus
        .iter()
        .find(|b| b.0 == who)
        .map_or(0, |b| i32::from(b.1));
    let heads = (0.5 + f32::from(sanity) / 100.0).clamp(0.05, 0.95);
    let at = |uptie: usize| {
        let tries = skills.iter().map(|s| {
            let need = if check.sins.contains(&s.sin) {
                check.need
            } else {
                check.other
            };
            (s.coins[uptie], i32::from(need))
        });
        let chosen = tries.max_by(|(a, x), (b, y)| {
            let rank = |c: &Coins, need: i32| (at_least(c, need, heads), c.most());
            rank(a, *x)
                .partial_cmp(&rank(b, *y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chosen.map_or(0.0, |(c, need)| at_least(&c, need - bonus, heads))
    };
    at(0).min(at(1))
}

impl Coins {
    /// 낼 수 있는 가장 높은 값.
    pub fn most(&self) -> i32 {
        i32::from(self.base) + (i32::from(self.coin) * i32::from(self.count)).max(0)
    }
}

/// 코인을 다 던져 `need` 이상이 나올 확률.
fn at_least(c: &Coins, need: i32, heads: f32) -> f32 {
    let n = i32::from(c.count);
    let mut ways = 1.0;
    let mut sum = 0.0;
    for k in 0..=n {
        if i32::from(c.base) + k * i32::from(c.coin) >= need {
            sum += ways * heads.powi(k) * (1.0 - heads).powi(n - k);
        }
        ways = ways * (n - k) as f32 / (k + 1) as f32;
    }
    f32::min(sum, 1.0)
}

/// 띠와 패널에 적을 판정 한 줄. 판정이 없으면 `None`.
pub fn line(data: &Data, team: &Team, choice: &Choice, case: &Case) -> Option<String> {
    let check = choice.check.as_ref()?;
    let mut line = format!("판정 {check}");
    match case.odds {
        Some(Odds { high: 0, .. }) => line += " · 이길 인격 없음",
        Some(o) => {
            let name = data.identities[usize::from(o.who)].name();
            line += &format!(" · {name} {o}");
        }
        None if team.members.is_empty() => line += " · 편성 모름",
        None => {}
    }
    let certain = case.odds.is_some_and(|o| o.low == 100);
    if let Some(lose) = case.lose.as_ref().filter(|_| !certain) {
        line += &match *lose == case.win {
            true => " · 져도 같음".to_owned(),
            false => format!(" · 지면 {lose}"),
        };
    }
    Some(line)
}

/// 결과 글대로 되면 내 편성이 잃는 것.
pub fn harm(data: &Data, team: &Team, text: &str) -> Harm {
    outcome(data, team, text).1
}

/// 결과 글을 짧게 줄이고, 내 편성이 잃는 것을 본다.
fn outcome(data: &Data, team: &Team, text: &str) -> (String, Harm) {
    let mut short: Vec<String> = Vec::new();
    let mut worst = Harm::None;
    let mut fight = false;
    for part in text.split(" / ").filter(|p| !p.is_empty()) {
        if part.ends_with("전투 발생") {
            fight = true;
            worst = worst.max(Harm::Fight);
            continue;
        }
        let (mut line, mut harm) = effect(part);
        if let Some(count) = lacking(data, team, part) {
            if count == 0 {
                harm = Harm::None;
                line += "(해당 없음)";
            } else {
                line += &format!("({count}명)");
            }
        }
        worst = worst.max(harm);
        // 「전원 체력 +20%, 전원 정신력 +10」의 둘째 「전원」은 군더더기다.
        for who in ["전원 ", "고른 인격 "] {
            let same = |l: &String| l.starts_with(who) && !l.ends_with("사망");
            if short.last().is_some_and(same)
                && let Some(rest) = line.strip_prefix(who).filter(|r| *r != "사망")
            {
                line = rest.to_owned();
            }
        }
        short.push(line);
    }
    let mut line = short.join(", ");
    if fight {
        line = if line.is_empty() {
            "전투".into()
        } else {
            format!("전투 이기면 {line}")
        };
    }
    (line, worst)
}

/// 「○○ 속성 죄를 보유하지 않은」 것에 걸리는 편성 인원. 그런 말이 없거나 편성을 모르면 `None`.
fn lacking(data: &Data, team: &Team, part: &str) -> Option<usize> {
    let (before, after) = part.rsplit_once("보유하지 않은")?;
    if team.members.is_empty() || !after.contains("피해") {
        return None;
    }
    let sins: Vec<Sin> = Sin::ALL
        .into_iter()
        .filter(|s| before.contains(s.name()))
        .collect();
    let without = |who: u16, sin: &Sin| {
        let skills = &data.identities[usize::from(who)].skills;
        skills.iter().all(|s| s.sin != *sin)
    };
    let hit = team
        .members
        .iter()
        .filter(|m| sins.iter().any(|s| without(m.0, s)));
    Some(hit.count())
}

/// 효과 하나를 줄인 글과 손해.
fn effect(part: &str) -> (String, Harm) {
    if part.starts_with("아무 일도") {
        return ("아무 일 없음".into(), Harm::None);
    }
    let text = part.strip_prefix("전투 승리 시, ").unwrap_or(part);
    if let Some(gift) = text.strip_prefix("기프트 ") {
        return (gained(gift), Harm::None);
    }
    if !text.contains("만큼") && gained(text) != text {
        return (gained(text), Harm::None);
    }
    if let Some(cost) = text.strip_prefix("코스트 ") {
        return match (cost.strip_suffix(" 획득"), cost.strip_suffix(" 소멸")) {
            (Some(n), _) => (format!("코스트 +{n}"), Harm::None),
            (_, Some(n)) => (format!("코스트 -{n}"), Harm::Small),
            _ => (text.into(), Harm::None),
        };
    }
    let mut text = text.to_owned();
    for (long, short) in [
        (" 속성 죄를 보유하지 않은,", "·"),
        (" 속성 죄를 보유하지 않은 모든 아군", " 없는 인격"),
        (" 속성 죄를 보유하지 않은", " 없는"),
        (
            " 속성 공격 스킬을 보유하지 않은 모든 아군",
            " 스킬 없는 인격",
        ),
        (" 속성 공격 스킬을 보유하지 않은", " 스킬 없는"),
        (" 속성 죄를 보유한 모든 아군", " 있는 인격"),
        (" 속성 죄를 보유한", " 있는"),
        ("선택한 인격", "고른 인격"),
        ("선택한 아군", "고른 인격"),
        ("선택한 수감자", "고른 인격"),
        ("모든 아군", "전원"),
        ("편성한 모든 인격", "전원"),
        ("이전 효과들의 영향을 받지 않은 아군", "나머지"),
        ("최대 체력의 ", ""),
        ("체력, 정신력", "체력·정신력"),
        ("· ", "·"),
    ] {
        text = text.replace(long, short);
    }
    let harm = if text.contains("100%만큼 체력 피해") {
        text = text.replace("100%만큼 체력 피해", "사망");
        Harm::Death
    } else if text.contains("피해") {
        Harm::Hurt
    } else if text.contains(" -") || text.contains("잃음") {
        Harm::Small
    } else {
        Harm::None
    };
    (signed(&text), harm)
}

/// `옭아맨 타래 획득` → `옭아맨 타래`, `포장용 끈 획득[50%]` → `포장용 끈(50%)`
fn gained(text: &str) -> String {
    match text.split_once(" 획득") {
        Some((what, "")) if !what.contains("코스트") => what.into(),
        Some((what, odds)) if odds.starts_with('[') => {
            format!("{what}({})", odds.trim_matches(['[', ']']))
        }
        _ => text.into(),
    }
}

/// `10만큼 정신력 피해` → `정신력 -10`, `회복`은 `+`.
fn signed(text: &str) -> String {
    let parts = text.split(", ").map(|p| {
        let shorter = || {
            let (before, after) = p.split_once("만큼 ")?;
            let at = before.rfind(' ').map_or(0, |i| i + 1);
            let number = &before[at..];
            let bare = number.trim_end_matches('%');
            (!bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit())).then_some(())?;
            let (stat, sign) = match (after.strip_suffix(" 피해"), after.strip_suffix(" 회복"))
            {
                (Some(s), _) => (s, '-'),
                (_, Some(s)) => (s, '+'),
                _ => return None,
            };
            Some(format!("{}{stat} {sign}{number}", &before[..at]))
        };
        shorter().unwrap_or_else(|| p.to_owned())
    });
    parts.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coins(base: u8, coin: i8, count: u8) -> Coins {
        Coins { base, coin, count }
    }

    #[test]
    fn coin_flips_are_counted_exactly() {
        assert_eq!(at_least(&coins(4, 4, 2), 12, 0.5), 0.25);
        assert_eq!(at_least(&coins(4, 4, 2), 8, 0.5), 0.75);
        assert_eq!(at_least(&coins(4, 4, 2), 4, 0.5), 1.0);
        assert_eq!(at_least(&coins(4, 4, 2), 13, 0.95), 0.0);
        // 코인 위력이 음수면 뒷면이 좋다.
        assert_eq!(at_least(&coins(16, -5, 3), 16, 0.5), 0.125);
        assert_eq!(coins(16, -5, 3).most(), 16);
    }

    #[test]
    fn long_sentences_become_short() {
        for (long, short, harm) in [
            (
                "모든 아군 10만큼 체력, 정신력 피해",
                "전원 체력·정신력 -10",
                Harm::Hurt,
            ),
            (
                "선택한 인격 12만큼 체력 피해, 8만큼 정신력 피해",
                "고른 인격 체력 -12, 정신력 -8",
                Harm::Hurt,
            ),
            (
                "선택한 인격 100%만큼 체력 피해",
                "고른 인격 사망",
                Harm::Death,
            ),
            (
                "모든 아군 최대 체력의 20%만큼 체력 회복",
                "전원 체력 +20%",
                Harm::None,
            ),
            ("코스트 60 소멸", "코스트 -60", Harm::Small),
            (
                "전투 승리 시, 기프트 흰 목화, 옭아맨 타래 획득",
                "흰 목화, 옭아맨 타래",
                Harm::None,
            ),
            ("포장용 끈 획득[50%]", "포장용 끈(50%)", Harm::None),
            (
                "이번 전투 동안 속도 +2",
                "이번 전투 동안 속도 +2",
                Harm::None,
            ),
        ] {
            assert_eq!(effect(long), (short.to_owned(), harm));
        }
    }
}
