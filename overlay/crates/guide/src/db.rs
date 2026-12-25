//! 앱이 읽는 SQLite 데이터베이스(`pack/data.db`).
//!
//! 묶는 도구가 [`save`]로 쓰고 앱이 [`open`]으로 읽는다. 표의 번호(`id`)는 0부터 빠짐없이
//! 이어지고, 다른 표를 가리키는 목록은 그 번호를 `,`로 이어 적는다.

use std::str::FromStr;

use rusqlite::{Connection, MAIN_DB, Params, Row, params};

use crate::data::*;

const SCHEMA: &str = "
CREATE TABLE meta(format INTEGER, icons TEXT, notes TEXT) STRICT;
CREATE TABLE gift(id INTEGER PRIMARY KEY, name TEXT, grade INTEGER, keyword TEXT, packs TEXT, recipe TEXT, effect TEXT, sold INTEGER, extreme INTEGER) STRICT;
CREATE TABLE pack(id INTEGER PRIMARY KEY, name TEXT, kind TEXT, floors TEXT, gifts TEXT) STRICT;
CREATE TABLE event(id INTEGER PRIMARY KEY, name TEXT, packs TEXT, first_line TEXT) STRICT;
CREATE TABLE choice(event INTEGER, id INTEGER, step INTEGER, text TEXT, sins TEXT, need INTEGER, other INTEGER, gifts TEXT, result TEXT, fail_gifts TEXT, fail TEXT, more INTEGER, PRIMARY KEY(event, id)) STRICT, WITHOUT ROWID;
CREATE TABLE bonus(event INTEGER, choice INTEGER, identity INTEGER, value INTEGER, PRIMARY KEY(event, choice, identity)) STRICT, WITHOUT ROWID;
CREATE TABLE identity(id INTEGER PRIMARY KEY, title TEXT, sinner TEXT) STRICT;
CREATE TABLE skill(identity INTEGER, slot INTEGER, sin TEXT, base INTEGER, coin INTEGER, coins INTEGER, base3 INTEGER, coin3 INTEGER, coins3 INTEGER, PRIMARY KEY(identity, slot)) STRICT, WITHOUT ROWID;
CREATE TABLE guide(id INTEGER PRIMARY KEY, deck TEXT, level TEXT, keywords TEXT, start_keyword TEXT, start_gifts TEXT, fuse_all INTEGER, buy_all INTEGER, crowd TEXT, crowd_count INTEGER) STRICT;
CREATE TABLE guide_note(guide INTEGER, text TEXT) STRICT;
CREATE TABLE guide_member(guide INTEGER, identity INTEGER, skill TEXT, bench INTEGER, core INTEGER) STRICT;
CREATE TABLE guide_plan(guide INTEGER, name TEXT, observe TEXT, why TEXT) STRICT;
CREATE TABLE guide_stop(guide INTEGER, floors TEXT, best INTEGER, pack INTEGER, any INTEGER, spare INTEGER, plan INTEGER, gifts TEXT, why TEXT, need TEXT) STRICT;
CREATE TABLE guide_avoid_pack(guide INTEGER, pack INTEGER, floors TEXT, why TEXT) STRICT;
CREATE TABLE guide_want(guide INTEGER, gift INTEGER, must INTEGER, why TEXT) STRICT;
CREATE TABLE guide_craft(guide INTEGER, avoid INTEGER, gift INTEGER, must INTEGER, plan INTEGER, why TEXT) STRICT;
CREATE TABLE guide_avoid_gift(guide INTEGER, gift INTEGER, why TEXT) STRICT;
CREATE TABLE guide_answer(guide INTEGER, event INTEGER, step INTEGER, choice INTEGER, why TEXT) STRICT;
";

type Got<T> = rusqlite::Result<T>;

impl From<rusqlite::Error> for LoadError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Broken(format!("데이터베이스 이상: {e}"))
    }
}

fn joined<T: ToString>(list: &[T]) -> String {
    let all: Vec<String> = list.iter().map(T::to_string).collect();
    all.join(",")
}

/// 목록 칸. 숫자가 아닌 것이 있으면 상한 파일이다.
fn list<T: FromStr>(row: &Row, i: usize) -> Got<Vec<T>> {
    let text = row.get_ref(i)?.as_str()?;
    let cells = text.split(',').filter(|c| !c.is_empty());
    let bad = || rusqlite::Error::InvalidColumnType(i, text.into(), rusqlite::types::Type::Text);
    cells.map(|c| c.parse().map_err(|_| bad())).collect()
}

fn all<T>(
    db: &Connection,
    sql: &str,
    p: impl Params,
    read: impl FnMut(&Row) -> Got<T>,
) -> Got<Vec<T>> {
    db.prepare_cached(sql)?.query_map(p, read)?.collect()
}

