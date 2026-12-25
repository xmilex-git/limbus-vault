//! 공략 데이터를 어디서 가져올지. 받아 둔 것, 없으면 실행 파일에 들어 있는 것.

use std::sync::Arc;

use guide::data::{self, Data, FORMAT, Header, LoadError};
use guide::shelf::Shelf;
use guide::store::Store;
use platform::net;
use vision::icon::Icons;

const HOST: &str = "raw.githubusercontent.com";
const FOLDER: &str = "/xmilex-git/limbus-vault/main/overlay/pack/";
const TEXT: &str = "data.tsv";
const PICTURES: &str = "icons.bin";
const NOTES: &str = "notes.bin";
/// 받아 둔 것을 어느 앱 버전이 받았는지. 앱이 바뀌면 앱에 든 것이 더 새것일 수 있다.
const STAMP: &str = "받은 데이터";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/xmilex-git/limbus-vault/releases";

static BUILT_IN_TEXT: &str = include_str!("../../../pack/data.tsv");
static BUILT_IN_PICTURES: &[u8] = include_bytes!("../../../pack/icons.bin");
static BUILT_IN_NOTES: &[u8] = include_bytes!("../../../pack/notes.bin");

#[derive(Clone)]
pub struct Supply {
    pub data: Arc<Data>,
    pub icons: Arc<Icons>,
}

impl Supply {
    pub fn load(store: &dyn Store) -> Self {
        Self::cached(store).unwrap_or_else(Self::built_in)
    }

    pub fn built_in() -> Self {
        Self {
            data: Arc::new(Data::parse(BUILT_IN_TEXT).expect("앱에 든 데이터는 묶을 때 검사했다")),
            icons: Arc::new(Icons::parse(BUILT_IN_PICTURES).expect("앱에 든 그림")),
        }
    }

    fn cached(store: &dyn Store) -> Option<Self> {
        if store.load(STAMP).ok()??.trim() != VERSION {
            return None;
        }
        let text = String::from_utf8(store.get(TEXT).ok()??).ok()?;
        let data = check(&text).ok()?;
        let icons = if data.icons == built_in().icons {
            Icons::parse(BUILT_IN_PICTURES)?
        } else {
            let bytes = store.get(PICTURES).ok()??;
            (id(&bytes) == data.icons).then_some(())?;
            Icons::parse(bytes)?
        };
        Some(Self {
            data: Arc::new(data),
            icons: Arc::new(icons),
        })
    }
}

fn id(bytes: &[u8]) -> String {
    format!("{:08x}", data::hash(bytes))
}

fn built_in() -> Header<'static> {
    data::header(BUILT_IN_TEXT).expect("앱에 든 데이터는 묶을 때 검사했다")
}

/// 공략 글과 그림. 몇 MB라서 글을 펼칠 때만 읽는다. 받아 둔 것이 상했으면 앱에 든 것을 쓴다.
pub fn shelf(store: &dyn Store, data: &Data) -> Shelf {
    let kept = || {
        let bytes = store.get(NOTES).ok()??;
        (id(&bytes) == data.notes).then_some(())?;
        Shelf::parse(bytes)
    };
    (data.notes != built_in().notes)
        .then(kept)
        .flatten()
        .unwrap_or_else(|| Shelf::parse(BUILT_IN_NOTES).expect("앱에 든 공략 글"))
}

/// 형식뿐 아니라 받다가 깨지지 않았는지도 본다.
fn check(text: &str) -> Result<Data, LoadError> {
    let data = Data::parse(text)?;
    let body = text
        .split_once('\n')
        .and_then(|(_, rest)| rest.strip_suffix("END\n"));
    match body {
        Some(b) if id(b.as_bytes()) == data.version => Ok(data),
        _ => Err(LoadError::Broken("내용이 첫 줄과 다름".into())),
    }
}

/// 새 데이터가 있는지 본 결과.
pub enum Fresh {
    Same,
    New(Box<Received>),
    /// 이 앱이 못 읽는 새 형식이다. 앱을 바꿔야 한다.
    NeedsNewApp,
    Failed(String),
}

