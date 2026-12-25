//! 게임 창을 알아보고 클라이언트 영역(제목 표시줄과 테두리를 뺀 부분)의 위치를 구한다.

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_HWNDPREV, GWL_EXSTYLE, GetClientRect, GetWindow, GetWindowDisplayAffinity,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, PWSTR};

pub use vision::frame::Area;

/// 창을 가진 프로세스의 실행 파일 이름이 `exe`인지 본다. 대소문자는 무시한다.
pub fn belongs_to(hwnd: HWND, exe: &str) -> bool {
    process_name(hwnd).is_some_and(|name| name.eq_ignore_ascii_case(exe))
}

fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    path.rsplit('\\').next().map(str::to_owned)
}

/// Windows에서 애니메이션 효과를 켜 두었는지. 끈 사람에게는 움직이는 것을 안 보여 준다.
pub fn likes_motion() -> bool {
    let mut on = BOOL(1);
    let out = Some((&raw mut on).cast());
    let _ =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, out, Default::default()) };
    on.as_bool()
}

/// 클라이언트 영역. 최소화됐거나 창이 사라졌으면 `None`.
pub fn client_area(hwnd: HWND) -> Option<Area> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        GetClientRect(hwnd, &mut rect).ok()?;
        ClientToScreen(hwnd, &mut origin).ok().ok()?;
    }
    (rect.right > 0 && rect.bottom > 0).then_some(Area {
        x: origin.x,
        y: origin.y,
        width: rect.right,
        height: rect.bottom,
    })
}

/// 그림자를 뺀, 눈에 보이는 창 테두리까지의 영역.
pub(crate) fn visible_bounds(hwnd: HWND) -> windows::core::Result<Area> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )?;
    }
    Ok(Area {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    })
}

fn is_ours(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

fn has(hwnd: HWND, style: WINDOW_EX_STYLE) -> bool {
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & style.0 != 0 }
}

/// 우리가 게임 위에 얹은 표시인지. 본 창은 아니다.
fn is_overlay(hwnd: HWND) -> bool {
    is_ours(hwnd) && has(hwnd, WS_EX_NOACTIVATE)
}

/// 화면을 뜰 때 안 찍히게 해 둔 우리 창인지.
fn is_unseen(hwnd: HWND) -> bool {
    let mut how = 0;
    is_ours(hwnd)
        && unsafe { GetWindowDisplayAffinity(hwnd, &mut how) }.is_ok()
        && how == WDA_EXCLUDEFROMCAPTURE.0
}

/// `hwnd` 바로 위에 있는 창. 우리 표시는 건너뛴다. 없거나 항상 위에 있는 창이면 `None`이다.
pub fn just_above(hwnd: HWND) -> Option<HWND> {
    let mut above = unsafe { GetWindow(hwnd, GW_HWNDPREV) }.ok()?;
    while !above.is_invalid() && is_overlay(above) {
        above = unsafe { GetWindow(above, GW_HWNDPREV) }.ok()?;
    }
    (!above.is_invalid() && !has(above, WS_EX_TOPMOST)).then_some(above)
}

/// 다른 창이 게임 화면 위에 겹쳐 있는지 본다. 화면에서 직접 복사하기 전에 확인해야
/// 메신저 알림 같은 남의 창이 그림에 들어가지 않는다. 클릭이 통과하는 오버레이는 세지 않는다.
pub fn is_covered(hwnd: HWND, area: Area) -> bool {
    let mut above = unsafe { GetWindow(hwnd, GW_HWNDPREV) };
    while let Ok(w) = above {
        if w.is_invalid() {
            break;
        }
        if !is_overlay(w) && !is_unseen(w) && blocks(w, area) {
            return true;
        }
        above = unsafe { GetWindow(w, GW_HWNDPREV) };
    }
    false
}

fn blocks(hwnd: HWND, area: Area) -> bool {
    let mut r = RECT::default();
    let mut cloaked = 0u32;
    unsafe {
        if !IsWindowVisible(hwnd).as_bool()
            || has(hwnd, WS_EX_TRANSPARENT)
            || GetWindowRect(hwnd, &mut r).is_err()
        {
            return false;
        }
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
    }
    cloaked == 0
        && r.left < area.x + area.width
        && r.right > area.x
        && r.top < area.y + area.height
        && r.bottom > area.y
}

/// 실행 파일 이름으로 보이는 창을 찾는다. 창을 전부 훑으므로 자주 부르지 않는다.
pub fn find(exe: &str) -> Option<HWND> {
    struct Search<'a> {
        exe: &'a str,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        let search = unsafe { &mut *(param.0 as *mut Search) };
        // 시작할 때 잠깐 뜨는 작은 창은 게임 화면이 아니다. 최소화된 게임은 게임이다.
        let whole = || {
            unsafe { IsIconic(hwnd) }.as_bool()
                || client_area(hwnd).is_some_and(|a| a.width >= 600 && a.height >= 300)
        };
        if unsafe { IsWindowVisible(hwnd) }.as_bool() && whole() && belongs_to(hwnd, search.exe) {
            search.found = Some(hwnd);
        }
        BOOL::from(search.found.is_none())
    }
    let mut search = Search { exe, found: None };
    // 찾아서 중간에 멈추면 오류로 돌아오므로 결과는 `found`로만 판단한다.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    search.found
}
