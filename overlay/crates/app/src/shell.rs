//! 창과 메시지. 모든 것이 화면 스레드 하나에서 돈다.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use app::eye::{self, News, Order};
use app::hoops::Hoops;
use app::reader::Reader;
use app::settings::{Hotkey, MOD_ALT, MOD_CONTROL, MOD_SHIFT};
use app::state::{State, Status};
use app::supply::{self, Fresh, RELEASES, Supply};
use app::ui::{Act, Page, Ui};
use app::{home, marks, panel};
use guide::store::{Memory, Sqlite, Store};
use platform::gdi::Canvas;
use platform::glass::{Glass, Pane};
use platform::layered;
use platform::paint::{Painter, Rect};
use platform::window;
use platform::{Area, Frame};
use vision::screen::Kind;
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmFlush, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture,
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, UnregisterHotKey, VK_CONTROL, VK_ESCAPE, VK_MENU,
    VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::tray;

const CLASS: PCWSTR = w!("mephistopheles");
const OVERLAY: PCWSTR = w!("mephistopheles-overlay");
const HOME: PCWSTR = w!("mephistopheles-home");
const NAME: PCWSTR = w!("메피스토펠레스");

const WM_MAIL: u32 = WM_APP + 1;
const WM_FRONT: u32 = WM_APP + 2;
const WM_TRAY: u32 = WM_APP + 3;
const WM_OPEN: u32 = WM_APP + 4;
/// 본 창을 다시 그린다. 점마다 투명도가 있는 창에는 `WM_PAINT`가 안 온다.
const WM_DRAW: u32 = WM_APP + 5;
const HOTKEY: i32 = 1;
/// 도울 것이 없는 화면(전투, 로딩)이 이어지면 안내 띠를 치운다.
const QUIET: usize = 1;
const QUIET_MS: u32 = 1500;
const NOTICE: usize = 2;
const NOTICE_MS: u32 = 4000;
/// 게임이 켜지거나 꺼졌는지 보는 간격. 창을 옮겨 다닐 때는 바로 안다.
const CHECK: usize = 3;
const CHECK_MS: u32 = 2000;
/// 유리 고리를 한 장 더 그릴 때.
const SPIN: usize = 4;
/// 이만큼 움직여야 누른 것이 아니라 끈 것이다.
const DRAG: i32 = 6;

static MAIN: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// 다른 스레드가 보내는 것.
#[expect(clippy::large_enum_variant, reason = "한 번에 하나씩만 오간다")]
enum Mail {
    Eye(News),
    Data(Fresh),
    NewVersion(Option<String>),
}

/// 개발하면서 쓰는 것들. 보통은 아무것도 안 준다.
struct Options {
    exe: String,
    folder: Option<PathBuf>,
    /// 화면 갈무리에 오버레이가 찍히게 둔다.
    visible: bool,
    /// 본 창 없이 켠다.
    tray: bool,
    offline: bool,
}

impl Options {
    fn read(mut args: impl Iterator<Item = String>) -> Self {
        let mut o = Self {
            exe: "LimbusCompany.exe".into(),
            folder: None,
            visible: false,
            tray: false,
            offline: false,
        };
        while let Some(a) = args.next() {
            match a.as_str() {
                "--exe" => o.exe = args.next().unwrap_or_default(),
                "--folder" => o.folder = args.next().map(PathBuf::from),
                "--visible" => o.visible = true,
                "--tray" => o.tray = true,
                "--offline" => o.offline = true,
                _ => {}
            }
        }
        o
    }
}

/// 안내 띠 창의 상태.
#[derive(Default)]
struct Band {
    hot: Vec<(Rect, Act)>,
    scale: f32,
    at: (i32, i32),
    size: (i32, i32),
    mouse: Option<(f32, f32)>,
    press: Option<Press>,
    shown: bool,
}

struct Press {
    from: POINT,
    window: (i32, i32),
    act: Option<Act>,
    dragged: bool,
}

struct HomeWindow {
    hwnd: HWND,
    hot: Vec<(Rect, Act)>,
    mouse: Option<(f32, f32)>,
    pressed: Option<Act>,
    focus: Option<usize>,
    scroll: f32,
    tall: f32,
    /// 글과 단추. 유리와 따로 그려 두면 뒤만 바뀌었을 때 다시 안 그려도 된다.
    layer: Option<Canvas>,
    glass: Option<Behind>,
    /// 지금 스크린샷에 나온다. 이때 뒤를 뜨면 우리 창이 찍힌다.
    exposed: bool,
    /// 뒤를 볼 수 없는 옛 Windows.
    solid: bool,
    /// 지금 그려진 쪽. 바뀌면 맨 위로 올린다.
    showing: (Page, Option<usize>, bool),
    /// 그리라고 이미 알렸다.
    dirty: bool,
    /// 펼쳐 둔 공략 글. `painter`의 색과 그림을 쓰므로 같이 버려야 한다.
    reader: Option<Reader>,
}

/// 본 창 뒤의 화면과, 그것으로 만든 유리.
struct Behind {
    glass: Glass,
    /// 뒤 화면을 떠 오고, 다 그린 그림도 여기에 담는다.
    canvas: Canvas,
    /// 다음에 볼 때까지 (밀리초). 뒤가 그대로면 늘어난다.
    wait: u32,
}

/// 유리 뒤를 다시 볼 때를 알리는 타이머.
const LOOK: usize = 1;
const SOON: u32 = 80;
const LATER: u32 = 400;

