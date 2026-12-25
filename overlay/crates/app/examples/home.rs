//! 본 창을 그림으로 그려 본다. `home <나올 그림.png> <공략|상세|글|등반|기록|설정> [굴린 만큼] [뒤에 깔 그림]`

use std::path::Path;

use app::home;
use app::state::State;
use app::supply::Supply;
use app::ui::{Act, Page, Ui};
use guide::store::{Memory, Store};
use platform::gdi::Canvas;
use platform::glass::{Glass, Pane};
use platform::paint::{Painter, Rect};
use platform::{Area, image};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

#[allow(clippy::too_many_lines)]
fn main() {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut store = Memory::default();
    let line = "2026-12-24 21:10:00\t거미집의 검 료슈 1인클 - 15층\t15\t레이크 월드;낙화\t안식처;찢어진 피주머니";
    store.append(app::state::RUNS, line).unwrap();
    let supply = Supply::built_in();
    let icons = supply.icons.clone();
    let mut state = State::new(Box::new(store), supply, String::new);
    state.progress.lineup = state.data().guides[3]
        .members
        .iter()
        .map(|m| m.identity)
        .take(7)
        .collect();
    state.fits = guide::advise::suggest(state.data(), &state.progress.lineup);
    state.act(Act::Choose(3));
    for _ in 0..4 {
        state.act(Act::FloorUp);
    }
    state.progress.visited = vec![(1, 2), (2, 9), (3, 14)];
    state.progress.owned = state.data().guides[3]
        .wants
        .iter()
        .map(|w| w.gift)
        .step_by(3)
        .collect();
    state.page = match args[1].as_str() {
        "등반" => Page::Run,
        "기록" => Page::Log,
        "설정" => Page::Settings,
        _ => Page::Guides,
    };
    match args[1].as_str() {
        "상세" => state.looking = Some(3),
        "글" => {
            state.act(Act::Read(args.get(4).map_or(3, |g| g.parse().unwrap())));
        }
        _ => {}
    }
    let scroll = args.get(2).map_or(0.0, |s| s.parse().unwrap());
    let scale = 1.5;
    let canvas = Canvas::new((home::SIZE.0 * scale) as i32, (home::SIZE.1 * scale) as i32).unwrap();
    Painter::new()
        .unwrap()
        .draw(&canvas, scale, |pen| {
            let mouse = std::env::var("MOUSE").ok().and_then(|m| {
                let (x, y) = m.split_once(',')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            });
            let mut ui = Ui::new(pen, &icons, mouse);
            home::paint(&mut ui, &state, home::SIZE, scroll, args.len() < 4);
            println!("높이 {}, 눌리는 곳 {}", ui.tall, ui.hot.len());
        })
        .unwrap();
    let Some(behind) = args.get(3) else {
        return image::write_png(Path::new(&args[0]), canvas.frame()).unwrap();
    };
    // 뒤에 다른 화면이 있을 때 유리가 어떻게 보이는지.
    let mut behind = image::read(Path::new(behind)).unwrap();
    let size = canvas.size();
    behind = behind.crop(Area::new(300, 200, size.0, size.1), 1.0);
    let panes = home::panes(home::SIZE).map(|r| Pane {
        area: Rect::new(r.x * scale, r.y * scale, r.w * scale, r.h * scale),
        radius: home::RADIUS * scale,
    });
    let mut glass = Glass::new(size, scale, &panes);
    let time = std::time::Instant::now();
    glass.look(&behind.pixels);
    let looked = time.elapsed();
    let mut done = vec![0; behind.pixels.len()];
    glass.paint(&canvas.frame().pixels, &mut done);
    for (under, over) in
        (behind.pixels.as_chunks_mut::<4>().0.iter_mut()).zip(done.as_chunks::<4>().0)
    {
        let see = 255 - u32::from(over[3]);
        for (u, o) in under.iter_mut().zip(over) {
            *u = (u32::from(*u) * see / 255 + u32::from(*o)).min(255) as u8;
        }
    }
    println!("흐리기 {looked:?}, 전부 {:?}", time.elapsed());
    behind
        .pixels
        .iter_mut()
        .skip(3)
        .step_by(4)
        .for_each(|a| *a = 255);
    image::write_png(Path::new(&args[0]), behind).unwrap();
}
