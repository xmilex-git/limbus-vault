//! 모든 이벤트 선택지가 어떻게 보일지 적어 본다: `cases <덱 이름>`.
use guide::advise::Advisor;
use guide::odds::Case;
use guide::progress::Progress;

fn main() {
    let pack = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pack/data.db");
    let data = guide::db::open(&std::fs::read(pack).unwrap()).unwrap();
    let deck = std::env::args().nth(1).unwrap_or_default();
    let guide = data.guides.iter().find(|g| g.deck.contains(&deck)).unwrap();
    let progress = Progress::default();
    let advisor = Advisor {
        data: &data,
        guide,
        progress: &progress,
    };
    let team = advisor.team(&[None; 12]);
    for (e, event) in data.events.iter().enumerate() {
        println!("@{}", event.name);
        for (i, c) in event.choices.iter().enumerate() {
            let same: Vec<u16> = (0..event.choices.len() as u16)
                .filter(|n| event.choices[usize::from(*n)].step == c.step)
                .collect();
            let advice = advisor.choices(e as u16, &same, &team);
            let at = same.iter().position(|n| usize::from(*n) == i).unwrap();
            let case = Case::read(&data, &team, c);
            let check = match (&c.check, case.odds) {
                (Some(k), Some(o)) => {
                    format!(
                        " | {k} {} {o} | 지면 {}",
                        data.identities[usize::from(o.who)].name(),
                        case.lose.unwrap()
                    )
                }
                _ => String::new(),
            };
            let mark = advice[at].as_ref().map_or(String::new(), |a| {
                format!(" <{:?} {}: {}>", a.rank, a.score, a.why)
            });
            println!(
                "  {} {} → [{}] {}{check}{mark}",
                c.step,
                c.text,
                case.safety.name(),
                case.win
            );
        }
    }
}
