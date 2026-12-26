//! 고난과 제약이 합을 얼마나 불리하게 하는지.
//!
//! 고층에서는 합을 한 번 지면 그대로 무너지므로 합 손해를 가장 먼저 보고, 같을 때만 적이 얼마나
//! 단단하고 아파지는지를 본다. 공격 레벨이 3 높을 때마다 합 위력 +1이고, 적 레벨이 1 오르면
//! 공격·방어 레벨이 1씩 오른다.

use crate::data::Identity;

/// 카드에 적힌 고난 하나. 없는 것은 0이다.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Trial {
    /// 적 레벨 증가.
    pub level: u8,
    pub attack: u8,
    pub defense: u8,
    /// 최대 체력 (%).
    pub health: f32,
    /// 합 위력, 최종 위력, 기본 위력을 더한 것. 합에서는 셋이 똑같다.
    pub power: u8,
    /// 그중 피해도 늘리는 최종 위력과 기본 위력.
    pub force: u8,
    pub coin: u8,
    /// 받는 피해량 감소와 가하는 피해량 증가 (%).
    pub guard: f32,
    pub harm: f32,
}

/// 코인 위력 +1이 합에 더하는 값. 3코인 스킬의 절반이 앞면일 때다.
const COINS: f32 = 1.5;
/// 적 레벨 1에 늘어나는 체력 (%). 체력은 레벨에 비례하므로 65레벨에서 많아야 이만큼이다.
const HEALTH: f32 = 1.5;
/// 받는 피해 감소와 가하는 피해 증가가 같이 붙은 완강함은 거르는 게 정석이다. 합 위력으로 친 값.
const STUBBORN: f32 = 1.0;

impl Trial {
    /// 「공격 레벨 +3, 최대 체력 +5%」. 아는 것이 하나도 없으면 `None`.
    pub fn parse(level: u8, text: &str) -> Option<Self> {
        let mut text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        // 글자 읽기가 늘 같은 꼴로 틀리는 것. 「5%」는 「50/0」, 「+1」은 「+l」이 되고, 게임이 붙여 쓴
        // 「+2,최대」는 「+기최대」가 된다.
        for (bad, good) in [
            ("0/0", "%"),
            ("+l", "+1"),
            ("+I", "+1"),
            ("+|", "+1"),
            ("벨+기최대", "벨+2,최대"),
        ] {
            text = text.replace(bad, good);
        }
        let mut t = Self {
            level,
            ..Self::default()
        };
        let mut known = false;
        let mut from = 0;
        let mut rest = text.as_str();
        // 숫자마다 그 앞에 적힌 이름을 본다.
        while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
            let end = rest[start..]
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .map_or(rest.len(), |e| start + e);
            let name = &rest[..start];
            // 부호가 둘이면 앞의 숫자 하나를 못 읽고 지나친 것이다.
            if name.matches(['+', '-']).count() > 1 {
                return None;
            }
            let percent = rest[end..].starts_with('%');
            let value: f32 = rest[start..end].trim_end_matches('.').parse().ok()?;
            let small = value as u8;
            from += end;
            known = true;
            let is = |a: &str| name.contains(a);
            // 「체력」과 「피해」는 자주 뭉개져서 같이 적힌 말로도 알아본다.
            let health = is("체력") || is("최대");
            let harm = is("피해") || is("가하는") || is("량증가");
            match () {
                // 전투 전체에 걸리는 「보스 전투 최대 체력」도 여기다.
                () if health => t.health += value,
                () if is("공격") => t.attack = small,
                () if is("방어") => t.defense = small,
                () if is("받는") => t.guard = value,
                () if harm => t.harm = value,
                // 빼기 코인은 더하기 코인과 짝이라 한 번만 센다.
                () if is("빼기") => {}
                () if is("코인") => t.coin = small,
                () if is("수비") => {}
                () if is("합위") => t.power += small,
                () if is("최종") || is("기본") => {
                    t.power += small;
                    t.force += small;
                }
                () => known = false,
            }
            // 퍼센트일 자리에 표시가 없으면 못 읽은 것이다.
            let share = health || is("받는") || harm;
            if !known || share != percent {
                return None;
            }
            rest = &text[from..];
        }
        known.then_some(t)
    }

    /// 적의 합 위력이 평균 얼마나 오르는지.
    pub fn clash(&self) -> f32 {
        f32::from(self.level + self.attack) / 3.0
            + f32::from(self.power)
            + f32::from(self.coin) * COINS
    }

    /// 적이 얼마나 단단해지는지 (%). 공격 레벨과 방어 레벨이 같던 때를 기준으로 한다.
    pub fn tough(&self) -> f32 {
        let health = 1.0 + (self.health + f32::from(self.level) * HEALTH) / 100.0;
        let through = (1.0 - gap(self.level + self.defense)) * (1.0 - self.guard / 100.0);
        (health / through - 1.0) * 100.0
    }

    /// 맞았을 때 얼마나 더 아픈지 (%).
    pub fn pain(&self) -> f32 {
        // 코인 하나의 위력이 보통 15 안팎이다.
        let force = f32::from(self.force) + f32::from(self.coin) * COINS;
        let more = (1.0 + gap(self.level + self.attack)) * (1.0 + self.harm / 100.0);
        (more * (1.0 + force / 15.0) - 1.0) * 100.0
    }

    /// 합 위력으로 친 손해. 단단하고 아픈 것은 합이 비슷할 때만 갈리게 작게 더한다.
    pub fn burden(&self) -> f32 {
        let stubborn = if self.is_stubborn() { STUBBORN } else { 0.0 };
        self.clash() + (self.tough() + self.pain()) / 400.0 + stubborn
    }

    pub fn is_stubborn(&self) -> bool {
        self.guard > 0.0 && self.harm > 0.0
    }

    /// 띠에 적을 한 줄.
    pub fn line(&self) -> String {
        let mut line = format!(
            "적 합 +{:.1} · 단단 +{:.0}% · 아픔 +{:.0}%",
            self.clash(),
            self.tough(),
            self.pain()
        );
        if self.is_stubborn() {
            line += " · 완강함은 거름";
        }
        line
    }
}

