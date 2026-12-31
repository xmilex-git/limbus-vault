//! 실제 묶음(`pack/data.db`)으로 추천이 공략 노트와 같은 답을 내는지 본다.

use guide::advise::{Advice, Advisor, Hunt, Rank, suggest};
use guide::data::{Choice, Data, GiftId, LoadError, PackId};
use guide::odds::{Case, Safety, Team};
use guide::progress::Progress;
use guide::shop::swaps;

fn data() -> Data {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pack/data.db");
    guide::db::open(&std::fs::read(path).unwrap()).unwrap()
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
    let advice = advisor.choices(e as u16, &shown, &advisor.team(&[None; 12]));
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
        ("거미집의 검 료슈 1인클", "탱고", 1, "모른 척"),
        ("거미집의 검 료슈 1인클", "쐐기 사무소", 1, "형제 사무소"),
        ("거미집의 검 료슈 1인클", "절망의 기사", 1, "사양한다"),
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
        (
            "네오 흑수 호흡·파열덱",
            "참격 vs 관통 vs 타격",
            1,
            "참격을 담기에",
        ),
        ("네오 흑수 호흡·파열덱", "탱고", 1, "모른 척"),
        (
            "네오 흑수 호흡·파열덱",
            "김삿갓의 과거 2",
            1,
            "김삿갓에게 대답을 맡긴다",
        ),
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
    // 붉은 색술은 재료이면서 층별 필수라 필수로 친다.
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
        must.1 == part.1 && part.1 > want.1,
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

/// 1층은 황금색 항아리·게걸스러운 망치·생존의 이정표 중 하나가 떠야 간다.
#[test]
fn the_first_floor_hunts_for_a_cost_gift() {
    let data = data();
    let g = &data.guides[guide(&data, "거미집의 검 료슈 1인클")];
    let mut progress = Progress {
        floor: 1,
        ..Progress::default()
    };
    let [jar, sign, other] =
        ["황금색 항아리", "리베이트 토큰", "부적 묶음"].map(|n| gift(&data, n));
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

/// 2층은 헬스 치킨이 떠야 한다. 다른 팩은 권하지 않는다.
#[test]
fn the_second_floor_hunts_for_a_pack() {
    let data = data();
    let sauce = gift(&data, "탱고 닭양념장");
    let [chicken, fall] = ["헬스 치킨", "낙화"].map(|n| data.pack_id(n).unwrap());
    let good = [gift(&data, "순찰용 손전등")];
    for deck in ["거미집의 검 료슈 1인클"] {
        let mut progress = Progress {
            floor: 2,
            ..Progress::default()
        };
        let g = &data.guides[guide(&data, deck)];
        let see = |progress: &Progress, pack, left| {
            let a = Advisor {
                data: &data,
                guide: g,
                progress,
            };
            let seen: [(PackId, &[GiftId]); 1] = [(pack, &good)];
            let rank = a.packs(2, &seen)[0].as_ref().map(|a| a.rank);
            (rank, a.hunt(2, &seen, left))
        };
        assert_eq!(
            see(&progress, fall, Some(4)),
            (None, Some(Hunt::Refresh))
        );
        assert_eq!(see(&progress, fall, Some(0)), (None, Some(Hunt::Reset)));
        let found = (Some(Rank::Pick), Some(Hunt::Found(Vec::new())));
        assert_eq!(see(&progress, chicken, Some(0)), found);
        // 거기서만 나오는 것이 있으면 이미 들른 것이다.
        progress.has(sauce);
        assert_eq!(see(&progress, fall, Some(0)).1, None);
    }
}

/// 네오 흑수덱은 생강꽃 가지를 관측으로 들고 가서 2층에 낙화를 찾지 않는다.
#[test]
fn an_observed_gift_frees_the_second_floor() {
    let data = data();
    let g = &data.guides[guide(&data, "네오 흑수 호흡·파열덱")];
    let [fall, chicken] = ["낙화", "헬스 치킨"].map(|n| data.pack_id(n).unwrap());
    let progress = Progress {
        floor: 2,
        ..Progress::default()
    };
    let a = Advisor {
        data: &data,
        guide: g,
        progress: &progress,
    };
    assert_eq!(g.plans.len(), 1);
    assert_eq!(a.hunt(2, &[(fall, &[])], Some(3)), Some(Hunt::Refresh));
    let found = Some(Hunt::Found(Vec::new()));
    assert_eq!(a.hunt(2, &[(chicken, &[])], Some(3)), found);
}

/// 3·4층에만 나오는 두 팩은 두 층 안에 다 간다. 하나도 안 뜨면 다른 팩을 권하지 않고 새로고침한다.
#[test]
fn packs_with_a_deadline_come_before_anything_else() {
    let data = data();
    let g = &data.guides[guide(&data, "르누아르 진동·충전덱")];
    let id = |n: &str| data.pack_id(n).unwrap();
    let [open, bullet, other] = ["오픈런", "탄환이 찍은 마침표", "흘리는 것들"].map(id);
    let lure = [gift(&data, "순찰용 손전등"), gift(&data, "진실의 종")];
    let look = |progress: &Progress, floor: u8, packs: &[PackId], left| {
        let a = Advisor {
            data: &data,
            guide: g,
            progress,
        };
        let seen: Vec<(PackId, &[GiftId])> = packs.iter().map(|p| (*p, &lure[..])).collect();
        let score = |a: Option<Advice>| a.map_or(0, |a| a.score);
        let scores: Vec<i32> = a.packs(floor, &seen).into_iter().map(score).collect();
        (scores, a.hunt(floor, &seen, left))
    };
    let mut progress = Progress {
        floor: 3,
        ..Progress::default()
    };
    let (scores, hunt) = look(&progress, 3, &[other], Some(3));
    assert_eq!((scores, hunt), (vec![0], Some(Hunt::Refresh)));
    assert_eq!(look(&progress, 3, &[other], Some(0)).1, Some(Hunt::Reset));
    let (scores, hunt) = look(&progress, 3, &[other, bullet, open], Some(3));
    assert_eq!(hunt, Some(Hunt::Found(Vec::new())));
    assert!(scores[0] == 0 && scores[1] > 0 && scores[2] > scores[1]);
    // 3층에서 하나를 갔으면 4층은 나머지 하나다.
    progress.picked(bullet);
    progress.at_floor(4);
    let (scores, hunt) = look(&progress, 4, &[bullet, open, other], None);
    assert_eq!(hunt, Some(Hunt::Found(Vec::new())));
    assert!(scores[0] == 0 && scores[1] > 0 && scores[2] == 0);
}

/// 10층까지 공략에 적힌 팩은 다 들른다. 남은 것이 하나도 안 뜨면 새로고침이다.
#[test]
fn every_pack_of_the_route_is_hunted() {
    let data = data();
    let id = |n: &str| data.pack_id(n).unwrap();
    let mut progress = Progress::default();
    for (floor, pack) in [
        (2, "헬스 치킨"),
        (3, "오픈런"),
        (4, "탄환이 찍은 마침표"),
        (6, "시간살인시간 BokGak"),
        (7, "워프특급 살인사건 BokGak"),
        (8, "심야청소 BokGak"),
    ] {
        progress.jump(floor);
        progress.picked(id(pack));
    }
    // 5층에 들어가는 것은 못 봤지만 거기서만 나오는 기프트가 있다.
    progress.has(gift(&data, "볼품없는 긍지"));
    progress.at_floor(9);
    let deck = &data.guides[guide(&data, "르누아르 진동·충전덱")];
    let see = |progress: &Progress, floor, packs: &[&str], left| {
        let a = Advisor {
            data: &data,
            guide: deck,
            progress,
        };
        let seen: Vec<(PackId, &[GiftId])> = packs.iter().map(|p| (id(p), &[][..])).collect();
        let picks = a.packs(floor, &seen).iter().map(Option::is_some).collect();
        (picks, a.hunt(floor, &seen, left))
    };
    let shown = ["3호선", "5호선", "검과 작품"];
    let none: Vec<bool> = vec![false; 3];
    assert_eq!(
        see(&progress, 9, &shown, Some(5)),
        (none.clone(), Some(Hunt::Refresh))
    );
    assert_eq!(
        see(&progress, 9, &shown, Some(0)),
        (none, Some(Hunt::Reset))
    );
    let (picks, hunt) = see(&progress, 9, &["3호선", "번잡한 색채"], Some(5));
    assert_eq!(picks, [false, true]);
    assert_eq!(hunt, Some(Hunt::Found(Vec::new())));
    // 9층에서 하나를 갔으면 10층은 나머지다.
    progress.picked(id("번잡한 색채"));
    progress.at_floor(10);
    let both = ["번잡한 색채", "보존의 신념"];
    assert_eq!(see(&progress, 10, &both, Some(5)).0, [false, true]);
}

/// 11~14층도 공략 팩부터 간다. 12층까지만 갈 만한 것이 남았으면 그것이 먼저다.
#[test]
fn the_climb_hunts_for_its_packs() {
    let data = data();
    let id = |n: &str| data.pack_id(n).unwrap();
    let deck = &data.guides[guide(&data, "르누아르 진동·충전덱")];
    let see = |progress: &Progress, floor, packs: &[&str]| {
        let a = Advisor {
            data: &data,
            guide: deck,
            progress,
        };
        let seen: Vec<(PackId, &[GiftId])> = packs.iter().map(|p| (id(p), &[][..])).collect();
        (a.packs(floor, &seen), a.hunt(floor, &seen, Some(3)))
    };
    let score = |a: &Option<Advice>| a.as_ref().map_or(0, |a| a.score);
    let mut progress = Progress {
        floor: 11,
        ..Progress::default()
    };
    let (all, hunt) = see(
        &progress,
        11,
        &[
            "거미집 ： 엄지",
            "즉결처형의 시간",
            "축복의 카니발",
            "영겁의 굴레",
        ],
    );
    assert_eq!(hunt, Some(Hunt::Found(Vec::new())));
    assert!(score(&all[1]) > score(&all[0]) && all[0].is_some());
    assert!(all[1].as_ref().unwrap().why.contains("12층까지만"));
    assert!(all[2].is_none());
    assert_eq!(all[3].as_ref().unwrap().rank, Rank::Avoid);
    assert_eq!(
        see(&progress, 11, &["축복의 카니발"]).1,
        Some(Hunt::Refresh)
    );
    progress.picked(id("거미집 ： 엄지"));
    progress.at_floor(12);
    assert_eq!(
        see(&progress, 12, &["거미집 ： 검지"]).1,
        Some(Hunt::Refresh)
    );
    progress.picked(id("즉결처형의 시간"));
    progress.at_floor(13);
    let (all, hunt) = see(&progress, 13, &["한 봄 밤의 꿈 2", "거미집 ： 검지"]);
    assert_eq!(hunt, Some(Hunt::Found(Vec::new())));
    assert!(score(&all[1]) > score(&all[0]) && all[0].is_some());
}

/// 15층은 어느 공략이든 영겁의 굴레가 먼저고, 공략에 없는 팩은 전부 피한다.
#[test]
fn the_last_floor_takes_only_easy_packs() {
    let data = data();
    let progress = Progress {
        floor: 15,
        ..Progress::default()
    };
    let id = |n: &str| data.pack_id(n).unwrap();
    let packs = ["즉결처형의 시간", "페어리테일", "영겁의 굴레", "3호선"].map(id);
    for guide in data.guides.iter().filter(|g| g.level == "15층") {
        let a = Advisor {
            data: &data,
            guide,
            progress: &progress,
        };
        let seen = packs.map(|p| (p, &[][..]));
        let all: Vec<Advice> = a.packs(15, &seen).into_iter().flatten().collect();
        let ranks: Vec<Rank> = all.iter().map(|a| a.rank).collect();
        let expected = [Rank::Avoid, Rank::Pick, Rank::Pick, Rank::Avoid];
        assert_eq!(ranks, expected, "{}", guide.deck);
        assert!(all[2].score > all[1].score, "{}", guide.deck);
        assert_eq!(a.hunt(15, &seen[..1], Some(1)), Some(Hunt::Refresh));
        assert_eq!(a.hunt(15, &seen[..1], Some(0)), Some(Hunt::Reset));
        // 15층에 갈 것을 그 전에 써 버리지 않는다.
        for floor in 11..=14 {
            let early = a.packs(floor, &seen[2..3]);
            assert_eq!(early[0].as_ref().unwrap().rank, Rank::Avoid);
        }
    }
}

/// 어느 공략이든 1층의 코스트 기프트를 빼면 10층까지 층마다 꼭 갈 팩이 있다.
#[test]
fn every_floor_to_the_tenth_has_a_pack() {
    let data = data();
    let progress = Progress::default();
    for guide in &data.guides {
        for floor in 2..=10 {
            let a = Advisor {
                data: &data,
                guide,
                progress: &progress,
            };
            let quarry = a.quarry(floor).unwrap_or_default();
            assert!(!quarry.packs.is_empty(), "{} {floor}층", guide.deck);
            for p in quarry.packs {
                assert!(data.pack(p).comes(floor), "{} {floor}층", data.pack(p).name);
            }
        }
    }
}

/// 이 층이 마지막 기회인 것이 있으면 그 팩부터 찾는다.
#[test]
fn a_must_pack_is_hunted_on_its_last_floor() {
    let data = data();
    let progress = Progress::default();
    let names = |deck: &str, floor: u8| -> Vec<&str> {
        let a = Advisor {
            data: &data,
            guide: &data.guides[guide(&data, deck)],
            progress: &progress,
        };
        let packs = a.quarry(floor).map_or(Vec::new(), |q| q.packs);
        packs.iter().map(|p| data.pack(*p).name.as_str()).collect()
    };
    assert_eq!(names("르누아르 진동·충전덱", 9).len(), 6);
    assert_eq!(names("르누아르 진동·충전덱", 10).len(), 6);
    assert_eq!(names("르루주 출혈·충전덱", 2), ["헬스 치킨"]);
    assert_eq!(names("중지덱", 3), ["탄환이 찍은 마침표"]);
    assert_eq!(names("중지덱", 5).len(), 7);
}

/// 중지덱은 한 길이다. 첫 팩만 따라가면 공략 노트의 차례가 그대로 나온다.
#[test]
fn the_middle_deck_follows_one_route() {
    let data = data();
    let g = &data.guides[guide(&data, "중지덱")];
    let mut progress = Progress::default();
    let mut route = Vec::new();
    for floor in 1..=15 {
        progress.at_floor(floor);
        let a = Advisor {
            data: &data,
            guide: g,
            progress: &progress,
        };
        let first = a.quarry(floor).unwrap().packs[0];
        progress.picked(first);
        route.push(data.pack(first).name.as_str());
    }
    let note = [
        "공장 자동화",
        "헬스 치킨",
        "탄환이 찍은 마침표",
        "LCB 정기검진 BokGak",
        "심야청소 BokGak",
        "2호선",
        "20번구의 기적 BokGak",
        "타래 엮기",
        "1호선",
        "3호선",
        "거미집 ： 중지",
        "즉결처형의 시간",
        "거미집 ： 엄지",
        "2호선 - 종착역",
        "영겁의 굴레",
    ];
    assert_eq!(route, note);
}

/// 중지덱의 4~10층 팩은 뜬 것부터 간다. 어디로 갔는지는 짐작하지 않는다.
#[test]
fn the_middle_deck_takes_whatever_comes_from_the_fourth_floor() {
    let data = data();
    let id = |n: &str| data.pack_id(n).unwrap();
    let see = |deck: &str, progress: &Progress| {
        let a = Advisor {
            data: &data,
            guide: &data.guides[guide(&data, deck)],
            progress,
        };
        let packs = a.quarry(progress.floor).map_or(Vec::new(), |q| q.packs);
        (packs, a.here())
    };
    let mut progress = Progress::default();
    let start = ["공장 자동화", "헬스 치킨", "탄환이 찍은 마침표"];
    for (floor, pack) in (1..).zip(start) {
        progress.at_floor(floor);
        progress.picked(id(pack));
    }
    progress.at_floor(4);
    let fourth = [
        "LCB 정기검진 BokGak",
        "심야청소 BokGak",
        "2호선",
        "20번구의 기적 BokGak",
    ];
    assert_eq!(see("중지덱", &progress), (fourth.map(id).to_vec(), None));
    progress.picked(id("20번구의 기적 BokGak"));
    assert_eq!(see("중지덱", &progress).1, Some(id("20번구의 기적 BokGak")));
    progress.at_floor(5);
    let fifth = see("중지덱", &progress).0;
    assert_eq!(fifth.len(), 6);
    assert!(fifth.contains(&id("LCB 정기검진 BokGak")));

    // 공략 팩이 하나뿐인 층이라도 고르는 화면에 없었으면 거기로 간 것이 아니다.
    let (deck, only) = ("정통 화진덱", id("교본"));
    let mut lost = Progress {
        floor: 5,
        ..Progress::default()
    };
    assert_eq!(see(deck, &lost).1, Some(only));
    lost.offered = vec![id("2호선"), id("LCB 정기검진 BokGak")];
    assert_eq!(see(deck, &lost).1, None);
    lost.offered.push(only);
    assert_eq!(see(deck, &lost).1, Some(only));
}

/// 화진덱의 3·4층은 탄환이 찍은 마침표와 20번구의 기적 중 뜬 것부터. 원판과 BokGak은 하나만 간다.
#[test]
fn the_burn_deck_takes_the_third_and_fourth_floor_in_any_order() {
    let data = data();
    let id = |n: &str| data.pack_id(n).unwrap();
    let guide = &data.guides[guide(&data, "정통 화진덱")];
    let left = |progress: &Progress| -> Vec<&str> {
        let a = Advisor {
            data: &data,
            guide,
            progress,
        };
        let packs = a.quarry(progress.floor).map_or(Vec::new(), |q| q.packs);
        packs.iter().map(|p| data.pack(*p).name.as_str()).collect()
    };
    let (bullet, first, again) = (
        "탄환이 찍은 마침표",
        "20번구의 기적",
        "20번구의 기적 BokGak",
    );
    let mut third = Progress::default();
    for (floor, pack) in (1..).zip(["신앙과 침식", "낙화"]) {
        third.at_floor(floor);
        third.picked(id(pack));
    }
    third.at_floor(3);
    assert_eq!(left(&third), [bullet, first]);

    let mut fourth = third.clone();
    fourth.picked(id(bullet));
    fourth.at_floor(4);
    assert_eq!(left(&fourth), [first, again]);

    // 인형 셋을 다 얻었거나 이미 합쳤으면 BokGak은 안 간다. 덜 얻었어도 이 층이 마지막인 쪽이 먼저다.
    let mut fourth = third;
    fourth.picked(id(first));
    fourth.at_floor(4);
    assert_eq!(left(&fourth)[0], bullet);
    let mut made = fourth.clone();
    for doll in ["슬픈 봉제인형", "거대한 선물 보따리", "털방울 모자"] {
        fourth.has(data.gift_id(doll).unwrap());
    }
    assert_eq!(left(&fourth), [bullet]);
    made.has(data.gift_id("기쁜 봉제인형").unwrap());
    assert_eq!(left(&made), [bullet]);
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
    p.jump(1);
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
        let db = guide::db::open(broken.as_bytes());
        assert!(matches!(db, Err(LoadError::Broken(_))));
    }
}

fn event<'a>(data: &'a Data, name: &str, text: &str) -> &'a Choice {
    let e = data.events.iter().find(|e| e.name == name).unwrap();
    e.choices.iter().find(|c| c.text.starts_with(text)).unwrap()
}

