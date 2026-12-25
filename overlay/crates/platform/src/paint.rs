//! 그리기. Direct2D를 그래픽 장치 없이(소프트웨어로) 돌려서 메모리를 적게 쓴다.
//!
//! 좌표는 배율 100% 기준의 점이고, `Painter::draw`에 준 배율만큼 커져서 그려진다.

use std::cell::RefCell;
use std::collections::HashMap;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::Frame;
use crate::gdi::Canvas;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    /// 사방으로 `by`만큼 줄인다. 음수면 키운다.
    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            self.w - 2.0 * by,
            self.h - 2.0 * by,
        )
    }
    pub fn moved(&self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y, self.w, self.h)
    }
    /// 위에서 `h`만큼 떼어 낸다.
    pub fn cut_top(&mut self, h: f32) -> Self {
        let top = Self::new(self.x, self.y, self.w, h);
        self.y += h;
        self.h -= h;
        top
    }
    pub fn cut_left(&mut self, w: f32) -> Self {
        let left = Self::new(self.x, self.y, w, self.h);
        self.x += w;
        self.w -= w;
        left
    }
    pub fn cut_right(&mut self, w: f32) -> Self {
        self.w -= w;
        Self::new(self.right(), self.y, w, self.h)
    }
    fn raw(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.right(),
            bottom: self.bottom(),
        }
    }
}

/// `0xRRGGBB`와 불투명도.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub u32, pub f32);

impl Color {
    pub fn fade(self, by: f32) -> Self {
        Self(self.0, self.1 * by)
    }
    fn raw(self) -> D2D1_COLOR_F {
        let part = |shift: u32| (self.0 >> shift & 255) as f32 / 255.0;
        D2D1_COLOR_F {
            r: part(16),
            g: part(8),
            b: part(0),
            a: self.1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fill {
    Flat(Color),
    /// 위에서 아래로.
    Down(Color, Color),
    /// 왼쪽 위에서 오른쪽 아래로, 가운데 색까지.
    Slant(Color, Color, Color),
}

impl From<Color> for Fill {
    fn from(c: Color) -> Self {
        Self::Flat(c)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
    /// 단추에 쓰는 그림 글자.
    Symbol,
}

impl Weight {
    pub(crate) fn raw(self) -> DWRITE_FONT_WEIGHT {
        match self {
            Self::Regular | Self::Symbol => DWRITE_FONT_WEIGHT_NORMAL,
            Self::Medium => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            Self::Bold => DWRITE_FONT_WEIGHT_BOLD,
        }
    }
}

/// 글자 크기(점)와 굵기.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Font(pub u16, pub Weight);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Centre,
    Right,
}

pub struct Painter {
    pub(crate) write: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    dashes: ID2D1StrokeStyle,
    formats: RefCell<HashMap<Font, IDWriteTextFormat>>,
    pictures: RefCell<HashMap<u32, ID2D1Bitmap>>,
}

impl Painter {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            // 배경이 비치는 곳에서는 색이 번지는 글자 다듬기를 쓸 수 없다.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dashes = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    dashStyle: D2D1_DASH_STYLE_CUSTOM,
                    ..Default::default()
                },
                Some(&[4.0, 3.0]),
            )?;
            Ok(Self {
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                target,
                dashes,
                formats: RefCell::default(),
                pictures: RefCell::default(),
            })
        }
    }

    /// `canvas`를 비우고 `f`가 시키는 대로 그린다.
    pub fn draw<R>(&self, canvas: &Canvas, scale: f32, f: impl FnOnce(&Pen) -> R) -> Result<R> {
        let (width, height) = canvas.size();
        unsafe {
            self.target.BindDC(
                canvas.dc(),
                &RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                },
            )?;
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target.SetTransform(&Matrix3x2::scale(scale, scale));
            let out = f(&Pen::new(self, scale));
            self.target.EndDraw(None, None)?;
            Ok(out)
        }
    }

    pub(crate) fn format(&self, font: Font) -> Result<IDWriteTextFormat> {
        if let Some(f) = self.formats.borrow().get(&font) {
            return Ok(f.clone());
        }
        // 한글은 Windows가 알아서 맑은 고딕으로 이어 그린다.
        let family = match font.1 {
            Weight::Symbol => w!("Segoe MDL2 Assets"),
            _ => w!("Segoe UI"),
        };
        let format = unsafe {
            self.write.CreateTextFormat(
                family,
                None,
                font.1.raw(),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font.0.into(),
                w!("ko-kr"),
            )?
        };
        self.formats.borrow_mut().insert(font, format.clone());
        Ok(format)
    }

    /// 너비 `width`, 높이 `height` 안에 놓은 글. 넘치면 끝을 …로 줄인다.
    fn lay(&self, text: &str, font: Font, width: f32, height: f32) -> Result<IDWriteTextLayout> {
        let text = HSTRING::from(keep_words(text));
        unsafe {
            let format = self.format(font)?;
            let layout =
                self.write
                    .CreateTextLayout(&text, &format, width.max(1.0), height.max(1.0))?;
            let sign = self.write.CreateEllipsisTrimmingSign(&format)?;
            layout.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )?;
            Ok(layout)
        }
    }

    /// `Pen::picture`가 기억해 둔 그림을 버린다. 큰 그림이 안 보이게 됐을 때 쓴다.
    pub fn forget(&self, key: u32) {
        self.pictures.borrow_mut().remove(&key);
    }

    /// 글이 차지할 (너비, 높이).
    pub fn measure(&self, text: &str, font: Font, width: f32) -> (f32, f32) {
        let mut m = DWRITE_TEXT_METRICS::default();
        let laid = self
            .lay(text, font, width, 10_000.0)
            .and_then(|l| unsafe { l.GetMetrics(&mut m) });
        match laid {
            // 딱 맞추면 다시 그릴 때 줄이 바뀔 수 있어 조금 올린다.
            Ok(()) => (m.widthIncludingTrailingWhitespace.ceil() + 1.0, m.height),
            Err(_) => (0.0, 0.0),
        }
    }
}

