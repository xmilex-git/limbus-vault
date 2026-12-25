//! Windows 내장 기능으로 그림 파일을 읽고 쓴다. 부르는 쪽에서 COM을 초기화해 둬야 한다.

use std::path::Path;

use windows::Win32::Foundation::{E_FAIL, GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_CUR, STREAM_SEEK_SET,
};
use windows::core::{Error, GUID, HSTRING, Interface, Result};

use crate::Frame;

fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// PNG로 저장한다. 투명도는 버린다.
pub fn write_png(path: &Path, frame: Frame) -> Result<()> {
    unsafe {
        let stream = wic()?.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        encode(&stream.cast()?, frame)
    }
}

/// PNG 파일이 될 바이트를 만든다.
pub fn png(frame: Frame) -> Result<Vec<u8>> {
    unsafe {
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        encode(&stream, frame)?;
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_CUR, Some(&mut size))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0; size as usize];
        let mut got = 0;
        stream
            .Read(bytes.as_mut_ptr().cast(), size as u32, Some(&mut got))
            .ok()?;
        bytes.truncate(got as usize);
        Ok(bytes)
    }
}

/// 새 버퍼를 만들지 않으려고 `frame`의 메모리를 그대로 쓴다.
fn encode(stream: &IStream, mut frame: Frame) -> Result<()> {
    let count = frame.width as usize * frame.height as usize;
    assert_eq!(frame.pixels.len(), count * 4);
    for i in 0..count {
        frame.pixels.copy_within(i * 4..i * 4 + 3, i * 3);
    }
    frame.pixels.truncate(count * 3);

    unsafe {
        let factory = wic()?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
        let mut output = None;
        encoder.CreateNewFrame(&mut output, std::ptr::null_mut())?;
        let output = output.ok_or_else(|| Error::from(E_FAIL))?;
        output.Initialize(None)?;
        output.SetSize(frame.width, frame.height)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        output.SetPixelFormat(&mut format)?;
        if format != GUID_WICPixelFormat24bppBGR {
            return Err(Error::new(E_FAIL, "PNG가 24비트 색을 받지 않는다"));
        }
        output.WritePixels(frame.height, frame.width * 3, &frame.pixels)?;
        output.Commit()?;
        encoder.Commit()
    }
}

/// Windows가 아는 형식(PNG, JPEG 등)의 그림을 읽는다.
pub fn read(path: &Path) -> Result<Frame> {
    unsafe {
        let decoder = wic()?.CreateDecoderFromFilename(
            &HSTRING::from(path),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        pixels(&decoder.GetFrame(0)?.cast()?, &GUID_WICPixelFormat32bppBGRA)
    }
}

/// 메모리에 있는 그림 파일을 그리기 좋게 푼다. 투명도를 색에 미리 곱해 둔다.
pub fn unpack(bytes: &[u8]) -> Result<Frame> {
    unpack_within(bytes, u32::MAX)
}

/// 너비가 `most`를 넘으면 줄여서 푼다. 화면에 보일 만큼만 메모리를 쓴다.
pub fn unpack_within(bytes: &[u8], most: u32) -> Result<Frame> {
    unsafe {
        let factory = wic()?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let picture = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        picture.GetSize(&mut width, &mut height)?;
        if width <= most {
            return pixels(&picture.cast()?, &GUID_WICPixelFormat32bppPBGRA);
        }
        let small = factory.CreateBitmapScaler()?;
        let by = f64::from(most.max(1)) / f64::from(width);
        let height = (f64::from(height) * by).round().max(1.0) as u32;
        small.Initialize(
            &picture,
            most.max(1),
            height,
            WICBitmapInterpolationModeFant,
        )?;
        pixels(&small.cast()?, &GUID_WICPixelFormat32bppPBGRA)
    }
}

fn pixels(picture: &IWICBitmapSource, format: &GUID) -> Result<Frame> {
    unsafe {
        let source = WICConvertBitmapSource(format, picture)?;
        let (mut width, mut height) = (0, 0);
        source.GetSize(&mut width, &mut height)?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        source.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
        Ok(Frame {
            width,
            height,
            pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    #[test]
    fn png_round_trip_keeps_every_pixel() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let (width, height) = (37u32, 11u32); // 줄 끝 정렬 문제를 잡으려고 홀수로 둔다.
        let pixels: Vec<u8> = (0..width * height)
            .flat_map(|i| {
                [
                    (i % 251) as u8,
                    (i * 7 % 253) as u8,
                    (i * 13 % 247) as u8,
                    255,
                ]
            })
            .collect();
        let path = std::env::temp_dir().join(format!("overlay-png-{}.png", std::process::id()));
        write_png(
            &path,
            Frame {
                width,
                height,
                pixels: pixels.clone(),
            },
        )
        .unwrap();
        let back = read(&path).unwrap();
        let bytes = png(Frame {
            width,
            height,
            pixels: pixels.clone(),
        })
        .unwrap();
        assert_eq!(unpack(&bytes).unwrap().pixels, pixels);
        let small = unpack_within(&bytes, 10).unwrap();
        assert_eq!((small.width, small.height), (10, 3));
        std::fs::remove_file(&path).unwrap();
        assert_eq!((back.width, back.height), (width, height));
        assert_eq!(back.pixels, pixels);
    }
}