fn team(data: &Data, names: &[&str], sanity: Option<i8>) -> Team {
    let id = |n: &&str| {
        let at = data.identities.iter().position(|i| i.name() == *n);
        (at.unwrap_or_else(|| panic!("{n}")) as u16, sanity)
    };
    Team {
        members: names.iter().map(id).collect(),
    }
}

#[test]
fn checks_are_weighed_with_my_own_team() {
    let data = data();
    // 분노/탐식 12. 유리한 속성이 아니면 24가 필요하다.
    let choice = event(&data, "지네사도", "몸에 있는");
    let weak = team(&data, &["LCB 수감자 이상"], Some(45));
    let strong = team(
        &data,
        &["LCB 수감자 이상", "거미집 중지 제자 이스마엘"],
        Some(0),
    );
    let [weak, strong] = [weak, strong].map(|t| Case::read(&data, &t, choice).odds.unwrap());
    assert_eq!(weak.high, 0);
    let name = data.identities[usize::from(strong.who)].name();
    assert_eq!(
        (name.as_str(), strong.low, strong.high),
        ("거미집 중지 제자 이스마엘", 50, 50)
    );
    // 정신력을 모르면 낮을 때부터 높을 때까지.
    let unknown = team(&data, &["거미집 중지 제자 이스마엘"], None);
    let odds = Case::read(&data, &unknown, choice).odds.unwrap();
    assert!(odds.low == 50 && odds.high > 90, "{odds}");
}