/// 한글은 글자마다 줄이 바뀔 수 있어 "3 / 회"처럼 끊긴다. 낱말 안에 "여기서 끊지 말 것"
/// 표시(U+2060)를 넣어 빈칸에서만 바뀌게 한다.
fn keep_words(text: &str) -> String {
    let hangul = |c: char| ('가'..='힣').contains(&c);
    let mut out = String::with_capacity(text.len() * 2);
    let mut last = ' ';
    for c in text.chars() {
        let joined = hangul(c) && (last.is_alphanumeric() || last == '(')
            || hangul(last) && (c.is_alphanumeric() || matches!(c, ')' | '(' | ',' | '.'));
        if joined {
            out.push('\u{2060}');
        }
        out.push(c);
        last = c;
    }
    out
}

/// `Painter::draw` 안에서만 쓰는 붓. 하나쯤 못 그려도 나머지는 그린다.
pub struct Pen<'a> {
    painter: &'a Painter,
    /// 한 점이 몇 픽셀인지.
    pub scale: f32,
}

impl std::ops::Deref for Pen<'_> {
    type Target = Painter;
    fn deref(&self) -> &Painter {
        self.painter
    }
}

impl<'a> Pen<'a> {
    pub(crate) fn new(painter: &'a Painter, scale: f32) -> Self {
        Self { painter, scale }
    }

    pub(crate) fn draw_layout(&self, layout: &IDWriteTextLayout, at: Vector2, brush: &ID2D1Brush) {
        unsafe {
            self.target
                .DrawTextLayout(at, layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }

    pub(crate) fn brush(&self, fill: Fill, area: Rect) -> Result<ID2D1Brush> {
        let flat = |c: Color| unsafe {
            self.target
                .CreateSolidColorBrush(&c.raw(), None)
                .and_then(|b| b.cast::<ID2D1Brush>())
        };
        let (from, to, stops) = match fill {
            Fill::Flat(c) => return flat(c),
            Fill::Down(a, b) => (
                (area.x, area.y),
                (area.x, area.bottom()),
                vec![(0.0, a), (1.0, b)],
            ),
            Fill::Slant(a, b, c) => (
                (area.x, area.y),
                (area.right(), area.bottom()),
                vec![(0.0, a), (0.5, b), (1.0, c)],
            ),
        };
        unsafe {
            let brush = self.target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 {
                        x: from.0,
                        y: from.1,
                    },
                    endPoint: Vector2 { x: to.0, y: to.1 },
                },
                None,
                &self.stops(&stops)?,
            )?;
            brush.cast()
        }
    }

