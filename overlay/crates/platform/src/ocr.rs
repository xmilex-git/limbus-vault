//! Windows에 들어 있는 한국어 글자 읽기(OCR).

use windows::Globalization::Language;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap,
};
use windows::Media::Ocr::OcrEngine;
use windows::Win32::System::WinRT::IMemoryBufferByteAccess;
use windows::core::{Interface, Result, h};

use crate::{Frame, Line};

pub struct Reader {
    engine: OcrEngine,
}

impl Reader {
    /// 한국어 글자 읽기가 PC에 없으면 `None`.
    pub fn new() -> Result<Option<Self>> {
        let korean = Language::CreateLanguage(h!("ko"))?;
        if !OcrEngine::IsLanguageSupported(&korean)? {
            return Ok(None);
        }
        Ok(Some(Self {
            engine: OcrEngine::TryCreateFromLanguage(&korean)?,
        }))
    }

    /// 끝날 때까지 기다린다. 화면 스레드에서 부르지 않는다.
    pub fn read(&self, frame: &Frame) -> Result<Vec<Line>> {
        let bitmap = to_bitmap(frame)?;
        let result = self.engine.RecognizeAsync(&bitmap)?.join()?;
        bitmap.Close()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, 0f32, 0f32);
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                left = left.min(r.X);
                top = top.min(r.Y);
                right = right.max(r.X + r.Width);
                bottom = bottom.max(r.Y + r.Height);
            }
            lines.push(Line {
                text: line.Text()?.to_string_lossy(),
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            });
        }
        Ok(lines)
    }
}

impl vision::screen::Reader for Reader {
    fn read(&mut self, picture: &Frame) -> Vec<Line> {
        // 한 장 못 읽은 것은 다음에 다시 읽으면 되므로 빈 결과로 둔다.
        if picture.width == 0 || picture.height == 0 {
            return Vec::new();
        }
        Self::read(self, picture).unwrap_or_default()
    }
}

fn to_bitmap(frame: &Frame) -> Result<SoftwareBitmap> {
    let bitmap = SoftwareBitmap::CreateWithAlpha(
        BitmapPixelFormat::Bgra8,
        frame.width as i32,
        frame.height as i32,
        BitmapAlphaMode::Ignore,
    )?;
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::Write)?;
    let plane = buffer.GetPlaneDescription(0)?;
    let reference = buffer.CreateReference()?;
    let access: IMemoryBufferByteAccess = reference.cast()?;
    let (mut data, mut capacity) = (std::ptr::null_mut(), 0);
    let row = frame.width as usize * 4;
    unsafe {
        access.GetBuffer(&mut data, &mut capacity)?;
        let bytes = std::slice::from_raw_parts_mut(data, capacity as usize);
        for (y, line) in frame.pixels.chunks_exact(row).enumerate() {
            let start = plane.StartIndex as usize + y * plane.Stride as usize;
            bytes[start..start + row].copy_from_slice(line);
        }
    }
    reference.Close()?;
    buffer.Close()?;
    Ok(bitmap)
}
