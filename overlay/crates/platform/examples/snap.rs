//! 켜져 있는 게임 창을 한 장 찍는다. `snap <저장할 png>`. 그림은 이 PC에만 둔다.

use platform::{image, wgc, window};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

fn main() {
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let game = window::find("LimbusCompany.exe").expect("게임 없음");
    let area = window::client_area(game).expect("최소화됨");
    let frame = wgc::capture(game, area).unwrap();
    let path = std::env::args().nth(1).expect("저장할 자리");
    image::write_png(std::path::Path::new(&path), frame).unwrap();
    println!("{area:?}");
}
