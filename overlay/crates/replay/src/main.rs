//! 모은 화면을 다시 읽어 정답률을 잰다.
//!
//! `replay <폴더> [번호,번호…]` — 폴더의 `truth.tsv`(번호 ⇥ 화면 종류 ⇥ 이름;이름…)와 비교한다.
//! `replay <폴더> --learn` — 제목 무늬(`data/titles.bin`)를 정답에 맞춰 새로 만든다. 제목 글씨
//! 자리만 64×12 흑백으로 줄인 평균이라 다른 내용은 남지 않는다.
//! 이름 칸이 없으면 종류만 본다. 그림과 정답은 이 PC에만 두고 저장소에 올리지 않는다.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use guide::data::Data;
use platform::{image, ocr::Reader};
use vision::bars::Border;
use vision::frame::Area;
use vision::icon::Icons;
use vision::layout::Layout;
use vision::screen::{Item, KEYWORDS, Seer, What};
use vision::title;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

#[derive(Default)]
struct Score {
    screens: u32,
    kinds: u32,
    names: u32,
    right: u32,
    /// 확실하다고 했는데 틀린 것. 이게 가장 나쁘다.
    wrong: u32,
    /// 화면에는 있는데 못 읽었거나 "?"로 둔 것.
    unsure: u32,
    millis: u128,
}

fn main() {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().expect("화면을 모은 폴더"));
    let only: Vec<String> = args
        .next()
        .map(|a| a.split(',').map(str::to_owned).collect())
        .unwrap_or_default();

    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack");
    let data = guide::db::open(&std::fs::read(pack.join("data.db")).unwrap()).unwrap();
    let icons = Icons::parse(std::fs::read(pack.join("icons.bin")).unwrap()).unwrap();
    let seer = Seer::new(&data, icons.into());
    let mut reader = Reader::new().unwrap().expect("한국어 OCR 없음");

    let truth: Truth = std::fs::read_to_string(folder.join("truth.tsv"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut cells = l.split('\t');
            let id = cells.next()?.to_owned();
            let kind = cells.next()?.to_owned();
            let names = cells
                .next()
                .map(|n| n.split(';').map(str::to_owned).collect());
            Some((id, (kind, names)))
        })
        .collect();

    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    files.sort();
    if only == ["--learn"] {
        return learn(&files, &truth);
    }
    let mut scores: BTreeMap<String, Score> = BTreeMap::new();
    for file in files {
        let id = file.file_stem().unwrap().to_string_lossy()[..4].to_owned();
        if !only.is_empty() && !only.contains(&id) {
            continue;
        }
        let mut frame = image::read(&file).unwrap();
        // `SCALE=0.6`처럼 주면 작은 창에서 찍은 것처럼 줄여서 읽는다.
        if let Some(k) = std::env::var("SCALE").ok().and_then(|k| k.parse().ok()) {
            let all = Area::new(0, 0, frame.width as i32, frame.height as i32);
            frame = frame.crop(all, k);
        }
        // 앱처럼 게임이 두른 검은 띠를 빼고 본다.
        let all = Area::new(0, 0, frame.width as i32, frame.height as i32);
        let mut border = Border::default();
        border.add(&frame);
        frame.keep(border.inside(all));
        let started = Instant::now();
        let screen = seer.see(&frame, &mut reader);
        let millis = started.elapsed().as_millis();
        let names: Vec<(String, bool)> = screen
            .items
            .iter()
            .map(|i| (name(&data, i), i.sure))
            .collect();
        if !only.is_empty() || std::env::var_os("REPLAY_ALL").is_some() {
            let picked: Vec<&str> = screen
                .picked
                .iter()
                .map(|g| data.gift(*g).name.as_str())
                .collect();
            println!(
                "{id} {} {:?} {millis}ms 고름 {picked:?} 새로고침 {:?} 입장 전 {}",
                screen.kind.label(),
                screen.floor,
                screen.refresh.map(|r| r.0),
                screen.entry
            );
            let name = |g: &guide::data::GiftId| data.gift(*g).name.as_str();
            if let Some(tab) = screen.tab {
                println!("   탭 {tab:?}");
            }
            if !screen.marked.is_empty() {
                let of = |have| {
                    let mine = screen.marked.iter().filter(move |m| m.1 == have);
                    mine.map(|m| name(&m.0)).collect::<Vec<_>>()
                };
                println!("   보유 중 {:?} 없음 {:?}", of(true), of(false));
            }
            for trial in &screen.trials {
                let line = trial.map_or("못 읽음".into(), |t| format!("{t:?}"));
                println!("   고난 {line}");
            }
            if let Some(limited) = &screen.limited {
                println!(
                    "   팩 한정 {:?}",
                    limited.iter().map(name).collect::<Vec<_>>()
                );
            }
            if screen.sanity.iter().any(Option::is_some) {
                println!("   정신력 {:?}", screen.sanity);
            }
            for (i, (n, sure)) in screen.items.iter().zip(&names) {
                println!(
                    "   {}{n}  ← {:?} {:?}",
                    if *sure { "" } else { "? " },
                    i.read,
                    i.area
                );
                if let What::Pack { bonus, .. } = &i.what {
                    let names: Vec<&str> =
                        bonus.iter().map(|g| data.gift(*g).name.as_str()).collect();
                    println!("      보너스 {names:?}");
                }
            }
        }
        let Some((kind, wanted)) = truth.get(&id) else {
            continue;
        };
        let score = scores.entry(kind.clone()).or_default();
        score.screens += 1;
        score.millis += millis;
        if screen.kind.label() == kind {
            score.kinds += 1;
        } else {
            println!("{id}: {kind} 화면을 {}(으)로 봄", screen.kind.label());
            continue;
        }
        let Some(wanted) = wanted else { continue };
        let mut left: Vec<&String> = wanted.iter().collect();
        score.names += wanted.len() as u32;
        for (n, sure) in &names {
            match left.iter().position(|w| *w == n) {
                Some(i) if *sure => {
                    left.swap_remove(i);
                    score.right += 1;
                }
                _ if *sure => {
                    score.wrong += 1;
                    println!("{id}: 없는 이름을 확실하다고 함: {n}");
                }
                _ => {}
            }
        }
        score.unsure += left.len() as u32;
        if !left.is_empty() {
            println!("{id}: 못 읽음 {left:?}");
        }
    }
    println!("\n| 화면 | 장 | 종류 맞음 | 이름 | 맞음 | 틀림 | 모름 | 평균 시간 |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    for (kind, s) in &scores {
        println!(
            "| {kind} | {} | {} | {} | {} | {} | {} | {}ms |",
            s.screens,
            s.kinds,
            s.names,
            s.right,
            s.wrong,
            s.unsure,
            s.millis / u128::from(s.screens.max(1))
        );
    }
}

