//! 화면을 뜨는 방식이 다른 프로그램의 화면을 얼마나 끊기게 하는지 잰다.
//! 작은 창에 화면 주사율대로 그리면서 옆에서 화면을 뜨고, 늦게 나온 프레임을 센다.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use platform::gdi::{self, Canvas};
use platform::live::Live;
use platform::window::{self, Area};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn main() {
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let game = window::find("LimbusCompany.exe").expect("게임 없음").0 as isize;
    let way = Arc::new(AtomicU8::new(0));
    let chosen = way.clone();
    std::thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let game = HWND(game as *mut _);
        let area: Area = window::client_area(game).unwrap();
        let mut small = Canvas::new(64, 36).unwrap();
        let mut live = None;
        loop {
            match chosen.load(Ordering::Relaxed) {
                1 => {
                    let _ = small.grab(area);
                    std::thread::sleep(Duration::from_millis(500));
                }
                2 => {
                    let _ = small.grab(area);
                    let _ = gdi::capture(area);
                    std::thread::sleep(Duration::from_millis(250));
                }
                3 => {
                    let l = live.get_or_insert_with(|| Live::new(game).unwrap());
                    if l.look(area).unwrap() {
                        let _ = l.thumb(64, 36);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                4 => {
                    let l = live.get_or_insert_with(|| Live::new(game).unwrap());
                    if l.look(area).unwrap() {
                        let _ = l.thumb(64, 36);
                        let _ = l.picture();
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    });
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("jitter"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            w!("jitter"),
            w!("jitter"),
            WS_POPUP,
            20,
            20,
            320,
            180,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: hwnd,
            Windowed: true.into(),
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        let (mut chain, mut device, mut context) = (None, None, None);
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&desc),
            Some(&mut chain),
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .unwrap();
        let (chain, device, context) = (chain.unwrap(), device.unwrap(), context.unwrap());
        for (n, name) in [
            "아무것도 안 함",
            "지금: GDI 축소판 0.5초마다",
            "지금: GDI 읽는 중 0.25초마다",
            "새것: WGC 축소판 0.05초마다",
            "새것: WGC 읽는 중 0.1초마다",
        ]
        .iter()
        .enumerate()
        {
            way.store(n as u8, Ordering::Relaxed);
            let started = Instant::now();
            let mut last = Instant::now();
            let mut gaps = Vec::new();
            let mut i = 0u32;
            while started.elapsed() < Duration::from_secs(8) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                let back: ID3D11Texture2D = chain.GetBuffer(0).unwrap();
                let mut target = None;
                device
                    .CreateRenderTargetView(&back, None, Some(&mut target))
                    .unwrap();
                i += 1;
                let v = (i % 60) as f32 / 60.0;
                context.ClearRenderTargetView(target.as_ref().unwrap(), &[v, 0.2, 0.3, 1.0]);
                let _ = chain.Present(1, DXGI_PRESENT(0));
                // 처음 1초는 준비하는 시간이다.
                if started.elapsed() > Duration::from_secs(1) {
                    gaps.push(last.elapsed().as_secs_f64() * 1000.0);
                }
                last = Instant::now();
            }
            gaps.sort_by(f64::total_cmp);
            let usual = gaps[gaps.len() / 2];
            let late = gaps.iter().filter(|g| **g > usual * 1.6).count();
            println!(
                "{name}: 보통 {usual:.1}ms, 늦은 프레임 {late}/{} , 가장 늦음 {:.1}ms",
                gaps.len(),
                gaps[gaps.len() - 1]
            );
        }
    }
}
