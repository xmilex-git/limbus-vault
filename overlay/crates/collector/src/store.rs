//! 한 번 실행할 때마다 폴더 하나에 그림과 기록을 남긴다.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use platform::{Frame, image};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::Result;

/// 한 번 실행해서 저장하는 양의 상한.
const LIMIT_BYTES: u64 = 4 << 30;

pub struct Store {
    dir: PathBuf,
    log: File,
    count: u32,
    bytes: u64,
}

impl Store {
    pub fn create(root: &Path) -> Result<Self> {
        let t = unsafe { GetLocalTime() };
        let dir = root.join(format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        ));
        fs::create_dir_all(&dir)?;
        let mut log = File::create(dir.join("log.tsv"))?;
        writeln!(log, "time\tfile\treason\tmethod\twidth\theight\tnote")?;
        Ok(Self {
            dir,
            log,
            count: 0,
            bytes: 0,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn summary(&self) -> String {
        let mb = self.bytes >> 20;
        if self.is_full() {
            format!("{}장 저장, {mb}MB (용량 상한이라 멈춤)", self.count)
        } else {
            format!("{}장 저장, {mb}MB", self.count)
        }
    }

    fn is_full(&self) -> bool {
        self.bytes >= LIMIT_BYTES
    }

    /// 저장했거나 상한에 닿아 더 할 일이 없으면 `true`.
    pub fn save(&mut self, frame: Frame, reason: &str, method: &str) -> bool {
        if self.is_full() {
            return true;
        }
        let (width, height) = (frame.width, frame.height);
        let number = self.count + 1;
        let name = format!("{number:04}_{reason}_{method}_{width}x{height}.png");
        let path = self.dir.join(&name);
        if let Err(e) = image::write_png(&path, frame) {
            let _ = fs::remove_file(&path); // 쓰다 만 그림을 남기지 않는다.
            self.note(&format!("저장 실패: {e}"));
            return false;
        }
        self.count = number;
        self.bytes += fs::metadata(&path).map_or(0, |m| m.len());
        self.line(&format!("{name}\t{reason}\t{method}\t{width}\t{height}\t"));
        true
    }

    /// 기록에만 남긴다. 처리가 끝났다는 뜻으로 `true`를 돌려준다.
    pub fn note(&mut self, text: &str) -> bool {
        let text = text.replace(['\t', '\r', '\n'], " ");
        self.line(&format!("\t\t\t\t\t{text}"));
        true
    }

    fn line(&mut self, rest: &str) {
        let t = unsafe { GetLocalTime() };
        // 기록을 못 남겨도 그림 수집은 계속한다.
        let _ = writeln!(
            self.log,
            "{:02}:{:02}:{:02}.{:03}\t{rest}",
            t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
    }
}
