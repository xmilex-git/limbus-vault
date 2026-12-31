#!/usr/bin/env python3
"""Rust판과 Blood판 `replay`의 출력을 화면마다 견준다.

    compare_replay.py rust.txt blood.txt

걸린 시간은 빼고 본다. 다른 화면이 하나라도 있으면 1로 끝난다.
Rust판은 REPLAY_ALL을 켜고 같은 화면 폴더로 돌린다.
"""

import difflib
import re
import sys
from pathlib import Path

# 화면 하나의 첫 줄: `0001 상점 Some(3) 123ms 고름 [...] ...`
HEAD = re.compile(r"^(.{1,4}) \S+ (?:None|Some\(\d+\)) \d+ms 고름 \[")
MILLIS = re.compile(r"\b\d+(?:\.\d+)?ms\b")
TABLE = "| 화면 |"


def read(path: Path) -> str:
    """PowerShell의 `>`는 UTF-16으로 적는다."""
    raw = path.read_bytes()
    if raw.startswith((b"\xff\xfe", b"\xfe\xff")):
        return raw.decode("utf-16")
    return raw.decode("utf-8-sig", errors="replace")


def split(text: str) -> tuple[dict[str, list[str]], list[str]]:
    """화면마다의 줄들과, 어느 화면에도 들지 않은 줄들(실패한 까닭 등)."""
    groups: dict[str, list[str]] = {}
    loose: list[str] = []
    current = loose
    for line in text.split("\n"):
        line = line.rstrip("\r")
        if line.startswith(TABLE):
            break  # 표는 위의 것을 센 것뿐이다.
        if line.startswith("실패: "):
            loose.append(line)
            continue
        if head := HEAD.match(line):
            key, n = head[1], 2
            while key in groups:
                key, n = f"{head[1]}#{n}", n + 1
            current = groups[key] = []
            line = MILLIS.sub("_ms", line, count=1)
        if line:
            current.append(line)
    return groups, loose


def main() -> int:
    if len(sys.argv) != 3:
        print("사용법: compare_replay.py rust.txt blood.txt", file=sys.stderr)
        return 2
    sys.stdout.reconfigure(encoding="utf-8")
    (rust, rust_loose), (blood, blood_loose) = (split(read(Path(p))) for p in sys.argv[1:])
    for name, loose in (("rust", rust_loose), ("blood", blood_loose)):
        for line in loose:
            print(f"{name}: {line}")
    if not rust or not blood:
        print(f"화면이 없음: rust {len(rust)}장, blood {len(blood)}장")
        return 1

    ids = sorted(rust.keys() | blood.keys())
    different = [i for i in ids if rust.get(i) != blood.get(i)]
    print(f"{len(ids)}장 가운데 {len(ids) - len(different)}장 같음, {len(different)}장 다름")
    for i in different:
        print()
        if i not in rust or i not in blood:
            print(f"{i}: {'rust' if i not in rust else 'blood'} 출력에 없음")
            continue
        for line in difflib.unified_diff(rust[i], blood[i], f"rust/{i}", f"blood/{i}", lineterm=""):
            print(line)
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
