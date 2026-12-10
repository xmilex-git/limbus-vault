#!/usr/bin/env python3
"""노트 본문의 Obsidian 전용 문법을 GitHub와 Obsidian 둘 다에서 보이는 문법으로 바꾼다.

- ![[X.webp|40]]   → ![40](상대경로/X.webp)        (Obsidian은 alt 숫자를 너비로 씀, GitHub는 원본 크기)
- [[공식명|약칭]]   → [약칭](상대경로/공식명.md)
- > [!tip] 제목     → > [!TIP]\\n> **제목**           (GitHub 알림 5종으로 맞춤)
frontmatter는 건드리지 않는다 (Obsidian 속성 링크는 [[ ]]여야 해서).
여러 번 돌려도 결과가 같다.

  python3 -I .claude/skills/limbus-guide/scripts/obsidian_to_gfm.py            # 림버스/ 전체
  python3 -I .claude/skills/limbus-guide/scripts/obsidian_to_gfm.py 파일.md ...  # 지정 파일만
"""
import os, re, sys

VAULT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..', '..'))
LIM = os.path.join(VAULT, '림버스')
CALLOUT = {'note': 'NOTE', 'info': 'NOTE', 'abstract': 'NOTE', 'summary': 'NOTE', 'question': 'NOTE', 'example': 'NOTE',
           'quote': 'NOTE', 'tip': 'TIP', 'hint': 'TIP', 'success': 'TIP', 'check': 'TIP', 'done': 'TIP',
           'important': 'IMPORTANT', 'warning': 'WARNING', 'caution': 'CAUTION', 'attention': 'WARNING',
           'danger': 'CAUTION', 'error': 'CAUTION', 'failure': 'CAUTION', 'bug': 'CAUTION'}

def index():
    idx = {}
    for root, dirs, files in os.walk(VAULT):
        dirs[:] = [d for d in dirs if not d.startswith('.')]
        for f in files:
            p = os.path.join(root, f)
            idx.setdefault(f, p)
            if f.endswith('.md'): idx.setdefault(f[:-3], p)
    return idx

def enc(path):
    return path.replace('%', '%25').replace(' ', '%20').replace('(', '%28').replace(')', '%29')

def rel(target, src):
    return enc(os.path.relpath(target, os.path.dirname(src)).replace(os.sep, "/"))

def convert_body(body, src, idx):
    def img(m):
        name, size = m.group(1), m.group(2)
        t = idx.get(name)
        if not t: return m.group(0)
        return f'![{size or ""}]({rel(t, src)})'
    body = re.sub(r'!\[\[([^\]|\\]+)(?:\\?\|(\d+)(?:x\d+)?)?\]\]', img, body)
    def link(m):
        name, label = m.group(1), m.group(2)
        t = idx.get(name)
        text = label or name
        return f'[{text}]({rel(t, src)})' if t else text
    body = re.sub(r'\[\[([^\]|\\#]+)(?:\\?\|([^\]]*))?\]\]', link, body)
    out = []
    for line in body.split('\n'):
        m = re.match(r'^(>\s*)\[!(\w+)\][-+]?\s*(.*)$', line)
        if m:
            t = m.group(2)
            kind = t.upper() if t.upper() in {'NOTE', 'TIP', 'IMPORTANT', 'WARNING', 'CAUTION'} else CALLOUT.get(t.lower(), 'NOTE')
            out.append(f'{m.group(1)}[!{kind}]')
            if m.group(3).strip(): out.append(f'{m.group(1)}**{m.group(3).strip()}**')
            continue
        out.append(line)
    return '\n'.join(out)

def convert_file(path, idx):
    t = open(path, encoding='utf-8').read()
    fm, body = '', t
    if t.startswith('---\n'):
        end = t.index('\n---', 4) + 4
        fm, body = t[:end], t[end:]
    new = fm + convert_body(body, path, idx)
    if new != t:
        open(path, 'w', encoding='utf-8').write(new)
        return True
    return False

def main(paths=None):
    idx = index()
    if not paths:
        paths = [os.path.join(r, f) for r, _, fs in os.walk(LIM) for f in fs if f.endswith('.md')]
    n = sum(convert_file(p, idx) for p in paths)
    print(f'converted {n}/{len(paths)} files')
    check(paths)

def check(paths):
    """본문에 남은 [[ ]]와 깨진 상대 링크를 보고한다. 노트가 없는 이름은 [[ ]]가 평문으로 바뀌어 있다."""
    import urllib.parse
    bad = 0
    for f in paths:
        t = open(f, encoding='utf-8').read()
        body = t[t.index('\n---', 4) + 4:] if t.startswith('---\n') else t
        if '[[' in body: print('WIKILINK LEFT', f); bad += 1
        for m in re.finditer(r'\]\(([^)\s]+)\)', body):
            u = m.group(1)
            if re.match(r'[a-z]+:', u): continue
            if not os.path.exists(os.path.normpath(os.path.join(os.path.dirname(f), urllib.parse.unquote(u)))):
                print('BROKEN', f, u); bad += 1
    print('link problems:', bad)

if __name__ == '__main__':
    main(sys.argv[1:])
