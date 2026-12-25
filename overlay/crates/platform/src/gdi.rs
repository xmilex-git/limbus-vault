//! 화면의 일부를 메모리로 복사한다. 그래픽 장치를 만들지 않아 가볍지만, 위에 겹친 창도 같이 찍힌다.

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HALFTONE, HBITMAP, HDC, HGDIOBJ,
    ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::core::Result;

use crate::Frame;
use crate::window::Area;

/// 정해진 크기의 재사용 버퍼. 화면을 이 크기로 줄여서 담는다.
pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Result<Self> {
        assert!(width > 0 && height > 0);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // 음수면 위에서 아래로 저장된다.
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let original = SelectObject(dc, bitmap.into());
            SetStretchBltMode(dc, HALFTONE);
            Ok(Self {
                dc,
                bitmap,
                original,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }

    pub fn from_frame(frame: &Frame) -> Result<Self> {
        let canvas = Self::new(frame.width as i32, frame.height as i32)?;
        assert_eq!(
            frame.pixels.len(),
            frame.width as usize * frame.height as usize * 4
        );
        unsafe {
            std::ptr::copy_nonoverlapping(frame.pixels.as_ptr(), canvas.bits, frame.pixels.len());
        }
        Ok(canvas)
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }
    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn pixels(&mut self) -> &mut [u8] {
        let len = self.width as usize * self.height as usize * 4;
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, len)
        }
    }

    /// 그려 둔 그림을 꺼낸다.
    pub fn frame(&self) -> Frame {
        let len = self.width as usize * self.height as usize * 4;
        let _ = unsafe { GdiFlush() };
        Frame {
            width: self.width as u32,
            height: self.height as u32,
            pixels: unsafe { std::slice::from_raw_parts(self.bits, len) }.to_vec(),
        }
    }

    /// 화면의 `area`를 복사한다. 크기가 다르면 평균을 내며 줄인다.
    pub fn grab(&mut self, area: Area) -> Result<&[u8]> {
        unsafe {
            let screen = GetDC(None);
            let copied = if (area.width, area.height) == (self.width, self.height) {
                BitBlt(
                    self.dc,
                    0,
                    0,
                    self.width,
                    self.height,
                    Some(screen),
                    area.x,
                    area.y,
                    SRCCOPY,
                )
            } else {
                StretchBlt(
                    self.dc,
                    0,
                    0,
                    self.width,
                    self.height,
                    Some(screen),
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    SRCCOPY,
                )
                .ok()
            };
            ReleaseDC(None, screen);
            copied?;
            let _ = GdiFlush();
            Ok(std::slice::from_raw_parts(
                self.bits,
                self.width as usize * self.height as usize * 4,
            ))
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// 원본 크기 그대로 한 장 찍는다.
pub fn capture(area: Area) -> Result<Frame> {
    let mut canvas = Canvas::new(area.width, area.height)?;
    let pixels = canvas.grab(area)?.to_vec();
    Ok(Frame {
        width: area.width as u32,
        height: area.height as u32,
        pixels,
    })
}
