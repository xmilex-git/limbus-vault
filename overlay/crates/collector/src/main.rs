//! 거울 던전 화면 수집 도구.
//!
//! 게임 창이 앞에 있을 때만, 처음 보는 화면이 떠서 멈추면 원본 크기 PNG로 저장한다.
//! 그림은 이 PC에만 남는다. 네트워크 기능이 없다.
#![windows_subsystem = "windows"]

mod options;
mod store;
mod tray;

use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};

use platform::gdi::{self, Canvas};
use platform::window::{self, Area};
use platform::{Frame, wgc};
use vision::change::{Reason, THUMB_H, THUMB_W, Thumb, Watcher};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_F9,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_SYSTEM_FOREGROUND,
    GetForegroundWindow, GetMessageW, KillTimer, MB_ICONERROR, MB_ICONINFORMATION, MSG,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, WINDOW_EX_STYLE,
    WINEVENT_OUTOFCONTEXT, WM_APP, WM_DESTROY, WM_HOTKEY, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use options::Options;
use store::Store;

const TITLE: PCWSTR = w!("거울 던전 화면 수집");
const POLL_MS: u32 = 500;
/// 캡처가 실패하면 이만큼 쉬었다가 다시 한다. 실패할 때마다 그래픽 장치를 만드는 걸 막는다.
const RETRY_MS: u64 = 5_000;
const TIMER: usize = 1;
const HOTKEY: i32 = 1;
const WM_FOREGROUND: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;

static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static COLLECTOR: RefCell<Option<Collector>> = const { RefCell::new(None) };
}

struct Collector {
    options: Options,
    store: Store,
    watcher: Watcher,
    /// 게임이 앞에 있는 동안만 있다.
    active: Option<Active>,
    paused: bool,
    last_size: Option<(i32, i32)>,
    retry_after: u64,
}

struct Active {
    game: HWND,
    thumbnail: Canvas,
}

impl Collector {
    /// 앞에 있는 창이 바뀌었다. 게임이 아니면 타이머까지 꺼서 아무 일도 하지 않는다.
    fn refresh_focus(&mut self, main: HWND) {
        let game = if self.paused {
            None
        } else if self.options.ignore_focus {
            window::find(&self.options.exe)
        } else {
            Some(unsafe { GetForegroundWindow() })
                .filter(|w| !w.is_invalid() && window::belongs_to(*w, &self.options.exe))
        };
        if game == self.active.as_ref().map(|a| a.game) {
            return;
        }
        self.watcher.interrupt();
        self.active = game.and_then(|game| {
            let thumbnail = Canvas::new(THUMB_W as i32, THUMB_H as i32).ok()?;
            Some(Active { game, thumbnail })
        });
        unsafe {
            if self.active.is_some() {
                SetTimer(Some(main), TIMER, POLL_MS, None);
            } else {
                let _ = KillTimer(Some(main), TIMER);
            }
        }
    }

    fn tick(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        let Some(area) = window::client_area(active.game) else {
            self.watcher.interrupt();
            return;
        };
        if self.last_size.replace((area.width, area.height)) != Some((area.width, area.height)) {
            self.watcher.forget_saved();
        }
        let Ok(pixels) = active.thumbnail.grab(area) else {
            return;
        };
        let thumb = Thumb::from_bgra(pixels);
        let now = unsafe { GetTickCount64() };
        let Some(reason) = self.watcher.observe(thumb, now) else {
            return;
        };
        if now < self.retry_after {
            return;
        }
        let label = match reason {
            Reason::Settled => "auto",
            Reason::Moving => "moving",
        };
        let game = active.game;
        let done = match best_capture(game, area) {
            Capture::Got(frame, method) => self.store.save(frame, label, method),
            // 정말 검은 화면이거나 두 방식 모두 막힌 경우. 같은 화면을 계속 다시 찍지 않는다.
            Capture::Blank => self.store.note("검은 화면이라 저장하지 않음"),
            Capture::Failed(why) => {
                self.store.note(&why);
                false
            }
        };
        if done {
            self.watcher.mark_saved(thumb);
        } else {
            self.retry_after = now + RETRY_MS;
        }
    }

    /// 단축키. 두 캡처 방식을 모두 저장해서 어느 쪽이 되는지 비교할 수 있게 한다.
    fn save_now(&mut self) -> bool {
        let Some(game) = self.active.as_ref().map(|a| a.game) else {
            return false;
        };
        let Some(area) = window::client_area(game) else {
            return false;
        };
        let mut saved = false;
        match wgc::capture(game, area) {
            Ok(frame) => saved |= self.save_or_note_blank(frame, "wgc"),
            Err(e) => {
                self.store.note(&format!("wgc 실패: {e}"));
            }
        }
        if window::is_covered(game, area) {
            self.store.note("gdi 건너뜀: 다른 창이 겹쳐 있음");
        } else {
            match gdi::capture(area) {
                Ok(frame) => saved |= self.save_or_note_blank(frame, "gdi"),
                Err(e) => {
                    self.store.note(&format!("gdi 실패: {e}"));
                }
            }
        }
        saved
    }

