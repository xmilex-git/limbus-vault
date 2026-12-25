//! 보관함의 노트·표·공략 파일을 검사해서 앱이 읽는 묶음으로 만든다.
//!
//! `cargo run -p packer` 은 `overlay/pack/`을 새로 쓰고, `-- --check`는 지금 묶음이 최신인지만 본다.
//! 공식명이 틀리거나 조합식이 비어 있으면 어디가 틀렸는지 모두 적고 실패한다.

mod guides;
mod icons;
mod notes;
mod terse;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// 틀린 곳을 모아 두는 곳. 하나 고칠 때마다 다시 돌리지 않게 전부 모아서 보여준다.
#[derive(Default)]
pub struct Problems(Vec<String>);

impl Problems {
    fn add(&mut self, text: impl Into<String>) {
        self.0.push(text.into());
    }
}

/// 이름 목록. 기록에 나오는 이름이 실제로 있는지 볼 때 쓴다.
#[derive(Default)]
pub struct Names {
    gifts: HashSet<String>,
    packs: HashSet<String>,
    identities: HashSet<String>,
    /// 이벤트 → (단계, 선택지)
    events: HashMap<String, Vec<(u8, String)>>,
}

fn table(path: &Path, problems: &mut Problems) -> Vec<Vec<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.split('\t').map(|c| c.trim().to_owned()).collect())
            .collect(),
        Err(e) => {
            problems.add(format!("{}: {e}", path.display()));
            Vec::new()
        }
    }
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map_or("", String::as_str)
}

/// 노트의 「효과 요약」 첫 줄. 링크와 꾸밈을 벗긴다.
fn effect(note: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(note) else {
        return String::new();
    };
    let line = text
        .split_once("## 효과 요약")
        .and_then(|(_, rest)| rest.lines().map(str::trim).find(|l| !l.is_empty()))
        .filter(|l| !l.starts_with(['#', '>']))
        .unwrap_or("");
    let mut out = String::new();
    let mut rest = line.trim_start_matches("- ");
    // [글](주소) → 글
    while let Some((before, after)) = rest.split_once("](") {
        match (before.rfind('['), after.find(')')) {
            (Some(open), Some(close)) => {
                out += &before[..open];
                out += &before[open + 1..];
                rest = &after[close + 1..];
            }
            _ => break,
        }
    }
    out += rest;
    out.replace("**", "").replace('\t', " ")
}

/// 앱이 읽는 세 파일.
struct Pack {
    text: String,
    icons: Vec<u8>,
    notes: Vec<u8>,
}

