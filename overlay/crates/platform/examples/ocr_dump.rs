//! 모은 화면을 통째로 읽어 글자와 위치를 적는다: `ocr_dump <폴더> [배율] > 결과.txt`

use platform::{image, ocr::Reader, window::Area};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

fn main() {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let folder = std::env::args().nth(1).expect("폴더");
    let scale: f32 = std::env::args().nth(2).map_or(1.0, |s| s.parse().unwrap());
    let reader = Reader::new().unwrap().expect("한국어 OCR이 없다");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    files.sort();
    for file in files {
        let full = image::read(&file).unwrap();
        let area = Area {
            x: 0,
            y: 0,
            width: full.width as i32,
            height: full.height as i32,
        };
        let started = std::time::Instant::now();
        let small = full.crop(area, scale);
        let lines = reader.read(&small).unwrap();
        println!(
            "# {} {}x{} {}ms",
            file.file_stem().unwrap().to_string_lossy(),
            full.width,
            full.height,
            started.elapsed().as_millis()
        );
        for l in lines {
            println!(
                "{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                l.text,
                l.x / scale,
                l.y / scale,
                l.width / scale,
                l.height / scale
            );
        }
    }
}
