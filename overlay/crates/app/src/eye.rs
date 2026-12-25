//! 게임 화면을 지켜보는 스레드.
//!
//! 창 캡처를 켜 두고 1초에 열몇 번 축소판(64×36)만 비교한다. 달라졌을 때만 원본을 한 장 꺼내
//! 제목 무늬로 화면 종류를 보고, 새 화면이거나 내용이 바뀌었을 때만 글자를 읽는다.
//! 표시를 지울지는 얼마나 바뀌었는지가 아니라 제목이 바뀌었는지로 정한다. 테마팩처럼
//! 흔들리는 화면에서 표시가 깜빡이지 않게 하기 위해서다.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use platform::gdi::{self, Canvas};
use platform::live::Live;
use platform::window::{self, Area};
use platform::{Frame, ocr, wgc};
use vision::bars::Border;
use vision::change::{Motion, THUMB_H, THUMB_W, Thumb};
use vision::screen::{Kind, Screen, Seer};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow};

use crate::supply::Supply;

const TICK: Duration = Duration::from_millis(50);
/// 도울 것이 없는 화면(전투)과 게임이 뒤에 있을 때는 뜸하게 본다.
const LAZY: Duration = Duration::from_millis(150);
/// 창 캡처를 못 쓰는 PC. 한 번 볼 때마다 바탕화면을 붙잡으므로 자주 못 본다.
const HEAVY: Duration = Duration::from_millis(250);
/// 이보다 오래 쉬면 글자 읽기 도구를 버린다.
const DROP_READER: Duration = Duration::from_secs(60);
/// 읽은 뒤로 이만큼 바뀌면 다른 화면일 수 있다.
const OTHER: usize = 90;
/// 한 칸짜리 변화(상점에서 하나 팔림)도 놓치지 않는 값.
const SLIGHT: usize = 6;
/// 나타나는 중인 화면을 이 간격으로 읽어 본다.
const EAGER: Duration = Duration::from_millis(120);
/// 같은 화면에서 다시 읽는 간격. 결과가 그대로면 점점 늘린다.
const SOON: Duration = Duration::from_millis(200);
/// 계속 움직이는 화면은 이 간격으로 본다.
const RESTLESS: Duration = Duration::from_millis(2000);
const SLOWEST: Duration = Duration::from_secs(4);
/// 추천을 누르고 이만큼 지나도 화면이 그대로면 안 눌린 것이다. 표시를 되돌린다.
const CLICKED: Duration = Duration::from_millis(600);
/// 이만큼 지나도 안 멈추면 원래 움직이는 화면이다.
const NEVER_STILL: Duration = Duration::from_millis(700);

/// 화면 스레드가 시키는 일.
pub enum Order {
    /// 이 창을 지켜본다 (HWND를 숫자로). `keen`이면 앞에 없어도 자주 본다. 시험할 때 쓴다.
    Watch {
        game: isize,
        keen: bool,
    },
    Rest,
    /// 화면이 그대로여도 다시 읽는다.
    Again,
    /// 추천한 것을 눌러 곧 다른 화면이 된다. 바뀌는 대로 읽는다.
    Leaving,
    /// 지금 화면을 달라고 한다.
    Picture,
    Supply(Supply),
}

/// 화면 스레드에 알리는 것.
#[expect(clippy::large_enum_variant, reason = "한 번에 하나씩만 오간다")]
pub enum News {
    Seen {
        screen: Screen,
        area: Area,
        /// 아는 화면이면 읽은 그림도 준다. 추천에 두른 유리 고리에 비친다.
        back: Option<Frame>,
    },
    /// 읽었던 화면이 사라졌다. 표시를 바로 치운다.
    Gone,
    /// 창이나 그 안의 게임 화면이 움직였거나 크기가 바뀌었다.
    Moved(Area),
    /// 게임 화면 안의 이 자리(픽셀)를 눌렀다.
    Pressed(i32, i32),
    Picture(Option<Frame>),
    /// 한국어 글자 읽기가 이 PC에 없다.
    NoReader,
}