    fn stops(&self, stops: &[(f32, Color)]) -> Result<ID2D1GradientStopCollection> {
        let stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|(position, c)| D2D1_GRADIENT_STOP {
                position: *position,
                color: c.raw(),
            })
            .collect();
        unsafe {
            self.target
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        }
    }

    pub fn fill(&self, area: Rect, radius: f32, fill: impl Into<Fill>) {
        if let Ok(brush) = self.brush(fill.into(), area) {
            unsafe {
                self.target
                    .FillRoundedRectangle(&rounded(area, radius), &brush);
            }
        }
    }

    /// 테두리. 선의 가운데가 `area`의 가장자리에 놓인다.
    pub fn stroke(&self, area: Rect, radius: f32, width: f32, fill: impl Into<Fill>) {
        self.outline(area, radius, width, fill.into(), None);
    }

    pub fn dashed(&self, area: Rect, radius: f32, width: f32, fill: impl Into<Fill>) {
        self.outline(area, radius, width, fill.into(), Some(&self.dashes));
    }

    fn outline(
        &self,
        area: Rect,
        radius: f32,
        width: f32,
        fill: Fill,
        style: Option<&ID2D1StrokeStyle>,
    ) {
        if let Ok(brush) = self.brush(fill, area) {
            unsafe {
                self.target
                    .DrawRoundedRectangle(&rounded(area, radius), &brush, width, style);
            }
        }
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        if let Ok(brush) = self.brush(color.into(), Rect::default()) {
            let at = |(x, y)| Vector2 { x, y };
            unsafe {
                self.target.DrawLine(at(from), at(to), &brush, width, None);
            }
        }
    }

    /// 가운데에서 바깥으로 옅어지는 빛.
    pub fn glow(&self, centre: (f32, f32), radius: f32, color: Color) {
        let paint = || -> Result<()> {
            unsafe {
                let brush = self.target.CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: Vector2 {
                            x: centre.0,
                            y: centre.1,
                        },
                        gradientOriginOffset: Vector2::default(),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    None,
                    &self.stops(&[
                        (0.0, color),
                        (0.5, color.fade(0.35)),
                        (1.0, color.fade(0.0)),
                    ])?,
                )?;
                let area = Rect::new(
                    centre.0 - radius,
                    centre.1 - radius,
                    radius * 2.0,
                    radius * 2.0,
                );
                self.target.FillRectangle(&area.raw(), &brush);
            }
            Ok(())
        };
        let _ = paint();
    }

    /// `area` 안에 글을 쓴다. 세로로는 가운데, 넘치면 줄을 바꾸고 그래도 넘치면 줄인다.
    pub fn text(&self, area: Rect, text: &str, font: Font, align: Align, color: Color) {
        let paint = || -> Result<()> {
            let layout = self.lay(text, font, area.w, area.h)?;
            unsafe {
                layout.SetTextAlignment(match align {
                    Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Align::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })?;
                layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                let one_line = self.measure("가", font, 1000.0).1 * 1.9 > area.h;
                if one_line {
                    layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                }
                self.target.DrawTextLayout(
                    Vector2 {
                        x: area.x,
                        y: area.y,
                    },
                    &layout,
                    &self.brush(color.into(), area)?,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
            Ok(())
        };
        let _ = paint();
    }

    /// `key`로 기억해 두는 그림. 처음 그릴 때만 `load`를 부른다.
    pub fn picture(
        &self,
        key: u32,
        area: Rect,
        opacity: f32,
        load: impl FnOnce() -> Option<Frame>,
    ) {
        let known = self.pictures.borrow().get(&key).cloned();
        let Some(bitmap) = known.or_else(|| {
            let bitmap = self.upload(&load()?).ok()?;
            self.pictures.borrow_mut().insert(key, bitmap.clone());
            Some(bitmap)
        }) else {
            return;
        };
        unsafe {
            self.target.DrawBitmap(
                &bitmap,
                Some(&area.raw()),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    fn upload(&self, frame: &Frame) -> Result<ID2D1Bitmap> {
        unsafe {
            self.target.CreateBitmap(
                D2D_SIZE_U {
                    width: frame.width,
                    height: frame.height,
                },
                Some(frame.pixels.as_ptr().cast()),
                frame.width * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                },
            )
        }
    }

    /// `f`가 그리는 것 중 `area` 밖은 버린다.
    pub fn clip(&self, area: Rect, f: impl FnOnce()) {
        unsafe {
            self.target
                .PushAxisAlignedClip(&area.raw(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            f();
            self.target.PopAxisAlignedClip();
        }
    }
}

fn rounded(area: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    let radius = radius.min(area.w / 2.0).min(area.h / 2.0).max(0.0);
    D2D1_ROUNDED_RECT {
        rect: area.raw(),
        radiusX: radius,
        radiusY: radius,
    }
}