#[test]
fn identity_bonuses_change_the_odds() {
    let data = data();
    // 검계는 10을 더 받는다.
    let choice = event(&data, "검계 조직원과 노모", "검을 차고 있는 자를 위협");
    let odds = |n: &str| Case::read(&data, &team(&data, &[n], Some(0)), choice).odds;
    let plain = odds("LCB 수감자 이상").unwrap();
    let blade = odds("검계 살수 싱클레어").unwrap();
    assert!(blade.low > plain.low, "{blade} {plain}");
}

#[test]
fn harm_counts_only_the_ones_it_hits() {
    let data = data();
    // 질투가 없는 인격만 다친다.
    let choice = event(&data, "꿈꾸는 전기양", "바닥에");
    let safety = |n: &str| Case::read(&data, &team(&data, &[n], None), choice).safety;
    assert_eq!(safety("LCB 수감자 이상"), Safety::Safe);
    assert_eq!(safety("LCB 수감자 뫼르소"), Safety::Loss);
}

/// 어떤 편성이어도 모든 선택지에 적을 말이 있고, 긴 원문이 그대로 남지 않는다.
#[test]
fn every_choice_says_what_happens() {
    let data = data();
    let all = Team {
        members: (0..data.identities.len() as u16)
            .map(|i| (i, None))
            .collect(),
    };
    for e in &data.events {
        for c in &e.choices {
            let case = Case::read(&data, &all, c);
            let text = format!("{} {}", case.win, case.lose.unwrap_or_default());
            for long in ["만큼", "보유하지", "일어나지 않았다", "결과 모름"] {
                assert!(!text.contains(long), "{} / {}: {text}", e.name, c.text);
            }
        }
    }
}