/// `mirrored`는 우리 표시가 화면 갈무리에 같이 찍히는 PC(옛 Windows)인지다.
pub fn start(
    supply: Supply,
    mirrored: bool,
    tell: impl Fn(News) + Send + 'static,
) -> Sender<Order> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("eye".into())
        .spawn(move || {
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            Eye {
                seer: None,
                supply,
                reader: None,
                tell,
                watch: None,
                no_reader: false,
                mirrored,
            }
            .run(&rx);
        })
        .expect("스레드 생성 실패");
    tx
}

struct Eye<F> {
    supply: Supply,
    seer: Option<Seer>,
    reader: Option<ocr::Reader>,
    tell: F,
    watch: Option<Watch>,
    no_reader: bool,
    mirrored: bool,
}

/// 게임 화면을 뜨는 방법.
enum Sight {
    Live(Box<Live>),
    /// 옛 Windows. 화면을 복사하므로 위에 덮인 창도 찍힌다.
    Copy(Canvas),
}

impl Sight {
    fn new(game: HWND) -> Option<Self> {
        match Live::new(game) {
            Ok(live) => Some(Self::Live(Box::new(live))),
            Err(_) => Self::copy(),
        }
    }

    fn copy() -> Option<Self> {
        Canvas::new(THUMB_W as i32, THUMB_H as i32)
            .ok()
            .map(Self::Copy)
    }

    fn thumb(&mut self, area: Area) -> windows::core::Result<Option<Thumb>> {
        Ok(match self {
            Self::Live(live) => live
                .look(area)?
                .then(|| live.thumb(THUMB_W, THUMB_H))
                .transpose()?
                .map(|p| Thumb::from_bgra(&p)),
            Self::Copy(canvas) => Some(Thumb::from_bgra(canvas.grab(area)?)),
        })
    }

    /// 방금 본 모습의 원본.
    fn picture(&self, game: HWND, area: Area) -> Option<Frame> {
        match self {
            Self::Live(live) => live.picture().ok(),
            // 화면 복사가 검게 나오는 PC도 있다.
            Self::Copy(_) => gdi::capture(area)
                .ok()
                .filter(|f| !f.is_blank())
                .or_else(|| wgc::capture(game, area).ok()),
        }
    }
}

/// 마지막으로 읽은 것.
struct Seen {
    thumb: Thumb,
    screen: Screen,
    /// 화면이 멈춘 다음에 읽었다. 나타나는 중에 읽은 것은 멈추면 다시 읽는다.
    settled: bool,
}

/// 게임이 켜져 있는 동안만 있다.
struct Watch {
    game: HWND,
    keen: bool,
    sight: Sight,
    /// 창 안쪽 전체. 검은 띠도 들어 있다.
    area: Option<Area>,
    border: Border,
    /// 검은 띠를 뺀, 마지막으로 알린 자리.
    inside: Option<Area>,
    motion: Motion,
    seen: Option<Seen>,
    read_at: Instant,
    /// 다시 읽기까지 기다릴 시간.
    wait: Duration,
    /// 표시를 치워 둔 상태가 언제부터인지. 표시가 떠 있으면 `None`.
    gone: Option<Instant>,
    /// 제목이 달라 보인 횟수. 한 번은 마우스나 효과가 가린 것일 수 있다.
    doubt: u8,
    /// 화면이 크게 바뀌어서 다시 읽어야 한다.
    stirred: bool,
    /// 결과가 그대로여도 한 번 더 알려야 한다.
    confirm: bool,
    glanced_at: Instant,
    /// 추천한 것을 누른 때와 그때의 축소판. 화면이 바뀌기 전에 옛 화면을 다시 읽지 않는다.
    left: Option<(Instant, Thumb)>,
    held: bool,
    last: Option<Thumb>,
    /// 방금 표시를 그렸다. 다음 축소판에는 그 표시가 들어 있다.
    drawn: bool,
    failures: u8,
}