impl Pack {
    fn files(&self) -> [(&'static str, &[u8]); 3] {
        [
            ("data.tsv", self.text.as_bytes()),
            ("icons.bin", &self.icons),
            ("notes.bin", &self.notes),
        ]
    }
}

fn build(root: &Path) -> (Pack, Problems) {
    let mut problems = Problems::default();
    let tables = root.join("overlay/data");
    let gifts = table(&tables.join("gifts.tsv"), &mut problems);
    let packs = table(&tables.join("packs.tsv"), &mut problems);
    let events = table(&tables.join("events.tsv"), &mut problems);
    let identities = table(&tables.join("identities.tsv"), &mut problems);

    let mut names = Names::default();
    for (rows, set, what) in [
        (&gifts, &mut names.gifts, "기프트"),
        (&packs, &mut names.packs, "테마팩"),
    ] {
        for row in rows {
            if !set.insert(cell(row, 0).to_owned()) {
                problems.add(format!("{what} 이름 중복: {}", cell(row, 0)));
            }
        }
    }

    let mut body = String::new();
    for row in &gifts {
        let name = cell(row, 0);
        let recipe: Vec<&str> = cell(row, 7).split(" + ").map(str::trim).collect();
        let has_recipe = !cell(row, 7).is_empty();
        if has_recipe {
            if recipe.len() < 2 || recipe.iter().any(|r| r.is_empty()) {
                problems.add(format!("기프트 「{name}」의 조합식 비어 있음"));
            }
            for part in recipe.iter().filter(|r| !names.gifts.contains(**r)) {
                problems.add(format!("기프트 「{name}」의 재료가 없는 이름: 「{part}」"));
            }
        }
        for pack in list(cell(row, 6)).filter(|p| !names.packs.contains(*p)) {
            problems.add(format!(
                "기프트 「{name}」의 테마팩이 없는 이름: 「{pack}」"
            ));
        }
        let note = root.join(format!("림버스/에고기프트/{name}.md"));
        let recipe = if has_recipe {
            recipe.join(";")
        } else {
            String::new()
        };
        writeln!(
            body,
            "G\t{name}\t{}\t{}\t{}\t{recipe}\t{}",
            cell(row, 1),
            cell(row, 2),
            cell(row, 6),
            terse::terse(&effect(&note))
        )
        .unwrap();
    }
    for row in &packs {
        let name = cell(row, 0);
        for gift in list(cell(row, 5)).filter(|g| !names.gifts.contains(*g)) {
            problems.add(format!(
                "테마팩 「{name}」의 기프트가 없는 이름: 「{gift}」"
            ));
        }
        let floors: Vec<String> = cell(row, 3).chars().map(String::from).collect();
        writeln!(
            body,
            "P\t{name}\t{}\t{}\t{}",
            cell(row, 1),
            floors.join(";"),
            cell(row, 5)
        )
        .unwrap();
    }
    let mut event = String::new();
    for row in &events {
        if let Some(name) = cell(row, 0).strip_prefix('@') {
            event = name.to_owned();
            if names.events.insert(event.clone(), Vec::new()).is_some() {
                problems.add(format!("이벤트 이름 중복: {name}"));
            }
            for pack in list(cell(row, 1)).filter(|p| !names.packs.contains(*p)) {
                problems.add(format!(
                    "이벤트 「{name}」의 테마팩이 없는 이름: 「{pack}」"
                ));
            }
            writeln!(body, "E\t{name}\t{}\t{}", cell(row, 1), cell(row, 2)).unwrap();
            continue;
        }
        let text = cell(row, 1);
        for gift in list(cell(row, 3))
            .chain(list(cell(row, 5)))
            .filter(|g| !names.gifts.contains(*g))
        {
            problems.add(format!(
                "이벤트 「{event}」의 기프트가 없는 이름: 「{gift}」"
            ));
        }
        let step: u8 = cell(row, 0).parse().unwrap_or(0);
        if step == 0 || text.is_empty() {
            problems.add(format!(
                "이벤트 「{event}」에 이상한 줄: {}",
                row.join(" | ")
            ));
        }
        names
            .events
            .entry(event.clone())
            .or_default()
            .push((step, text.to_owned()));
        let more = if cell(row, 7).is_empty() { "" } else { "1" };
        writeln!(
            body,
            "C\t{step}\t{text}\t{}\t{}\t{}\t{}\t{}\t{more}",
            cell(row, 2),
            cell(row, 3),
            cell(row, 4),
            cell(row, 5),
            cell(row, 6)
        )
        .unwrap();
    }
    for row in &identities {
        names
            .identities
            .insert(format!("{} {}", cell(row, 0), cell(row, 1)));
        writeln!(body, "I\t{}\t{}", cell(row, 0), cell(row, 1)).unwrap();
    }

    // 노트가 있는데 표에 없으면 이름이 바뀌었거나 표가 낡은 것이다.
    for (folder, set) in [("에고기프트", &names.gifts), ("테마팩", &names.packs)] {
        for note in stems(&root.join("림버스").join(folder), "md") {
            if !set.contains(&note) {
                problems.add(format!("{folder} 노트가 표에 없음: {note}"));
            }
        }
    }

    guides::write(root, &names, &mut body, &mut problems);
    let order: Vec<&str> = gifts.iter().map(|r| cell(r, 0)).collect();
    let icons = icons::build(&root.join("림버스/_첨부/기프트"), &order, &mut problems);
    let notes = notes::build(root, &names, &mut problems);

    let text = format!(
        "geodeon\t{}\t{:08x}\t{:08x}\t{:08x}\n{body}END\n",
        guide::data::FORMAT,
        guide::data::hash(body.as_bytes()),
        guide::data::hash(&icons),
        guide::data::hash(&notes)
    );
    if problems.0.is_empty()
        && let Err(e) = guide::data::Data::parse(&text)
    {
        problems.add(format!("묶은 파일을 앱이 못 읽음: {e}"));
    }
    (Pack { text, icons, notes }, problems)
}

pub fn list(cell: &str) -> impl Iterator<Item = &str> {
    cell.split(';').map(str::trim).filter(|s| !s.is_empty())
}

pub fn stems(folder: &Path, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    names
}

fn main() -> ExitCode {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let (pack, problems) = build(&root);
    if !problems.0.is_empty() {
        for p in &problems.0 {
            eprintln!("- {p}");
        }
        eprintln!("틀린 곳 {}개. 묶지 않음.", problems.0.len());
        return ExitCode::FAILURE;
    }
    let out = root.join("overlay/pack");
    if std::env::args().any(|a| a == "--check") {
        let same =
            |(name, bytes): (&str, &[u8])| std::fs::read(out.join(name)).is_ok_and(|b| b == bytes);
        if !pack.files().into_iter().all(same) {
            eprintln!("묶음이 낡음. `cargo run -p packer` 실행 필요.");
            return ExitCode::FAILURE;
        }
        println!("묶음 최신.");
        return ExitCode::SUCCESS;
    }
    let written = std::fs::create_dir_all(&out).and_then(|()| {
        pack.files()
            .into_iter()
            .try_for_each(|(name, bytes)| std::fs::write(out.join(name), bytes))
    });
    if let Err(e) = written {
        eprintln!("저장 실패: {e}");
        return ExitCode::FAILURE;
    }
    for (name, bytes) in pack.files() {
        println!("{name} {}KB", bytes.len() / 1024);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 필요한 파일만 있는 작은 보관함을 만들어 묶어 본다.
    fn problems(name: &str, recipe: &str, wanted: &str) -> Vec<String> {
        let root = std::env::temp_dir().join(format!("packer-{}-{name}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let gifts = format!("가\t화상\t1\n나\t화상\t1\n다\t화상\t2\t\t\t\t\t{recipe}\n");
        write("overlay/data/gifts.tsv", &gifts);
        write("overlay/data/packs.tsv", "팩\t\t\t1\t\t가\n");
        write("overlay/data/events.tsv", "");
        write("overlay/data/identities.tsv", "LCB 수감자\t이상\n");
        write("림버스/공략/덱 - 15층.md", "");
        let guide = format!(
            "format = 1\ndeck = \"덱\"\nlevel = \"15층\"\ncore = []\nkeywords = []\n\
             [[member]]\nname = \"LCB 수감자 이상\"\n\
             [[plan]]\nname = \"기본\"\nobserve = []\n\
             [[pack]]\nfloors = [1]\nbest = 1\nnames = [\"팩\"]\n\
             [[gift]]\nname = \"{wanted}\"\n"
        );
        write("overlay/guides/덱 - 15층.toml", &guide);
        let (_, found) = build(&root);
        std::fs::remove_dir_all(&root).unwrap();
        // 그림은 여기서 보려는 것이 아니다.
        let keep = |p: &String| p.contains('「');
        found.0.into_iter().filter(keep).collect()
    }

    #[test]
    fn a_good_vault_has_no_problems() {
        assert_eq!(problems("good", "가 + 나", "다"), Vec::<String>::new());
    }

    #[test]
    fn unknown_names_are_refused() {
        let found = problems("names", "가 + 없는것", "오타");
        assert!(found.iter().any(|p| p.contains("없는것")), "{found:?}");
        assert!(found.iter().any(|p| p.contains("오타")), "{found:?}");
    }

    #[test]
    fn half_empty_recipes_are_refused() {
        for (n, recipe) in ["가", "가 + "].iter().enumerate() {
            let found = problems(&format!("recipe{n}"), recipe, "다");
            assert!(found.iter().any(|p| p.contains("비어")), "{found:?}");
        }
    }
}