struct App {
    state: State,
    options: Options,
    folder: PathBuf,
    main: HWND,
    marks: HWND,
    hoop_window: HWND,
    hoops: Option<Hoops>,
    /// 앱을 켠 때. 고리의 빛이 어디쯤 돌았는지 정한다.
    born: Instant,
    /// 고리를 움직여도 되는지. 우리 창이 갈무리에 찍히는 PC에서는 화면이 바뀐 것으로 읽힌다.
    lively: bool,
    /// 유리 고리에 비칠 게임 화면. 고리를 만들면 버린다.
    back: Option<Frame>,
    band_window: HWND,
    band: Band,
    home: Option<HomeWindow>,
    /// 그릴 일이 있는 동안만 있다. 그림과 글꼴을 들고 있어 몇 MB쯤 된다.
    painter: Option<Rc<Painter>>,
    orders: Sender<Order>,
    mail: Receiver<Mail>,
    post: Post,
    game: Option<HWND>,
    area: Area,
    /// 읽은 화면이 사라졌다. 표시를 내린다.
    gone: bool,
    /// 도울 것이 없는 화면이 이어지고 있다.
    quiet: bool,
    /// 단축키로 숨겼다.
    hidden: bool,
    /// 단축키로 불러냈다. 전투 중에도 보인다.
    peek: bool,
    tray: tray::Icon,
}

#[derive(Clone)]
struct Post(Sender<Mail>);