fn shopper(data: &Data, deck: &str, pack: &str, owned: &[&str]) -> (usize, Progress) {
    let mut progress = Progress {
        floor: 6,
        owned: owned.iter().map(|g| gift(data, g)).collect(),
        ..Progress::default()
    };
    progress.visited.extend(data.pack_id(pack).map(|p| (6, p)));
    (guide(data, deck), progress)
}

/// 이 층 한정이 없으면 덱 키워드 기프트를 전부 권하고, 4단계 재료를 앞에 둔다.
#[test]
fn a_shop_recommends_everything_the_deck_can_use() {
    let data = data();
    let (g, mut progress) = shopper(&data, "르누아르 진동·충전덱", "", &["무정전 전원장치"]);
    let shelf = [
        "미니어처 전봇대",
        "모조발전기",
        "흔들리는 술통",
        "블러디 가젯",
        "뒤엉킨 뼛조각",
    ];
    let ids: Vec<GiftId> = shelf.iter().map(|n| gift(&data, n)).collect();
    let see = |progress: &Progress| -> Vec<Option<(Rank, String)>> {
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress,
        };
        let all = a.shop(&ids).into_iter();
        all.map(|a| a.map(|a| (a.rank, a.why))).collect()
    };
    let got = see(&progress);
    let why = |i: usize| got[i].as_ref().map_or("", |a| a.1.as_str());
    assert!(got[..3].iter().all(|a| a.as_ref().unwrap().0 == Rank::Pick));
    assert!(why(0).starts_with("제 5종 영구기관 재료"), "{}", why(0));
    assert_eq!(why(1), "충전 키워드");
    assert!(why(2).starts_with("무진팔방종 재료"), "{}", why(2));
    assert_eq!(got[3..], [None, None]);

    // 이 층에서만 나오는 것이 남아 있으면 그것부터.
    progress.visited = vec![(6, data.pack_id("워프특급 살인사건 BokGak").unwrap())];
    let got = see(&progress);
    assert_eq!(got[1].as_ref().unwrap().0, Rank::Extra);
    let a = Advisor {
        data: &data,
        guide: &data.guides[g],
        progress: &progress,
    };
    let left = a.local_left();
    assert!(!left.is_empty());
    progress.owned.extend(left);
    assert_eq!(see(&progress)[1].as_ref().unwrap().0, Rank::Pick);
}

