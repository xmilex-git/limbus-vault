//! 작업 표시줄 알림 아이콘과 메뉴.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HICON, MF_SEPARATOR, MF_STRING,
    PostMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_LBUTTONUP,
    WM_NULL, WM_RBUTTONUP,
};
use windows::core::{PCWSTR, w};

use app::ui::Act;

/// 살아 있는 동안 알림 아이콘을 보여 준다.
pub struct Icon(NOTIFYICONDATAW);

impl Icon {
    pub fn add(owner: HWND, message: u32, icon: HICON) -> Self {
        let mut icon = Self(NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: owner,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: message,
            hIcon: icon,
            ..Default::default()
        });
        copy(&mut icon.0.szTip, app::NAME);
        icon.show();
        icon
    }

    /// 탐색기가 다시 켜지면 아이콘이 사라지므로 그때도 부른다.
    pub fn show(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.0) };
    }

    pub fn say(&self, title: &str, text: &str) {
        let mut data = self.0;
        data.uFlags |= NIF_INFO;
        copy(&mut data.szInfoTitle, title);
        copy(&mut data.szInfo, text);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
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

/// 아이콘을 누르면 앱을 열고, 오른쪽 단추면 메뉴를 띄운다.
pub fn clicked(owner: HWND, lparam: LPARAM) -> Option<Act> {
    match lparam.0 as u32 {
        WM_LBUTTONUP => Some(Act::OpenHome),
        WM_RBUTTONUP => menu(owner),
        _ => None,
    }
}

fn menu(owner: HWND) -> Option<Act> {
    const OPEN: usize = 1;
    const QUIT: usize = 2;
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, OPEN, w!("메피스토펠레스 열기"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, QUIT, w!("끝내기"));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // 이렇게 해야 메뉴 바깥을 눌렀을 때 메뉴가 닫힌다 (TrackPopupMenu 문서).
        let _ = SetForegroundWindow(owner);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY;
        let picked = TrackPopupMenu(menu, flags, at.x, at.y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match picked.0 as usize {
            OPEN => Some(Act::OpenHome),
            QUIT => Some(Act::Quit),
            _ => None,
        }
    }
}
