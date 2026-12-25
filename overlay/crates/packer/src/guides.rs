//! `overlay/guides/*.toml`을 읽어 이름을 확인하고 묶음에 적는다.

use std::fmt::Write as _;
use std::path::Path;

use serde::Deserialize;

use crate::{Names, Problems, stems};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    deck: String,
    level: String,
    core: Vec<String>,
    /// 이 덱으로 보려면 편성에 있어야 하는 무리.
    crowd: Option<Crowd>,
    keywords: Vec<String>,
    fuse: Range,
    buy: Range,
    #[serde(default)]
    start_keyword: String,
    #[serde(default)]
    start_gifts: Vec<String>,
    #[serde(default)]
    notes: Vec<String>,
    member: Vec<Member>,
    plan: Vec<Plan>,
    pack: Vec<Pack>,
    #[serde(default)]
    avoid_pack: Vec<AvoidPack>,
    #[serde(default)]
    gift: Vec<Gift>,
    #[serde(default)]
    craft: Vec<Craft>,
    #[serde(default)]
    avoid: Vec<Avoid>,
    #[serde(default)]
    avoid_craft: Vec<Craft>,
    #[serde(default)]
    event: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Crowd {
    /// 인격 이름의 앞말.
    name: String,
    count: u8,
}

/// 덱 키워드 것을 다 챙기는지, 공략에 적힌 것만 챙기는지.
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Range {
    All,
    Listed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    name: String,
    #[serde(default)]
    skill: String,
    #[serde(default)]
    bench: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    name: String,
    observe: Vec<String>,
    #[serde(default)]
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    floors: Vec<u8>,
    best: u8,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    any: bool,
    #[serde(default)]
    spare: bool,
    #[serde(default)]
    plan: String,
    #[serde(default)]
    gifts: Vec<String>,
    #[serde(default)]
    need: Vec<String>,
    #[serde(default)]
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AvoidPack {
    name: String,
    floors: Vec<u8>,
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Gift {
    name: String,
    #[serde(default)]
    must: bool,
    #[serde(default)]
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Craft {
    to: String,
    #[serde(default)]
    must: bool,
    #[serde(default)]
    plan: String,
    #[serde(default)]
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Avoid {
    gifts: Vec<String>,
    why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    name: String,
    step: u8,
    pick: String,
    #[serde(default)]
    why: String,
}

struct Check<'a> {
    file: &'a str,
    names: &'a Names,
    problems: &'a mut Problems,
}

impl Check<'_> {
    fn bad(&mut self, text: impl std::fmt::Display) {
        self.problems.add(format!("공략 「{}」: {text}", self.file));
    }
    fn gifts<'b>(&mut self, gifts: impl IntoIterator<Item = &'b String>) -> String {
        let gifts: Vec<&str> = gifts.into_iter().map(String::as_str).collect();
        for g in &gifts {
            if !self.names.gifts.contains(*g) {
                self.bad(format_args!("모르는 기프트 「{g}」"));
            }
        }
        gifts.join(";")
    }
    fn pack(&mut self, pack: &str) {
        if !self.names.packs.contains(pack) {
            self.bad(format_args!("모르는 테마팩 「{pack}」"));
        }
    }
    fn floors(&mut self, floors: &[u8]) -> String {
        if floors.is_empty() || floors.iter().any(|f| !(1..=15).contains(f)) {
            self.bad(format_args!("층이 1~15가 아님 {floors:?}"));
        }
        let floors: Vec<String> = floors.iter().map(u8::to_string).collect();
        floors.join(";")
    }
}

pub fn flag(on: bool) -> &'static str {
    if on { "1" } else { "" }
}

pub fn write(root: &Path, names: &Names, body: &mut String, problems: &mut Problems) {
    let folder = root.join("overlay/guides");
    let stems = stems(&folder, "toml");
    if stems.is_empty() {
        problems.add("앱용 공략 파일 없음");
    }
    for stem in &stems {
        let text = std::fs::read_to_string(folder.join(format!("{stem}.toml"))).unwrap_or_default();
        match toml::from_str::<File>(&text) {
            Ok(file) => one(
                file,
                body,
                Check {
                    file: stem,
                    names,
                    problems,
                },
            ),
            Err(e) => problems.add(format!("공략 「{stem}」: {e}")),
        }
        if !root.join(format!("림버스/공략/{stem}.md")).exists() {
            problems.add(format!("공략 「{stem}」: 같은 이름의 공략 노트 없음"));
        }
    }
    for note in crate::stems(&root.join("림버스/공략"), "md") {
        if !stems.contains(&note) {
            println!("알림: 앱용 파일이 아직 없는 공략: {note}");
        }
    }
}