/// 들어가는 것을 못 본 팩에서 먹을 것을 다 먹어도, 남은 공략 팩에 있다고 착각하지 않는다.
#[test]
fn a_finished_pack_is_still_the_pack_we_are_in() {
    let data = data();
    let deck = "르누아르 진동·충전덱";
    let all = ["르누아르 메종 슬랙스", "르누아르 메리 제인"];
    let (g, mut progress) = shopper(&data, deck, "", &all);
    let pack = |name: &str| data.pack_id(name).unwrap();
    let (faith, last) = (pack("보존의 신념"), pack("번잡한 색채"));
    let mine = data.guides[g]
        .stops
        .iter()
        .filter(|s| s.floors.contains(&6));
    let rest = mine
        .filter_map(|s| s.pack)
        .filter(|p| ![faith, last].contains(p));
    progress.visited = rest.map(|p| (8, p)).collect();
    progress.floor = 9;
    let see = |progress: &Progress| {
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress,
        };
        let local = a.rerolls(&[]).iter().any(|r| !r.local.is_empty());
        (a.here(), a.must_draw(), local)
    };
    assert_eq!(see(&progress), (Some(faith), vec![], false));
    // 두 층 내리 못 봤으면 다 먹은 팩은 앞 층이고, 지금은 남은 팩이다.
    let mut lost = progress.clone();
    lost.floor = 10;
    assert_eq!(see(&lost).0, Some(last));
    // 그 층을 적어 두었으면 다음 층에서는 남은 팩에 있다고 본다.
    progress.visited.push((9, faith));
    progress.floor = 10;
    let (here, left, local) = see(&progress);
    assert_eq!((here, local), (Some(last), true));
    assert!(!left.is_empty());
}