pub struct Received {
    pub supply: Supply,
    text: Vec<u8>,
    /// 바뀐 묶음만. (이름, 내용)
    packs: Vec<(&'static str, Vec<u8>)>,
}

/// 인터넷에서 새 데이터를 본다. 오래 걸릴 수 있어 화면 스레드에서 부르지 않는다.
pub fn fetch(now: &Supply) -> Fresh {
    // 앱보다 옛 형식이면 앱에 든 것이 더 새것이다.
    let mut same = false;
    let got = net::get(HOST, &format!("{FOLDER}{TEXT}"), 8 << 20, |so_far| {
        // 첫 줄만 보고 이미 가진 것이면 바로 그만 받는다.
        if let Some(end) = so_far.iter().position(|b| *b == b'\n')
            && let Ok(first) = std::str::from_utf8(&so_far[..end])
            && let Some(h) = data::header(first)
        {
            let d = &now.data;
            same = h.format < FORMAT
                || (h.format, h.version, h.icons, h.notes)
                    == (FORMAT, &*d.version, &*d.icons, &*d.notes);
        }
        !same
    });
    let text = match got {
        Ok(Some(t)) => t,
        Ok(None) => return Fresh::Same,
        Err(e) => return Fresh::Failed(e.message()),
    };
    if same {
        return Fresh::Same;
    }
    let data = match std::str::from_utf8(&text).map(check) {
        Ok(Ok(d)) => d,
        Ok(Err(LoadError::Newer)) => return Fresh::NeedsNewApp,
        Ok(Err(e)) => return Fresh::Failed(e.to_string()),
        Err(_) => return Fresh::Failed("글자 깨짐".into()),
    };
    let mut packs = Vec::new();
    let mut icons = now.icons.clone();
    if data.icons != now.data.icons {
        let bytes = match pack(PICTURES, &data.icons) {
            Ok(b) => b,
            Err(why) => return Fresh::Failed(why),
        };
        match Icons::parse(bytes.clone()) {
            Some(i) => icons = Arc::new(i),
            None => return Fresh::Failed("그림 깨짐".into()),
        }
        packs.push((PICTURES, bytes));
    }
    if data.notes != now.data.notes {
        match pack(NOTES, &data.notes) {
            Ok(b) if Shelf::parse(b.clone()).is_some() => packs.push((NOTES, b)),
            Ok(_) => return Fresh::Failed("공략 글 깨짐".into()),
            Err(why) => return Fresh::Failed(why),
        }
    }
    Fresh::New(Box::new(Received {
        supply: Supply {
            data: Arc::new(data),
            icons,
        },
        text,
        packs,
    }))
}

/// 묶음 하나를 받는다. 첫 줄에 적힌 것과 다르면 덜 받은 것이다.
fn pack(name: &str, wanted: &str) -> Result<Vec<u8>, String> {
    match net::get(HOST, &format!("{FOLDER}{name}"), 64 << 20, |_| true) {
        Ok(Some(b)) if id(&b) == wanted => Ok(b),
        Ok(_) => Err(format!("{name} 덜 받음")),
        Err(e) => Err(e.message()),
    }
}

/// 받은 것을 다음에 켤 때 쓰게 남긴다.
pub fn keep(store: &mut dyn Store, got: &Received) -> std::io::Result<()> {
    for (name, bytes) in &got.packs {
        store.put(name, bytes)?;
    }
    store.put(TEXT, &got.text)?;
    store.save(STAMP, VERSION)
}

/// 새 앱 버전이 있으면 그 번호.
pub fn newer_app() -> Option<String> {
    let path = "/repos/xmilex-git/limbus-vault/releases?per_page=10";
    let bytes = net::get("api.github.com", path, 1 << 20, |_| true).ok()??;
    let text = String::from_utf8(bytes).ok()?;
    newest(&text).filter(|v| numbers(v) > numbers(VERSION))
}

/// 릴리스 목록에서 가장 높은 `mephistopheles-v1.2.3`의 번호.
fn newest(json: &str) -> Option<String> {
    json.split("\"tag_name\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').nth(1))
        .filter_map(|tag| tag.strip_prefix("mephistopheles-v"))
        .max_by_key(|v| numbers(v))
        .map(str::to_owned)
}

fn numbers(version: &str) -> Vec<u32> {
    version.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use guide::store::Memory;

    fn received(text: String) -> Received {
        Received {
            supply: Supply::built_in(),
            text: text.into_bytes(),
            packs: Vec::new(),
        }
    }

    #[test]
    fn kept_data_is_used_next_time_and_damage_is_noticed() {
        let mut store = Memory::default();
        assert!(Supply::cached(&store).is_none());
        // 덱 이름 하나만 바뀐 새 데이터.
        let (first, rest) = BUILT_IN_TEXT.split_once('\n').unwrap();
        let body = rest
            .strip_suffix("END\n")
            .unwrap()
            .replace("중지덱", "새 중지덱");
        let Header { icons, notes, .. } = data::header(first).unwrap();
        let text = format!(
            "geodeon\t{FORMAT}\t{}\t{icons}\t{notes}\n{body}END\n",
            id(body.as_bytes())
        );
        keep(&mut store, &received(text.clone())).unwrap();
        let s = Supply::load(&store);
        assert!(s.data.guides.iter().any(|g| g.deck == "새 중지덱"));

        // 한 글자라도 깨지면 앱에 든 것으로 돌아간다.
        keep(
            &mut store,
            &received(text.replacen("새 중지덱", "헌 중지덱", 1)),
        )
        .unwrap();
        let s = Supply::load(&store);
        assert!(s.data.guides.iter().any(|g| g.deck == "중지덱"));
    }

    #[test]
    fn received_guide_notes_are_used_only_when_whole() {
        let mut store = Memory::default();
        let mut data = Data::parse(BUILT_IN_TEXT).unwrap();
        let bytes = guide::shelf::pack(&[("공략/새 글.md".into(), b"new".to_vec())]);
        data.notes = id(&bytes);
        store.put(NOTES, &bytes).unwrap();
        assert_eq!(shelf(&store, &data).text("공략/새 글.md"), Some("new"));
        store.put(NOTES, &bytes[1..]).unwrap();
        let old = shelf(&store, &data);
        for g in &data.guides {
            let name = format!("공략/{} - {}.md", g.deck, g.level);
            assert!(old.text(&name).is_some(), "{name}");
        }
    }

    #[test]
    fn data_from_another_app_version_is_ignored() {
        let mut store = Memory::default();
        keep(&mut store, &received(BUILT_IN_TEXT.into())).unwrap();
        assert!(Supply::cached(&store).is_some());
        store.save(STAMP, "0.0.1").unwrap();
        assert!(Supply::cached(&store).is_none());
    }

    #[test]
    fn release_numbers_are_compared_as_numbers() {
        let json = r#"[{"tag_name": "mephistopheles-v0.9.0"},{"tag_name":"mephistopheles-v0.10.0"},{"tag_name":"other"}]"#;
        assert_eq!(newest(json).as_deref(), Some("0.10.0"));
        assert!(numbers("0.10.0") > numbers("0.9.9"));
        assert_eq!(newest("[]"), None);
    }
}
