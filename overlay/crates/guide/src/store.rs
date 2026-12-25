//! 앱이 남기는 모든 것이 지나가는 곳.
//!
//! 앱은 `Store`만 안다. 보통은 데이터베이스 하나(`Sqlite`)고, 다른 곳에 두려면 이 규격을 구현해서
//! 앱을 켤 때 넘겨주면 된다. 새 구현은 아래 `tests::keeps_the_promises`를 통과해야 한다.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

/// 이름은 `진행`, `설정`처럼 앱이 정한 짧은 글이다. 구현이 알맞은 자리로 바꾼다.
pub trait Store {
    /// 문서 하나. 저장한 적이 없으면 `None`.
    fn load(&self, name: &str) -> io::Result<Option<String>>;
    /// 문서를 통째로 바꾼다. 중간에 꺼져도 옛것이나 새것 중 하나는 온전해야 한다.
    fn save(&mut self, name: &str, text: &str) -> io::Result<()>;
    /// 기록 끝에 한 줄 보탠다. `line`에는 줄바꿈이 없다.
    fn append(&mut self, log: &str, line: &str) -> io::Result<()>;
    /// 기록을 오래된 것부터.
    fn lines(&self, log: &str) -> io::Result<Vec<String>>;
    /// 받아 둔 데이터나 그림 같은 덩어리.
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>>;
    fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>;
}

/// SQLite 파일 하나에 다 둔다.
pub struct Sqlite(Connection);

const TABLES: &str = "
CREATE TABLE doc(name TEXT PRIMARY KEY, text TEXT NOT NULL) STRICT, WITHOUT ROWID;
CREATE TABLE log(id INTEGER PRIMARY KEY, name TEXT NOT NULL, line TEXT NOT NULL) STRICT;
CREATE INDEX log_name ON log(name, id);
CREATE TABLE blob(name TEXT PRIMARY KEY, bytes BLOB NOT NULL) STRICT;
";

/// 예전에 지난 등반을 남기던 이름. 이제 안 남기므로 있던 것도 지운다.
const PAST_RUNS: &str = "등반 기록";

impl Sqlite {
    pub const FILE: &str = "mephistopheles.db";

    /// 폴더의 데이터베이스를 연다. 없으면 만들고, 예전에 파일로 남긴 기록이 있으면 옮겨 담는다.
    /// 예전 파일은 지난 등반만 지우고 건드리지 않는다.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let mut db = Connection::open(folder.join(Self::FILE)).map_err(io::Error::other)?;
        Self::prepare(&mut db, folder).map_err(io::Error::other)?;
        Ok(Self(db))
    }

    fn prepare(db: &mut Connection, folder: &Path) -> rusqlite::Result<()> {
        db.busy_timeout(Duration::from_secs(2))?;
        // 몇 줄씩만 읽고 쓰므로 캐시는 작아도 된다.
        db.pragma_update(None, "cache_size", -128)?;
        let t = db.transaction()?;
        let version: u32 = t.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            t.execute_batch(TABLES)?;
            Self::bring_files(&t, folder)?;
        }
        if version < 2 {
            t.execute("DELETE FROM log WHERE name = ?", [PAST_RUNS])?;
            t.pragma_update(None, "user_version", 2)?;
            let _ = fs::remove_file(folder.join(format!("{PAST_RUNS}.log")));
        }
        t.commit()
    }

    fn bring_files(db: &Connection, folder: &Path) -> rusqlite::Result<()> {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        for path in files.map(|e| e.path()) {
            let part = |p: Option<&std::ffi::OsStr>| p.and_then(|p| p.to_str()).map(str::to_owned);
            let (Some(name), Some(ending)) = (part(path.file_stem()), part(path.extension()))
            else {
                continue;
            };
            match (ending.as_str(), fs::read(&path)) {
                ("txt", Ok(b)) => {
                    let text = String::from_utf8_lossy(&b);
                    db.execute("INSERT INTO doc VALUES(?, ?)", params![name, text])?;
                }
                ("log", Ok(b)) => {
                    for line in String::from_utf8_lossy(&b).lines() {
                        let sql = "INSERT INTO log(name, line) VALUES(?, ?)";
                        db.execute(sql, params![name, line])?;
                    }
                }
                ("png", Ok(b)) => {
                    let name = format!("{name}.png");
                    db.execute("INSERT INTO blob VALUES(?, ?)", params![name, b])?;
                }
                // 받아 둔 데이터는 새로 받으면 된다.
                _ => {}
            }
        }
        Ok(())
    }

    fn put_row(&self, sql: &str, p: impl rusqlite::Params) -> io::Result<()> {
        self.0.execute(sql, p).map(|_| ()).map_err(io::Error::other)
    }

    fn one<T: rusqlite::types::FromSql>(&self, sql: &str, name: &str) -> io::Result<Option<T>> {
        let got = self.0.query_row(sql, [name], |r| r.get(0)).optional();
        got.map_err(io::Error::other)
    }
}

