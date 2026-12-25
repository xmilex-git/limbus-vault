//! 게임 없이 캡처를 시험하는 창. 폴더의 그림을 차례로 보여 준다.
//!
//! `fakegame <폴더> <너비> <높이> <그림당 ms> [activate]` — 끝까지 보여 주면 스스로 닫힌다.
//! `activate`를 주면 진짜 게임처럼 입력을 받는 창으로 앞에 띄운다.

use std::cell::RefCell;
use std::path::PathBuf;

use platform::{Frame, image};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, BeginPaint, DIB_RGB_COLORS, EndPaint,
    FillRect, GetStockObject, HALFTONE, HBRUSH, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    SetStretchBltMode, StretchDIBits,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

struct Show {
    files: std::vec::IntoIter<PathBuf>,
    current: Frame,
}

thread_local! {
    static SHOW: RefCell<Option<Show>> = const { RefCell::new(None) };
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => SHOW.with_borrow_mut(|s| {
                let show = s.as_mut().unwrap();
                match show.files.next() {
                    Some(f) => {
                        show.current = image::read(&f).unwrap();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    None => PostQuitMessage(0),
                }
            }),
            WM_PAINT => SHOW.with_borrow(|s| {
                let f = &s.as_ref().unwrap().current;
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r).unwrap();
                FillRect(dc, &r, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                // 게임처럼 높이에 맞추고 가운데에 놓는다.
                let w = r.bottom * f.width as i32 / f.height as i32;
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: f.width as i32,
                        biHeight: -(f.height as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                SetStretchBltMode(dc, HALFTONE);
                StretchDIBits(
                    dc,
                    (r.right - w) / 2,
                    0,
                    w,
                    r.bottom,
                    0,
                    0,
                    f.width as i32,
                    f.height as i32,
                    Some(f.pixels.as_ptr().cast()),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                let _ = EndPaint(hwnd, &ps);
            }),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<i32>().unwrap();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&args[0])
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "png" || e == "jpg"))
        .collect();
    files.sort();
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let mut files = files.into_iter();
        let current = image::read(&files.next().unwrap()).unwrap();
        SHOW.set(Some(Show { files, current }));
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("fakegame"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: number(1),
            bottom: number(2),
        };
        AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0)).unwrap();
        // 평소에는 쓰던 창의 입력을 빼앗지 않도록 활성화하지 않고 띄운다.
        let activate = args.get(4).is_some_and(|a| a == "activate");
        let (style, show) = if activate {
            (WS_EX_TOPMOST, SW_SHOW)
        } else {
            (WS_EX_NOACTIVATE | WS_EX_TOPMOST, SW_SHOWNOACTIVATE)
        };
        let hwnd = CreateWindowExW(
            style,
            class.lpszClassName,
            w!("fakegame"),
            WS_OVERLAPPEDWINDOW,
            40,
            40,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = ShowWindow(hwnd, show);
        if activate {
            let _ = SetForegroundWindow(hwnd);
        }
        SetTimer(Some(hwnd), 1, number(3) as u32, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}
