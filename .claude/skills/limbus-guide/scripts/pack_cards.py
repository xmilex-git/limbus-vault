"""테마팩 카드 그림에서 앱이 팩을 알아보는 무늬(overlay/data/cards.bin)를 만든다.

    python3 -I .claude/skills/limbus-guide/scripts/pack_cards.py

재료: cache/테마팩 무늬/<공식명>.png (영문 위키 카드에서 테두리 밖 흰 자리를 뺀 것, 93×180).
      `：`는 파일명에서도 그대로 쓴다. 재료가 없는 팩은 이미 만들어 둔 무늬를 그대로 둔다.
형식: 카드마다 이름 길이(1) · 이름(UTF-8) · 익스트림이면 1(1) · 16×28 RGB.
"""
import pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve()
ROOT = HERE.parents[4]
ART = HERE.parents[1] / "cache" / "테마팩 무늬"
OUT = ROOT / "overlay" / "data" / "cards.bin"
WIDE, TALL = 16, 28
SIZE = WIDE * TALL * 3


def old():
    cards, data = {}, OUT.read_bytes() if OUT.exists() else b""
    while data:
        n = data[0]
        cards[data[1 : 1 + n].decode()] = data[2 + n : 2 + n + SIZE]
        data = data[2 + n + SIZE :]
    return cards


def shrink(path):
    out = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-vf", f"scale={WIDE}:{TALL}:flags=area",
         "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        capture_output=True, check=True).stdout
    assert len(out) == SIZE, path
    return out


cards, out, missing = old(), b"", []
for line in (ROOT / "overlay/data/packs.tsv").read_text(encoding="utf8").splitlines():
    if not line or line.startswith("#"):
        continue
    name, kind = line.split("\t")[:2]
    art = ART / f"{name}.png"
    card = shrink(art) if art.exists() else cards.get(name)
    if card is None:
        missing.append(name)
        continue
    raw = name.encode()
    out += bytes([len(raw)]) + raw + bytes([kind == "익스트림"]) + card
OUT.write_bytes(out)
print(f"{OUT.name}: {len(out)}바이트, 그림 없는 팩: {', '.join(missing) or '없음'}")
