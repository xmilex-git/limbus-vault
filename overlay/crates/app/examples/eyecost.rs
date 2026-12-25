//! 켜져 있는 게임을 지켜보는 데 드는 CPU와 메모리를 잰다. `eyecost <초>`

use std::time::{Duration, Instant};

use app::eye::{self, News, Order};
use app::supply::Supply;
use platform::window;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::w;

fn cpu() -> f64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d).unwrap() };
    let s = |f: FILETIME| ((u64::from(f.dwHighDateTime) << 32) + u64::from(f.dwLowDateTime)) as f64;
    (s(t[2]) + s(t[3])) / 1e7
}

fn main() {
    let secs: u64 = std::env::args().nth(1).map_or(20, |s| s.parse().unwrap());
    // 시험 창(`eyelag`)이 떠 있으면 그것을 본다.
    let game = unsafe { FindWindowW(w!("eyelag"), None) }
        .ok()
        .or_else(|| window::find("LimbusCompany.exe"))
        .expect("게임 없음");
    let orders = eye::start(Supply::built_in(), false, |n: News| match n {
        News::Seen { screen, .. } => println!(
            "{} {:?} {}개",
            screen.kind.label(),
            screen.floor,
            screen.items.len()
        ),
        News::Gone => println!("지움"),
        _ => {}
    });
    let before = memory();
    orders
        .send(Order::Watch {
            game: game.0 as isize,
            keen: true,
        })
        .unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let (from, at) = (cpu(), Instant::now());
    std::thread::sleep(Duration::from_secs(secs));
    let used = (cpu() - from) / at.elapsed().as_secs_f64() * 100.0;
    println!(
        "CPU 한 코어의 {used:.2}%, 메모리 {}MB (지켜보기 전 {before}MB)",
        memory()
    );
}

fn memory() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of_val(&m) as u32;
    unsafe {
        let p = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
        GetProcessMemoryInfo(GetCurrentProcess(), p, size).unwrap();
    }
    m.PrivateUsage >> 20
}
