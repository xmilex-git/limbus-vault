//! 앱 아이콘 `icon.ico`를 그린다. 로고(`home::logo`)를 바꿨을 때만 돌린다.

use std::io::Cursor;
use std::path::Path;

use app::home;
use app::supply::Supply;
use app::ui::Ui;
use image::{ImageFormat, RgbaImage};
use platform::Frame;
use platform::gdi::Canvas;
use platform::paint::{Painter, Rect};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// 미리 곱해 둔 투명도를 풀어서 PNG로 만든다.
fn png(frame: Frame) -> Vec<u8> {
    let mut picture = RgbaImage::new(frame.width, frame.height);
    for (p, from) in picture.pixels_mut().zip(frame.pixels.chunks(4)) {
        let alpha = u32::from(from[3]).max(1);
        let c = |i: usize| (u32::from(from[i]) * 255 / alpha).min(255) as u8;
        p.0 = [c(2), c(1), c(0), from[3]];
    }
    let mut out = Cursor::new(Vec::new());
    picture.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

fn main() {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let icons = Supply::built_in().icons;
    let painter = Painter::new().unwrap();
    let pictures: Vec<(u8, Vec<u8>)> = [16, 20, 24, 32, 48, 64, 256]
        .map(|side| {
            let canvas = Canvas::new(side, side).unwrap();
            let area = Rect::new(0.0, 0.0, side as f32, side as f32);
            painter.forget(home::LOGO);
            painter
                .draw(&canvas, 1.0, |pen| {
                    home::logo(&Ui::new(pen, &icons, None), area);
                })
                .unwrap();
            // 256은 0으로 적는다.
            (side as u8, png(canvas.frame()))
        })
        .into();
    let mut out = vec![0, 0, 1, 0, pictures.len() as u8, 0];
    let mut at = 6 + 16 * pictures.len() as u32;
    for (side, png) in &pictures {
        out.extend([*side, *side, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += png.len() as u32;
    }
    out.extend(pictures.into_iter().flat_map(|p| p.1));
    std::fs::write(Path::new(env!("CARGO_MANIFEST_DIR")).join("icon.ico"), out).unwrap();
}
