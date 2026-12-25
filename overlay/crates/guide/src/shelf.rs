//! 공략 글과 그 안의 그림을 담은 묶음 `notes.bin`.
//!
//! ```text
//! "GDNT" | 개수 u32 | 개수 × (이름 길이 u16, 이름, 내용 길이 u32) | 내용들
//! ```
//! 이름은 `공략/중지덱 - 15층.md`처럼 폴더까지다. 숫자는 모두 리틀 엔디언.

use std::borrow::Cow;
use std::ops::Range;

const MAGIC: &[u8; 4] = b"GDNT";

pub struct Shelf {
    bytes: Cow<'static, [u8]>,
    files: Vec<(String, Range<usize>)>,
}

pub fn pack(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let number = |n: usize| u32::try_from(n).expect("4GB보다 작다").to_le_bytes();
    out.extend(number(files.len()));
    for (name, content) in files {
        let size = u16::try_from(name.len()).expect("짧은 이름");
        out.extend(size.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(number(content.len()));
    }
    for (_, content) in files {
        out.extend(content);
    }
    out
}

impl Shelf {
    pub fn parse(bytes: impl Into<Cow<'static, [u8]>>) -> Option<Self> {
        let bytes = bytes.into();
        let mut rest = bytes.strip_prefix(MAGIC)?;
        let mut take = |n: usize| {
            let (a, b) = rest.split_at_checked(n)?;
            rest = b;
            Some(a)
        };
        let number = |b: &[u8]| Some(u32::from_le_bytes(b.try_into().ok()?) as usize);
        let count = number(take(4)?)?;
        let mut sizes = Vec::new();
        let mut head = 8;
        for _ in 0..count {
            let len = usize::from(u16::from_le_bytes(take(2)?.try_into().ok()?));
            let name = std::str::from_utf8(take(len)?).ok()?.to_owned();
            sizes.push((name, number(take(4)?)?));
            head += 6 + len;
        }
        let mut files = Vec::with_capacity(sizes.len());
        for (name, size) in sizes {
            let end = head.checked_add(size)?;
            files.push((name, head..end));
            head = end;
        }
        (head == bytes.len()).then_some(Self { bytes, files })
    }

    /// 그림을 기억할 때 쓰는 번호.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|(n, _)| n == name)
    }

    pub fn get(&self, index: usize) -> &[u8] {
        self.files
            .get(index)
            .map_or(&[], |(_, r)| &self.bytes[r.clone()])
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        std::str::from_utf8(self.get(self.find(name)?)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_whole() {
        let files = [
            ("공략/가.md".to_owned(), "글".as_bytes().to_vec()),
            ("인격/나".to_owned(), vec![1, 2, 3]),
        ];
        let packed = pack(&files);
        let shelf = Shelf::parse(packed.clone()).unwrap();
        assert_eq!(shelf.text("공략/가.md"), Some("글"));
        assert_eq!(shelf.get(shelf.find("인격/나").unwrap()), [1, 2, 3]);
        assert!(shelf.find("없음").is_none());
        // 어디서 끊겨도 터지지 않고 못 읽는다고 한다.
        for cut in 0..packed.len() {
            assert!(Shelf::parse(packed[..cut].to_vec()).is_none());
        }
    }
}