impl Watch {
    fn new(game: HWND, keen: bool) -> Option<Self> {
        Some(Self {
            game,
            keen,
            sight: Sight::new(game)?,
            area: None,
            border: Border::default(),
            inside: None,
            motion: Motion::default(),
            seen: None,
            read_at: Instant::now(),
            wait: Duration::ZERO,
            gone: Some(Instant::now()),
            doubt: 0,
            stirred: false,
            confirm: false,
            glanced_at: Instant::now(),
            left: None,
            held: false,
            last: None,
            drawn: false,
            failures: 0,
        })
    }

    fn pace(&self) -> Duration {
        let idle = self.gone.is_none()
            && self
                .seen
                .as_ref()
                .is_some_and(|s| s.settled && s.screen.kind == Kind::Other);
        if matches!(self.sight, Sight::Copy(_)) {
            HEAVY
        } else if idle || !self.keen && unsafe { GetForegroundWindow() } != self.game {
            LAZY
        } else {
            TICK
        }
    }

    /// 게임이 앞에 있을 때 새로 누른 자리. 게임이 아니라 Windows에 물어본다.
    fn press(&mut self, area: Area) -> Option<(i32, i32)> {
        // 아래 비트는 지난번에 물어본 뒤로 눌린 적이 있는지다.
        let state = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16;
        let down = state & 0x8000 != 0;
        let fresh = !self.held && (down || state & 1 != 0);
        self.held = down;
        if !fresh || unsafe { GetForegroundWindow() } != self.game {
            return None;
        }
        let mut at = POINT::default();
        unsafe { GetCursorPos(&mut at) }.ok()?;
        let (x, y) = (at.x - area.x, at.y - area.y);
        ((0..area.width).contains(&x) && (0..area.height).contains(&y)).then_some((x, y))
    }

    /// 방금 본 모습의 원본에서 게임이 그려진 자리만.
    fn picture(&mut self, area: Area) -> Option<Frame> {
        let mut frame = self.sight.picture(self.game, area)?;
        self.border.add(&frame);
        let inside = self.border.inside(area);
        frame.keep(Area {
            x: inside.x - area.x,
            y: inside.y - area.y,
            ..inside
        });
        Some(frame)
    }

    fn forget(&mut self) {
        self.left = None;
        self.motion = Motion::default();
        self.seen = None;
        self.wait = Duration::ZERO;
        self.doubt = 0;
        self.gone = Some(Instant::now());
    }
}

