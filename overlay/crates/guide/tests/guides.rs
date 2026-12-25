//! 실제 묶음(`pack/data.tsv`)으로 추천이 공략 노트와 같은 답을 내는지 본다.

use guide::advise::{Advisor, Hunt, Rank, suggest};
use guide::data::{Data, GiftId, LoadError};
use guide::progress::Progress;

fn data() -> Data {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pack/data.tsv");
    Data::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn guide(data: &Data, deck: &str) -> usize {
    data.guides.iter().position(|g| g.deck == deck).unwrap()
}

fn gift(data: &Data, name: &str) -> GiftId {
    data.gift_id(name).unwrap_or_else(|| panic!("{name}"))
}

/// `event`의 `step`단계에서 가장 권하는 선택지의 글.
fn answer(data: &Data, deck: &str, event: &str, step: u8, owned: &[&str]) -> String {
    let progress = Progress {
        floor: 7,
        owned: owned.iter().map(|g| gift(data, g)).collect(),
        ..Progress::default()
    };
    let advisor = Advisor {
        data,
        guide: &data.guides[guide(data, deck)],
        progress: &progress,
    };
    let e = data
        .events
        .iter()
        .position(|e| e.name == event)
        .unwrap_or_else(|| panic!("{event}"));
    let choices = &data.events[e].choices;
    let shown: Vec<u16> = (0..choices.len() as u16)
        .filter(|c| choices[usize::from(*c)].step == step)
        .collect();
    let advice = advisor.choices(e as u16, &shown);
    let best = shown
        .iter()
        .zip(advice)
        .filter_map(|(c, a)| Some((a.filter(|a| a.rank == Rank::Pick)?.score, *c)))
        .max_by_key(|(s, c)| (*s, std::cmp::Reverse(*c)));
    best.map_or(String::new(), |(_, c)| choices[usize::from(c)].text.clone())
}

/// 공략 노트의 "선택지 정답표".
#[test]
fn event_answers_match_the_notes() {
    let data = data();
    let cases = [
        (
            "거미집의 검 료슈 1인클",
            "교육 및 기계장치",
            1,
            "거미줄을 응시",
        ),
        ("거미집의 검 료슈 1인클", "마탄의 사수", 1, "직접 쏘고 싶다"),
        ("거미집의 검 료슈 1인클", "톱니교단", 1, "지나간다"),
        ("거미집의 검 료슈 1인클", "노움", 1, "지나간다"),
        (
            "거미집의 검 료슈 1인클",
            "아늑한 침대",
            1,
            "침대에 다가간다",
        ),
        (
            "거미집의 검 료슈 1인클",
            "감정과 불꽃",
            1,
            "우리가 그 표본이다",
        ),
        ("거미집의 검 료슈 1인클", "김삿갓의 과거 1", 1, "도울 방법"),
        (
            "거미집의 검 료슈 1인클",
            "김삿갓의 과거 2",
            1,
            "김삿갓에게 대답을 맡긴다",
        ),
        ("네오 흑수 호흡·파열덱", "마탄의 사수", 1, "직접 쏘고 싶다"),
        ("네오 흑수 호흡·파열덱", "톱니교단", 1, "의자에 앉아본다"),
        ("네오 흑수 호흡·파열덱", "두 행인과의 대화", 1, "고래 싸움"),
        ("네오 흑수 호흡·파열덱", "기습", 1, "도망가는 것을 잡는다"),
        ("르루주 출혈·충전덱", "톱니교단", 1, "의자에 앉아본다"),
        ("르루주 출혈·충전덱", "생체 인증", 1, "인증을 받는다"),
        ("르루주 출혈·충전덱", "경혈식 무기 발견", 1, "무기를 줍는다"),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(deck, event, step, want)| {
            let got = answer(&data, deck, event, *step, &[]);
            (!got.contains(want)).then(|| format!("{deck} / {event}: 「{got}」 (노트: {want})"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn owned_gifts_are_not_recommended_again() {
    let data = data();
    let deck = "거미집의 검 료슈 1인클";
    assert!(answer(&data, deck, "마탄의 사수", 1, &["흑염 파이프"]) != "직접 쏘고 싶다고 말한다.");
}

#[test]
fn must_beats_parts_beats_wants_and_avoid_is_marked() {
    let data = data();
    let g = &data.guides[guide(&data, "거미집의 검 료슈 1인클")];
    let mut progress = Progress::default();
    let ids = ["생강꽃 가지", "붉은 색술", "안식처"].map(|n| gift(&data, n));
    let scores = |progress: &Progress| {
        let a = Advisor {
            data: &data,
            guide: g,
            progress,
        };
        ids.map(|i| a.gift(i).map(|a| (a.rank, a.score)))
    };
    let [must, part, want] = scores(&progress).map(Option::unwrap);
    assert!(
        must.1 > part.1 && part.1 > want.1,
        "{must:?} {part:?} {want:?}"
    );
    // 본국검보를 만들고 나면 붉은 색술은 더 필요 없다.
    progress.has(gift(&data, "본국검보"));
    assert!(scores(&progress)[1].is_none_or(|p| p.1 < part.1));

    let a = Advisor {
        data: &data,
        guide: g,
        progress: &progress,
    };
    for (bad, _) in &g.avoid_gifts {
        assert_eq!(a.gift(*bad).unwrap().rank, Rank::Avoid);
    }
    assert!(!g.avoid_gifts.is_empty());
}

#[test]
fn outside_picks_appear_only_when_nothing_from_the_guide_is_there() {
    let data = data();
    let g = &data.guides[guide(&data, "중지덱")];
    let progress = Progress::default();
    let a = Advisor {
        data: &data,
        guide: g,
        progress: &progress,
    };
    let strangers: Vec<GiftId> = (0..data.gifts.len() as u16)
        .filter(|i| a.gift(*i).is_none())
        .take(3)
        .collect();
    let extras = |ids: &[GiftId]| {
        let picks = a.gifts(ids);
        picks
            .iter()
            .flatten()
            .filter(|p| p.rank == Rank::Extra)
            .count()
    };
    assert_eq!(extras(&strangers), 1);
    let wanted = g.wants[0].gift;
    assert_eq!(extras(&[strangers[0], wanted]), 0);
}

#[test]
fn packs_follow_the_route() {
    let data = data();
    let g = &data.guides[guide(&data, "거미집의 검 료슈 1인클")];
    let mut progress = Progress {
        floor: 5,
        ..Progress::default()
    };
    let packs = ["교본", "경험기억", "낙화"].map(|n| data.pack_id(n).unwrap());
    let look = |progress: &Progress| {
        let a = Advisor {
            data: &data,
            guide: g,
            progress,
        };
        let seen: Vec<(u16, &[GiftId])> = packs.iter().map(|p| (*p, &[][..])).collect();
        a.packs(progress.floor, &seen)
            .iter()
            .map(|a| a.as_ref().map_or(0, |a| a.score))
            .collect::<Vec<_>>()
    };
    let first = look(&progress);
    assert!(first[0] > first[1] && first[1] > first[2], "{first:?}");
    // 교본을 다녀왔으면 6층에서는 다시 권하지 않는다.
    progress.picked(packs[0]);
    progress.at_floor(6);
    let later = look(&progress);
    assert!(later[1] > later[0], "{later:?}");
}

/// 1층은 황금색 항아리나 게걸스러운 망치가 떠야 간다.
#[test]
fn the_first_floor_hunts_for_a_cost_gift() {
    let data = data();
    let g = &data.guides[guide(&data, "르누아르 진동·충전덱")];
    let mut progress = Progress {
        floor: 1,
        ..Progress::default()
    };
    let [jar, sign, other] =
        ["황금색 항아리", "생존의 이정표", "부적 묶음"].map(|n| gift(&data, n));
    let packs = ["레이크 월드", "신앙과 침식"].map(|n| data.pack_id(n).unwrap());
    let with = [(packs[0], &[jar, other][..]), (packs[1], &[sign][..])];
    let without = [(packs[0], &[other][..]), (packs[1], &[sign][..])];
    let a = Advisor {
        data: &data,
        guide: g,
        progress: &progress,
    };
    assert_eq!(a.hunt(1, &with, Some(0)), Some(Hunt::Found(vec![jar])));
    assert_eq!(a.hunt(1, &without, Some(2)), Some(Hunt::Refresh));
    assert_eq!(a.hunt(1, &without, None), Some(Hunt::Refresh));
    assert_eq!(a.hunt(1, &without, Some(0)), Some(Hunt::Reset));
    assert_eq!(a.hunt(2, &without, Some(0)), None);
    let ranks = |seen| {
        let all = a.packs(1, seen);
        all.into_iter()
            .map(|a| a.map(|a| a.rank))
            .collect::<Vec<_>>()
    };
    assert_eq!(ranks(&with), [Some(Rank::Pick), Some(Rank::Extra)]);
    assert_eq!(ranks(&without), [None, Some(Rank::Extra)]);
    // 이미 얻었으면 더 찾지 않는다.
    progress.has(jar);
    let a = Advisor {
        data: &data,
        guide: g,
        progress: &progress,
    };
    assert_eq!(a.hunt(1, &without, Some(0)), None);
}

#[test]
fn guides_are_suggested_by_core_identities_first() {
    let data = data();
    for (i, g) in data.guides.iter().enumerate() {
        let lineup: Vec<u16> = g.members.iter().map(|m| m.identity).collect();
        let fits = suggest(&data, &lineup);
        assert_eq!(fits[0].guide, i, "{}", g.deck);
        assert_eq!(fits.len(), 3);
    }
}

#[test]
fn progress_survives_saving_and_new_runs_start_clean() {
    let data = data();
    let mut p = Progress {
        guide: Some(1),
        plan: Some(0),
        lineup: vec![3, 7],
        ..Progress::default()
    };
    p.at_floor(1);
    p.picked(5);
    p.has(10);
    p.at_floor(2);
    // 9층은 잘못 읽은 것이다.
    p.at_floor(9);
    assert_eq!(p.floor, 2);
    assert_eq!(Progress::from_text(&p.to_text(&data), &data), p);
    p.at_floor(1);
    assert_eq!(p.floor, 2);
    let old = p.jump(1).unwrap();
    assert_eq!((old.floor, old.owned.len()), (2, 1));
    assert_eq!((p.owned.len(), p.guide, p.lineup), (0, None, vec![3, 7]));
}

#[test]
fn fusing_uses_up_the_parts() {
    let data = data();
    let to = data.gifts.iter().position(|g| g.recipe.len() >= 2).unwrap() as u16;
    let mut p = Progress::default();
    for part in &data.gift(to).recipe {
        p.has(*part);
    }
    p.gained(&data, to, true);
    assert_eq!(p.owned, [to]);
}

#[test]
fn newer_or_broken_data_is_refused() {
    let newer = "geodeon\t99\ta\tb\tc\nEND";
    assert_eq!(Data::parse(newer).err(), Some(LoadError::Newer));
    for broken in ["", "geodeon\t1\ta\tb\tc\nG\t기프트", "<html>404</html>"] {
        assert!(matches!(Data::parse(broken), Err(LoadError::Broken(_))));
    }
}