type Truth = HashMap<String, (String, Option<Vec<String>>)>;

fn learn(files: &[PathBuf], truth: &Truth) {
    let mut seen: BTreeMap<&str, Vec<title::Pattern>> = BTreeMap::new();
    for file in files {
        let id = &file.file_stem().unwrap().to_string_lossy()[..4];
        let Some((kind, _)) = truth.get(id) else {
            continue;
        };
        let frame = image::read(file).unwrap();
        let layout = Layout::new(frame.width, frame.height);
        for spot in title::SPOTS.iter().filter(|s| s.kind.label() == kind) {
            let patterns = seen.entry(spot.kind.label()).or_default();
            patterns.extend(title::look(&frame, &layout, spot, (0, 0)));
        }
    }
    let mut out = Vec::new();
    for spot in &title::SPOTS {
        // 넘어가는 중인 화면이나 빈 자리도 섞여 있다. 닮은 것이 가장 많은 무늬와 그 친구들만 모은다.
        let patterns = &seen[spot.kind.label()];
        let friends = |p: &title::Pattern| -> Vec<&title::Pattern> {
            patterns
                .iter()
                .filter(|q| title::compare(p, q) > 0.8)
                .collect()
        };
        let group = patterns.iter().map(friends).max_by_key(Vec::len).unwrap();
        let sum: Vec<f32> = (0..title::SIZE)
            .map(|i| group.iter().map(|p| p[i]).sum())
            .collect();
        let (low, high) = sum
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let scale = 255.0 / (high - low).max(1e-6);
        out.extend(sum.iter().map(|v| ((v - low) * scale) as u8));
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/titles.bin");
    std::fs::write(&path, out).unwrap();
    println!("{}에 저장함", path.display());
}

fn name(data: &Data, item: &Item) -> String {
    match &item.what {
        What::Gift(g) => data.gift(*g).name.clone(),
        What::Pack { id, bonus } => {
            let bonus: Vec<&str> = bonus.iter().map(|g| data.gift(*g).name.as_str()).collect();
            if std::env::var_os("REPLAY_BONUS").is_some() {
                format!("{}[{}]", data.pack(*id).name, bonus.join(","))
            } else {
                data.pack(*id).name.clone()
            }
        }
        What::Keyword(k) => KEYWORDS[usize::from(*k)].into(),
        What::Identity(i) => data.identities[*i as usize].title.clone(),
        What::Choice { event, choice } => {
            let e = &data.events[*event as usize];
            format!("{}: {}", e.name, e.choices[*choice as usize].text)
        }
    }
}
