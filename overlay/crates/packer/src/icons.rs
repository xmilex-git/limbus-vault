//! 기프트 아이콘 묶음. 앞에는 비교용 특징, 뒤에는 화면에 그릴 작은 PNG.
//!
//! ```text
//! "GDIC" | 개수 u32 | 개수 × (특징 SIDE*SIDE*4바이트 RGBA) | (개수+1) × PNG 시작 위치 u32 | PNG들
//! ```
//! 순서는 `gifts.tsv`와 같다. 숫자는 모두 리틀 엔디언.

use std::io::Cursor;
use std::path::Path;

use image::{ImageFormat, RgbaImage, imageops};

use crate::Problems;

const SIDE: u32 = 16;
const THUMB: u32 = 48;

pub fn build(folder: &Path, names: &[&str], problems: &mut Problems) -> Vec<u8> {
    let (mut features, mut offsets, mut pngs) = (Vec::new(), Vec::new(), Vec::new());
    for name in names {
        offsets.push(pngs.len() as u32);
        let path = folder.join(format!("{name}.webp"));
        let icon = match image::open(&path) {
            Ok(i) => i.into_rgba8(),
            Err(e) => {
                problems.add(format!("아이콘 읽기 실패: {name}.webp ({e})"));
                continue;
            }
        };
        features.extend(feature(&icon));
        let small = imageops::resize(&icon, THUMB, THUMB, imageops::FilterType::Triangle);
        let mut png = Cursor::new(Vec::new());
        small
            .write_to(&mut png, ImageFormat::Png)
            .expect("메모리에 PNG 쓰기");
        pngs.extend(png.into_inner());
    }
    offsets.push(pngs.len() as u32);

    let mut out = b"GDIC".to_vec();
    out.extend((names.len() as u32).to_le_bytes());
    out.extend(features);
    out.extend(offsets.iter().flat_map(|o| o.to_le_bytes()));
    out.extend(pngs);
    out
}

/// SIDE×SIDE RGBA로 줄인다. 투명도는 비교할 때 그 점을 얼마나 믿을지로 쓴다.
fn feature(icon: &RgbaImage) -> Vec<u8> {
    // 투명한 점의 색이 섞이지 않게 투명도를 곱해서 줄이고 다시 나눈다.
    let mut flat = icon.clone();
    for p in flat.pixels_mut() {
        for c in 0..3 {
            p[c] = (u16::from(p[c]) * u16::from(p[3]) / 255) as u8;
        }
    }
    let small = imageops::resize(&flat, SIDE, SIDE, imageops::FilterType::Triangle);
    small
        .pixels()
        .flat_map(|p| {
            let a = u16::from(p[3]).max(1);
            let c = |i: usize| (u16::from(p[i]) * 255 / a).min(255) as u8;
            [c(0), c(1), c(2), p[3]]
        })
        .collect()
}
