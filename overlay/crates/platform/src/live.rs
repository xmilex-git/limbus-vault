//! 게임 창을 계속 잡아 두고 필요할 때 지금 모습을 꺼낸다.
//!
//! 화면을 복사하는 방식(GDI)은 한 번 볼 때마다 바탕화면 전체를 붙잡아서 게임이 끊겨 보인다.
//! 여기서는 Windows 창 캡처를 켜 둔 채로 그래픽 카드 안에서 줄이고, 작은 결과만 가져온다.
//! 위에 겹친 창이나 우리 표시는 찍히지 않는다.

use std::time::{Duration, Instant};

use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Error, Interface, Result, factory};

use crate::Frame;
use crate::window::{Area, visible_bounds};

/// 새 그림을 이만큼만 기다린다. 멈춘 창은 새 그림을 안 주므로 그때는 들고 있던 것을 쓴다.
const FRESH: Duration = Duration::from_millis(20);
/// 축소판을 만들 때 가져오는 그림의 최소 너비.
const SMALL: u32 = 128;

/// 창 안쪽 크기에 맞춘 그림판.
struct Board {
    size: (u32, u32),
    /// 창 안쪽 그림. 반씩 줄인 그림들이 딸려 있다.
    shot: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    level: u32,
    small: ID3D11Texture2D,
    small_size: (u32, u32),
    filled: bool,
}

pub struct Live {
    hwnd: HWND,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    board: Option<Board>,
}

