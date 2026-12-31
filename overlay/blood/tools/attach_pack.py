#!/usr/bin/env python3
"""앱에 들어갈 데이터를 실행 파일 뒤에 붙인다.

    attach_pack.py in.exe out.exe pack_dir data_dir

붙는 모양 (숫자는 모두 리틀 엔디언, 위치는 파일 처음부터):

    실행 파일 | 묶음들 | 목록 | 끝
    목록: 묶음마다 이름 길이 u16, 이름(UTF-8), 위치 u64, 크기 u64
    끝 36바이트: 실행 파일 크기 u64, 목록 위치 u64, 목록 크기 u64, 묶음 수 u32, "MEPHPACK"

읽는 쪽은 app/supply.blood다. 이미 붙어 있는 파일을 넣으면 떼고 다시 붙인다.
"""

import os
import struct
import sys
from pathlib import Path

MAGIC = b"MEPHPACK"
FOOTER = struct.Struct("<QQQI8s")
LOGO = Path(__file__).resolve().parent.parent.parent / "crates" / "app" / "logo.png"


def strip(exe: bytes) -> bytes:
    """이미 붙어 있으면 실행 파일만 남긴다."""
    if len(exe) < FOOTER.size:
        return exe
    base, at, size, _, magic = FOOTER.unpack_from(exe, len(exe) - FOOTER.size)
    if magic != MAGIC:
        return exe
    if not base <= at or at + size + FOOTER.size != len(exe):
        sys.exit("붙어 있는 데이터가 깨짐. 새로 만든 실행 파일로 다시 시도")
    return exe[:base]


def version(content: bytes) -> str:
    """guide.db.version과 같은 FNV-1a."""
    h = 0x811C9DC5
    for b in content:
        h = (h ^ b) * 0x01000193 & 0xFFFFFFFF
    return f"{h:08x}"


def check(packs: dict[str, bytes]) -> None:
    """head에 적힌 버전이 실제 묶음과 같은지. 다르면 앱이 켜지지 않는다."""
    cells = packs["head"].decode().splitlines()[0].split("\t")
    for wanted, name in zip(cells[2:5], ("data.db", "icons.bin", "notes.bin")):
        if version(packs[name]) != wanted:
            sys.exit(f"{name}이 head와 다름. 묶음을 다시 만들 것")


def attach(exe: bytes, packs: dict[str, bytes]) -> bytes:
    out = bytearray(strip(exe))
    base = len(out)
    table = bytearray()
    for name, content in packs.items():
        label = name.encode()
        table += struct.pack("<H", len(label)) + label + struct.pack("<QQ", len(out), len(content))
        out += content
    at = len(out)
    out += table
    out += FOOTER.pack(base, at, len(table), len(packs), MAGIC)
    return bytes(out)


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit("사용법: attach_pack.py in.exe out.exe pack_dir data_dir")
    source, target, pack, data = map(Path, sys.argv[1:])
    files = [
        pack / "head",
        pack / "data.db",
        pack / "icons.bin",
        pack / "notes.bin",
        LOGO,
        data / "cards.bin",
        data / "titles.bin",
    ]
    packs = {f.name: f.read_bytes() for f in files}
    check(packs)
    made = attach(source.read_bytes(), packs)
    # 쓰다가 멈춰도 반쪽짜리 실행 파일이 남지 않게 옆에 쓰고 이름을 바꾼다.
    fresh = target.with_name(target.name + ".tmp")
    fresh.write_bytes(made)
    os.replace(fresh, target)
    print(f"{target}: {len(made):,}바이트")


if __name__ == "__main__":
    main()
