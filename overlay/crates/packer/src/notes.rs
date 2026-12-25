//! 공략 글(마크다운)과 그 안의 그림을 `notes.bin`으로 묶는다. 형식은 `guide::shelf`에 있다.
//!
//! 기프트 아이콘은 `icons.bin`에 이미 있어서 넣지 않는다.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;

use guide::note::{Link, Note};
use guide::shelf;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, imageops};

use crate::{Names, Problems, stems};

/// 인격 그림 한 변.
const FACE: u32 = 80;
/// 공략표의 너비와 JPEG 품질. 글씨가 뭉개지지 않는 선에서 줄인다.
const CHART: u32 = 1600;
const QUALITY: u8 = 80;

pub fn build(root: &Path, names: &Names, problems: &mut Problems) -> Vec<u8> {
    let vault = root.join("림버스");
    let (mut files, mut pictures) = (Vec::new(), BTreeSet::new());
    for stem in stems(&vault.join("공략"), "md") {
        let text = match std::fs::read_to_string(vault.join(format!("공략/{stem}.md"))) {
            Ok(t) => t.replace("\r\n", "\n"),
            Err(e) => {
                problems.add(format!("공략 글 「{stem}」 읽기 실패: {e}"));
                continue;
            }
        };
        let note = Note::parse(&text);
        for link in &note.links {
            if let Link::Note(folder, name) = link
                && !vault.join(format!("{folder}/{name}.md")).exists()
            {
                problems.add(format!("공략 글 「{stem}」의 깨진 링크: {folder}/{name}"));
            }
        }
        for p in note.pictures() {
            match p
                .strip_prefix("기프트/")
                .map(|g| g.trim_end_matches(".webp"))
            {
                Some(g) if names.gifts.contains(g) => {}
                Some(g) => problems.add(format!("공략 글 「{stem}」의 없는 기프트 그림: {g}")),
                None => {
                    pictures.insert(p.to_owned());
                }
            }
        }
        files.push((format!("공략/{stem}.md"), text.into_bytes()));
    }
    for name in pictures {
        match image::open(vault.join("_첨부").join(&name)) {
            Ok(picture) => files.push((name, shrink(&picture))),
            Err(e) => problems.add(format!("그림 읽기 실패: {name} ({e})")),
        }
    }
    shelf::pack(&files)
}

fn shrink(picture: &DynamicImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    if picture.width() <= 256 {
        let small = imageops::resize(picture, FACE, FACE, imageops::FilterType::Triangle);
        small
            .write_to(&mut out, ImageFormat::Png)
            .expect("메모리에 PNG 쓰기");
    } else {
        JpegEncoder::new_with_quality(&mut out, QUALITY)
            .encode_image(
                &picture
                    .resize(CHART, CHART, imageops::FilterType::Lanczos3)
                    .to_rgb8(),
            )
            .expect("메모리에 JPEG 쓰기");
    }
    out.into_inner()
}
