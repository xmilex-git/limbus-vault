//! 떠 있는 창을 두 방식으로 찍어 같은 그림인지, 반복해도 메모리가 늘지 않는지 본다.
//!
//! `capture_check <실행 파일 이름> <반복 횟수>`

use std::time::Instant;

use platform::{gdi, wgc, window};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

fn usage() -> (f64, u32) {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let mut handles = 0;
    unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(),
            size_of_val(&m) as u32,
        )
        .unwrap();
        GetProcessHandleCount(GetCurrentProcess(), &mut handles).unwrap();
    }
    (m.PrivateUsage as f64 / 1048576.0, handles)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).unwrap();
        RoInitialize(RO_INIT_MULTITHREADED).unwrap();
    }
    println!("시작 {:?}", usage());
    let hwnd = window::find(&args[0]).expect("창이 없다");
    let area = window::client_area(hwnd).unwrap();
    println!("{area:?} 가려짐 {}", window::is_covered(hwnd, area));

    let a = gdi::capture(area).unwrap();
    println!("gdi 한 장 뒤 {:?}", usage());
    let b = wgc::capture(hwnd, area).unwrap();
    println!("wgc 한 장 뒤 {:?}", usage());
    assert_eq!((a.width, a.height), (b.width, b.height));
    let different = a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.pixels.as_chunks::<4>().0)
        .filter(|(p, q)| p[..3] != q[..3])
        .count();
    println!("두 방식에서 다른 픽셀 {different}");
    drop((a, b));

    for (name, wgc_mode) in [("gdi", false), ("wgc", true)] {
        let started = Instant::now();
        let rounds: u32 = args[1].parse().unwrap();
        for i in 1..=rounds {
            if wgc_mode {
                wgc::capture(hwnd, area).unwrap();
            } else {
                gdi::capture(area).unwrap();
            }
            if i % (rounds / 4) == 0 {
                println!("{name} {i}번 {:?}", usage());
            }
        }
        println!("{name} 평균 {:?}", started.elapsed() / rounds);
    }
}