impl Store for Sqlite {
    fn load(&self, name: &str) -> io::Result<Option<String>> {
        self.one("SELECT text FROM doc WHERE name = ?", name)
    }
    fn save(&mut self, name: &str, text: &str) -> io::Result<()> {
        self.put_row("INSERT OR REPLACE INTO doc VALUES(?, ?)", [name, text])
    }
    fn append(&mut self, log: &str, line: &str) -> io::Result<()> {
        self.put_row("INSERT INTO log(name, line) VALUES(?, ?)", [log, line])
    }
    fn lines(&self, log: &str) -> io::Result<Vec<String>> {
        let read = || -> rusqlite::Result<Vec<String>> {
            let mut sql = self
                .0
                .prepare("SELECT line FROM log WHERE name = ? ORDER BY id")?;
            sql.query_map([log], |r| r.get(0))?.collect()
        };
        read().map_err(io::Error::other)
    }
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.one("SELECT bytes FROM blob WHERE name = ?", name)
    }
    fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.put_row(
            "INSERT OR REPLACE INTO blob VALUES(?, ?)",
            params![name, bytes],
        )
    }
}

/// 폴더 하나에 파일로 둔다. `진행.txt`, `잘못 읽음.log`, 덩어리는 이름 그대로.
pub struct Files(PathBuf);

impl Files {
    pub fn open(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    /// 옆에 다 쓴 다음 이름을 바꾼다.
    fn replace(&self, name: &str, ending: &str, bytes: &[u8]) -> io::Result<()> {
        let fresh = self.path(name, &format!("{ending}.새것"));
        let mut file = fs::File::create(&fresh)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(fresh, self.path(name, ending))
    }

    fn path(&self, name: &str, ending: &str) -> PathBuf {
        let safe: String = name
            .chars()
            .map(|c| {
                if r#"\/:*?"<>|"#.contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        self.0.join(format!("{safe}{ending}"))
    }
}

fn missing_is_none<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Store for Files {
    fn load(&self, name: &str) -> io::Result<Option<String>> {
        missing_is_none(fs::read_to_string(self.path(name, ".txt")))
    }
    fn save(&mut self, name: &str, text: &str) -> io::Result<()> {
        self.replace(name, ".txt", text.as_bytes())
    }
    fn append(&mut self, log: &str, line: &str) -> io::Result<()> {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(log, ".log"))?
            .write_all(format!("{line}\n").as_bytes())
    }
    fn lines(&self, log: &str) -> io::Result<Vec<String>> {
        let text = missing_is_none(fs::read_to_string(self.path(log, ".log")))?;
        Ok(text
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect())
    }
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        missing_is_none(fs::read(self.path(name, "")))
    }
    fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.replace(name, "", bytes)
    }
}

/// 껐다 켜면 사라진다. 시험과, 저장할 수 없는 환경에서 쓴다.
#[derive(Default)]
pub struct Memory {
    docs: HashMap<String, String>,
    logs: HashMap<String, Vec<String>>,
    blobs: HashMap<String, Vec<u8>>,
}

