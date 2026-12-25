//! 실행 옵션. 평소에는 아무것도 주지 않는다. 시험할 때만 쓴다.

use std::path::PathBuf;

pub struct Options {
    /// 찍을 프로그램의 실행 파일 이름.
    pub exe: String,
    /// 저장할 폴더.
    pub out: PathBuf,
    /// 창이 앞에 있지 않아도 찍는다. 시작할 때 창이 이미 떠 있어야 한다.
    pub ignore_focus: bool,
}

impl Options {
    pub fn parse(args: impl Iterator<Item = String>) -> Self {
        let home = std::env::var_os("USERPROFILE").unwrap_or_default();
        let mut options = Self {
            exe: "LimbusCompany.exe".into(),
            // 문서나 사진 폴더는 OneDrive로 올라갈 수 있어서 쓰지 않는다.
            out: PathBuf::from(home).join("limbus-captures"),
            ignore_focus: false,
        };
        let mut args = args;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--exe" => options.exe = args.next().unwrap_or(options.exe),
                "--out" => options.out = args.next().map_or(options.out, PathBuf::from),
                "--ignore-focus" => options.ignore_focus = true,
                _ => {}
            }
        }
        options
    }
}
