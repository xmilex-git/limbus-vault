//! 게임 화면을 지켜보는 스레드. 바뀌어서 멈춘 화면만 읽는다.
//!
//! 1초에 두 번 축소판(64×36)만 비교하고, 달라졌을 때만 원본을 한 장 떠서 읽은 뒤 버린다.
//! 게임이 다른 창에 가려져 있으면 읽지 않고 마지막 결과를 둔다.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use platform::gdi::{self, Canvas};
use platform::window::{self, Area};
use platform::{Frame, ocr, wgc};
use vision::change::{THUMB_H, THUMB_W, Thumb};
use vision::screen::{Kind, Screen, Seer};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::supply::Supply;

const TICK: Duration = Duration::from_millis(500);
/// 얻는 것을 고르고 확인하는 화면은 빨리 지나가므로 두 배로 자주 본다.
const HASTY: Duration = Duration::from_millis(250);
/// 이보다 오래 쉬면 글자 읽기 도구를 버린다.
const DROP_READER: Duration = Duration::from_secs(60);
/// 연속한 두 장에서 이만큼 이하로 바뀌면 멈춘 것이다.
const STILL: usize = 24;
/// 읽은 뒤로 이만큼 바뀌면 다른 화면이 된 것이다.
const OTHER: usize = 90;
/// 한 칸짜리 변화(상점에서 하나 팔림)도 놓치지 않는 값.
const SLIGHT: usize = 6;
/// 계속 움직이는 화면은 이 간격으로 본다.
const RESTLESS: Duration = Duration::from_millis(2000);
const SLOWEST: Duration = Duration::from_secs(4);

/// 화면 스레드가 시키는 일.
pub enum Order {
    /// 이 창을 지켜본다 (HWND를 숫자로).
    Watch(isize),
    Rest,
    /// 화면이 그대로여도 다시 읽는다.
    Again,
    /// 지금 화면을 달라고 한다.
    Picture,
    Supply(Supply),
}

