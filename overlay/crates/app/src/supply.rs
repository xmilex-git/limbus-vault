//! 공략 데이터를 어디서 가져올지. 받아 둔 것, 없으면 실행 파일에 들어 있는 것.

use std::sync::Arc;

use guide::data::{self, Data, FORMAT, Header, LoadError};
use guide::db::{self, version as id};
use guide::shelf::Shelf;
use guide::store::Store;
use platform::net;
use vision::icon::Icons;

const HOST: &str = "raw.githubusercontent.com";
const FOLDER: &str = "/xmilex-git/limbus-vault/main/overlay/pack/";
/// 묶음들의 버전만 적힌 한 줄. 이것만 봐도 새 데이터인지 안다.
const HEAD: &str = "head";
const DATA: &str = "data.db";
const PICTURES: &str = "icons.bin";
const NOTES: &str = "notes.bin";
/// 어느 앱 버전이 어떤 데이터를 받았는지. 앱이 바뀌면 앱에 든 것이 더 새것일 수 있다.
const STAMP: &str = "받은 데이터";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/xmilex-git/limbus-vault/releases";

static BUILT_IN_HEAD: &str = include_str!("../../../pack/head");
static BUILT_IN_DATA: &[u8] = include_bytes!("../../../pack/data.db");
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
            data: Arc::new(db::built_in(BUILT_IN_DATA).expect("앱에 든 데이터는 묶을 때 검사했다")),
            icons: Arc::new(Icons::parse(BUILT_IN_PICTURES).expect("앱에 든 그림")),
        }
    }

    fn cached(store: &dyn Store) -> Option<Self> {
        let stamp = store.load(STAMP).ok()??;
        let kept = stamp.strip_prefix(VERSION)?.strip_prefix(' ')?;
        let data = check(&store.get(DATA).ok()??, kept).ok()?;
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

fn built_in() -> Header<'static> {
    data::header(BUILT_IN_HEAD).expect("앱에 든 데이터는 묶을 때 검사했다")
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
fn check(bytes: &[u8], wanted: &str) -> Result<Data, LoadError> {
    if id(bytes) != wanted {
        return Err(LoadError::Broken("덜 받았거나 깨짐".into()));
    }
    db::open(bytes)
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
    /// 바뀐 것만. (이름, 내용)
    packs: Vec<(&'static str, Vec<u8>)>,
}

/// 인터넷에서 새 데이터를 본다. 오래 걸릴 수 있어 화면 스레드에서 부르지 않는다.
pub fn fetch(now: &Supply) -> Fresh {
    let got = match net::get(HOST, &format!("{FOLDER}{HEAD}"), 1 << 10, |_| true) {
        Ok(got) => got.unwrap_or_default(),
        Err(e) => return Fresh::Failed(e.message()),
    };
    let line = String::from_utf8_lossy(&got);
    let Some(head) = data::header(&line) else {
        return Fresh::Failed("데이터 버전 못 읽음".into());
    };
    let d = &now.data;
    match head.format {
        // 앱보다 옛 형식이면 앱에 든 것이 더 새것이다.
        ..FORMAT => return Fresh::Same,
        FORMAT => {}
        _ => return Fresh::NeedsNewApp,
    }
    if (head.version, head.icons, head.notes) == (&*d.version, &*d.icons, &*d.notes) {
        return Fresh::Same;
    }
    let bytes = match pack(DATA, head.version) {
        Ok(b) => b,
        Err(why) => return Fresh::Failed(why),
    };
    let data = match check(&bytes, head.version) {
        Ok(d) => d,
        Err(LoadError::Newer) => return Fresh::NeedsNewApp,
        Err(e) => return Fresh::Failed(e.to_string()),
    };
    let mut packs = vec![(DATA, bytes)];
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
        packs,
    }))
}

/// 묶음 하나를 받는다. `head`에 적힌 것과 다르면 덜 받은 것이다.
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
    store.save(STAMP, &format!("{VERSION} {}", got.supply.data.version))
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

    fn received(bytes: Vec<u8>) -> Received {
        let supply = Supply {
            data: Arc::new(db::open(&bytes).unwrap()),
            ..Supply::built_in()
        };
        Received {
            supply,
            packs: vec![(DATA, bytes)],
        }
    }

    #[test]
    fn kept_data_is_used_next_time_and_damage_is_noticed() {
        let mut store = Memory::default();
        assert!(Supply::cached(&store).is_none());
        // 덱 이름 하나만 바뀐 새 데이터.
        let mut data = db::built_in(BUILT_IN_DATA).unwrap();
        let guide = data.guides.iter_mut().find(|g| g.deck == "중지덱");
        guide.unwrap().deck = "새 중지덱".into();
        let mut bytes = db::save(&data).unwrap();
        keep(&mut store, &received(bytes.clone())).unwrap();
        let s = Supply::load(&store);
        assert!(s.data.guides.iter().any(|g| g.deck == "새 중지덱"));

        // 한 바이트라도 깨지면 앱에 든 것으로 돌아간다.
        *bytes.last_mut().unwrap() ^= 1;
        store.put(DATA, &bytes).unwrap();
        let s = Supply::load(&store);
        assert!(s.data.guides.iter().any(|g| g.deck == "중지덱"));
    }

    #[test]
    fn the_head_matches_the_built_in_data() {
        let (head, data) = (built_in(), Supply::built_in().data);
        assert_eq!(head.format, FORMAT);
        assert_eq!(
            (head.version, head.icons, head.notes),
            (&*data.version, &*data.icons, &*data.notes)
        );
    }

    #[test]
    fn received_guide_notes_are_used_only_when_whole() {
        let mut store = Memory::default();
        let mut data = db::built_in(BUILT_IN_DATA).unwrap();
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
        keep(&mut store, &received(BUILT_IN_DATA.to_vec())).unwrap();
        assert!(Supply::cached(&store).is_some());
        let stamp = store.load(STAMP).unwrap().unwrap();
        store.save(STAMP, &stamp.replace(VERSION, "0.0.1")).unwrap();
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