impl<F: Fn(News)> Eye<F> {
    fn run(&mut self, orders: &Receiver<Order>) {
        loop {
            let order = if let Some(w) = &self.watch {
                orders.recv_timeout(w.pace())
            } else if self.reader.is_some() || self.seer.is_some() {
                orders.recv_timeout(DROP_READER)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match order {
                Ok(Order::Watch { game, keen }) => {
                    self.watch = Watch::new(HWND(game as *mut _), keen);
                    self.ready();
                    self.tick();
                }
                Ok(Order::Rest) => self.watch = None,
                Ok(Order::Again) => {
                    if let Some(w) = &mut self.watch {
                        w.confirm = true;
                        if let Some(s) = &mut w.seen {
                            s.settled = false;
                        }
                    }
                }
                Ok(Order::Leaving) => {
                    if let Some(w) = &mut self.watch {
                        w.left = w.last.map(|t| (Instant::now(), t));
                        w.gone = Some(Instant::now());
                        w.wait = Duration::ZERO;
                        w.doubt = 0;
                        if let Some(s) = &mut w.seen {
                            s.settled = false;
                        }
                    }
                }
                Ok(Order::Picture) => {
                    // 우리 창과 남의 창이 안 찍히는 방식으로 뜬다.
                    let picture = self.watch.as_mut().and_then(|w| match &w.sight {
                        Sight::Live(_) => w.picture(w.area?),
                        Sight::Copy(_) => wgc::capture(w.game, w.border.inside(w.area?)).ok(),
                    });
                    (self.tell)(News::Picture(picture));
                }
                Ok(Order::Supply(s)) => {
                    self.supply = s;
                    self.seer = None;
                    if let Some(w) = &mut self.watch {
                        w.seen = None;
                    }
                }
                Err(RecvTimeoutError::Timeout) if self.watch.is_some() => self.tick(),
                Err(RecvTimeoutError::Timeout) => {
                    self.reader = None;
                    self.seer = None;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// 읽는 데 필요한 것을 미리 만든다. 글자 읽기가 이 PC에 없으면 거짓.
    fn ready(&mut self) -> bool {
        let supply = &self.supply;
        self.seer
            .get_or_insert_with(|| Seer::new(&supply.data, supply.icons.clone()));
        if self.reader.is_none() {
            self.reader = ocr::Reader::new().ok().flatten();
        }
        if self.reader.is_none() && !self.no_reader {
            self.no_reader = true;
            (self.tell)(News::NoReader);
        }
        self.reader.is_some()
    }

    fn tick(&mut self) {
        let ready = self.ready();
        let (Some(w), Some(seer)) = (&mut self.watch, &self.seer) else {
            return;
        };
        let Some(area) = window::client_area(w.game) else {
            if w.gone.is_none() {
                w.forget();
                (self.tell)(News::Gone);
            }
            return;
        };
        if w.area.replace(area) != Some(area) {
            // 크기를 바꾸는 순간에는 늘어난 그림이 찍힌다. 한 번 쉬고 본다.
            w.border = Border::default();
            w.inside = None;
            w.forget();
            (self.tell)(News::Moved(area));
            return;
        }
        if let Some((x, y)) = w.press(w.border.inside(area)) {
            (self.tell)(News::Pressed(x, y));
        }
        // 화면을 그대로 뜨면 위에 덮인 창을 게임으로 잘못 읽는다.
        if matches!(w.sight, Sight::Copy(_))
            && unsafe { GetForegroundWindow() } != w.game
            && window::is_covered(w.game, area)
        {
            w.motion = Motion::default();
            return;
        }
        let thumb = match w.sight.thumb(area) {
            Ok(Some(thumb)) => thumb,
            Ok(None) => return,
            Err(_) => {
                // 그래픽 드라이버가 다시 시작하면 여기로 온다. 거듭 안 되면 화면 복사로 바꾼다.
                w.failures += 1;
                let next = if w.failures < 4 {
                    Sight::new(w.game)
                } else {
                    Sight::copy()
                };
                if let Some(next) = next {
                    w.sight = next;
                }
                return;
            }
        };
        w.motion.add(thumb);
        w.last = Some(thumb);
        if let Some((at, then)) = &w.left {
            if at.elapsed() < CLICKED && then.changed_cells(&thumb) < OTHER {
                return;
            }
            w.left = None;
        }
        if std::mem::take(&mut w.drawn)
            && matches!(w.sight, Sight::Copy(_))
            && let Some(s) = &mut w.seen
        {
            // 우리가 그린 것을 화면이 바뀐 것으로 여기면 끝없이 깜빡인다.
            s.thumb = thumb;
            return;
        }
        w.stirred |= w.motion.jumped();
        let changed = w
            .seen
            .as_ref()
            .map_or(usize::MAX, |s| s.thumb.changed_cells(&thumb));
        let settled = w.seen.as_ref().is_some_and(|s| s.settled);
        if changed < SLIGHT && settled {
            w.stirred = false;
            return;
        }

        // 여기부터는 원본이 필요하다.
        let mut frame = None;
        let mut kind = w.seen.as_ref().map(|s| s.screen.kind);
        // 늘 흔들리는 화면이 그대로 흔들리는 동안에는 제목도 가끔만 본다.
        let glancing = w.gone.is_some()
            || changed >= OTHER
                && (w.doubt > 0 || w.motion.jumped() || w.glanced_at.elapsed() >= SOON);
        if glancing {
            w.glanced_at = Instant::now();
            let Some(f) = w.picture(area) else {
                return;
            };
            let inside = w.border.inside(area);
            if w.inside.replace(inside).unwrap_or(area) != inside {
                // 띠를 처음 봤거나, 게임 안에서 해상도를 바꿨다.
                w.forget();
                (self.tell)(News::Moved(inside));
            }
            let glance = seer.glance(&f);
            frame = Some(f);
            let left = match (glance, kind) {
                (Some(now), Some(old)) if now == old => {
                    w.doubt = 0;
                    false
                }
                (Some(Kind::Other), _) => {
                    w.doubt = w.doubt.saturating_add(1);
                    w.doubt >= 2
                }
                (Some(_), _) => true,
                // 무늬로는 모르는 화면이다. 크게 바뀐 순간만 떠난 것으로 본다.
                (None, _) => w.motion.jumped(),
            };
            if left && w.gone.is_none() {
                w.gone = Some(Instant::now());
                w.wait = Duration::ZERO;
                w.doubt = 0;
                (self.tell)(News::Gone);
            }
            if w.gone.is_some() {
                kind = glance;
            }
        }

        let since = w.read_at.elapsed();
        let still = w.motion.still();
        let restless = w.gone.is_some_and(|g| g.elapsed() >= NEVER_STILL);
        let due = match w.gone {
            // 새 화면. 제목이 보이면 다 멈추기 전에도 읽어 본다.
            Some(_) if still => since >= w.wait,
            Some(_) if kind.is_some_and(|k| k != Kind::Other) => since >= EAGER,
            Some(_) => restless && since >= NEVER_STILL.max(w.wait),
            // 보고 있던 화면의 내용이 바뀌었다.
            None if still => since >= w.wait.max(SOON) || w.stirred && since >= EAGER,
            None if w.stirred && !w.motion.jumped() => since >= SOON,
            None => since >= w.wait.max(RESTLESS),
        };
        if !due {
            return;
        }
        let mut back = None;
        let screen = if kind == Some(Kind::Other) && w.gone.is_some() {
            // 제목이 하나도 없다. 글자를 읽을 것도 없다.
            Screen {
                size: (area.width as u32, area.height as u32),
                ..Screen::default()
            }
        } else {
            let Some(reader) = self.reader.as_mut().filter(|_| ready) else {
                w.read_at = Instant::now();
                return;
            };
            let Some(frame) = frame.or_else(|| w.picture(area)) else {
                return;
            };
            let screen = seer.see(&frame, reader);
            back = (screen.kind != Kind::Other).then_some(frame);
            screen
        };
        w.read_at = Instant::now();
        let settled = still || restless || w.gone.is_none();
        // 스킬 교체는 목록이 없다. 누구 것이고 몇 개인지만 읽히면 된다.
        let whole = matches!(screen.skills, Some((Some(_), Some(_))));
        let clear = screen.kind != Kind::Other
            && (whole || !screen.items.is_empty())
            && screen.items.iter().all(|i| i.sure);
        if !settled && !clear {
            // 아직 흐리다. 조금 뒤에 다시 읽는다.
            return;
        }
        let old = w.seen.as_ref().filter(|_| w.gone.is_none());
        let same = old.is_some_and(|s| s.screen.agrees(&screen));
        // 흔들리는 동안 덜 읽힌 것으로 잘 읽힌 것을 덮지 않는다.
        let worse = (!still || screen.kind == Kind::Packs)
            && !w.stirred
            && old.is_some_and(|s| {
                s.screen.kind == screen.kind && s.screen.known() >= screen.known()
            });
        w.stirred = false;
        // 흔들리는 테마팩이나 전투처럼 결과가 그대로면 점점 뜸하게 본다.
        w.wait = if same || worse {
            (w.wait * 2).clamp(SOON * 2, SLOWEST)
        } else {
            SOON
        };
        if (same || worse) && !std::mem::take(&mut w.confirm) {
            if let Some(s) = &mut w.seen {
                s.thumb = thumb;
                s.settled = settled;
            }
            return;
        }
        w.gone = None;
        w.doubt = 0;
        w.confirm = false;
        w.drawn = self.mirrored;
        w.seen = Some(Seen {
            thumb,
            screen: screen.clone(),
            settled,
        });
        (self.tell)(News::Seen {
            screen,
            area: w.border.inside(area),
            back,
        });
    }
}
