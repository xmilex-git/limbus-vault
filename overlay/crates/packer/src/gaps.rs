//! 묶을 수는 있지만 비어 있어서 앱이 말해 주지 못하는 칸을 찾는다. 공략을 보충할 때 쓴다.

use guide::data::{Data, GiftId, Guide};

/// 공략 하나의 빈 곳. 앞이 급한 것이다.
pub fn of(data: &Data, g: &Guide) -> Vec<String> {
    let name = |id: &GiftId| data.gift(*id).name.as_str();
    let list = |ids: Vec<&str>| match ids.len() {
        n if n > 8 => format!("{} 외 {}개", ids[..8].join(", "), n - 8),
        _ => ids.join(", "),
    };
    let mut out = Vec::new();
    let mut say = |what: &str, ids: Vec<&str>, then: &str| {
        if !ids.is_empty() {
            out.push(format!("{what} {}개: {} → {then}", ids.len(), list(ids)));
        }
    };

    let who: Vec<String> = g
        .members
        .iter()
        .filter(|m| !m.bench && m.goal().is_none())
        .map(|m| data.identities[usize::from(m.identity)].name())
        .collect();
    say(
        "스킬 구성 없는 출전 인격",
        who.iter().map(String::as_str).collect(),
        "스킬 교체 추천 안 나옴",
    );

    let last = if g.level.starts_with("15") { 15 } else { 5 };
    let empty: Vec<String> = (1..=last)
        .filter(|f| !g.stops.iter().any(|s| !s.spare && s.floors.contains(f)))
        .map(|f| format!("{f}층"))
        .collect();
    say(
        "갈 팩이 없는 층",
        empty.iter().map(String::as_str).collect(),
        "테마팩 추천 안 나옴",
    );
    let bare = g.stops.iter().filter(|s| !s.any && !s.spare);
    let bare = bare.filter(|s| s.gifts.is_empty() && s.why.is_empty());
    say(
        "노릴 기프트도 까닭도 없는 팩",
        bare.map(|s| s.name(data)).collect(),
        "왜 가는지 안 보임",
    );

    let silent = |id: &GiftId, why: &str| why.is_empty() && data.gift(*id).effect.is_empty();
    let wants = g.wants.iter().filter(|w| silent(&w.gift, &w.why));
    say(
        "까닭도 효과도 없는 기프트",
        wants.map(|w| name(&w.gift)).collect(),
        "why를 적거나 기프트 노트를 만듦",
    );
    let must = g.wants.iter().filter(|w| w.must && w.why.is_empty());
    say(
        "까닭 없는 필수 기프트",
        must.map(|w| name(&w.gift)).collect(),
        "why 필요",
    );

    // 공략이 다 만들라고 하지 않으면, 덱 키워드 4단계마다 만들지 말지를 적어 둬야 한다.
    if !g.fuse_all {
        // 만들라고 한 것의 중간 재료도 말한 셈이다.
        let within = |to: GiftId, id| data.gift(to).recipe.contains(&id);
        let known = |id: GiftId| {
            g.crafts.iter().any(|c| within(c.to, id))
                || g.crafts.iter().chain(&g.avoid_crafts).any(|c| c.to == id)
                || g.wants.iter().any(|w| w.gift == id)
                || g.avoid_gifts.iter().any(|a| a.0 == id)
        };
        let fused = (0..data.gifts.len() as GiftId).filter(|id| {
            let gift = data.gift(*id);
            gift.grade == 4 && !gift.recipe.is_empty() && g.keywords.contains(&gift.keyword)
        });
        let unsaid: Vec<GiftId> = fused.filter(|id| !known(*id)).collect();
        say(
            "만들지 말지 안 적힌 덱 키워드 4단계",
            unsaid.iter().map(name).collect(),
            "craft나 avoid_craft",
        );
    }

    let mut lone = |missing: bool, text: &str| {
        if missing {
            out.push(text.to_owned());
        }
    };
    lone(g.start_keyword.is_empty(), "시작 키워드 없음");
    lone(g.start_gifts.is_empty(), "시작 기프트 없음");
    let observed = g.plans.iter().any(|p| !p.observe.is_empty());
    lone(!observed, "관측 기프트 없음 → 관측 화면 안내 안 나옴");
    let vague = g.plans.len() > 1 && g.plans.iter().any(|p| p.why.is_empty());
    lone(vague, "관측 안이 여럿인데 언제 고르는지(why) 없음");
    lone(
        g.answers.is_empty(),
        "이벤트 정답 없음 → 손익과 확률로만 추천함",
    );
    lone(
        g.avoid_packs.is_empty(),
        "지뢰 팩 없음. 원글에 정말 없는지 확인",
    );
    lone(
        g.avoid_gifts.is_empty() && g.avoid_crafts.is_empty(),
        "먹지 말 것·만들지 말 것 없음. 원글에 정말 없는지 확인",
    );
    out
}