/// 이 층 한정이 남았으면 그 키워드, 다 얻었으면 못 만든 4단계가 많은 키워드로 새로고침한다.
#[test]
fn a_keyword_refresh_looks_for_this_floor_first() {
    let data = data();
    let pack = "워프특급 살인사건 BokGak";
    let (g, mut progress) = shopper(&data, "르누아르 진동·충전덱", pack, &[]);
    let see = |progress: &Progress, shelf: &[GiftId]| {
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress,
        };
        a.rerolls(shelf)
    };
    let first = see(&progress, &[]).remove(0);
    assert!(!first.local.is_empty());
    assert_eq!(first.seek(), first.local);
    // 이미 진열된 것을 찾으러 새로고침하지는 않는다.
    let next = see(&progress, &first.local);
    assert!(
        next.iter()
            .all(|r| r.local.iter().all(|g| !first.local.contains(g)))
    );

    for r in see(&progress, &[]) {
        progress.owned.extend(r.local);
    }
    let all = see(&progress, &[]);
    assert!(all.iter().all(|r| r.local.is_empty()));
    assert!(
        all[0].fuse.len() >= 2 && !all[0].parts.is_empty(),
        "{all:?}"
    );
    assert!(all.windows(2).all(|r| r[0].fuse.len() >= r[1].fuse.len()));
    assert!(data.guides[g].keywords.contains(&all[0].keyword), "{all:?}");
}