impl Post {
    fn send(&self, mail: Mail) {
        let main = HWND(MAIN.load(Ordering::Relaxed) as *mut _);
        if self.0.send(mail).is_ok() {
            let _ = unsafe { PostMessageW(Some(main), WM_MAIL, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// 앱을 빌려 쓴다. 앱이 창을 움직이는 동안 다시 들어온 메시지면 `None`이고, 그때는 Windows의
/// 기본 처리에 맡기면 된다.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

impl HomeWindow {
    /// 창 뒤의 화면을 뜬다. 바뀐 것이 없으면 거짓.
    fn look(&mut self) -> bool {
        let Some(area) = window::client_area(self.hwnd) else {
            return false;
        };
        if self.exposed {
            let _ = layered::hide_from_capture(self.hwnd);
            self.exposed = false;
            // 숨긴 것이 화면에 반영된 다음에 떠야 우리 창이 안 들어간다.
            for _ in 0..2 {
                let _ = unsafe { DwmFlush() };
            }
        }
        let Some(b) = &mut self.glass else {
            return false;
        };
        (area.width, area.height) == b.canvas.size()
            && b.canvas.grab(area).is_ok_and(|p| b.glass.look(p))
    }

    /// 곧 다시 그린다. 여러 번 불러도 한 번만 그린다.
    fn redraw(&mut self) {
        if !std::mem::replace(&mut self.dirty, true) {
            let _ = unsafe { PostMessageW(Some(self.hwnd), WM_DRAW, WPARAM(0), LPARAM(0)) };
        }
    }

    /// 유리 위에 글과 단추를 얹어 창에 올린다.
    fn show(&mut self) {
        let Some(layer) = &mut self.layer else { return };
        let done = match &mut self.glass {
            Some(b) if b.canvas.size() == layer.size() => {
                b.glass.paint(layer.pixels(), b.canvas.pixels());
                &b.canvas
            }
            _ => &*layer,
        };
        // 그리는 사이에 크기가 바뀌었으면 곧 새 크기로 다시 그린다.
        if let Some(area) = window::client_area(self.hwnd)
            && (area.width, area.height) == done.size()
        {
            let _ = layered::show(self.hwnd, done, area.x, area.y);
        }
    }
}

impl App {
    fn painter(&mut self) -> Option<Rc<Painter>> {
        if self.painter.is_none() {
            self.painter = Painter::new().ok().map(Rc::new);
        }
        self.painter.clone()
    }

    /// 게임을 하는 중인지. 게임이 켜져 있어도 다른 창을 쓰고 있으면 거짓이다.
    fn playing(&self) -> bool {
        self.game == Some(unsafe { GetForegroundWindow() })
    }

    /// 앞에 있는 창이 바뀌었거나, 게임이 아직 있는지 볼 때가 됐다.
    fn front(&mut self) {
        let front = unsafe { GetForegroundWindow() };
        let exe = &self.options.exe;
        let alive = |w: &HWND| unsafe { IsWindow(Some(*w)) }.as_bool();
        let game = Some(front)
            .filter(|w| window::belongs_to(*w, exe) && window::client_area(*w).is_some())
            .or(self.game.filter(alive))
            .or_else(|| window::find(exe));
        if game == self.game {
            // 최소화하면 같이 사라지고, 다시 펴면 같이 나온다.
            let area = game.and_then(window::client_area).unwrap_or_default();
            if (area.width == 0) != (self.area.width == 0) {
                self.area = area;
                self.gone = true;
                self.draw();
            }
            self.stack();
            return;
        }
        self.game = game;
        self.gone = true;
        self.quiet = true;
        self.band.mouse = None;
        self.band.press = None;
        self.state.rest();
        match game {
            Some(g) => {
                self.area = window::client_area(g).unwrap_or_default();
                if self.state.status == Status::Waiting {
                    self.state.status = Status::Watching;
                }
                let _ = self.orders.send(Order::Watch {
                    game: g.0 as isize,
                    keen: false,
                });
            }
            None => {
                self.peek = false;
                let _ = self.orders.send(Order::Rest);
            }
        }
        self.draw();
        if game.is_none() && self.home.is_none() {
            self.painter = None;
        }
    }

    /// 표시와 띠를 게임 바로 위에 둔다. 게임을 하는 중이면 맨 위에, 다른 창을 쓰는 중이면
    /// 그 창보다는 아래에 둬서 게임과 한 몸처럼 보이게 한다.
    fn stack(&self) {
        for w in [self.hoop_window, self.marks, self.band_window] {
            if unsafe { IsWindowVisible(w) }.as_bool() {
                self.place(w);
            }
        }
    }

    fn place(&self, hwnd: HWND) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let put = |after: HWND| {
            let _ = unsafe { SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, flags) };
        };
        if self.playing() {
            return put(HWND_TOPMOST);
        }
        put(HWND_NOTOPMOST);
        put(self.game.and_then(window::just_above).unwrap_or(HWND_TOP));
    }

    /// 초점을 뺏지 않고 보이거나 숨긴다.
    fn show(&self, hwnd: HWND, shown: bool) {
        if shown {
            self.place(hwnd);
        } else if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
    }

    fn open_mail(&mut self) {
        while let Ok(mail) = self.mail.try_recv() {
            match mail {
                Mail::Eye(news) => self.hear(news),
                Mail::Data(fresh) => self.data(fresh),
                Mail::NewVersion(v) => {
                    if let Some(v) = &v {
                        let text = format!("새 버전 {v} 나옴. 설정에서 다운로드 가능");
                        self.tray.say(app::NAME, &text);
                    }
                    self.state.new_version = v;
                }
            }
        }
        self.draw();
    }

    fn hear(&mut self, news: News) {
        // 게임이 뒤로 간 다음 도착한 소식은 버린다.
        if self.game.is_none() && !matches!(news, News::NoReader) {
            return;
        }
        match news {
            News::Seen { screen, area, back } => {
                self.back = back;
                self.area = area;
                self.gone = false;
                let kind = screen.kind;
                if self.state.seen(screen) {
                    let _ = self.orders.send(Order::Again);
                }
                unsafe {
                    if kind == Kind::Other {
                        SetTimer(Some(self.main), QUIET, QUIET_MS, None);
                    } else {
                        let _ = KillTimer(Some(self.main), QUIET);
                        self.quiet = false;
                        self.peek = false;
                    }
                }
            }
            News::Gone => self.gone = true,
            News::Pressed(x, y) => {
                // 우리 패널을 누른 것은 게임을 누른 것이 아니다.
                let at = POINT {
                    x: x + self.area.x,
                    y: y + self.area.y,
                };
                let ours = self.band.shown && unsafe { WindowFromPoint(at) } == self.band_window;
                if !ours && self.state.pressed(x, y) {
                    self.gone = true;
                    let _ = self.orders.send(Order::Leaving);
                }
            }
            News::Moved(area) => {
                self.area = area;
                self.gone = true;
            }
            News::Picture(Some(frame)) if self.state.screen.is_some() => {
                self.state.start_fix(frame);
            }
            News::Picture(_) => self.state.say("화면 캡처 실패"),
            News::NoReader => {
                self.state.status = Status::NoReader;
                self.tray.say(
                    "글자 인식 불가",
                    "Windows에 한국어 글자 읽기(OCR)가 없음. 앱 설정에서 해결 방법 확인",
                );
            }
        }
    }

    fn look_for_data(&mut self) {
        if self.options.offline {
            self.state.news = "오프라인으로 실행함".into();
            return;
        }
        self.state.news = "새 데이터 확인 중".into();
        let (now, post) = (self.state.supply.clone(), self.post.clone());
        std::thread::spawn(move || {
            post.send(Mail::Data(supply::fetch(&now)));
            drop(now);
            post.send(Mail::NewVersion(supply::newer_app()));
        });
    }

    fn data(&mut self, fresh: Fresh) {
        self.state.news = match fresh {
            Fresh::Same => "최신 데이터".into(),
            Fresh::NeedsNewApp => "새 데이터는 새 앱 버전 필요. 앱 업데이트 권장".into(),
            Fresh::Failed(why) => format!("새 데이터 받기 실패. 기존 데이터 사용함 ({why})"),
            Fresh::New(got) => {
                let kept = supply::keep(self.state.store(), &got);
                let _ = self.orders.send(Order::Supply(got.supply.clone()));
                self.state.swap(got.supply);
                self.gone = true;
                // 그림 번호가 달라졌을 수 있다.
                if let Some(h) = &mut self.home {
                    h.reader = None;
                }
                self.painter = None;
                match kept {
                    Ok(()) => "새 데이터 받음".into(),
                    Err(_) => "새 데이터 받음. 저장은 실패".into(),
                }
            }
        };
    }

    /// 누른 것을 한다.
    fn perform(&mut self, act: Act) {
        let capturing = self.state.capturing;
        if let Some(act) = self.state.act(act) {
            match act {
                Act::OpenHome => self.open_home(),
                Act::Misread => {
                    let _ = self.orders.send(Order::Picture);
                }
                Act::ChangeKey => {
                    self.state.capturing = !capturing;
                    let _ = unsafe { UnregisterHotKey(Some(self.main), HOTKEY) };
                }
                Act::Update => self.look_for_data(),
                Act::OpenReleases => open(RELEASES),
                Act::OpenFolder => open(&self.folder.to_string_lossy()),
                Act::Jump(n) => {
                    if let Some(h) = &mut self.home
                        && let Some(y) = h.reader.as_ref().and_then(|r| r.head(n.into()))
                    {
                        h.scroll = y;
                    }
                }
                Act::Browse(link) => {
                    let reader = self.home.as_ref().and_then(|h| h.reader.as_ref());
                    if let Some(url) = reader.and_then(|r| r.address(link)) {
                        open(url);
                    }
                }
                Act::Minimise => {
                    if let Some(h) = &self.home {
                        let _ = unsafe { ShowWindow(h.hwnd, SW_MINIMIZE) };
                    }
                }
                Act::Close if self.state.settings.stay => self.close_home(),
                Act::Close => unsafe { PostQuitMessage(0) },
                Act::Quit => unsafe { PostQuitMessage(0) },
                _ => {}
            }
        }
        if capturing && !self.state.capturing {
            self.listen_hotkey();
        }
        if act == Act::Pin {
            self.pin_home();
        }
        if act == Act::ShowCapture {
            self.refresh_home(true);
        }
        self.draw();
    }

    fn listen_hotkey(&mut self) {
        let Hotkey { mods, key } = self.state.settings.hotkey;
        let ok = unsafe {
            let _ = UnregisterHotKey(Some(self.main), HOTKEY);
            let mods = HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT;
            RegisterHotKey(Some(self.main), HOTKEY, mods, key).is_ok()
        };
        if !ok {
            let key = self.state.settings.hotkey.label();
            self.state.say(format!("{key}: 다른 프로그램이 사용 중"));
        }
    }

    fn hotkey(&mut self) {
        if self.game.is_none() {
            self.open_home();
        } else if self.band.shown {
            self.hidden = true;
            self.peek = false;
            self.state.open = false;
        } else {
            self.hidden = false;
            self.peek = true;
        }
        self.draw();
    }

    fn draw(&mut self) {
        // 아래에 깔리는 것부터.
        self.draw_hoop();
        self.draw_marks();
        self.draw_band();
        if let Some(h) = &mut self.home {
            h.redraw();
        }
        if self.state.notice.is_some() {
            unsafe { SetTimer(Some(self.main), NOTICE, NOTICE_MS, None) };
        }
    }

    /// 유리 고리를 만들거나 치운다. 움직이는 것은 타이머가 한다.
    fn draw_hoop(&mut self) {
        let shown = self.game.is_some() && !self.gone && self.state.settings.marks;
        let game = (self.area.width, self.area.height);
        let tips = self.state.tips.as_ref().filter(|_| shown);
        let places = tips.map_or(Vec::new(), |t| marks::hoops(t, game));
        let back = self.back.take();
        if !self.hoops.as_ref().is_some_and(|h| h.is_at(&places)) {
            self.hoops = Hoops::new(places, game);
            if self.hoops.is_some() && back.is_none() {
                // 공략을 바꿔 자리만 옮겨졌다. 비칠 그림을 다시 달라고 한다.
                let _ = self.orders.send(Order::Again);
            }
        }
        let Some(h) = &mut self.hoops else {
            let _ = unsafe { KillTimer(Some(self.main), SPIN) };
            return self.show(self.hoop_window, false);
        };
        if let Some(frame) = back {
            h.set_back(&frame);
        }
        let pace = h.pace();
        let drawn = self.turn_hoops().is_some();
        self.show(self.hoop_window, drawn);
        if drawn && self.lively && window::likes_motion() {
            unsafe { SetTimer(Some(self.main), SPIN, pace, None) };
        }
    }

    /// 고리들을 지금 모습으로 그려 창에 올린다.
    fn turn_hoops(&mut self) -> Option<()> {
        let h = self.hoops.as_mut()?;
        let (x, y) = (self.area.x + h.area.x, self.area.y + h.area.y);
        let canvas = h.paint(self.born.elapsed().as_secs_f32());
        layered::show(self.hoop_window, canvas, x, y).ok()
    }

    fn draw_marks(&mut self) {
        let shown = self.game.is_some() && !self.gone && self.state.settings.marks;
        let game = (self.area.width, self.area.height);
        let painter = self.painter();
        let drawn = shown.then_some(()).and_then(|()| {
            let tips = self.state.tips.as_ref()?;
            let plan = marks::plan(tips, game)?;
            let canvas = Canvas::new(plan.area.width, plan.area.height).ok()?;
            let icons = &self.state.supply.icons;
            painter?
                .draw(&canvas, plan.scale(), |pen| {
                    plan.paint(&Ui::new(pen, icons, None), tips, self.state.data());
                })
                .ok()?;
            let (x, y) = (self.area.x + plan.area.x, self.area.y + plan.area.y);
            layered::show(self.marks, &canvas, x, y).ok()
        });
        self.show(self.marks, drawn.is_some());
    }

    fn draw_band(&mut self) {
        let wanted = !self.hidden
            && (self.peek || self.state.settings.panel && (!self.quiet || self.state.open));
        let shown =
            self.game.is_some() && self.area.width > 0 && wanted && self.paint_band().is_some();
        self.band.shown = shown;
        self.show(self.band_window, shown);
    }

    fn paint_band(&mut self) -> Option<()> {
        let painter = self.painter()?;
        let game = (self.area.width, self.area.height);
        let s = marks::scale(game.0);
        let view = self.state.view();
        let icons = &self.state.supply.icons;
        let mouse = self.band.mouse;
        let mut hot = Vec::new();
        let mut paint = |canvas: &Canvas, size| {
            let drawn = painter.draw(canvas, s, |pen| {
                let mut ui = Ui::new(pen, icons, mouse);
                let size = panel::paint(&mut ui, &view, size);
                hot = ui.hot;
                size
            });
            drawn.ok()
        };
        // 크기를 알아야 그릴 자리를 잡는다. 먼저 한 점짜리에 그려 재 본다.
        let (w, h) = paint(&Canvas::new(1, 1).ok()?, None)?;
        let canvas = Canvas::new((w * s).ceil() as i32, (h * s).ceil() as i32).ok()?;
        paint(&canvas, Some((w, h)))?;

        let size = canvas.size();
        let (x, y) = view.place(game, size);
        let moved = self.state.settings.moved;
        let shift = |v: i32, by: f32, room: i32, size: i32| {
            (v + (by * game.0 as f32) as i32).clamp(0, (room - size).max(0))
        };
        let mut at = (
            self.area.x + shift(x, moved.0, game.0, size.0),
            self.area.y + shift(y, moved.1, game.1, size.1),
        );
        // 끄는 중에는 손을 따라간다.
        if self.band.press.as_ref().is_some_and(|p| p.dragged) {
            at = self.band.at;
        }
        layered::show(self.band_window, &canvas, at.0, at.1).ok()?;
        self.band.hot = hot;
        self.band.scale = s;
        self.band.size = size;
        self.band.at = at;
        Some(())
    }

    /// 안내 띠 위의 마우스.
    fn band_mouse(&mut self, message: u32, lparam: LPARAM) {
        let at = point(lparam);
        let here = (at.0 / self.band.scale, at.1 / self.band.scale);
        let mut cursor = POINT::default();
        let _ = unsafe { GetCursorPos(&mut cursor) };
        match message {
            WM_LBUTTONDOWN => {
                self.band.press = Some(Press {
                    from: cursor,
                    window: self.band.at,
                    act: Ui::hit(&self.band.hot, here),
                    dragged: false,
                });
                unsafe { SetCapture(self.band_window) };
            }
            WM_MOUSEMOVE => {
                if let Some(p) = &mut self.band.press {
                    let (dx, dy) = (cursor.x - p.from.x, cursor.y - p.from.y);
                    p.dragged |= dx.abs().max(dy.abs()) >= DRAG;
                    if p.dragged {
                        self.band.at = (p.window.0 + dx, p.window.1 + dy);
                        let (x, y) = self.band.at;
                        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
                        let _ = unsafe { SetWindowPos(self.band_window, None, x, y, 0, 0, flags) };
                    }
                    return;
                }
                let before = self.band.mouse.and_then(|m| spot(&self.band.hot, m));
                if self.band.mouse.is_none() {
                    watch_leaving(self.band_window);
                }
                self.band.mouse = Some(here);
                if before != spot(&self.band.hot, here) {
                    self.draw_band();
                }
            }
            WM_LBUTTONUP => {
                let Some(p) = self.band.press.take() else {
                    return;
                };
                let _ = unsafe { ReleaseCapture() };
                if p.dragged {
                    let by = |to: i32, from: i32| (to - from) as f32 / self.area.width as f32;
                    let (dx, dy) = (
                        by(self.band.at.0, p.window.0),
                        by(self.band.at.1, p.window.1),
                    );
                    self.state.change_settings(|s| {
                        s.moved = (
                            (s.moved.0 + dx).clamp(-1.0, 1.0),
                            (s.moved.1 + dy).clamp(-1.0, 1.0),
                        );
                    });
                    self.draw_band();
                } else if let Some(act) =
                    p.act.filter(|a| Ui::hit(&self.band.hot, here) == Some(*a))
                {
                    self.perform(act);
                }
            }
            _ => {
                self.band.mouse = None;
                self.draw_band();
            }
        }
    }

    fn open_home(&mut self) {
        if let Some(h) = &self.home {
            unsafe {
                let _ = ShowWindow(h.hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(h.hwnd);
            }
            return;
        }
        if let Ok(hwnd) = create_home(self.state.settings.window) {
            let solid = layered::hide_from_capture(hwnd).is_err();
            self.home = Some(HomeWindow {
                hwnd,
                hot: Vec::new(),
                mouse: None,
                pressed: None,
                focus: None,
                scroll: 0.0,
                tall: 0.0,
                layer: None,
                glass: None,
                exposed: false,
                solid,
                showing: (self.state.page, self.state.looking, self.state.reading),
                dirty: false,
                reader: None,
            });
            self.pin_home();
            self.paint_home();
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                SetTimer(Some(hwnd), LOOK, SOON, None);
            }
        }
    }

    /// 본 창을 다른 창보다 항상 위에 두거나, 보통 창처럼 둔다.
    fn pin_home(&self) {
        let Some(h) = &self.home else { return };
        let after = if self.state.settings.pinned {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(h.hwnd, Some(after), 0, 0, 0, 0, flags) };
    }

    /// 본 창의 자리와 크기를 적어 둔다. 프로그램이 갑자기 꺼져도 남게 때때로 부른다.
    fn remember_home(&mut self) {
        let Some(h) = &self.home else { return };
        let mut r = RECT::default();
        // 최소화한 창은 화면 밖에 있는 것으로 나온다.
        if unsafe { IsIconic(h.hwnd).as_bool() || GetWindowRect(h.hwnd, &mut r).is_err() } {
            return;
        }
        let now = Some(Area::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
        if self.state.settings.window != now {
            self.state.change_settings(|s| s.window = now);
        }
    }

    fn close_home(&mut self) {
        self.remember_home();
        if let Some(h) = self.home.take() {
            let _ = unsafe { DestroyWindow(h.hwnd) };
        }
        self.state.capturing = false;
        self.state.looking = None;
        self.state.zoom = None;
        self.listen_hotkey();
        if self.game.is_none() {
            self.painter = None;
        }
    }

    fn paint_home(&mut self) {
        let painter = self.painter();
        let Some(h) = &mut self.home else { return };
        h.dirty = false;
        if unsafe { IsIconic(h.hwnd) }.as_bool() {
            return;
        }
        let (w, height) = client_size(h.hwnd);
        let s = scale_of(h.hwnd);
        let size = (w as f32 / s, height as f32 / s);
        let showing = (self.state.page, self.state.looking, self.state.reading);
        if h.showing != showing {
            h.showing = showing;
            h.scroll = 0.0;
        }
        let fits = |c: &Canvas| c.size() == (w, height);
        if !h.layer.as_ref().is_some_and(fits) {
            h.layer = Canvas::new(w.max(1), height.max(1)).ok();
        }
        if let (Some(painter), Some(layer)) = (painter, &h.layer) {
            // 내용이 줄어 스크롤이 남으면 줄여서 한 번 더 그린다.
            for _ in 0..2 {
                let _ = painter.draw(layer, s, |pen| {
                    let mut ui = Ui::new(pen, &self.state.supply.icons, h.mouse);
                    ui.focus = h.focus;
                    ui.reader = h.reader.take();
                    home::paint(&mut ui, &self.state, size, h.scroll, h.solid);
                    h.tall = ui.tall;
                    h.hot = ui.hot;
                    h.reader = ui.reader;
                });
                let deepest = home::deepest(size, h.tall);
                if h.scroll <= deepest {
                    break;
                }
                h.scroll = deepest;
            }
        }
        if !h.solid && !h.glass.as_ref().is_some_and(|g| fits(&g.canvas)) {
            // 크기가 바뀌었다. 새 크기로 뒤를 본다.
            let panes = home::panes(size).map(|r| Pane {
                area: Rect::new(r.x * s, r.y * s, r.w * s, r.h * s),
                radius: home::RADIUS * s,
            });
            h.glass = Canvas::new(w.max(1), height.max(1))
                .ok()
                .map(|canvas| Behind {
                    glass: Glass::new((w, height), s, &panes),
                    canvas,
                    wait: SOON,
                });
            h.look();
            unsafe { SetTimer(Some(h.hwnd), LOOK, SOON, None) };
        }
        h.show();
    }

    /// 창 뒤를 다시 본다. `moved`면 바로, 아니면 타이머가 부른 것이다.
    fn refresh_home(&mut self, moved: bool) {
        let still = self.options.visible || self.state.settings.capture;
        let playing = self.playing();
        let Some(h) = &mut self.home else { return };
        if h.solid || h.glass.is_none() {
            return;
        }
        if still && !moved {
            // 다 옮겼다. 이제 스크린샷에 나와도 된다.
            h.exposed = layered::show_in_capture(h.hwnd).is_ok();
            let _ = unsafe { KillTimer(Some(h.hwnd), LOOK) };
            return;
        }
        let changed = h.look();
        if changed {
            h.show();
        }
        let front = unsafe { GetForegroundWindow() } == h.hwnd;
        let Some(behind) = &mut h.glass else { return };
        behind.wait = match (changed, front) {
            (_, false) => 2 * LATER,
            (true, true) => SOON,
            (false, true) => (behind.wait * 2).min(LATER),
        };
        unsafe {
            if playing {
                // 게임하는 동안에는 본 창에 아무것도 쓰지 않는다.
                let _ = KillTimer(Some(h.hwnd), LOOK);
            } else {
                SetTimer(Some(h.hwnd), LOOK, behind.wait, None);
            }
        }
    }

    /// 본 창의 마우스와 글쇠. 처리했으면 참.
    fn home_input(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        let Some(h) = &mut self.home else {
            return false;
        };
        let s = scale_of(h.hwnd);
        let at = point(lparam);
        let here = (at.0 / s, at.1 / s);
        let mut act = None;
        match message {
            WM_MOUSEMOVE => {
                if h.mouse.is_none() {
                    watch_leaving(h.hwnd);
                }
                // 눌리는 곳 사이를 움직이거나, 설명이 뜨는 그림 위를 지날 때만 다시 그린다.
                let before = h.mouse.and_then(|m| spot(&h.hot, m));
                let explains = matches!(self.state.page, Page::Run) || self.state.looking.is_some();
                h.mouse = Some(here);
                h.focus = None;
                if !explains && before == spot(&h.hot, here) {
                    return true;
                }
            }
            WM_MOUSELEAVE => h.mouse = None,
            WM_LBUTTONDOWN => h.pressed = Ui::hit(&h.hot, here),
            WM_LBUTTONUP => {
                let up = Ui::hit(&h.hot, here);
                act = h.pressed.take().filter(|a| up == Some(*a));
            }
            WM_MOUSEWHEEL => {
                let (w, height) = client_size(h.hwnd);
                let turned = (wparam.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
                let deepest = home::deepest((w as f32 / s, height as f32 / s), h.tall);
                if self.state.zoom.is_some() {
                    return true;
                }
                h.scroll = (h.scroll - turned * 84.0).clamp(0.0, deepest);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => return self.home_key(wparam.0 as u16),
            _ => return false,
        }
        match act {
            Some(act) => self.perform(act),
            None => h.redraw(),
        }
        true
    }

    fn home_key(&mut self, key: u16) -> bool {
        let down = |k: u16| unsafe { GetKeyState(k.into()) } < 0;
        if self.state.capturing {
            if key == VK_ESCAPE.0 {
                self.state.capturing = false;
            } else {
                let mut mods = 0;
                for (k, bit) in [
                    (VK_CONTROL, MOD_CONTROL),
                    (VK_MENU, MOD_ALT),
                    (VK_SHIFT, MOD_SHIFT),
                ] {
                    if down(k.0) {
                        mods |= bit;
                    }
                }
                let hotkey = Hotkey {
                    mods,
                    key: key.into(),
                };
                if !hotkey.usable() {
                    return true;
                }
                self.state.change_settings(|s| s.hotkey = hotkey);
                self.state.capturing = false;
            }
            self.listen_hotkey();
            self.draw();
            return true;
        }
        let Some(h) = &mut self.home else {
            return false;
        };
        let count = h.hot.len();
        match key {
            k if k == VK_TAB.0 && count > 0 => {
                let step = if down(VK_SHIFT.0) { count - 1 } else { 1 };
                h.focus = Some(h.focus.map_or(0, |f| (f + step) % count));
            }
            k if k == VK_RETURN.0 || k == VK_SPACE.0 => {
                if let Some((_, act)) = h.focus.and_then(|f| h.hot.get(f)).copied() {
                    self.perform(act);
                    return true;
                }
            }
            k if k == VK_ESCAPE.0 => {
                let act = match (self.state.zoom, self.state.looking) {
                    (Some(_), _) => Act::Unzoom,
                    (_, Some(_)) => Act::Page(Page::Guides),
                    // 앱까지 꺼질 수 있어 Esc로는 창을 닫지 않는다.
                    _ => return true,
                };
                self.perform(act);
                return true;
            }
            _ => return false,
        }
        self.draw();
        true
    }
}

/// 마우스가 몇 번째 자리 위에 있는지.
fn spot(hot: &[(Rect, Act)], at: (f32, f32)) -> Option<usize> {
    hot.iter().rposition(|(r, _)| r.contains(at))
}

fn point(lparam: LPARAM) -> (f32, f32) {
    let (x, y) = (lparam.0 as i16, (lparam.0 >> 16) as i16);
    (x.into(), y.into())
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut r) };
    (r.right, r.bottom)
}

fn scale_of(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0
}

fn watch_leaving(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        ..Default::default()
    };
    let _ = unsafe { TrackMouseEvent(&mut track) };
}

fn open(target: &str) {
    let target = HSTRING::from(target);
    let none = PCWSTR::null();
    unsafe { ShellExecuteW(None, w!("open"), &target, none, none, SW_SHOWNORMAL) };
}

fn now() -> String {
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

unsafe extern "system" fn on_front(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let main = HWND(MAIN.load(Ordering::Relaxed) as *mut _);
    let _ = unsafe { PostMessageW(Some(main), WM_FRONT, WPARAM(0), LPARAM(0)) };
}

unsafe extern "system" fn main_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MAIL => {
            with(App::open_mail);
        }
        WM_FRONT => {
            with(|a| {
                a.front();
                a.refresh_home(true);
            });
        }
        WM_OPEN => {
            with(App::open_home);
        }
        WM_HOTKEY => {
            with(App::hotkey);
        }
        WM_TIMER => {
            if wparam.0 == CHECK {
                with(App::remember_home);
                with(App::front);
                return LRESULT(0);
            }
            if wparam.0 == SPIN {
                // 다른 창을 쓰는 동안에는 멈춘다.
                with(|a| a.playing().then(|| a.turn_hoops()));
                return LRESULT(0);
            }
            let _ = unsafe { KillTimer(Some(hwnd), wparam.0) };
            with(|a| {
                match wparam.0 {
                    QUIET => a.quiet = true,
                    _ => a.state.notice = None,
                }
                a.draw();
            });
        }
        WM_TRAY => {
            // 메뉴가 떠 있는 동안 다른 메시지도 돌아야 해서 앱을 빌리지 않고 띄운다.
            if let Some(act) = tray::clicked(hwnd, lparam) {
                with(|a| a.perform(act));
            }
        }
        _ => {
            thread_local! {
                static RESTARTED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
            }
            if message == RESTARTED.with(|m| *m) {
                with(|a| a.tray.show());
            }
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
    }
    LRESULT(0)
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // 눌러도 게임이 앞에 남는다.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE
            if with(|a| a.band_mouse(message, lparam)).is_some() =>
        {
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

unsafe extern "system" fn home_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let default = || unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    match message {
        // 테두리와 제목 표시줄이 없다. 창 전체가 우리 그림이다.
        WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
        WM_NCPAINT => return LRESULT(0),
        // -1이면 Windows가 켜지고 꺼진 제목 표시줄을 그리지 않는다.
        WM_NCACTIVATE => return unsafe { DefWindowProcW(hwnd, message, wparam, LPARAM(-1)) },
        // 뚫린 곳은 여기까지 오지 않는다.
        WM_NCHITTEST => {
            let (x, y) = point(lparam);
            let mut at = POINT {
                x: x as i32,
                y: y as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut at) };
            let s = scale_of(hwnd);
            let here = (at.x as f32 / s, at.y as f32 / s);
            let on_button = with(|a| a.home.as_ref().and_then(|h| Ui::hit(&h.hot, here))).flatten();
            let (w, h) = client_size(hwnd);
            let edge = grip(here, (w as f32 / s, h as f32 / s));
            return LRESULT(match edge {
                Some(e) => e as isize,
                None if here.1 < home::CAPTION && on_button.is_none() => HTCAPTION as isize,
                None => HTCLIENT as isize,
            });
        }
        WM_GETMINMAXINFO => {
            let s = scale_of(hwnd);
            let info = lparam.0 as *mut MINMAXINFO;
            unsafe {
                (*info).ptMinTrackSize = POINT {
                    x: (home::SMALLEST.0 * s) as i32,
                    y: (home::SMALLEST.1 * s) as i32,
                };
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = unsafe { *(lparam.0 as *const RECT) };
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let _ = unsafe { SetWindowPos(hwnd, None, r.left, r.top, w, h, flags) };
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => {
            with(|a| a.home.as_mut().map(HomeWindow::redraw));
        }
        WM_MOVE => {
            with(|a| a.refresh_home(true));
        }
        WM_TIMER => {
            with(|a| a.refresh_home(false));
            return LRESULT(0);
        }
        WM_DRAW => {
            with(App::paint_home);
            return LRESULT(0);
        }
        WM_CLOSE => {
            with(|a| a.perform(Act::Close));
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL
        | WM_KEYDOWN | WM_SYSKEYDOWN
            if with(|a| a.home_input(message, wparam, lparam)) == Some(true) =>
        {
            return LRESULT(0);
        }
        _ => {}
    }
    default()
}

/// 잡아서 창 크기를 바꾸는 가장자리.
fn grip((x, y): (f32, f32), (w, h): (f32, f32)) -> Option<u32> {
    const EDGE: f32 = 6.0;
    /// 모서리는 둥글게 깎여 있어 넉넉히 잡는다.
    const CORNER: f32 = 18.0;
    let (left, right) = (x < CORNER, x >= w - CORNER);
    let (top, bottom) = (y < CORNER, y >= h - CORNER);
    let near = x < EDGE || y < EDGE || x >= w - EDGE || y >= h - EDGE;
    let corner = (left || right) && (top || bottom);
    if !near && !corner {
        return None;
    }
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        _ => HTBOTTOM,
    })
}

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

fn register(instance: HINSTANCE, name: PCWSTR, proc: Proc) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: name,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        hIcon: icon(instance),
        ..Default::default()
    };
    unsafe { RegisterClassW(&class) };
}

/// 실행 파일에 든 아이콘. 없으면 Windows 기본 아이콘.
fn icon(instance: HINSTANCE) -> HICON {
    let ours = PCWSTR(std::ptr::without_provenance(1));
    unsafe {
        LoadIconW(Some(instance), ours)
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

fn create(
    instance: HINSTANCE,
    class: PCWSTR,
    style: WINDOW_STYLE,
    extra: WINDOW_EX_STYLE,
) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            extra,
            class,
            NAME,
            style,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

/// 본 창을 만든다. 아직 안 보인다. `last`는 지난번에 있던 자리다.
fn create_home(last: Option<Area>) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        // `WS_THICKFRAME`이 있어야 가장자리를 끌어 크기를 바꿀 수 있다. 보이는 테두리와 그림자,
        // Windows 11의 둥근 네모는 아래에서 끈다.
        let style = WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX;
        let hwnd = create(instance, HOME, style, WS_EX_APPWINDOW | WS_EX_LAYERED)?;
        for (attribute, value) in [
            (DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED.0 as u32),
            (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32),
            (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
        ] {
            let _ = DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), 4);
        }
        let s = GetDpiForSystem().max(96) as f32 / 96.0;
        let (screen_w, screen_h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let w = ((home::SIZE.0 * s) as i32).min(screen_w - 40);
        let h = ((home::SIZE.1 * s) as i32).min(screen_h - 80);
        let (x, y) = ((screen_w - w) / 2, (screen_h - h) / 2);
        let flags = SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE;
        let (x, y, w, h) = last
            .filter(|a| on_screen(*a))
            .map_or((x, y, w, h), |a| (a.x, a.y, a.width, a.height));
        SetWindowPos(hwnd, None, x, y, w, h, flags)?;
        // 배율이 다른 모니터로 가면 Windows가 크기를 바꾼다. 원래 크기로 되돌린다.
        SetWindowPos(hwnd, None, x, y, w, h, flags)?;
        Ok(hwnd)
    }
}

/// 제목 줄이 지금 있는 모니터에 걸쳐 있는지. 모니터를 뗐으면 창을 끌어올 수 없다.
fn on_screen(a: Area) -> bool {
    let caption = RECT {
        left: a.x + a.width / 4,
        top: a.y,
        right: a.x + a.width * 3 / 4,
        bottom: a.y + 30,
    };
    !unsafe { MonitorFromRect(&caption, MONITOR_DEFAULTTONULL) }.is_invalid()
}

pub fn run() -> Result<()> {
    let options = Options::read(std::env::args().skip(1));
    unsafe {
        // 매니페스트에도 있다. 이미 정해졌으면 실패해도 된다.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let _single = CreateMutexW(None, true, w!("Local\\mephistopheles"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // 이미 켜져 있으면 그 앱의 본 창을 연다.
            if let Ok(first) = FindWindowW(CLASS, None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(first), WM_OPEN, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        let instance = GetModuleHandleW(None)?.into();
        register(instance, CLASS, main_proc);
        register(instance, OVERLAY, overlay_proc);
        register(instance, HOME, home_proc);
        let main = create(instance, CLASS, WS_POPUP, WINDOW_EX_STYLE(0))?;
        MAIN.store(main.0 as isize, Ordering::Relaxed);
        let over = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let hoop = create(instance, OVERLAY, WS_POPUP, over | WS_EX_TRANSPARENT)?;
        let marks = create(instance, OVERLAY, WS_POPUP, over | WS_EX_TRANSPARENT)?;
        let band = create(instance, OVERLAY, WS_POPUP, over)?;
        let hidden = !options.visible
            && [hoop, marks, band]
                .into_iter()
                .all(|w| layered::hide_from_capture(w).is_ok());

        let lively = hidden || options.visible;

        let folder = options.folder.clone().unwrap_or_else(|| {
            let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
            let folder = local.join("mephistopheles");
            // 이름이 「거던 길잡이」였을 때의 기록을 이어받는다.
            if !folder.exists() {
                let _ = std::fs::rename(local.join("geodeon"), &folder);
            }
            folder
        });
        let kept = Sqlite::open(&folder);
        let broken = kept.is_err();
        let store: Box<dyn Store> = match kept {
            Ok(db) => Box::new(db),
            Err(_) => Box::new(Memory::default()),
        };
        let supply = Supply::load(store.as_ref());
        let state = State::new(store, supply.clone(), now);

        let (tx, mail) = channel();
        let post = Post(tx);
        let news = post.clone();
        let orders = eye::start(supply, !hidden, move |n| news.send(Mail::Eye(n)));
        let tray = tray::Icon::add(main, WM_TRAY, icon(instance));
        let quiet = options.tray;
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                state,
                options,
                folder,
                main,
                marks,
                hoop_window: hoop,
                hoops: None,
                born: Instant::now(),
                lively,
                back: None,
                band_window: band,
                band: Band::default(),
                home: None,
                painter: None,
                orders,
                mail,
                post,
                game: None,
                area: Area::default(),
                gone: true,
                quiet: true,
                hidden: false,
                peek: false,
                tray,
            });
        });
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_front),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        with(|a| {
            if broken {
                a.state.say("저장 폴더 열기 실패. 이번 실행은 저장 안 됨");
            }
            a.listen_hotkey();
            a.look_for_data();
            if !quiet {
                a.open_home();
            }
            a.front();
            SetTimer(Some(a.main), CHECK, CHECK_MS, None);
        });

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        // 트레이 아이콘을 치운다.
        APP.with(|a| a.borrow_mut().take());
    }
    Ok(())
}
