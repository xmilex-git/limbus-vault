//! 가짜 게임. 모아 둔 화면을 게임 창처럼 띄워 앱 전체를 시험한다. 게임이 필요 없다.
//!
//! `fakegame <폴더> <번호,번호…> <너비>x<높이> <초> <결과 폴더> [창]`
//! 앱은 `mephistopheles --exe fakegame.exe --folder <시험용 폴더> --visible --tray --offline`으로 켠다.
//! 화면마다 `<초>`만큼 보여 주고, 넘기기 직전에 창 자리의 화면을 결과 폴더에 저장한다.
//! 창으로 들어온 클릭은 `clicks.txt`에 적는다 (표시가 클릭을 통과시키는지 본다).

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};

use platform::gdi::{self, Canvas};
use platform::{Frame, image, window};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, HALFTONE, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    SetStretchBltMode, StretchBlt,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

struct Show {
    files: Vec<PathBuf>,
    at: usize,
    picture: Canvas,
    out: PathBuf,
}

thread_local! {
    static SHOW: RefCell<Option<Show>> = const { RefCell::new(None) };
}

fn load(path: &Path, (w, h): (i32, i32)) -> Canvas {
    let frame: Frame = image::read(path).unwrap();
    let full = Canvas::from_frame(&frame).unwrap();
    let canvas = Canvas::new(w, h).unwrap();
    let (fw, fh) = full.size();
    // 게임처럼 가로에 맞추고 위아래는 가운데를 기준으로 자르거나 검게 둔다.
    let tall = w * fh / fw;
    unsafe {
        SetStretchBltMode(canvas.dc(), HALFTONE);
        let y = (h - tall) / 2;
        let _ = StretchBlt(
            canvas.dc(),
            0,
            y,
            w,
            tall,
            Some(full.dc()),
            0,
            0,
            fw,
            fh,
            SRCCOPY,
        );
    }
    canvas
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            SHOW.with_borrow(|s| {
                if let Some(s) = s {
                    let (w, h) = s.picture.size();
                    let from = Some(s.picture.dc());
                    let _ = unsafe { BitBlt(dc, 0, 0, w, h, from, 0, 0, SRCCOPY) };
                }
            });
            let _ = unsafe { EndPaint(hwnd, &ps) };
        }
        WM_TIMER => {
            let area = window::client_area(hwnd).unwrap();
            let shot = gdi::capture(area).unwrap();
            SHOW.with_borrow_mut(|s| {
                let s = s.as_mut().unwrap();
                let name = s.files[s.at].file_stem().unwrap().to_string_lossy()[..4].to_owned();
                let path = s.out.join(format!("{:02} {name}.png", s.at));
                image::write_png(&path, shot).unwrap();
                s.at += 1;
                match s.files.get(s.at) {
                    Some(f) => s.picture = load(f, (area.width, area.height)),
                    None => unsafe { PostQuitMessage(0) },
                }
            });
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
        WM_LBUTTONDOWN => SHOW.with_borrow(|s| {
            let s = s.as_ref().unwrap();
            let mut log = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(s.out.join("clicks.txt"))
                .unwrap();
            let (x, y) = (lp.0 as i16, (lp.0 >> 16) as i16);
            writeln!(log, "{} {x} {y}", s.at).unwrap();
        }),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, message, wp, lp) },
    }
    LRESULT(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (w, h) = args[2].split_once('x').unwrap();
    let (w, h): (i32, i32) = (w.parse().unwrap(), h.parse().unwrap());
    let seconds: f32 = args[3].parse().unwrap();
    let out = PathBuf::from(&args[4]);
    std::fs::create_dir_all(&out).unwrap();
    let all: Vec<PathBuf> = std::fs::read_dir(&args[0])
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    let find = |id: &str| {
        let hit = |p: &&PathBuf| p.file_name().unwrap().to_string_lossy().starts_with(id);
        all.iter().find(hit).unwrap().clone()
    };
    let files: Vec<PathBuf> = args[1].split(',').map(find).collect();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let picture = load(&files[0], (w, h));
        SHOW.set(Some(Show {
            files,
            at: 0,
            picture,
            out,
        }));
        let instance = GetModuleHandleW(None).unwrap().into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: w!("fakegame"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let framed = args.get(5).is_some();
        let style = if framed {
            WS_OVERLAPPEDWINDOW
        } else {
            WS_POPUP
        } | WS_VISIBLE;
        let extra = WINDOW_EX_STYLE(0);
        let hwnd = CreateWindowExW(
            extra,
            class.lpszClassName,
            w!("fakegame"),
            style,
            0,
            0,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )
        .unwrap();
        let area = window::client_area(hwnd).unwrap();
        SHOW.with_borrow_mut(|s| {
            let s = s.as_mut().unwrap();
            s.picture = load(&s.files[0], (area.width, area.height));
        });
        let _ = SetForegroundWindow(hwnd);
        SetTimer(Some(hwnd), 1, (seconds * 1000.0) as u32, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}
