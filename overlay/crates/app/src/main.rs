//! 메피스토펠레스. 창 네 개를 띄우고 메시지를 나른다. 무엇을 보여 줄지는 `state`가 정한다.
//!
//! 보이지 않는 창(단축키·트레이) / 표시 창(클릭 통과) / 안내 띠(눌리지만 게임의 초점을 안 뺏음) /
//! 본 창(점마다 투명도가 있는 창, 닫으면 설정에 따라 앱도 끝남).
#![windows_subsystem = "windows"]

mod shell;
mod tray;

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::{HSTRING, w};

fn main() {
    if let Err(e) = shell::run() {
        let text = HSTRING::from(format!("시작 실패.\n{e}"));
        unsafe { MessageBoxW(None, &text, w!("메피스토펠레스"), MB_ICONERROR) };
    }
}