    fn save_or_note_blank(&mut self, frame: Frame, method: &str) -> bool {
        if frame.is_blank() {
            self.store.note(&format!("{method}: 검은 화면"));
            return false;
        }
        self.store.save(frame, "manual", method)
    }
}

enum Capture {
    Got(Frame, &'static str),
    Blank,
    Failed(String),
}

/// 창만 찍는 방식을 먼저 쓴다. 안 되면 화면에서 복사하되, 남의 창이 겹쳐 있으면 찍지 않는다.
fn best_capture(game: HWND, area: Area) -> Capture {
    let first = match wgc::capture(game, area) {
        Ok(frame) if !frame.is_blank() => return Capture::Got(frame, "wgc"),
        Ok(_) => None,
        Err(e) => Some(format!("wgc 실패: {e}")),
    };
    if window::is_covered(game, area) {
        return Capture::Failed(
            first.unwrap_or_else(|| "wgc 검은 화면".into()) + ", 다른 창이 겹쳐 있음",
        );
    }
    match gdi::capture(area) {
        Ok(frame) if !frame.is_blank() => Capture::Got(frame, "gdi"),
        Ok(_) => Capture::Blank,
        Err(e) => Capture::Failed(format!(
            "{}gdi 실패: {e}",
            first.map_or(String::new(), |f| f + ", ")
        )),
    }
}

fn with_collector<R>(f: impl FnOnce(&mut Collector) -> R) -> Option<R> {
    // 메뉴나 메시지 상자가 떠 있는 동안 메시지가 다시 들어올 수 있다. 그때는 건너뛴다.
    COLLECTOR.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
}

unsafe extern "system" fn on_foreground(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let main = HWND(MAIN_WINDOW.load(Ordering::Relaxed) as *mut _);
    let _ = unsafe { PostMessageW(Some(main), WM_FOREGROUND, WPARAM(0), LPARAM(0)) };
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TIMER => {
            with_collector(Collector::tick);
        }
        WM_FOREGROUND => {
            with_collector(|c| c.refresh_focus(hwnd));
        }
        WM_HOTKEY => {
            let saved = with_collector(Collector::save_now).unwrap_or(false);
            tray::beep(saved);
        }
        WM_TRAY => {
            if tray::wants_menu(lparam) {
                let state = with_collector(|c| (c.store.summary(), c.paused));
                if let Some((summary, paused)) = state {
                    match tray::show_menu(hwnd, &summary, paused) {
                        Some(tray::Command::TogglePause) => {
                            with_collector(|c| {
                                c.paused = !c.paused;
                                c.refresh_focus(hwnd);
                            });
                        }
                        Some(tray::Command::OpenFolder) => {
                            if let Some(dir) = with_collector(|c| c.store.dir().to_owned()) {
                                tray::open_folder(&dir);
                            }
                        }
                        Some(tray::Command::Quit) => unsafe { PostQuitMessage(0) },
                        None => {}
                    }
                }
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn run() -> Result<()> {
    let options = Options::parse(std::env::args().skip(1));
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let _single = CreateMutexW(None, true, w!("Local\\limbus-vault-collector"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            MessageBoxW(
                None,
                w!("이미 실행 중. 작업 표시줄 오른쪽 아이콘 확인."),
                TITLE,
                MB_ICONINFORMATION,
            );
            return Ok(());
        }

        let store = Store::create(&options.out)?;
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("limbus-vault-collector"),
            ..Default::default()
        };
        RegisterClassW(&class);
        // 보이지 않는 창. 알림 아이콘, 단축키, 타이머의 메시지를 받는다.
        let main = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class.lpszClassName,
            TITLE,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        MAIN_WINDOW.store(main.0 as isize, Ordering::Relaxed);

        let hotkey = RegisterHotKey(
            Some(main),
            HOTKEY,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            VK_F9.0.into(),
        )
        .is_ok();
        let _icon = tray::Icon::add(main, WM_TRAY, hotkey);
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );

        COLLECTOR.with(|c| {
            *c.borrow_mut() = Some(Collector {
                options,
                store,
                watcher: Watcher::default(),
                active: None,
                paused: false,
                last_size: None,
                retry_after: 0,
            });
        });
        with_collector(|c| c.refresh_focus(main));

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        let text = HSTRING::from(format!("시작 실패.\n{e}"));
        unsafe { MessageBoxW(None, &text, TITLE, MB_ICONERROR) };
    }
}
