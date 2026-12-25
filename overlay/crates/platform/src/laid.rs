//! 꾸밈이 섞인 글. 한 번 놓아 두고 여러 번 그린다. 글 사이에 그림 자리를 비워 둘 수 있다.
//!
//! 색은 그 `Painter`에 매여 있어서, 다른 `Painter`로는 그릴 수 없다.

#![allow(clippy::ref_as_ptr, clippy::inline_always)] // `implement`가 만드는 코드.

use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, IUnknown, Interface, Ref, Result, implement};
use windows_numerics::Vector2;

use crate::paint::{Color, Font, Painter, Pen, Rect, Weight};

pub enum Run {
    Text {
        text: String,
        weight: Weight,
        color: Color,
        under: bool,
        struck: bool,
    },
    /// 한 변이 이만큼인 빈자리.
    Gap(f32),
}

pub struct Laid {
    layout: IDWriteTextLayout,
    /// 조각마다 글자 위치 (시작, 길이).
    ranges: Vec<DWRITE_TEXT_RANGE>,
    /// 다 쓴 너비와 높이.
    pub size: (f32, f32),
}

#[implement(IDWriteInlineObject)]
struct Gap(f32);

#[allow(non_snake_case)]
impl IDWriteInlineObject_Impl for Gap_Impl {
    fn Draw(
        &self,
        _: *const core::ffi::c_void,
        _: Ref<IDWriteTextRenderer>,
        _: f32,
        _: f32,
        _: BOOL,
        _: BOOL,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn GetMetrics(&self) -> Result<DWRITE_INLINE_OBJECT_METRICS> {
        Ok(DWRITE_INLINE_OBJECT_METRICS {
            width: self.0,
            height: self.0,
            // 글자의 가운데와 그림의 가운데가 맞는다.
            baseline: self.0 / 2.0 + 5.0,
            supportsSideways: false.into(),
        })
    }
    fn GetOverhangMetrics(&self) -> Result<DWRITE_OVERHANG_METRICS> {
        Ok(DWRITE_OVERHANG_METRICS::default())
    }
    fn GetBreakConditions(
        &self,
        before: *mut DWRITE_BREAK_CONDITION,
        after: *mut DWRITE_BREAK_CONDITION,
    ) -> Result<()> {
        unsafe {
            *before = DWRITE_BREAK_CONDITION_NEUTRAL;
            // 바로 뒤 글과 한 줄에 있어야 한다.
            *after = DWRITE_BREAK_CONDITION_MAY_NOT_BREAK;
        }
        Ok(())
    }
}

impl Painter {
    /// 크기 `size`인 글을 너비 `width`에 놓는다. 줄 사이는 보통보다 조금 넓다.
    pub fn lay_out(&self, runs: &[Run], size: u16, width: f32) -> Result<Laid> {
        let (mut text, mut ranges) = (Vec::new(), Vec::new());
        for run in runs {
            let start = text.len();
            match run {
                Run::Text { text: t, .. } => text.extend(t.encode_utf16()),
                Run::Gap(_) => text.push(0xFFFC),
            }
            ranges.push(DWRITE_TEXT_RANGE {
                startPosition: start as u32,
                length: (text.len() - start) as u32,
            });
        }
        unsafe {
            let format = self.format(Font(size, Weight::Regular))?;
            let layout = self
                .write
                .CreateTextLayout(&text, &format, width.max(1.0), 100_000.0)?;
            layout
                .cast::<IDWriteTextLayout3>()?
                .SetLineSpacing(&DWRITE_LINE_SPACING {
                    method: DWRITE_LINE_SPACING_METHOD_PROPORTIONAL,
                    height: 1.2,
                    baseline: 1.1,
                    ..Default::default()
                })?;
            for (run, range) in runs.iter().zip(&ranges) {
                match run {
                    Run::Gap(side) => {
                        let gap: IDWriteInlineObject = Gap(*side).into();
                        layout.SetInlineObject(&gap, *range)?;
                    }
                    Run::Text {
                        weight,
                        color,
                        under,
                        struck,
                        ..
                    } => {
                        layout.SetFontWeight(weight.raw(), *range)?;
                        layout.SetUnderline(*under, *range)?;
                        layout.SetStrikethrough(*struck, *range)?;
                        let pen = Pen::new(self, 1.0);
                        let brush = pen.brush((*color).into(), Rect::default())?;
                        layout.SetDrawingEffect(&brush, *range)?;
                    }
                }
            }
            let mut laid = Laid {
                layout,
                ranges,
                size: (0.0, 0.0),
            };
            laid.measure()?;
            Ok(laid)
        }
    }
}

impl Laid {
    fn measure(&mut self) -> Result<()> {
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { self.layout.GetMetrics(&mut m)? };
        self.size = (m.widthIncludingTrailingWhitespace.ceil() + 1.0, m.height);
        Ok(())
    }

    /// 너비를 바꿔 다시 놓는다.
    pub fn fit(&mut self, width: f32) {
        let _ = unsafe { self.layout.SetMaxWidth(width.max(1.0)) };
        let _ = self.measure();
    }

    /// `run`번째 조각이 차지한 자리들. 줄이 바뀌면 여럿이다. 왼쪽 위가 (0, 0)이다.
    pub fn areas(&self, run: usize) -> Vec<Rect> {
        let Some(r) = self.ranges.get(run) else {
            return Vec::new();
        };
        let mut found = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
        let mut count = 0;
        for _ in 0..2 {
            let done = unsafe {
                self.layout.HitTestTextRange(
                    r.startPosition,
                    r.length,
                    0.0,
                    0.0,
                    Some(&mut found),
                    &mut count,
                )
            };
            if done.is_ok() {
                break;
            }
            // 자리가 모자랐다. 필요한 만큼 늘려 다시 한다.
            found.resize(count as usize, DWRITE_HIT_TEST_METRICS::default());
        }
        found.truncate(count as usize);
        found
            .iter()
            .map(|m| Rect::new(m.left, m.top, m.width, m.height))
            .collect()
    }
}

impl Pen<'_> {
    pub fn laid(&self, laid: &Laid, at: (f32, f32)) {
        let Ok(brush) = self.brush(Color(0xFF_FFFF, 1.0).into(), Rect::default()) else {
            return;
        };
        self.draw_layout(&laid.layout, Vector2 { x: at.0, y: at.1 }, &brush);
    }
}
