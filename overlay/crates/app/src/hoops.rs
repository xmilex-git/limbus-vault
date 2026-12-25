//! 추천에 두른 유리 고리들. 한 화면의 고리를 창 하나에 같이 그린다.

use platform::crystal::Crystal;
use platform::gdi::Canvas;
use platform::{Area, Frame};

use crate::marks::Hoop;

pub struct Hoops {
    /// 게임 창 안에서의 자리 (픽셀).
    pub area: Area,
    places: Vec<Hoop>,
    glass: Vec<Crystal>,
    canvas: Canvas,
}

impl Hoops {
    /// 그릴 것이 없거나 다 창 밖이면 `None`. 게임 창 밖으로 나가는 부분은 자른다.
    pub fn new(places: Vec<Hoop>, game: (i32, i32)) -> Option<Self> {
        let left = places.iter().map(|p| p.area.x).min()?.max(0);
        let top = places.iter().map(|p| p.area.y).min()?.max(0);
        let right = places.iter().map(|p| p.area.x + p.area.width).max()?;
        let bottom = places.iter().map(|p| p.area.y + p.area.height).max()?;
        let area = Area::new(
            left,
            top,
            right.min(game.0) - left,
            bottom.min(game.1) - top,
        );
        if area.width <= 0 || area.height <= 0 {
            return None;
        }
        let glass = places
            .iter()
            .map(|p| Crystal::new((p.area.width, p.area.height), p.ring, p.radius, p.tube))
            .collect();
        Some(Self {
            area,
            places,
            glass,
            canvas: Canvas::new(area.width, area.height).ok()?,
        })
    }

    pub fn is_at(&self, places: &[Hoop]) -> bool {
        self.places == places
    }

    /// 고리에 비칠 게임 화면을 알려 준다.
    pub fn set_back(&mut self, frame: &Frame) {
        for (glass, place) in self.glass.iter_mut().zip(&self.places) {
            glass.set_back(frame, place.area);
        }
    }

    /// 다음 장까지 쉴 시간 (밀리초). 큰 고리가 여럿이면 조금 뜸하게 그려 CPU를 아낀다.
    pub fn pace(&self) -> u32 {
        let dots: usize = self.glass.iter().map(Crystal::weight).sum();
        if dots > 40_000 { 45 } else { 30 }
    }

    /// `time`초일 때의 모습.
    pub fn paint(&mut self, time: f32) -> &Canvas {
        let size = self.canvas.size();
        let pixels = self.canvas.pixels();
        for (i, (glass, place)) in self.glass.iter().zip(&self.places).enumerate() {
            let at = (place.area.x - self.area.x, place.area.y - self.area.y);
            // 여럿이면 빛이 차례로 돈다.
            glass.paint(time + i as f32 * 0.5, pixels, size, at);
        }
        &self.canvas
    }
}