impl Live {
    /// 부르는 스레드에서 WinRT를 초기화해 둬야 한다. 잡힌 창에 노란 테두리가 남는
    /// 옛 Windows에서는 실패한다.
    pub fn new(hwnd: HWND) -> Result<Self> {
        let item: GraphicsCaptureItem = unsafe {
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(hwnd)?
        };
        let (mut device, mut context) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT
                    | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let (Some(device), Some(context)) = (device, context) else {
            return Err(Error::new(E_FAIL, "그래픽 장치를 만들지 못했다"));
        };
        let dxgi: IDXGIDevice = device.cast()?;
        // 그래픽 카드가 바쁘면 게임이 먼저다.
        let _ = unsafe { dxgi.SetGPUThreadPriority(-7) };
        let winrt: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()? };
        let size = item.Size()?;
        // 한 장만 받아 두고, 꺼낼 때까지는 아무 일도 안 하게 한다.
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            size,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        session.SetIsBorderRequired(false)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        Ok(Self {
            hwnd,
            device,
            context,
            winrt,
            pool,
            session,
            size,
            board: None,
        })
    }

    /// 창 안쪽 `area`의 지금 모습을 담는다. 담을 것이 없으면 거짓.
    pub fn look(&mut self, area: Area) -> Result<bool> {
        let size = (area.width as u32, area.height as u32);
        if self.board.as_ref().is_none_or(|b| b.size != size) {
            self.board = Some(self.board_of(size)?);
        }
        // 들고 있던 그림은 지난번에 본 직후의 것이다. 버리고 새것을 기다린다.
        let mut last = self.pool.TryGetNextFrame().ok();
        if let Some(old) = &last {
            self.keep(old, area)?;
        }
        let started = Instant::now();
        while started.elapsed() < FRESH {
            if let Some(old) = last.take() {
                old.Close()?;
            }
            if let Ok(new) = self.pool.TryGetNextFrame() {
                self.keep(&new, area)?;
                new.Close()?;
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        Ok(self.board.as_ref().is_some_and(|b| b.filled))
    }

    fn board_of(&self, (width, height): (u32, u32)) -> Result<Board> {
        let mut level = 0;
        while width >> (level + 1) >= SMALL {
            level += 1;
        }
        let small_size = ((width >> level).max(1), (height >> level).max(1));
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: level + 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        };
        let shot = self.texture(&desc)?;
        let mut view = None;
        unsafe {
            self.device
                .CreateShaderResourceView(&shot, None, Some(&mut view))?;
        }
        Ok(Board {
            size: (width, height),
            view: view.ok_or_else(|| Error::from(E_FAIL))?,
            small: self.readable(small_size)?,
            shot,
            level,
            small_size,
            filled: false,
        })
    }

    fn texture(&self, desc: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
        let mut made = None;
        unsafe { self.device.CreateTexture2D(desc, None, Some(&mut made))? };
        made.ok_or_else(|| Error::from(E_FAIL))
    }

    /// 메모리로 읽어 올 수 있는 그림판.
    fn readable(&self, (width, height): (u32, u32)) -> Result<ID3D11Texture2D> {
        self.texture(&D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        })
    }

    /// 창 전체 그림에서 안쪽만 그림판에 옮긴다.
    fn keep(&mut self, frame: &Direct3D11CaptureFrame, area: Area) -> Result<()> {
        let now = frame.ContentSize()?;
        if now != self.size {
            // 창 크기가 바뀌었다. 받는 그림 크기도 맞춘다.
            self.size = now;
            self.pool.Recreate(
                &self.winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                1,
                now,
            )?;
            return Ok(());
        }
        let bounds = visible_bounds(self.hwnd)?;
        let Some(board) = &mut self.board else {
            return Ok(());
        };
        let (width, height) = board.size;
        let left = (area.x - bounds.x).max(0) as u32;
        let top = (area.y - bounds.y).max(0) as u32;
        if left + width > now.Width as u32 || top + height > now.Height as u32 {
            return Ok(());
        }
        unsafe {
            let texture: ID3D11Texture2D = frame
                .Surface()?
                .cast::<IDirect3DDxgiInterfaceAccess>()?
                .GetInterface()?;
            let inside = D3D11_BOX {
                left,
                top,
                front: 0,
                right: left + width,
                bottom: top + height,
                back: 1,
            };
            self.context
                .CopySubresourceRegion(&board.shot, 0, 0, 0, 0, &texture, 0, Some(&inside));
            self.context.Flush();
        }
        board.filled = true;
        Ok(())
    }

    /// 담아 둔 모습을 `width`×`height`로 줄인다.
    pub fn thumb(&self, width: usize, height: usize) -> Result<Vec<u8>> {
        let board = self.board.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        unsafe {
            self.context.GenerateMips(&board.view);
            self.context.CopySubresourceRegion(
                &board.small,
                0,
                0,
                0,
                0,
                &board.shot,
                board.level,
                None,
            );
        }
        let small = self.read(&board.small, board.small_size)?;
        Ok(shrink(&small, width, height))
    }

    /// 담아 둔 모습 그대로. 메모리를 아끼려고 읽어 오는 그림판은 쓰고 버린다.
    pub fn picture(&self) -> Result<Frame> {
        let board = self.board.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        let full = self.readable(board.size)?;
        unsafe {
            self.context
                .CopySubresourceRegion(&full, 0, 0, 0, 0, &board.shot, 0, None);
        }
        self.read(&full, board.size)
    }

    fn read(&self, from: &ID3D11Texture2D, (width, height): (u32, u32)) -> Result<Frame> {
        let row = width as usize * 4;
        let mut pixels = Vec::with_capacity(row * height as usize);
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(from, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for y in 0..height as usize {
                let start = mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize);
                pixels.extend_from_slice(std::slice::from_raw_parts(start, row));
            }
            self.context.Unmap(from, 0);
        }
        Ok(Frame {
            width,
            height,
            pixels,
        })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// 칸마다 안에 든 점의 평균을 낸다.
fn shrink(frame: &Frame, width: usize, height: usize) -> Vec<u8> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let span = |i: usize, parts: usize, all: usize| {
        let from = i * all / parts;
        from..((i + 1) * all / parts).max(from + 1).min(all.max(from + 1))
    };
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let (mut sum, mut count) = ([0u32; 4], 0);
            for v in span(y, height, h) {
                for u in span(x, width, w) {
                    let at = (v.min(h - 1) * w + u.min(w - 1)) * 4;
                    for (s, p) in sum.iter_mut().zip(&frame.pixels[at..at + 4]) {
                        *s += u32::from(*p);
                    }
                    count += 1;
                }
            }
            out.extend(sum.map(|s| (s / count) as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_averages_each_cell() {
        let frame = Frame {
            width: 4,
            height: 2,
            pixels: [0u8, 100, 200, 200, 100, 200, 200, 200]
                .iter()
                .flat_map(|v| [*v; 4])
                .collect(),
        };
        assert_eq!(
            shrink(&frame, 2, 1),
            [100, 100, 100, 100, 200, 200, 200, 200]
        );
    }

    #[test]
    fn a_window_smaller_than_the_thumb_still_fills_every_cell() {
        let frame = Frame {
            width: 3,
            height: 1,
            pixels: vec![50; 12],
        };
        assert_eq!(shrink(&frame, 8, 4), vec![50; 8 * 4 * 4]);
    }
}
