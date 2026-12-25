//! HTTPS로 파일 하나 받기. Windows에 들어 있는 WinHTTP를 쓴다.
//! 보내는 것은 주소와 앱 이름뿐이다.

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

/// WinHTTP 손잡이를 자동으로 닫는다.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Result<Self> {
        if raw.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// `https://host/path`를 받는다. `go_on`은 지금까지 받은 것을 보고 계속 받을지 정한다.
/// `go_on`이 멈추게 했으면 `None`. `limit`바이트를 넘으면 오류다.
pub fn get(
    host: &str,
    path: &str,
    limit: usize,
    mut go_on: impl FnMut(&[u8]) -> bool,
) -> Result<Option<Vec<u8>>> {
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("mephistopheles"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5_000, 5_000, 10_000, 10_000)?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            &HSTRING::from(host),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;

        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Err(Error::new(E_FAIL, format!("서버 응답 {status}")));
        }

        let mut body = Vec::new();
        let mut chunk = vec![0u8; 16 * 1024];
        loop {
            let mut got = 0;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut got,
            )?;
            if got == 0 {
                return Ok(Some(body));
            }
            body.extend_from_slice(&chunk[..got as usize]);
            if body.len() > limit {
                return Err(Error::new(E_FAIL, "받는 파일이 너무 큼"));
            }
            if !go_on(&body) {
                return Ok(None);
            }
        }
    }
}