#[test]
fn missing_grade_four_gifts_skip_other_floors() {
    let mut data = data();
    // 만들지 말라고 적힌 것은 전부 합성하라고 해도 안 나온다. 여기서는 그것이 없을 때를 본다.
    let shy = data
        .guides
        .iter_mut()
        .find(|g| g.deck.starts_with("거미집"));
    shy.unwrap().avoid_crafts.clear();
    let names = |deck: &str, pack: &str, owned: &[&str], all: Option<bool>| -> Vec<String> {
        let (g, mut progress) = shopper(&data, deck, pack, owned);
        progress.fuse_all = all;
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress: &progress,
        };
        a.goals().into_iter().map(|g| g.name).collect()
    };
    let deck = "르누아르 진동·충전덱";
    let got = names(deck, "", &[], None);
    for want in [
        "무진팔방종",
        "연성진동",
        "제 1종 영구기관",
        "제 5종 영구기관",
        "충전식 장갑",
    ] {
        assert!(got.iter().any(|n| n == want), "{want}: {got:?}");
    }
    // 다른 층에서만 나오는 재료가 든 것은 그 층에서만.
    let warp = "C형 정리 요원 장비 세트";
    assert!(!got.iter().any(|n| n == warp), "{got:?}");
    let there = names(deck, "워프특급 살인사건 BokGak", &[], None);
    assert!(there.iter().any(|n| n == warp), "{there:?}");
    assert!(!names(deck, "", &["무진팔방종"], None).contains(&"무진팔방종".to_owned()));

    // 특정 것만 합성하는 덱은 공략에 적힌 것만. 사용자가 바꾸면 전부.
    let few = names("거미집의 검 료슈 1인클", "", &[], None);
    let many = names("거미집의 검 료슈 1인클", "", &[], Some(true));
    assert!(few.len() < many.len(), "{few:?} / {many:?}");
}

#[test]
fn a_ready_middle_ingredient_is_worth_fusing() {
    let data = data();
    let owned = ["무정전 전원장치", "미니어처 전봇대"];
    let (g, progress) = shopper(&data, "르누아르 진동·충전덱", "", &owned);
    let a = Advisor {
        data: &data,
        guide: &data.guides[g],
        progress: &progress,
    };
    assert!(a.ready().contains(&gift(&data, "인슐레이터")));
    assert!(a.treasure(gift(&data, "미니어처 전봇대")).is_some());
}

/// 합성창에는 이 층 한정 조합이 먼저 나오고, 없는 재료는 얻는 길을 적는다.
#[test]
fn recipes_put_this_floor_first() {
    let data = data();
    let owned = [
        "진실의 종",
        "감합된 톱니바퀴",
        "닉시 다이버전스",
        "은빛 시계 케이스",
        "빛바랜 시계 케이스",
        "이력서",
        "피뢰침",
        "무정전 전원장치",
        "미니어처 전봇대",
        "녹슨 시계침",
    ];
    let pack = "시간살인시간 BokGak";
    let (g, progress) = shopper(&data, "르누아르 진동·충전덱", pack, &owned);
    let a = Advisor {
        data: &data,
        guide: &data.guides[g],
        progress: &progress,
    };
    let all = a.recipes();
    let name = |id: GiftId| data.gift(id).name.as_str();
    let at = |n: &str| all.iter().position(|r| name(r.gift) == n).unwrap();
    let (e, y) = (at("회중시계： 타입 E"), at("회중시계： 타입 Y"));
    assert_eq!((e, y), (0, 1), "{all:?}");
    assert_eq!((all[e].number, all[y].number), (Some(1), None));
    assert!(all[y].how.contains("상점 진동 새로고침"), "{}", all[y].how);
    assert!(all.iter().skip(2).all(|r| !r.local), "{all:?}");
    // 중간 재료부터 만든다. 게임에 넣는 재료 그대로 보여 준다.
    let (middle, last) = (&all[at("인슐레이터")], &all[at("제 5종 영구기관")]);
    assert!(middle.ready() && middle.whole == Some(last.gift));
    assert_eq!((last.parts.len(), last.missing()), (3, 1));
    assert_eq!(last.how, "인슐레이터 먼저 합성");
    assert!(all[at("연성진동")].ready());
    let banned: Vec<&str> = a.banned().into_iter().map(name).collect();
    assert_eq!(banned, ["회중시계： 타입 L", "회중시계： 타입 P"]);
}