impl Store for Memory {
    fn load(&self, name: &str) -> io::Result<Option<String>> {
        Ok(self.docs.get(name).cloned())
    }
    fn save(&mut self, name: &str, text: &str) -> io::Result<()> {
        self.docs.insert(name.into(), text.into());
        Ok(())
    }
    fn append(&mut self, log: &str, line: &str) -> io::Result<()> {
        self.logs.entry(log.into()).or_default().push(line.into());
        Ok(())
    }
    fn lines(&self, log: &str) -> io::Result<Vec<String>> {
        Ok(self.logs.get(log).cloned().unwrap_or_default())
    }
    fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.blobs.get(name).cloned())
    }
    fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.blobs.insert(name.into(), bytes.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 어떤 구현이든 지켜야 하는 것. `open`은 같은 곳을 다시 여는 방법이다.
    fn keeps_the_promises<S: Store>(open: impl Fn(Option<S>) -> S) {
        let mut s = open(None);
        assert_eq!(s.load("진행").unwrap(), None);
        assert!(s.lines("잘못 읽음").unwrap().is_empty());
        s.save("진행", "층\t3\n").unwrap();
        s.save("진행", "층\t4\n").unwrap();
        s.save("설정", "").unwrap();
        s.append("잘못 읽음", "하나").unwrap();
        s.append("잘못 읽음", "둘\t2").unwrap();
        assert_eq!(s.get("잘못 읽음: 1/2.png").unwrap(), None);
        s.put("잘못 읽음: 1/2.png", b"\0\x01").unwrap();
        let s = open(Some(s));
        assert_eq!(s.get("잘못 읽음: 1/2.png").unwrap().unwrap(), b"\0\x01");
        assert_eq!(s.load("진행").unwrap().as_deref(), Some("층\t4\n"));
        assert_eq!(s.load("설정").unwrap().as_deref(), Some(""));
        assert_eq!(s.lines("잘못 읽음").unwrap(), ["하나", "둘\t2"]);
    }

    #[test]
    fn memory() {
        keeps_the_promises(|old: Option<Memory>| old.unwrap_or_default());
    }

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mephistopheles-{name}-{}", std::process::id()))
    }

    #[test]
    fn sqlite() {
        let folder = folder("sqlite");
        keeps_the_promises(|old| {
            drop(old);
            Sqlite::open(&folder).unwrap()
        });
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sqlite_takes_over_the_old_files_once() {
        let folder = folder("move");
        let mut old = Files::open(folder.clone()).unwrap();
        old.save("진행", "층\t4\n").unwrap();
        old.append("잘못 읽음", "하나").unwrap();
        old.append("잘못 읽음", "둘").unwrap();
        old.put("그림.png", b"\x01").unwrap();
        let mut s = Sqlite::open(&folder).unwrap();
        assert_eq!(s.load("진행").unwrap().as_deref(), Some("층\t4\n"));
        assert_eq!(s.lines("잘못 읽음").unwrap(), ["하나", "둘"]);
        assert_eq!(s.get("그림.png").unwrap().as_deref(), Some(&b"\x01"[..]));
        s.save("진행", "층\t5\n").unwrap();
        drop(s);
        let s = Sqlite::open(&folder).unwrap();
        assert_eq!(s.load("진행").unwrap().as_deref(), Some("층\t5\n"));
        assert_eq!(s.lines("잘못 읽음").unwrap().len(), 2);
        assert_eq!(old.load("진행").unwrap().as_deref(), Some("층\t4\n"));
        drop(s);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn past_runs_are_thrown_away() {
        let folder = folder("past");
        let mut old = Files::open(folder.clone()).unwrap();
        old.append(PAST_RUNS, "하나").unwrap();
        old.append("잘못 읽음", "둘").unwrap();
        old.save("진행", "층\t4\n").unwrap();
        let s = Sqlite::open(&folder).unwrap();
        assert!(s.lines(PAST_RUNS).unwrap().is_empty());
        assert!(old.lines(PAST_RUNS).unwrap().is_empty());
        // 앞 판이 만든 데이터베이스에 든 것도.
        s.0.pragma_update(None, "user_version", 1).unwrap();
        s.put_row("INSERT INTO log(name, line) VALUES(?, '셋')", [PAST_RUNS])
            .unwrap();
        drop(s);
        let s = Sqlite::open(&folder).unwrap();
        assert!(s.lines(PAST_RUNS).unwrap().is_empty());
        assert_eq!(s.lines("잘못 읽음").unwrap(), ["둘"]);
        assert_eq!(s.load("진행").unwrap().as_deref(), Some("층\t4\n"));
        drop(s);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files() {
        let folder = folder("files");
        keeps_the_promises(|_| Files::open(folder.clone()).unwrap());
        fs::remove_dir_all(folder).unwrap();
    }
}