/// 화면 스레드에 알리는 것.
pub enum News {
    Seen {
        screen: Screen,
        area: Area,
    },
    /// 읽었던 화면이 사라졌다. 표시를 바로 치운다.
    Gone,
    /// 창이 움직였거나 크기가 바뀌었다.
    Moved(Area),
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

/// 게임이 켜져 있는 동안만 있다.
struct Watch {
    game: HWND,
    canvas: Canvas,
    area: Option<Area>,
    previous: Option<Thumb>,
    /// 마지막으로 읽었을 때의 축소판과 결과.
    seen: Option<(Thumb, Screen)>,
    seen_at: Instant,
    /// 같은 결과가 이어지면 늘어난다.
    wait: Duration,
    gone: bool,
    /// 방금 표시를 그렸다. 다음 축소판에는 그 표시가 들어 있다.
    drawn: bool,
}

impl Watch {
    fn pace(&self) -> Duration {
        let hasty = |(_, s): &(Thumb, Screen)| {
            matches!(s.kind, Kind::StartKeyword | Kind::Observe | Kind::Acquired)
        };
        if self.seen.as_ref().is_some_and(hasty) {
            HASTY
        } else {
            TICK
        }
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
                Ok(Order::Watch(hwnd)) => {
                    let canvas = Canvas::new(THUMB_W as i32, THUMB_H as i32);
                    self.watch = canvas.ok().map(|canvas| Watch {
                        game: HWND(hwnd as *mut _),
                        canvas,
                        area: None,
                        previous: None,
                        seen: None,
                        seen_at: Instant::now(),
                        wait: Duration::ZERO,
                        gone: true,
                        drawn: false,
                    });
                    self.tick();
                }
                Ok(Order::Rest) => self.watch = None,
                Ok(Order::Again) => {
                    if let Some(w) = &mut self.watch {
                        w.seen = None;
                        w.wait = Duration::ZERO;
                    }
                }
                Ok(Order::Picture) => {
                    // 우리 창과 남의 창이 안 찍히는 방식으로 뜬다.
                    let picture = self.watch.as_ref().and_then(|w| {
                        let area = window::client_area(w.game)?;
                        wgc::capture(w.game, area).ok()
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

    fn tick(&mut self) {
        let Some(w) = &mut self.watch else { return };
        let Some(area) = window::client_area(w.game) else {
            if !w.gone {
                w.gone = true;
                w.seen = None;
                (self.tell)(News::Gone);
            }
            return;
        };
        if w.area.replace(area) != Some(area) {
            // 크기를 바꾸는 순간에는 늘어난 그림이 찍힌다. 한 번 쉬고 본다.
            w.previous = None;
            w.seen = None;
            w.wait = Duration::ZERO;
            (self.tell)(News::Moved(area));
            return;
        }
        // 화면을 그대로 뜨므로 위에 덮인 창이 있으면 그 창을 게임으로 잘못 읽는다.
        if unsafe { GetForegroundWindow() } != w.game && window::is_covered(w.game, area) {
            w.previous = None;
            return;
        }
        let Ok(pixels) = w.canvas.grab(area) else {
            return;
        };
        let thumb = Thumb::from_bgra(pixels);
        let still = w
            .previous
            .replace(thumb)
            .is_some_and(|p| p.changed_cells(&thumb) <= STILL);
        if std::mem::take(&mut w.drawn)
            && let Some((seen, _)) = &mut w.seen
        {
            // 우리가 그린 것을 화면이 바뀐 것으로 여기면 끝없이 깜빡인다.
            *seen = thumb;
            return;
        }
        let changed = w
            .seen
            .as_ref()
            .map_or(usize::MAX, |(t, _)| t.changed_cells(&thumb));
        if changed < SLIGHT {
            return;
        }
        if changed >= OTHER && !w.gone {
            // 다른 화면으로 넘어가는 중이다. 옛 표시를 남겨 두면 엉뚱한 곳을 가리킨다.
            w.gone = true;
            w.wait = Duration::ZERO;
            (self.tell)(News::Gone);
        }
        let since = w.seen_at.elapsed();
        let due = if changed >= OTHER && still {
            true
        } else if still {
            since >= w.wait
        } else {
            since >= w.wait.max(RESTLESS)
        };
        if !due {
            return;
        }
        let Some(frame) = picture(w.game, area) else {
            w.seen_at = Instant::now();
            w.wait = SLOWEST;
            return;
        };
        if self.reader.is_none() {
            self.reader = ocr::Reader::new().ok().flatten();
            if self.reader.is_none() {
                if !self.no_reader {
                    self.no_reader = true;
                    (self.tell)(News::NoReader);
                }
                w.seen_at = Instant::now();
                w.wait = SLOWEST;
                return;
            }
        }
        let supply = &self.supply;
        let seer = self
            .seer
            .get_or_insert_with(|| Seer::new(&supply.data, supply.icons.clone()));
        let Some(reader) = &mut self.reader else {
            return;
        };
        let screen = seer.see(&frame, reader);
        drop(frame);
        w.seen_at = Instant::now();
        let same = w.seen.as_ref().is_some_and(|(_, old)| *old == screen);
        // 흔들리는 테마팩이나 전투처럼 결과가 그대로면 점점 뜸하게 본다.
        w.wait = if same || screen.kind == Kind::Other {
            (w.wait * 2).clamp(TICK * 2, SLOWEST)
        } else {
            TICK
        };
        w.seen = Some((thumb, screen.clone()));
        if !same || w.gone {
            w.gone = false;
            w.drawn = self.mirrored;
            (self.tell)(News::Seen { screen, area });
        }
    }
}

/// 가벼운 화면 복사를 먼저 쓰고, 검게 나오는 PC에서만 창 캡처를 쓴다.
fn picture(game: HWND, area: Area) -> Option<Frame> {
    gdi::capture(area)
        .ok()
        .filter(|f| !f.is_blank())
        .or_else(|| wgc::capture(game, area).ok())
}
