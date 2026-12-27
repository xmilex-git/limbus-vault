//! 모아 둔 게임 화면 위에 표시와 패널을 합성해 본다. 게임도 창도 필요 없다.
//!
//! `preview <그림.png> <나올 그림.png> <덱 이름> [층] [탭] [가진 기프트;…]`

use std::path::Path;

use app::hoops::Hoops;
use app::{marks, panel, ui};
use guide::advise::{Advisor, suggest};
use guide::progress::Progress;
use platform::gdi::Canvas;
use platform::paint::Painter;
use platform::{Frame, image, ocr};
use vision::icon::Icons;
use vision::screen::{Seer, What};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// `over`를 `under`의 `(x, y)`에 얹는다.
fn blend(under: &mut Frame, over: &Frame, x: i32, y: i32) {
    for row in 0..over.height as i32 {
        for column in 0..over.width as i32 {
            let (px, py) = (x + column, y + row);
            if px < 0 || py < 0 || px >= under.width as i32 || py >= under.height as i32 {
                continue;
            }
            let from = (row as usize * over.width as usize + column as usize) * 4;
            let to = (py as usize * under.width as usize + px as usize) * 4;
            let alpha = u32::from(over.pixels[from + 3]);
            for c in 0..3 {
                let below = u32::from(under.pixels[to + c]) * (255 - alpha) / 255;
                under.pixels[to + c] = (below + u32::from(over.pixels[from + c])).min(255) as u8;
            }
        }
    }
}

fn main() {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack");
    let data = guide::db::open(&std::fs::read(pack.join("data.db")).unwrap()).unwrap();
    let icons =
        std::sync::Arc::new(Icons::parse(std::fs::read(pack.join("icons.bin")).unwrap()).unwrap());
    let mut picture = image::read(Path::new(&args[0])).unwrap();
    // 앱처럼 게임이 두른 검은 띠를 빼고 본다.
    let all = platform::Area::new(0, 0, picture.width as i32, picture.height as i32);
    let mut border = vision::bars::Border::default();
    border.add(&picture);
    picture.keep(border.inside(all));
    let mut reader = ocr::Reader::new().unwrap().unwrap();
    let screen = Seer::new(&data, icons.clone()).see(&picture, &mut reader);

    let mut progress = Progress {
        guide: data.guides.iter().position(|g| g.deck.contains(&args[2])),
        floor: args.get(3).map_or(0, |f| f.parse().unwrap()),
        ..Progress::default()
    };
    // 앱이 적어 둔 진행을 그대로 쓴다.
    if let Ok(run) = std::env::var("RUN") {
        progress = Progress::from_text(&std::fs::read_to_string(run).unwrap(), &data);
    }
    for g in args.get(5).iter().flat_map(|a| a.split(';')) {
        progress.owned.extend(data.gift_id(g));
    }
    if let Some(id) = std::env::var("PACK").ok().and_then(|p| data.pack_id(&p)) {
        progress.visited.push((progress.floor, id));
    }
    if screen.kind == vision::screen::Kind::Shop {
        progress.owned.extend(&screen.picked);
    }
    for (g, have) in &screen.marked {
        progress.owned.retain(|o| o != g);
        progress.owned.extend(have.then_some(g));
    }
    println!("{:?} {:?} {:?}", screen.picked, screen.skills, screen.swaps);
    for g in std::env::var("BONUS").iter().flat_map(|b| b.split(';')) {
        progress.bonus.extend(data.gift_id(g));
    }
    let mut offered = Vec::new();
    let mut shelf = Vec::new();
    for item in &screen.items {
        match item.what {
            What::Identity(id) => progress.lineup.push(id),
            What::Pack { id, .. } if item.sure => offered.push(id),
            What::Gift(g) if item.sure && !screen.picked.contains(&g) => shelf.push(g),
            _ => {}
        }
    }
    let fits = suggest(&data, &progress.lineup);
    // 덱 자리에 "자동"이라고 쓰면 앱처럼 편성을 보고 정한다.
    progress.by_hand = args[2] != "자동";
    if !progress.by_hand {
        progress.guide = fits.first().filter(|f| f.is_deck()).map(|f| f.guide);
    }
    let tips = progress.guide.map(|g| {
        let advisor = Advisor {
            data: &data,
            guide: &data.guides[g],
            progress: &progress,
        };
        let left = std::env::var("LEFT").ok().and_then(|n| n.parse().ok());
        marks::Tips::read(
            &screen,
            &advisor,
            left.or(screen.refresh.map(|r| r.0)),
            &shelf,
        )
    });
    println!("{:?} {:?}", screen.kind, screen.floor);
    println!("{:?}", tips.as_ref().and_then(|t| t.say.as_ref()));
    for t in tips.iter().flat_map(|t| &t.list) {
        println!("{:?}\t{}\t{}", t.look, t.name, t.why);
    }

    let painter = Painter::new().unwrap();
    let size = (picture.width as i32, picture.height as i32);
    if let Some(tips) = &tips
        && let Some(plan) = marks::plan(tips, size)
    {
        let canvas = Canvas::new(plan.area.width, plan.area.height).unwrap();
        painter
            .draw(&canvas, plan.scale(), |pen| {
                plan.paint(&ui::Ui::new(pen, &icons, None), tips, &data);
            })
            .unwrap();
        if let Some(mut hoops) = Hoops::new(marks::hoops(tips, size), size) {
            hoops.set_back(&picture);
            let start = std::time::Instant::now();
            for i in 0..50 {
                hoops.paint(i as f32);
            }
            println!(
                "유리 고리 {:?} 한 장 {:?}",
                hoops.area,
                start.elapsed() / 50
            );
            let time = std::env::var("TIME").ok().and_then(|t| t.parse().ok());
            let glass = hoops.paint(time.unwrap_or(0.0)).frame();
            blend(&mut picture, &glass, hoops.area.x, hoops.area.y);
        }
        blend(&mut picture, &canvas.frame(), plan.area.x, plan.area.y);
    }

    let tab = args.get(4).map_or("", String::as_str);
    let view = panel::View {
        data: &data,
        progress: &progress,
        fits: &fits,
        kind: screen.kind,
        tips: tips.as_ref(),
        packs: &offered,
        picked: &screen.picked,
        tab: match tab {
            "기프트" => ui::Tab::Gifts,
            "합성" => ui::Tab::Crafts,
            _ => ui::Tab::Now,
        },
        open: !tab.is_empty(),
        fix: None,
        notice: None,
    };
    let s = marks::scale(size.0);
    let paint = |canvas: &Canvas, size| {
        painter
            .draw(canvas, s, |pen| {
                panel::paint(&mut ui::Ui::new(pen, &icons, None), &view, size)
            })
            .unwrap()
    };
    let (w, h) = paint(&Canvas::new(1, 1).unwrap(), None);
    let canvas = Canvas::new((w * s).ceil() as i32, (h * s).ceil() as i32).unwrap();
    paint(&canvas, Some((w, h)));
    let (x, y) = view.place(size, canvas.size());
    blend(&mut picture, &canvas.frame(), x, y);
    image::write_png(Path::new(&args[1]), picture).unwrap();
}