/// 레벨 차이에 따른 피해 증감: 차이 / (차이 + 25).
fn gap(levels: u8) -> f32 {
    let levels = f32::from(levels);
    levels / (levels + 25.0)
}

/// 11층부터 층마다 고르는 제약 하나.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limit {
    pub name: &'static str,
    pub points: u8,
    hit: Hit,
    /// 합 말고 조심할 것.
    pub note: &'static str,
}

/// 합에 미치는 영향.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    None,
    /// 적의 합 위력이 이만큼 오른다.
    Power(f32),
    /// 아군 정신력이 평균 이만큼 낮아진다.
    Sanity(f32),
    /// 적의 정신력이 평균 이만큼 높아진다.
    Calm(f32),
}

const fn limit(name: &'static str, points: u8, hit: Hit, note: &'static str) -> Limit {
    Limit {
        name,
        points,
        hit,
        note,
    }
}

const LEVEL: Limit = limit("레벨 강화", 1, Hit::Power(1.0), "적 레벨 +3");
const WEAK: Limit = limit("쇠약", 1, Hit::None, "아군 최대 체력 -10%");

/// 층마다 나오는 제약 (나무위키 거울 던전 8). 정신력이 턴마다 깎이는 것은 5턴 싸움의 평균이다.
const LIMITS: [[Limit; 6]; 5] = [
    [
        LEVEL,
        WEAK,
        limit("불꽃 낙인 I", 2, Hit::None, "턴마다 체력 피해 5~20"),
        limit("인플레이션 I", 2, Hit::None, "상점 값 2배"),
        limit("자아 간섭 I", 2, Hit::None, "E.G.O 자원 2배"),
        limit(
            "전력 재분배",
            1,
            Hit::Power(1.0),
            "적이 죽을 때마다 공격 레벨 +3",
        ),
    ],
    [
        LEVEL,
        WEAK,
        limit("정신 착란 I", 2, Hit::Sanity(6.0), "턴마다 정신력 -3"),
        limit(
            "신경 촉진 I",
            2,
            Hit::None,
            "적 속도 +1. 합을 못 가로챌 수 있음",
        ),
        limit("정신력 고갈 I", 3, Hit::Sanity(10.0), "정신력 35까지만"),
        limit("정신적 고양", 2, Hit::Calm(20.0), "적 정신력 턴마다 +20"),
    ],
    [
        LEVEL,
        WEAK,
        limit("진동 차단", 2, Hit::None, "첫 흐트러짐 구간 삭제"),
        limit("인플레이션 II", 3, Hit::None, "상점 값 3배"),
        limit("자아 간섭 II", 3, Hit::None, "E.G.O 자원 3배"),
        limit("보호막 생성", 3, Hit::None, "적마다 보호막 3000"),
    ],
    [
        LEVEL,
        WEAK,
        limit("생명력 증폭", 2, Hit::None, "적 최대 체력 +30%"),
        limit("파괴력", 3, Hit::Power(2.0 * COINS), "적 코인 위력 +2"),
        limit("불꽃 낙인 II", 3, Hit::None, "턴마다 체력 피해 10~30"),
        limit("균열 증식", 3, Hit::None, "적이 거는 상태이상 2배"),
    ],
    [
        LEVEL,
        WEAK,
        limit("정신 착란", 3, Hit::Sanity(10.0), "턴마다 정신력 -5"),
        limit(
            "신경 촉진",
            3,
            Hit::None,
            "적 속도 +2. 합을 못 가로챌 수 있음",
        ),
        limit("정신력 고갈", 5, Hit::Sanity(15.0), "정신력 30까지만"),
        limit("상태이상 부여", 1, Hit::None, "턴마다 아군에게 상태이상 5"),
    ],
];

