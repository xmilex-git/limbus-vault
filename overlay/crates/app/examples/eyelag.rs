//! 화면이 바뀐 뒤 표시가 뜨기까지의 시간과 깜빡인 횟수를 잰다.
//!
//! `eyelag <그림>…` — 그림을 하나씩 0.3초 동안 나타나게 하고 3초 보여 준다.
//! 테마팩 화면은 게임처럼 팩만 위아래로 흔든다. 그림은 저장하지 않는다.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use app::eye::{self, News, Order};
use app::supply::Supply;
use platform::gdi::Canvas;
use platform::{Frame, image};
use vision::screen::Kind;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BitBlt, GetDC, SRCCOPY};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const FADE: f32 = 0.3;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn main() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let shots: Vec<(String, Frame)> = std::env::args()
        .skip(1)
        .map(|p| {
            let name = std::path::Path::new(&p)
                .file_stem()
                .unwrap()
                .to_string_lossy()[..4]
                .into();
            let f = image::read(std::path::Path::new(&p)).unwrap();
            (
                name,
                f.crop(
                    platform::Area::new(0, 0, f.width as i32, f.height as i32),
                    0.6,
                ),
            )
        })
        .collect();
    assert!(
        shots
            .iter()
            .all(|s| s.1.width == shots[0].1.width && s.1.height == shots[0].1.height),
        "그림 크기가 다름"
    );
    let (w, h) = (shots[0].1.width as i32, shots[0].1.height as i32);
    let hwnd = unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("eyelag"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let ex = WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let hwnd = CreateWindowExW(
            ex,
            w!("eyelag"),
            w!("eyelag"),
            WS_POPUP,
            60,
            60,
            w,
            h,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        hwnd
    };
    // `EACH=10000`처럼 주면 한 화면을 그만큼(ms) 보여 준다.
    let each = std::env::var("EACH").map_or(3300, |v| v.parse().unwrap());
    let each = Duration::from_millis(each);
    let (tx, rx) = channel();
    let orders = eye::start(Supply::built_in(), false, move |n: News| {
        let _ = tx.send((Instant::now(), n));
    });
    orders
        .send(Order::Watch {
            game: hwnd.0 as isize,
            keen: true,
        })
        .unwrap();
    let mut canvas = Canvas::new(w, h).unwrap();
    let dc = unsafe { GetDC(Some(hwnd)) };
    let mut waits = Vec::new();
    let mut blinks = 0;
    for (name, shot) in &shots {
        let started = Instant::now();
        let swings = sways(shot);
        while started.elapsed() < each {
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            let t = started.elapsed().as_secs_f32();
            let light = ((t / FADE).min(1.0) * 256.0) as u32;
            let row = w as usize * 4;
            let out = canvas.pixels();
            for y in 0..h as usize {
                let mut from = y;
                if swings && (h as usize * 24 / 100..h as usize * 74 / 100).contains(&y) {
                    from = (y as f32 + (t * 4.0).sin() * h as f32 * 0.006) as usize;
                }
                let line = &shot.pixels[from * row..(from + 1) * row];
                if light >= 256 {
                    out[y * row..(y + 1) * row].copy_from_slice(line);
                } else {
                    for (o, p) in out[y * row..].iter_mut().zip(line) {
                        *o = ((u32::from(*p) * light) >> 8) as u8;
                    }
                }
            }
            unsafe {
                let _ = BitBlt(dc, 0, 0, w, h, Some(canvas.dc()), 0, 0, SRCCOPY);
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        let mut first = None;
        let mut line = String::new();
        while let Ok((at, news)) = rx.try_recv() {
            let ms = at.duration_since(started).as_millis() as i64 - (FADE * 1000.0) as i64;
            match news {
                News::Seen { screen, .. } => {
                    line += &format!(" {}({})@{ms}", screen.kind.label(), screen.items.len());
                    if first.is_none() && screen.kind != Kind::Other && !screen.items.is_empty() {
                        first = Some(ms);
                    }
                }
                News::Gone => {
                    line += &format!(" 지움@{ms}");
                    if first.is_some() {
                        blinks += 1;
                    }
                }
                _ => {}
            }
        }
        waits.push(first);
        println!(
            "{name}: {}{line}",
            first.map_or("못 읽음".into(), |f| format!("{f}ms"))
        );
    }
    let mut ok: Vec<i64> = waits.iter().flatten().copied().collect();
    ok.sort_unstable();
    println!(
        "다 나타난 뒤 표시까지: 가운데 {}ms, 최대 {}ms, 못 읽음 {}, 깜빡임 {blinks}번",
        ok[ok.len() / 2],
        ok[ok.len() - 1],
        waits.len() - ok.len()
    );
}

/// 테마팩을 고르는 화면인지. 위쪽 가운데의 노란 제목으로 가린다.
fn sways(f: &Frame) -> bool {
    let (w, h) = (f.width as usize, f.height as usize);
    let mut yellow = 0;
    for y in h * 12 / 100..h * 17 / 100 {
        for x in w * 42 / 100..w * 58 / 100 {
            let p = &f.pixels[(y * w + x) * 4..];
            yellow += usize::from(p[2] > 200 && p[1] > 200 && p[0] < 80);
        }
    }
    yellow > w * h / 2000
}