/// 하나뿐인 재료를 두 조합에 같이 쓰라고 하지 않는다.
#[test]
fn a_part_goes_into_one_recipe_only() {
    let data = data();
    for guide in &data.guides {
        let progress = Progress {
            floor: 6,
            owned: (0..data.gifts.len() as GiftId)
                .filter(|g| data.gift(*g).recipe.is_empty())
                .collect(),
            fuse_all: Some(true),
            ..Progress::default()
        };
        let a = Advisor {
            data: &data,
            guide,
            progress: &progress,
        };
        let all = a.recipes();
        let ready: Vec<_> = all.iter().filter(|r| r.ready()).collect();
        assert!(!ready.is_empty(), "{}", guide.deck);
        let mut parts: Vec<GiftId> = ready
            .iter()
            .flat_map(|r| r.parts.iter().map(|p| p.0))
            .collect();
        let count = parts.len();
        parts.sort_unstable();
        parts.dedup();
        assert_eq!(parts.len(), count, "{}", guide.deck);
        let numbers: Vec<usize> = ready.iter().filter_map(|r| r.number).collect();
        assert_eq!(numbers, (1..=ready.len()).collect::<Vec<_>>());
    }
}

#[test]
fn skills_move_towards_the_guide() {
    assert_eq!(swaps([3, 2, 1], [0, 1, 5]), [0, 1, 3]);
    assert_eq!(swaps([3, 2, 1], [1, 1, 4]), [0, 1, 2]);
    assert_eq!(swaps([3, 2, 1], [0, 4, 2]), [2, 0, 1]);
    assert_eq!(swaps([0, 1, 5], [0, 1, 5]), [0, 0, 0]);
    let data = data();
    let (g, mut progress) = shopper(&data, "중지덱", "", &[]);
    let (alone, _) = shopper(&data, "거미집의 검 료슈 1인클", "", &[]);
    let goal_in = |g: usize, progress: &Progress, sinner| {
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress,
        };
        a.skill_goal(sinner)
    };
    let goal = |progress: &Progress, sinner| goal_in(g, progress, sinner);
    assert_eq!(goal(&progress, 6), Some([0, 1, 5]));
    assert_eq!(goal(&progress, 4), Some([0, 5, 1]));
    assert_eq!(goal_in(alone, &progress, 6), None, "공략에 구성이 없다");
    // 같은 수감자의 다른 인격을 쓰고 있으면 말하지 않는다.
    let other = data.identities.iter().position(|i| i.sinner == 6).unwrap();
    progress.lineup = vec![other as u16];
    assert_eq!(goal(&progress, 6), None);
}

/// 공략이 층마다 먹으라고 한 것은 전부 필수다. 11층부터는 클리어하면 주니 상점에서 안 뽑는다.
#[test]
fn every_gift_on_a_floor_is_a_must() {
    let data = data();
    for guide in &data.guides {
        let progress = Progress::default();
        let a = Advisor {
            data: &data,
            guide,
            progress: &progress,
        };
        let plan = |s: &&guide::data::Stop| s.plan.is_none_or(|p| p == 0);
        let named = guide.stops.iter().filter(|s| s.pack.is_some() && !s.spare);
        for id in named.filter(plan).flat_map(|s| &s.gifts) {
            assert!(a.is_must(*id), "{} {}", guide.deck, data.gift(*id).name);
        }
    }
    let (g, mut progress) = shopper(&data, "르누아르 진동·충전덱", "거미집 ： 엄지", &[]);
    let see = |progress: &Progress| {
        let a = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress,
        };
        let local = a.rerolls(&[]).iter().any(|r| !r.local.is_empty());
        (a.local_left().len(), local, a.local_goals())
    };
    progress.floor = 12;
    progress.visited = vec![(12, data.pack_id("거미집 ： 엄지").unwrap())];
    let (left, local, goals) = see(&progress);
    assert_eq!((left, local, goals.len()), (0, false, 1));
    assert!(goals[0].1.starts_with("클리어하면 받음"), "{}", goals[0].1);
}