/// 이 층에서 고를 제약과 합 손해. 합에 덜 불리한 것부터, 같으면 점수가 높은 것부터.
pub fn limits(all: &[Identity], lineup: &[u16], floor: u8) -> Vec<(Limit, f32)> {
    let Some(list) = floor
        .checked_sub(11)
        .and_then(|i| LIMITS.get(usize::from(i)))
    else {
        return Vec::new();
    };
    // 앞면이 1% 덜 나오면 우리 합 위력이 얼마나 줄어드는지. 빼기 코인이면 오히려 는다.
    let coins: Vec<f32> = lineup
        .iter()
        .filter_map(|i| all.get(usize::from(*i)))
        .flat_map(|i| &i.skills)
        .map(|s| f32::from(s.coins[1].coin) * f32::from(s.coins[1].count))
        .collect();
    let each = match coins.len() {
        0 => 0.1,
        n => coins.iter().sum::<f32>() / n as f32 / 100.0,
    };
    let mut list: Vec<(Limit, f32)> = list
        .iter()
        .map(|l| {
            let cost = match l.hit {
                Hit::None => 0.0,
                Hit::Power(p) => p,
                Hit::Sanity(s) => s * each,
                Hit::Calm(s) => s * 0.1,
            };
            (*l, cost.max(0.0))
        })
        .collect();
    list.sort_by(|a, b| a.1.total_cmp(&b.1).then(b.0.points.cmp(&a.0.points)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trial(level: u8, text: &str) -> Trial {
        Trial::parse(level, text).unwrap()
    }

    #[test]
    fn a_trial_is_read_from_its_text() {
        let t = trial(1, "공격 레벨 +3, 최대 세력 +5%");
        assert_eq!((t.level, t.attack, t.health), (1, 3, 5.0));
        let t = trial(
            3,
            "합 위력 +1, 기본 위력 +2, 공격 레벨 +2, 방어레벨 +2,\n최대 체력 +32.5%, 피해량 증가 10%, 보스 전투 최대 체력 +30%",
        );
        assert_eq!((t.power, t.force, t.attack, t.defense), (3, 2, 2, 2));
        assert_eq!((t.health, t.harm), (62.5, 10.0));
        let t = trial(
            1,
            "더하기 코인 위력 +1, 빼기 코인 위력 -1, 가하는 피해량 +5%",
        );
        assert_eq!((t.coin, t.power, t.harm), (1, 0, 5.0));
        assert!(trial(1, "받는 피해량 -25%\n가하는 피해량 +25%").is_stubborn());
        assert_eq!(trial(2, "수비 스킬 최종 위력 +1").power, 0);
        // 글자 읽기가 자주 틀리는 꼴.
        let t = trial(2, "공격 레벨 + l, 최대 세틱 +2.50/0,\n가하는 표!öH량 +50/0");
        assert_eq!((t.attack, t.health, t.harm), (1, 2.5, 5.0));
        assert_eq!(trial(1, "받는 표!해량 -50/0").guard, 5.0);
        let t = trial(
            1,
            "합 위력 +3, 공격 레벨 +2, 방어레벨 +기최대 체력 +42.5%, Ⅱ]해량 증가",
        );
        assert_eq!((t.power, t.defense, t.health), (3, 2, 42.5));
        assert_eq!(trial(1, "최대 체력 +40%, 표!öH량 증가 10%,").harm, 10.0);
        for bad in [
            "기본 위력 + ㅣ, 공격 레벨 +1",
            "끔싁 래픧 +4, 최대 체력 +10%",
            "최대 체력 +50",
            "???",
            "",
            "속도 +1",
        ] {
            assert_eq!(Trial::parse(1, bad), None, "{bad}");
        }
    }

    /// 합에 덜 불리한 것이 먼저고, 합이 같으면 덜 단단하고 덜 아픈 것이 먼저다.
    #[test]
    fn clashes_come_first() {
        let order = [
            trial(1, "최대 체력 +15%"),
            trial(2, "방어 레벨 +3, 최대 체력 +7.5%"),
            trial(1, "합 위력 +1, 최대 체력 +7.5%"),
            trial(1, "최종 위력 +1, 최대 체력 +5%"),
            trial(1, "더하기 코인 위력 +1, 빼기 코인 위력 -1"),
        ];
        assert!(
            order.is_sorted_by(|a, b| a.burden() < b.burden()),
            "{order:?}"
        );
        // 체력이 아무리 늘어도 공격 레벨 3보다 낫다.
        let tall = trial(0, "최대 체력 +72.5%");
        assert!(tall.burden() < trial(0, "공격 레벨 +3").burden());
    }

    #[test]
    fn limits_put_the_harmless_first() {
        let names =
            |floor| -> Vec<&str> { limits(&[], &[], floor).iter().map(|l| l.0.name).collect() };
        assert!(names(10).is_empty() && names(16).is_empty());
        assert_eq!(names(14).last(), Some(&"파괴력"));
        assert_eq!(names(12)[0], "신경 촉진 I");
        let points: u8 = (11..=15)
            .flat_map(|f| limits(&[], &[], f))
            .map(|l| l.0.points)
            .sum();
        assert_eq!(points, 60);
    }
}
