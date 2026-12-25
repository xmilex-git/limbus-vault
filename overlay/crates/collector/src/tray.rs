//! 작업 표시줄 알림 아이콘과 메뉴.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    Shell_NotifyIconW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDI_APPLICATION, LoadIconW,
    MB_ICONERROR, MB_OK, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, PostMessageW,
    SW_SHOWNORMAL, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_LBUTTONUP,
    WM_NULL, WM_RBUTTONUP,
};
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    TogglePause = 1,
    OpenFolder,
    Quit,
}

/// 살아 있는 동안 알림 아이콘을 보여 준다.
pub struct Icon(NOTIFYICONDATAW);

impl Icon {
    pub fn add(owner: HWND, message: u32, hotkey: bool) -> Self {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: owner,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_INFO,
            uCallbackMessage: message,
            hIcon: unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default(),
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        copy(&mut data.szTip, "거울 던전 화면 수집");
        copy(&mut data.szInfoTitle, "화면 수집 시작함");
        copy(
            &mut data.szInfo,
            if hotkey {
                "림버스 화면이 바뀔 때마다 이 PC에 저장함. 바로 저장: Ctrl+Shift+F9"
            } else {
                "림버스 화면이 바뀔 때마다 이 PC에 저장함. Ctrl+Shift+F9는 다른 프로그램이 사용 중."
            },
        );
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
        Self(data)
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.0) };
    }
}

fn copy(target: &mut [u16], text: &str) {
    let last = target.len() - 1;
    for (slot, unit) in target[..last].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

pub fn wants_menu(lparam: LPARAM) -> bool {
    matches!(lparam.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP)
}

pub fn show_menu(owner: HWND, summary: &str, paused: bool) -> Option<Command> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let check = if paused { MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(summary));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, check, Command::TogglePause as usize, w!("잠시 멈춤"));
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            Command::OpenFolder as usize,
            w!("저장 폴더 열기"),
        );
        let _ = AppendMenuW(menu, MF_STRING, Command::Quit as usize, w!("종료"));

        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // 이렇게 해야 메뉴 바깥을 눌렀을 때 메뉴가 닫힌다 (TrackPopupMenu 문서).
        let _ = SetForegroundWindow(owner);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            at.x,
            at.y,
            None,
            owner,
            None,
        );
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        [Command::TogglePause, Command::OpenFolder, Command::Quit]
            .into_iter()
            .find(|c| *c as i32 == picked.0)
    }
}

pub fn open_folder(dir: &Path) {
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(dir),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// 바로 저장의 결과를 소리로 알린다. 게임 화면을 가리지 않기 위해서다.
pub fn beep(ok: bool) {
    let _ = unsafe { MessageBeep(if ok { MB_OK } else { MB_ICONERROR }) };
}
