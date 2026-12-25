//! 실행 파일에 아이콘·버전·매니페스트를 넣는다. `.res`는 단순한 형식이라 리소스 컴파일러 없이 쓴다.

use std::path::Path;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
</assembly>"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let icon = std::fs::read("icon.ico").expect("icon.ico");
    let mut res = Vec::new();
    // 32비트 리소스 파일은 빈 항목으로 시작한다.
    entry(&mut res, 0, 0, &[]);

    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut group = icon[..6].to_vec();
    for i in 0..usize::from(count) {
        let head = &icon[6 + i * 16..][..16];
        let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap()) as usize;
        entry(&mut res, 3, i as u16 + 1, &icon[number(12)..][..number(8)]);
        group.extend(&head[..12]);
        group.extend((i as u16 + 1).to_le_bytes());
    }
    entry(&mut res, 14, 1, &group);
    entry(&mut res, 16, 1, &version());
    entry(&mut res, 24, 1, MANIFEST.as_bytes());

    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("app.res");
    std::fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

fn entry(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    let korean: u16 = if kind == 0 { 0 } else { 0x0412 };
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for v in [0xFFFF, kind, 0xFFFF, id, 0, 0, 0, korean] {
        res.extend(v.to_le_bytes());
    }
    res.extend([0; 8]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

/// 파일 속성과 작업 관리자에 보이는 이름과 버전.
fn version() -> Vec<u8> {
    let text = std::env::var("CARGO_PKG_VERSION").unwrap();
    let n: Vec<u32> = text.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let mut fixed = Vec::new();
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16);
    for v in [
        0xFEEF_04BD,
        0x1_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend(u32::to_le_bytes(v));
    }
    let strings: Vec<u8> = [
        ("FileDescription", "메피스토펠레스"),
        ("ProductName", "메피스토펠레스"),
        ("InternalName", "mephistopheles"),
        ("OriginalFilename", "mephistopheles.exe"),
        ("FileVersion", &text),
        ("ProductVersion", &text),
        ("LegalCopyright", "MIT"),
    ]
    .iter()
    .flat_map(|(name, value)| {
        let value: Vec<u8> = wide(value);
        let mut b = block(name, value.len() as u16 / 2, 1, &value);
        b.resize(b.len().next_multiple_of(4), 0);
        b
    })
    .collect();
    let table = block("041204B0", 0, 1, &strings);
    let mut children = block("StringFileInfo", 0, 1, &table);
    children.resize(children.len().next_multiple_of(4), 0);
    let translation = block("Translation", 4, 0, &[0x12, 0x04, 0xB0, 0x04]);
    children.extend(block("VarFileInfo", 0, 1, &translation));
    fixed.extend(children);
    block("VS_VERSION_INFO", 52, 0, &fixed)
}

fn wide(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

/// 버전 정보의 한 덩어리: 길이, 값 길이, 종류, 이름, 내용.
fn block(name: &str, value: u16, kind: u16, content: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend(value.to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend(wide(name));
    out.resize(out.len().next_multiple_of(4), 0);
    out.extend(content);
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}