fn one(file: File, body: &mut String, mut check: Check) {
    if format!("{} - {}", file.deck, file.level) != check.file {
        check.bad("파일 이름이 「덱 - 난이도」와 다름");
    }
    if file.format != 1 {
        check.bad(format_args!("모르는 형식 {}", file.format));
    }
    if file.plan.is_empty() {
        check.bad("관측 안이 하나는 있어야 함");
    }
    let plan = |check: &mut Check, name: &str| -> String {
        if name.is_empty() {
            return String::new();
        }
        match file.plan.iter().position(|p| p.name == name) {
            Some(i) => i.to_string(),
            None => {
                check.bad(format_args!("없는 관측 안 「{name}」"));
                String::new()
            }
        }
    };
    let mut line = |text: String| writeln!(body, "{text}").unwrap();

    let start = check.gifts(&file.start_gifts);
    let crowd = file.crowd.as_ref().map_or(String::new(), |c| {
        let known = check.names.sinners_with(&c.name);
        if c.name.is_empty() || c.count == 0 || known < usize::from(c.count) {
            check.bad(format_args!(
                "「{}」 인격은 {known}명인데 {}명을 찾음",
                c.name, c.count
            ));
        }
        format!("{}\t{}", c.name, c.count)
    });
    line(format!(
        "D\t{}\t{}\t{}\t{}\t{start}\t{}\t{}\t{crowd}",
        file.deck,
        file.level,
        file.keywords.join(";"),
        file.start_keyword,
        flag(file.fuse == Range::All),
        flag(file.buy == Range::All)
    ));
    for n in &file.notes {
        line(format!("N\t{}", spoken(n)));
    }
    for name in &file.core {
        if !file.member.iter().any(|m| &m.name == name && !m.bench) {
            check.bad(format_args!("핵심 인격이 편성에 없음 「{name}」"));
        }
    }
    for m in &file.member {
        if !check.names.has_identity(&m.name) {
            check.bad(format_args!("모르는 인격 「{}」", m.name));
        }
        let sum: Option<u32> = m.skill.split('-').map(|n| n.parse::<u32>().ok()).sum();
        if !m.skill.is_empty() && (sum != Some(6) || m.skill.split('-').count() != 3) {
            check.bad(format_args!("스킬 구성이 여섯 개가 아님 「{}」", m.skill));
        }
        line(format!(
            "M\t{}\t{}\t{}\t{}",
            m.name,
            m.skill,
            flag(m.bench),
            flag(file.core.contains(&m.name))
        ));
    }
    for p in &file.plan {
        let observe = check.gifts(&p.observe);
        line(format!("O\t{}\t{observe}\t{}", p.name, spoken(&p.why)));
    }
    for p in &file.pack {
        if p.names.len() > 1 {
            check.bad("테마팩 칸에는 팩 하나만 가능");
        }
        if p.any != p.names.is_empty() {
            check.bad("테마팩 칸은 팩 이름이나 any 중 하나여야 함");
        }
        p.names.iter().for_each(|n| check.pack(n));
        if !p.floors.contains(&p.best) {
            check.bad(format_args!("best {}층이 floors에 없음", p.best));
        }
        let floors = check.floors(&p.floors);
        let gifts = check.gifts(&p.gifts);
        let need = check.gifts(&p.need);
        if !p.need.is_empty() && !p.any {
            check.bad("need는 any인 칸에만 가능");
        }
        let plan = plan(&mut check, &p.plan);
        line(format!(
            "F\t{floors}\t{}\t{}\t{}\t{}\t{plan}\t{gifts}\t{}\t{need}",
            p.best,
            p.names.join(";"),
            flag(p.any),
            flag(p.spare),
            spoken(&p.why)
        ));
    }
    for p in &file.avoid_pack {
        check.pack(&p.name);
        let floors = check.floors(&p.floors);
        line(format!("X\t{}\t{floors}\t{}", p.name, spoken(&p.why)));
    }
    for g in &file.gift {
        check.gifts([&g.name]);
        line(format!(
            "W\t{}\t{}\t{}",
            g.name,
            flag(g.must),
            spoken(&g.why)
        ));
    }
    for (kind, crafts) in [("K", &file.craft), ("B", &file.avoid_craft)] {
        for c in crafts {
            check.gifts([&c.to]);
            let plan = plan(&mut check, &c.plan);
            line(format!(
                "{kind}\t{}\t{}\t{plan}\t{}",
                c.to,
                flag(c.must),
                spoken(&c.why)
            ));
        }
    }
    for a in &file.avoid {
        check.gifts(&a.gifts);
        for g in &a.gifts {
            line(format!("A\t{g}\t{}", spoken(&a.why)));
        }
    }
    for e in &file.event {
        // 선택지는 앞부분만 적어도 된다. 하나로 정해지지 않으면 틀린 것이다.
        let found: Vec<&(u8, String)> = check
            .names
            .events
            .get(&e.name)
            .into_iter()
            .flatten()
            .filter(|(step, text)| *step == e.step && text.starts_with(&e.pick))
            .collect();
        match found[..] {
            [(step, text)] => line(format!("S\t{}\t{step}\t{text}\t{}", e.name, spoken(&e.why))),
            _ => check.bad(format_args!(
                "이벤트 선택지 못 찾음 「{}」 {}단계 「{}」",
                e.name, e.step, e.pick
            )),
        }
    }
}

/// 공략 파일의 칸이 빠졌거나 모르는 칸이 있으면 그 까닭.
#[cfg(test)]
pub fn unreadable(text: &str) -> Option<String> {
    toml::from_str::<File>(text).err().map(|e| e.to_string())
}

/// 파일 이름에 못 써서 바꿔 둔 쌍점을 읽는 글에서는 되돌린다.
fn spoken(text: &str) -> String {
    text.replace("：：", "::")
}
