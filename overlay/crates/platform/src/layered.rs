//! 뒤가 비치는 창. 점마다 투명도가 있어서 투명한 곳은 클릭이 아래 창으로 간다.

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, ULW_ALPHA, UpdateLayeredWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};
use windows::core::Result;

use crate::gdi::Canvas;

/// `canvas`를 화면의 `(x, y)`에 올린다. 창은 `WS_EX_LAYERED`여야 한다.
/// Windows가 그림을 가져가므로 부른 뒤에는 `canvas`를 버려도 된다.
pub fn show(hwnd: HWND, canvas: &Canvas, x: i32, y: i32) -> Result<()> {
    let (cx, cy) = canvas.size();
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            None,
            Some(&POINT { x, y }),
            Some(&SIZE { cx, cy }),
            Some(canvas.dc()),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            }),
            ULW_ALPHA,
        )
    }
}

/// 화면을 찍을 때 이 창이 안 나오게 한다. 우리가 그린 표시를 게임 화면으로 잘못 읽지 않기 위해서다.
pub fn hide_from_capture(hwnd: HWND) -> Result<()> {
    unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }
}

pub fn show_in_capture(hwnd: HWND) -> Result<()> {
    unsafe { SetWindowDisplayAffinity(hwnd, WDA_NONE) }
}
