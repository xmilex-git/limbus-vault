//! 사용자가 바꾸는 설정. `이름<탭>값` 한 줄씩 글로 저장한다.

use std::fmt::Write;

use platform::Area;

pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: u32,
    pub key: u32,
}

impl Hotkey {
    /// 글자·숫자·F키에 Ctrl이나 Alt가 붙은 것만. 게임 조작과 겹치지 않게 한다.
    pub fn usable(self) -> bool {
        let function = (0x70..=0x87).contains(&self.key);
        let letter = (0x30..=0x39).contains(&self.key) || (0x41..=0x5A).contains(&self.key);
        function || letter && self.mods & (MOD_CONTROL | MOD_ALT) != 0
    }

    pub fn label(self) -> String {
        let mut out = String::new();
        for (bit, name) in [
            (MOD_CONTROL, "Ctrl+"),
            (MOD_ALT, "Alt+"),
            (MOD_SHIFT, "Shift+"),
        ] {
            if self.mods & bit != 0 {
                out += name;
            }
        }
        match self.key {
            0x70..=0x87 => {
                let _ = write!(out, "F{}", self.key - 0x6F);
            }
            k => out.push(char::from_u32(k).unwrap_or('?')),
        }
        out
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub hotkey: Hotkey,
    pub marks: bool,
    pub panel: bool,
    /// 스크린샷에 본 창이 나오게 한다. 그러면 유리 뒤를 계속 볼 수 없다.
    pub capture: bool,
    /// 본 창을 닫아도 알림 영역에 남아 오버레이를 계속 띄운다.
    pub stay: bool,
    /// 본 창을 다른 창보다 항상 위에 둔다.
    pub pinned: bool,
    /// 사용자가 끌어서 옮긴 만큼 (게임 너비를 1로 본 비율).
    pub moved: (f32, f32),
    /// 본 창이 마지막에 있던 자리와 크기 (화면 픽셀). 다음에 그대로 띄운다.
    pub window: Option<Area>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: Hotkey {
                mods: MOD_CONTROL | MOD_SHIFT,
                key: 'G' as u32,
            },
            marks: true,
            panel: true,
            capture: false,
            stay: false,
            pinned: true,
            moved: (0.0, 0.0),
            window: None,
        }
    }
}

impl Settings {
    pub fn to_text(&self) -> String {
        let on = |b| if b { "켬" } else { "끔" };
        let window = self.window.map_or(String::new(), |a| {
            format!("창\t{}\t{}\t{}\t{}\n", a.x, a.y, a.width, a.height)
        });
        format!(
            "단축키\t{}\t{}\n표시\t{}\n패널\t{}\n캡처\t{}\n트레이\t{}\n항상 위\t{}\n옮김\t{}\t{}\n{window}",
            self.hotkey.mods,
            self.hotkey.key,
            on(self.marks),
            on(self.panel),
            on(self.capture),
            on(self.stay),
            on(self.pinned),
            self.moved.0,
            self.moved.1
        )
    }

    /// 모르는 줄과 말이 안 되는 값은 기본값으로 둔다.
    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            match cells[..] {
                ["단축키", mods, key] => {
                    if let (Ok(mods), Ok(key)) = (mods.parse(), key.parse())
                        && (Hotkey { mods, key }).usable()
                    {
                        s.hotkey = Hotkey { mods, key };
                    }
                }
                ["표시", v] => s.marks = v != "끔",
                ["패널", v] => s.panel = v != "끔",
                ["캡처", v] => s.capture = v == "켬",
                ["트레이", v] => s.stay = v == "켬",
                ["항상 위", v] => s.pinned = v != "끔",
                ["옮김", x, y] => {
                    let read = |v: &str| v.parse().ok().filter(|v: &f32| v.abs() <= 1.0);
                    if let (Some(x), Some(y)) = (read(x), read(y)) {
                        s.moved = (x, y);
                    }
                }
                ["창", x, y, w, h] => {
                    let all = [x, y, w, h].map(|v| v.parse::<i32>().ok());
                    if let [Some(x), Some(y), Some(w @ 1..), Some(h @ 1..)] = all {
                        s.window = Some(Area::new(x, y, w, h));
                    }
                }
                _ => {}
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving() {
        let s = Settings {
            hotkey: Hotkey {
                mods: MOD_ALT,
                key: 0x72,
            },
            marks: false,
            panel: true,
            capture: true,
            stay: true,
            pinned: false,
            moved: (0.25, -0.1),
            window: Some(Area::new(-1065, 551, 980, 660)),
        };
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(s.hotkey.label(), "Alt+F3");
    }

    #[test]
    fn nonsense_falls_back() {
        let text = "단축키\t0\t65\n옮김\tNaN\t9\n??\n";
        assert_eq!(Settings::from_text(text), Settings::default());
        assert_eq!(Settings::default().hotkey.label(), "Ctrl+Shift+G");
    }
}