/// 데이터베이스 파일의 내용. 같은 데이터면 언제나 같은 바이트다.
pub fn save(data: &Data) -> Got<Vec<u8>> {
    let mut db = Connection::open_in_memory()?;
    let t = db.transaction()?;
    t.execute_batch(SCHEMA)?;
    let put = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> Got<()> {
        let marks = vec!["?"; p.len()].join(",");
        t.prepare_cached(&format!("INSERT INTO {sql} VALUES({marks})"))?
            .execute(p)
            .map(|_| ())
    };
    put("meta", params![FORMAT, data.icons, data.notes])?;
    for (i, g) in data.gifts.iter().enumerate() {
        put(
            "gift",
            params![
                i as i64,
                g.name,
                g.grade,
                g.keyword,
                joined(&g.packs),
                joined(&g.recipe),
                g.effect,
                g.sold,
                g.extreme
            ],
        )?;
    }
    for (i, p) in data.packs.iter().enumerate() {
        put(
            "pack",
            params![
                i as i64,
                p.name,
                p.kind.name(),
                joined(&p.floors),
                joined(&p.gifts)
            ],
        )?;
    }
    for (i, d) in data.identities.iter().enumerate() {
        put(
            "identity",
            params![i as i64, d.title, SINNERS[usize::from(d.sinner)]],
        )?;
        for (n, s) in d.skills.iter().enumerate() {
            let [a, b] = s.coins;
            put(
                "skill",
                params![
                    i as i64,
                    n as i64 + 1,
                    s.sin.name(),
                    a.base,
                    a.coin,
                    a.count,
                    b.base,
                    b.coin,
                    b.count
                ],
            )?;
        }
    }
    for (e, event) in data.events.iter().enumerate() {
        put(
            "event",
            params![e as i64, event.name, joined(&event.packs), event.first_line],
        )?;
        for (i, c) in event.choices.iter().enumerate() {
            let k = c.check.as_ref();
            let sins: Vec<&str> =
                k.map_or(Vec::new(), |k| k.sins.iter().map(|s| s.name()).collect());
            put(
                "choice",
                params![
                    e as i64,
                    i as i64,
                    c.step,
                    c.text,
                    joined(&sins),
                    k.map(|k| k.need),
                    k.map(|k| k.other),
                    joined(&c.gifts),
                    c.result,
                    joined(&c.fail_gifts),
                    c.fail,
                    c.more
                ],
            )?;
            for (who, by) in k.map_or(&[][..], |k| &k.bonus) {
                put("bonus", params![e as i64, i as i64, who, by])?;
            }
        }
    }
    for (n, g) in data.guides.iter().enumerate() {
        let n = n as i64;
        put(
            "guide",
            params![
                n,
                g.deck,
                g.level,
                joined(&g.keywords),
                g.start_keyword,
                joined(&g.start_gifts),
                g.fuse_all,
                g.buy_all,
                g.crowd.as_ref().map(|c| &c.0),
                g.crowd.as_ref().map(|c| c.1)
            ],
        )?;
        for text in &g.notes {
            put("guide_note", params![n, text])?;
        }
        for m in &g.members {
            put(
                "guide_member",
                params![n, m.identity, m.skill, m.bench, m.core],
            )?;
        }
        for p in &g.plans {
            put("guide_plan", params![n, p.name, joined(&p.observe), p.why])?;
        }
        for s in &g.stops {
            put(
                "guide_stop",
                params![
                    n,
                    joined(&s.floors),
                    s.best,
                    s.pack,
                    s.any,
                    s.spare,
                    s.plan,
                    joined(&s.gifts),
                    s.why,
                    joined(&s.need)
                ],
            )?;
        }
        for a in &g.avoid_packs {
            put(
                "guide_avoid_pack",
                params![n, a.pack, joined(&a.floors), a.why],
            )?;
        }
        for w in &g.wants {
            put("guide_want", params![n, w.gift, w.must, w.why])?;
        }
        for (avoid, crafts) in [(false, &g.crafts), (true, &g.avoid_crafts)] {
            for c in crafts {
                put(
                    "guide_craft",
                    params![n, avoid, c.to, c.must, c.plan, c.why],
                )?;
            }
        }
        for (gift, why) in &g.avoid_gifts {
            put("guide_avoid_gift", params![n, gift, why])?;
        }
        for a in &g.answers {
            put("guide_answer", params![n, a.event, a.step, a.choice, a.why])?;
        }
    }
    t.commit()?;
    Ok(db.serialize(MAIN_DB)?.to_vec())
}

