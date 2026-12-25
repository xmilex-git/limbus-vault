//! 게임 화면을 뜨는 데 걸리는 시간을 방식마다 잰다. 그림은 저장하지 않는다.

use std::time::Instant;

use platform::gdi::{self, Canvas};
use platform::live::Live;
use platform::{wgc, window};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

fn time(name: &str, n: u32, mut f: impl FnMut()) {
    let mut all: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    all.sort_by(f64::total_cmp);
    println!(
        "{name}: 가운데 {:.1}ms, 최대 {:.1}ms",
        all[all.len() / 2],
        all[all.len() - 1]
    );
}

fn main() {
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let exe = std::env::args()
        .nth(1)
        .unwrap_or("LimbusCompany.exe".into());
    let game = window::find(&exe).expect("게임 없음");
    let area = window::client_area(game).expect("최소화됨");
    println!(
        "{area:?} 앞에 있음 {} 덮임 {}",
        unsafe { GetForegroundWindow() } == game,
        window::is_covered(game, area)
    );
    let mut small = Canvas::new(64, 36).unwrap();
    time("축소판(GDI)", 20, || drop(small.grab(area).map(|_| ())));
    time("원본(GDI)", 10, || drop(gdi::capture(area)));
    time("원본(WGC 매번 새로)", 5, || {
        drop(wgc::capture(game, area).unwrap())
    });
    let mut live = Live::new(game).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let pause = || std::thread::sleep(std::time::Duration::from_millis(50));
    time("켜 둔 WGC 보기", 20, || {
        assert!(live.look(area).unwrap());
    });
    time("켜 둔 WGC 축소판", 20, || {
        drop(live.thumb(64, 36).unwrap())
    });
    time("켜 둔 WGC 원본", 10, || drop(live.picture().unwrap()));
    // 멈춘 화면에서 두 방식이 같은 그림을 주는지, 연달아 볼 때 얼마나 바뀌는지.
    let mut before: Option<Vec<u8>> = None;
    let mut moved = Vec::new();
    for _ in 0..40 {
        live.look(area).unwrap();
        let now = live.thumb(64, 36).unwrap();
        if let Some(b) = &before {
            moved.push(
                b.chunks(4)
                    .zip(now.chunks(4))
                    .filter(|(a, b)| a[1].abs_diff(b[1]) > 14)
                    .count(),
            );
        }
        before = Some(now);
        pause();
    }
    println!("50ms마다 바뀐 칸 {moved:?}");
}