/// 실행 파일에 든 것. 베끼지 않고 그 자리에서 읽는다.
pub fn built_in(bytes: &'static [u8]) -> Result<Data, LoadError> {
    let mut db = Connection::open_in_memory()?;
    db.deserialize_bytes(MAIN_DB, bytes)?;
    read(&db, version(bytes))
}

/// 인터넷에서 받은 것.
pub fn open(bytes: &[u8]) -> Result<Data, LoadError> {
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), true)?;
    read(&db, version(bytes))
}

/// 파일 내용으로 정하는 버전.
pub fn version(bytes: &[u8]) -> String {
    format!("{:08x}", hash(bytes))
}

fn read(db: &Connection, version: String) -> Result<Data, LoadError> {
    let (format, icons, notes) =
        db.query_row("SELECT format, icons, notes FROM meta", [], |r| {
            Ok((r.get::<_, u32>(0)?, r.get(1)?, r.get(2)?))
        })?;
    if format > FORMAT {
        return Err(LoadError::Newer);
    }
    let gifts = all(
        db,
        "SELECT name, grade, keyword, packs, recipe, effect, sold, extreme FROM gift ORDER BY id",
        [],
        |r| {
            Ok(Gift {
                name: r.get(0)?,
                grade: r.get(1)?,
                keyword: r.get(2)?,
                packs: list(r, 3)?,
                recipe: list(r, 4)?,
                effect: r.get(5)?,
                sold: r.get(6)?,
                extreme: r.get(7)?,
            })
        },
    )?;
    let packs = all(
        db,
        "SELECT name, kind, floors, gifts FROM pack ORDER BY id",
        [],
        |r| {
            Ok(Pack {
                name: r.get(0)?,
                kind: PackKind::from_name(r.get_ref(1)?.as_str()?),
                floors: list(r, 2)?,
                gifts: list(r, 3)?,
            })
        },
    )?;
    let mut identities = all(
        db,
        "SELECT title, sinner FROM identity ORDER BY id",
        [],
        |r| {
            let sinner = r.get_ref(1)?.as_str()?;
            Ok(Identity {
                title: r.get(0)?,
                sinner: SINNERS.iter().position(|s| *s == sinner).unwrap_or(0) as u8,
                skills: Vec::new(),
            })
        },
    )?;
    let coins = |r: &Row, i: usize| -> Got<Coins> {
        Ok(Coins {
            base: r.get(i)?,
            coin: r.get(i + 1)?,
            count: r.get(i + 2)?,
        })
    };
    let sin = |r: &Row, i: usize, name: &str| {
        Sin::from_name(name).ok_or_else(|| {
            let _ = r;
            rusqlite::Error::InvalidColumnType(i, name.into(), rusqlite::types::Type::Text)
        })
    };
    let skills = all(
        db,
        "SELECT identity, sin, base, coin, coins, base3, coin3, coins3 FROM skill ORDER BY identity, slot",
        [],
        |r| {
            let s = Skill {
                sin: sin(r, 1, r.get_ref(1)?.as_str()?)?,
                coins: [coins(r, 2)?, coins(r, 5)?],
            };
            Ok((r.get::<_, u16>(0)?, s))
        },
    )?;
    for (i, s) in skills {
        identities
            .get_mut(usize::from(i))
            .ok_or(LoadError::Broken("없는 인격의 스킬".into()))?
            .skills
            .push(s);
    }
    let mut events = all(
        db,
        "SELECT name, packs, first_line FROM event ORDER BY id",
        [],
        |r| {
            Ok(Event {
                name: r.get(0)?,
                packs: list(r, 1)?,
                first_line: r.get(2)?,
                choices: Vec::new(),
            })
        },
    )?;
    let choices = all(
        db,
        "SELECT event, step, text, sins, need, other, gifts, result, fail_gifts, fail, more FROM choice ORDER BY event, id",
        [],
        |r| {
            let names = r.get_ref(3)?.as_str()?;
            let sins: Vec<Sin> = names
                .split(',')
                .filter(|n| !n.is_empty())
                .map(|n| sin(r, 3, n))
                .collect::<Got<_>>()?;
            let check = match (r.get(4)?, r.get(5)?) {
                (Some(need), Some(other)) => Some(Check {
                    sins,
                    need,
                    other,
                    bonus: Vec::new(),
                }),
                _ => None,
            };
            let c = Choice {
                step: r.get(1)?,
                text: r.get(2)?,
                check,
                gifts: list(r, 6)?,
                result: r.get(7)?,
                fail_gifts: list(r, 8)?,
                fail: r.get(9)?,
                more: r.get(10)?,
            };
            Ok((r.get::<_, u16>(0)?, c))
        },
    )?;
    for (e, c) in choices {
        events
            .get_mut(usize::from(e))
            .ok_or(LoadError::Broken("없는 이벤트의 선택지".into()))?
            .choices
            .push(c);
    }
    let bonus = all(
        db,
        "SELECT event, choice, identity, value FROM bonus ORDER BY event, choice, identity",
        [],
        |r| {
            Ok((
                r.get::<_, u16>(0)?,
                r.get::<_, u16>(1)?,
                (r.get(2)?, r.get(3)?),
            ))
        },
    )?;
    for (e, c, b) in bonus {
        let check = events
            .get_mut(usize::from(e))
            .and_then(|e| e.choices.get_mut(usize::from(c))?.check.as_mut());
        check
            .ok_or(LoadError::Broken("없는 판정의 보정".into()))?
            .bonus
            .push(b);
    }
    let mut guides = all(
        db,
        "SELECT deck, level, keywords, start_keyword, start_gifts, fuse_all, buy_all, crowd, crowd_count FROM guide ORDER BY id",
        [],
        |r| {
            Ok(Guide {
                deck: r.get(0)?,
                level: r.get(1)?,
                keywords: list(r, 2)?,
                start_keyword: r.get(3)?,
                start_gifts: list(r, 4)?,
                notes: Vec::new(),
                members: Vec::new(),
                plans: Vec::new(),
                stops: Vec::new(),
                avoid_packs: Vec::new(),
                wants: Vec::new(),
                crafts: Vec::new(),
                avoid_gifts: Vec::new(),
                avoid_crafts: Vec::new(),
                answers: Vec::new(),
                fuse_all: r.get(5)?,
                buy_all: r.get(6)?,
                crowd: Option::zip(r.get(7)?, r.get(8)?),
            })
        },
    )?;
    for (n, g) in guides.iter_mut().enumerate() {
        let n = [n as i64];
        g.notes = all(
            db,
            "SELECT text FROM guide_note WHERE guide = ? ORDER BY rowid",
            n,
            |r| r.get(0),
        )?;
        g.members = all(
            db,
            "SELECT identity, skill, bench, core FROM guide_member WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(Member {
                    identity: r.get(0)?,
                    skill: r.get(1)?,
                    bench: r.get(2)?,
                    core: r.get(3)?,
                })
            },
        )?;
        g.plans = all(
            db,
            "SELECT name, observe, why FROM guide_plan WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(Plan {
                    name: r.get(0)?,
                    observe: list(r, 1)?,
                    why: r.get(2)?,
                })
            },
        )?;
        g.stops = all(
            db,
            "SELECT floors, best, pack, any, spare, plan, gifts, why, need FROM guide_stop WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(Stop {
                    floors: list(r, 0)?,
                    best: r.get(1)?,
                    pack: r.get(2)?,
                    any: r.get(3)?,
                    spare: r.get(4)?,
                    plan: r.get(5)?,
                    gifts: list(r, 6)?,
                    why: r.get(7)?,
                    need: list(r, 8)?,
                })
            },
        )?;
        g.avoid_packs = all(
            db,
            "SELECT pack, floors, why FROM guide_avoid_pack WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(AvoidPack {
                    pack: r.get(0)?,
                    floors: list(r, 1)?,
                    why: r.get(2)?,
                })
            },
        )?;
        g.wants = all(
            db,
            "SELECT gift, must, why FROM guide_want WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(Want {
                    gift: r.get(0)?,
                    must: r.get(1)?,
                    why: r.get(2)?,
                })
            },
        )?;
        for (avoid, crafts) in [(0, &mut g.crafts), (1, &mut g.avoid_crafts)] {
            let sql = "SELECT gift, must, plan, why FROM guide_craft WHERE guide = ? AND avoid = ? ORDER BY rowid";
            *crafts = all(db, sql, [n[0], avoid], |r| {
                Ok(Craft {
                    to: r.get(0)?,
                    must: r.get(1)?,
                    plan: r.get(2)?,
                    why: r.get(3)?,
                })
            })?;
        }
        g.avoid_gifts = all(
            db,
            "SELECT gift, why FROM guide_avoid_gift WHERE guide = ? ORDER BY rowid",
            n,
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        g.answers = all(
            db,
            "SELECT event, step, choice, why FROM guide_answer WHERE guide = ? ORDER BY rowid",
            n,
            |r| {
                Ok(Answer {
                    event: r.get(0)?,
                    step: r.get(1)?,
                    choice: r.get(2)?,
                    why: r.get(3)?,
                })
            },
        )?;
    }
    let data = Data {
        version,
        icons,
        notes,
        gifts,
        packs,
        events,
        identities,
        guides,
    };
    data.sound()?;
    Ok(data)
}
