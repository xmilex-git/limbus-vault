# 공략표 PNG 만들기 (아카 190572001 공략표와 같은 구성).
# 쓰기: python3 -I route_png.py <명세.json>
#   명세: scripts/routes/<덱> - <난이도>.json
#   출력: 림버스/_첨부/공략/<덱> - <난이도> 1 편성.png · 2 등반 루트.png · 3 익스트림.png · 4 속성별 기프트.png  (각 1920x1080)
# 슬라이드 3~4장:
#   1 편성/교체 스킬/시작 기프트 : 세로 인격 일러스트 표 + 시작 기프트 + 메모
#   2 등반 루트 (1~10층)        : 층 칸 10개. 층 꼬리표 → 팩 카드 그림 → 기프트 아이콘
#      칸에 "alt": {pack, label, items} 를 주면 같은 층의 다른 팩을 작은 카드로 아래에 붙인다
#      1번 장 아래 줄(선택): bench [대기 인격 공식명], crafts [{combo, to}], shop_groups [{label, gifts}]
#   3 익스트림 등반 루트 (11~15층): 팩 카드를 가운데 크게, 아래에 기프트
#   4 속성별 기프트 (명세에 by_keyword가 있을 때만): 먹을 기프트 전부를 속성별로 작은 아이콘 + 이름
#      by_keyword: [{label, items: [{g, at: 얻는 곳 꼬리표(예: 8층·합성), opt}]}]
# 그림 재료는 cache/ (git에 안 올림. 큰 그림) 를 먼저 쓰고, 없으면 보관함의 64px 아이콘을 쓴다.
#   cache/테마팩/<공식명>.webp  팩 카드 (없으면 글자 카드)
#   cache/인격/<공식명>.webp    세로 일러스트
#   cache/기프트/<공식명>.webp  128px 아이콘
# 등급·키워드는 보관함 노트에서 읽는다. Edge(또는 Chrome) 헤드리스로 찍는다.
import base64, json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
VAULT = os.path.abspath(os.path.join(HERE, '..', '..', '..', '..'))
V = os.path.join(VAULT, '림버스')
CACHE = os.path.join(HERE, '..', 'cache')
TIER = {1: 'I', 2: 'II', 3: 'III', 4: 'IV', 5: 'V'}
KW = {'화상': '#e8622c', '출혈': '#c81e36', '진동': '#d9a900', '파열': '#2fa35c', '침잠': '#2f6fe0',
      '호흡': '#57b6e6', '충전': '#12b5d8', '참격': '#8a8a8a', '관통': '#8a8a8a', '타격': '#8a8a8a'}
SW, SH = 1280, 720          # 슬라이드 CSS 크기. 1.5배로 찍어 1920x1080.
OCT = 'polygon(25% 0,75% 0,100% 25%,100% 75%,75% 100%,25% 100%,0 75%,0 25%)'
# 높이 계산용 고정 크기 (CSS와 같은 값)
TAG_H, CARD_W, BIG_H, SMALL_H, COMBO_H, ANY_H, GAP = 18, 100, 84, 70, 82, 76, 6
TINY_H = 50                  # 칸에 "compact": true 면 이름 없이 작은 아이콘 2열 (기프트가 많은 칸)
KG_N, KG_H, KG_GAP = 10, 58, 4   # 속성별 기프트: 한 줄 개수, 줄 높이, 묶음 사이
CARD_H = round(CARD_W * 600 / 325)

CSS = '''
*{box-sizing:border-box;margin:0;padding:0}
body{width:1280px;height:720px;background:#fff;font-family:"Malgun Gothic","Apple SD Gothic Neo",sans-serif;color:#111;padding:26px 36px 0;overflow:hidden;position:relative}
.hd{height:84px;display:flex;justify-content:space-between;align-items:flex-start}
.hd .deck{font-size:19px;font-weight:800;color:#555;display:flex;align-items:center;gap:6px}
.hd h1{font-size:33px;font-weight:900;letter-spacing:-1.5px;line-height:1.15}
.hd .memo{text-align:right;font-size:15px;font-weight:800;line-height:1.45;max-width:640px;padding-top:6px}
.chip{display:inline-block;color:#fff;font-size:11px;font-weight:800;border-radius:9px;padding:1px 7px;line-height:16px}
.src{position:absolute;right:36px;bottom:10px;font-size:10px;color:#999}
.lg{position:absolute;left:36px;bottom:9px;font-size:10.5px;color:#666;display:flex;align-items:center;gap:5px}
.lg .dot{width:9px;height:9px;border-radius:50%%;display:inline-block;margin-left:8px}
.lg .bx{width:12px;height:12px;display:inline-block;margin-left:8px;border-radius:2px}

/* 게임식 팔각 아이콘 틀 */
.fr{position:relative;width:var(--s);height:var(--s);flex:none}
.oct{position:absolute;inset:0;clip-path:%(OCT)s;background:repeating-linear-gradient(135deg,#d9b13c 0 5px,#3a2f14 5px 10px)}
.mid{position:absolute;inset:8%%;clip-path:%(OCT)s;background:#8a6d22}
.in{position:absolute;inset:11%%;clip-path:%(OCT)s;background:radial-gradient(circle at 50%% 45%%,#54452a,#1b160d 78%%);display:flex;align-items:center;justify-content:center}
.in img{width:88%%;height:88%%;object-fit:contain} .in span{color:#888;font-weight:900}
.tier{position:absolute;top:3%%;left:7%%;font-family:Impact,"Arial Narrow",sans-serif;font-weight:400;font-size:calc(var(--s)*.27);line-height:1;color:#ff9d2e;
  text-shadow:-1px -1px 0 #000,1px -1px 0 #000,-1px 1px 0 #000,1px 1px 0 #000;letter-spacing:.5px}
.kw{position:absolute;right:2%%;bottom:2%%;width:21%%;height:21%%;border-radius:50%%;border:1.5px solid #fff;box-shadow:0 0 0 1px #000}
.nm{font-size:10px;font-weight:700;line-height:1.15;text-align:center;word-break:keep-all;color:#222;text-wrap:balance}

/* 팩 카드 */
.pack{position:relative;flex:none}
.pack img{width:100%%;display:block}
.pack .ko{position:absolute;left:5%%;right:5%%;top:73.5%%;height:14.5%%;display:flex;align-items:center;justify-content:center;text-align:center;
  background:linear-gradient(180deg,transparent,#0b0b0bf2 22%%,#0b0b0bf2 78%%,transparent);color:#ffcf5c;font-weight:900;line-height:1.1;word-break:keep-all;text-wrap:balance;
  text-shadow:0 1px 2px #000}
.pack.ext .ko{left:13%%;right:13%%;top:78%%;height:13%%;color:#fff3d6;background:linear-gradient(180deg,transparent,#120707f5 20%%,#120707f5 80%%,transparent)}
.pack.txt{background:linear-gradient(170deg,#3c3c3c,#151515 60%%,#000);border:2px solid #000;border-radius:6px;display:flex;align-items:center;justify-content:center;
  color:#ffcf5c;font-weight:900;text-align:center;padding:6px;word-break:keep-all}
.pack .sub{position:absolute;left:0;right:0;bottom:-15px;font-size:10px;color:#666;text-align:center;font-weight:700}

/* 2: 등반 루트 */
.route{display:grid;grid-template-columns:repeat(%(NCOL)d,1fr);gap:10px}
.col{display:flex;flex-direction:column;align-items:center}
.tag{width:100%%;height:%(TAG_H)dpx;background:#161616;color:#fff;font-size:10px;font-weight:800;display:flex;align-items:center;justify-content:center;border-radius:2px;margin-bottom:6px}
.items{width:100%%;display:flex;flex-direction:column;align-items:center;gap:%(GAP)dpx;margin-top:8px}
.items.sub{margin-top:22px}
.g{display:flex;flex-direction:column;align-items:center;gap:3px}
.g.big{height:%(BIG_H)dpx} .g.small{height:%(SMALL_H)dpx;width:50%%} .g.tiny{height:%(TINY_H)dpx;width:50%%} .g.tiny .nm{display:none}
.pair{display:flex;width:100%%;justify-content:center}
.opt{opacity:.45}
.combo{width:100%%;height:%(COMBO_H)dpx;border:1.5px solid #7d44b8;border-radius:6px;background:#f6effc;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px}
.combo.opt{border-style:dashed}
.mats{display:flex;gap:3px;justify-content:center}
.res{display:flex;align-items:center;gap:3px} .res .nm{text-align:left;max-width:54px;font-size:9.5px} .arr{font-size:8px;color:#7d44b8}
.any .mats{flex-wrap:wrap;max-width:110px}
.any{width:100%%;height:%(ANY_H)dpx;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px}

/* 3: 익스트림 */
.ext{display:flex;justify-content:center;gap:44px;margin-top:4px}
.ecol{display:flex;flex-direction:column;align-items:center;width:150px}
.ecol .tag{background:#3b1557}
.ecol .items{gap:8px;margin-top:12px} .ecol .items.sub{margin-top:28px}
.ecol .g.big{height:auto} .ecol .nm{font-size:11.5px}
.erow{display:flex;gap:10px;justify-content:center;flex-wrap:wrap}

/* 1: 편성 */
.team{display:grid;grid-template-columns:repeat(%(NTEAM)d,1fr);border:1px solid #bbb;border-right:0}
.pc{border-right:1px solid #bbb;display:flex;flex-direction:column}
.pc .no{height:20px;font-size:10px;font-weight:800;display:flex;align-items:center;justify-content:center;border-bottom:1px solid #bbb}
.pc .art{height:212px;position:relative;background:#eee;overflow:hidden}
.pc .art img{width:100%%;height:100%%;object-fit:cover;object-position:50%% 0;display:block}
.pc .kws{position:absolute;left:6px;bottom:6px;display:flex;gap:4px}
.pc .pn{height:56px;font-size:15px;font-weight:900;line-height:1.2;padding:0 4px;text-align:center;word-break:keep-all;display:flex;flex-direction:column;align-items:center;justify-content:center;border-top:1px solid #bbb}
.pc .pn small{font-size:11px;font-weight:700;color:#444;text-wrap:balance}
.pc .ps{height:32px;font-size:18px;font-weight:900;display:flex;align-items:center;justify-content:center;border-top:1px solid #bbb;letter-spacing:1px}
.pc .pe{height:26px;font-size:11px;font-weight:700;color:#555;display:flex;align-items:center;justify-content:center;border-top:1px solid #bbb;text-align:center;padding:0 4px}
.below{display:flex;gap:28px;margin-top:22px;align-items:flex-start}
.sgs{display:flex;gap:22px}
.start{display:flex;gap:10px} .start .g{width:112px;height:auto} .start .nm{font-size:12px}
.lbl{font-size:12px;font-weight:900;color:#555;margin-bottom:6px}
.notes{flex:1;font-size:14px;font-weight:700;line-height:1.6;color:#222;padding-left:18px;border-left:4px solid #161616}
.notes li{margin-left:16px}
.more{display:flex;gap:26px;margin-top:10px;align-items:flex-start}
.more .lbl{margin-bottom:4px} .more .row{display:flex;gap:8px}
.more .bn{width:70px;text-align:center} .more .bn img{width:46px;height:46px;border-radius:6px;object-fit:cover;object-position:50%% 18%%}
.more .bn .nm{font-size:9.5px} .more .combo{width:122px;height:78px} .more .start .g{width:62px} .more .start{gap:4px} .more .start .nm{font-size:10px}

/* 4: 속성별 기프트 */
.kwcols{display:grid;grid-template-columns:1fr 1fr;gap:16px;margin-top:-6px}
.kwg{display:flex;border:1px solid #ccc;border-radius:5px;overflow:hidden;margin-bottom:%(KG_GAP)dpx}
.kwl{width:22px;flex:none;color:#fff;font-size:12px;font-weight:900;line-height:1.15;display:flex;align-items:center;justify-content:center;text-align:center}
.kwi{flex:1;display:grid;grid-template-columns:repeat(%(KG_N)d,minmax(0,1fr));grid-auto-rows:%(KG_H)dpx;padding-top:3px}
.kwi .g{position:relative;gap:1px} .kwi .nm{font-size:8.5px;line-height:1.1;letter-spacing:-.4px;width:100%%;overflow-wrap:anywhere}
.at{position:absolute;top:0;right:1px;background:#161616;color:#fff;font-size:8px;font-weight:800;line-height:11px;padding:0 3px;border-radius:3px;z-index:1}
'''

def b64(path):
    if not os.path.exists(path): return None
    ext = os.path.splitext(path)[1][1:]
    return f'data:image/{ext};base64,' + base64.b64encode(open(path, 'rb').read()).decode()

def asset(kind, name):
    """cache(큰 그림) 먼저, 없으면 보관함 64px 아이콘. kind: 기프트 | 인격 | 테마팩"""
    src = b64(os.path.join(CACHE, kind, name + '.webp'))
    if not src and kind != '테마팩':
        src = b64(os.path.join(V, '_첨부', kind, name + '.webp'))
        if src: print(f'cache 없음, 64px 아이콘 사용 ({kind}):', name)
    if not src: print(f'그림 없음 ({kind}):', name)
    return src

def front(folder, name, key):
    p = os.path.join(V, folder, name + '.md')
    if not os.path.exists(p):
        print(f'노트 없음 ({folder}):', name); return None
    m = re.search(rf'^{key}:\s*(.+)$', open(p, encoding='utf-8').read(), re.M)
    return m.group(1).strip().strip('"') if m else None

def esc(s): return s.replace('：：', '::').replace('&', '&amp;').replace('<', '&lt;')

def chips(kws):
    return ''.join(f'<span class="chip" style="background:{KW.get(k, "#777")}">{esc(k)}</span>' for k in kws)

def frame(name, size):
    kw = front('에고기프트', name, '키워드') or '범용'
    gr = front('에고기프트', name, '등급')
    src = asset('기프트', name)
    img = f'<img src="{src}">' if src else '<span>?</span>'
    tier = f'<b class="tier">{TIER.get(int(gr[0]), "")}</b>' if gr and gr[0].isdigit() else ''
    dot = f'<i class="kw" style="background:{KW[kw]}"></i>' if kw in KW else ''
    return (f'<div class="fr" style="--s:{size}px"><div class="oct"></div><div class="mid"></div>'
            f'<div class="in">{img}</div>{tier}{dot}</div>')

def gift(it, cls, size):
    o = ' opt' if it.get('opt') else ''
    return f'<div class="g {cls}{o}">{frame(it["g"], size)}<div class="nm">{esc(it["g"])}</div></div>'

def pack(name, width, ext=False, sub=''):
    # ext=True: 익스트림 팩 카드 (이름띠 위치가 다름). 익스트림 층의 하드 팩은 명세 칸에 "hard": true
    src = asset('테마팩', name)
    fs = max(10, round(width * 0.115))
    subh = f'<div class="sub">{esc(sub)}</div>' if sub else ''
    if not src:
        return (f'<div class="pack txt" style="width:{width}px;height:{round(width * 600 / 325)}px;font-size:{fs + 2}px">'
                f'{esc(name)}{subh}</div>')
    return (f'<div class="pack{" ext" if ext else ""}" style="width:{width}px"><img src="{src}">'
            f'<div class="ko" style="font-size:{fs}px">{esc(name)}</div>{subh}</div>')

def route_items(items, compact=False):
    """등반 루트 칸의 기프트들. 낱개가 3개 이하면 큰 아이콘 한 줄씩, 넘으면 작은 아이콘 2열.
    compact=True (명세 칸의 "compact": true): 이름 없이 작은 아이콘 2열. 기프트가 많아 넘칠 때 쓴다."""
    singles = [i for i in items if 'g' in i]
    small = len(singles) > 3 or compact
    row_h = TINY_H if compact else SMALL_H
    out, h, n, buf = [], 0, 0, []
    def flush():
        nonlocal h, n
        if buf:
            out.append(f'<div class="pair">{"".join(buf)}</div>'); h += row_h; n += 1; buf.clear()
    for it in items:
        o = ' opt' if it.get('opt') else ''
        if 'combo' in it:
            flush()
            mats = ''.join(frame(m, 28) for m in it['combo'])
            out.append(f'<div class="combo{o}"><div class="mats">{mats}</div><div class="res"><span class="arr">▶</span>'
                       f'{frame(it["to"], 40)}<div class="nm">{esc(it["to"])}</div></div></div>'); h += COMBO_H; n += 1
        elif 'any' in it:
            flush()
            ics = ''.join(frame(m, 24) for m in it['any'])
            out.append(f'<div class="any{o}"><div class="mats">{ics}</div><div class="nm">{esc(it.get("label", ""))}</div></div>'); h += ANY_H; n += 1
        elif small:
            buf.append(gift(it, 'tiny' if compact else 'small', 44))
            if len(buf) == 2: flush()
        else:
            out.append(gift(it, 'big', 58)); h += BIG_H; n += 1
    flush()
    return ''.join(out), h + GAP * max(n - 1, 0)

def head(spec, title, memo=''):
    memo_h = '<br>'.join(esc(m) for m in memo) if isinstance(memo, list) else esc(memo)
    return (f'<div class="hd"><div><div class="deck">{esc(spec["deck"])} {chips(spec.get("keywords", []))}</div>'
            f'<h1>{esc(title)}</h1></div><div class="memo">{memo_h}</div></div>')

LEGEND = ('<div class="lg">왼쪽 위 = 등급 · 오른쪽 아래 점 = 키워드'
          + ''.join(f'<i class="dot" style="background:{KW[k]}"></i>{k}' for k in ['출혈', '충전', '화상', '진동', '파열', '침잠', '호흡'])
          + '<i class="bx" style="border:1.5px solid #7d44b8;background:#f6effc"></i>합성 (재료 ▶ 완성)'
          '<i class="bx" style="background:#ccc"></i>흐림 = 챙길 수 있으면</div>')

def page(spec, body, ncol=10, legend=True):
    css = CSS % dict(OCT=OCT, NCOL=ncol, NTEAM=max(len(spec.get('team', [])), 1), TAG_H=TAG_H, GAP=GAP,
                     BIG_H=BIG_H, SMALL_H=SMALL_H, TINY_H=TINY_H, COMBO_H=COMBO_H, ANY_H=ANY_H,
                     KG_N=KG_N, KG_H=KG_H, KG_GAP=KG_GAP)
    return (f'<!DOCTYPE html><html><head><meta charset="utf-8"><style>{css}</style></head><body>{body}'
            f'{LEGEND if legend else ""}<div class="src">{esc(spec.get("source", ""))}</div></body></html>')

def full(name):
    # 공식명 그대로 두 줄로: 인격 이름 / 수감자
    title, sinner = name.rsplit(' ', 1)
    return f'<small>{esc(title)}</small>{esc(sinner)}'

def slide_team(spec):
    cells = ''
    for i, p in enumerate(spec['team'], 1):
        src = asset('인격', p['name'])
        kws = [re.sub(r'\s*\(.*?\)', '', k).strip() for k in (front('인격', p['name'], '키워드') or '').split('·')]
        ego = f'<div class="pe">{esc(p["ego"])}</div>' if any(q.get('ego') for q in spec['team']) and p.get('ego') is not None else \
              ('<div class="pe"></div>' if any(q.get('ego') for q in spec['team']) else '')
        cells += (f'<div class="pc"><div class="no">{i}번</div><div class="art">{f"<img src={chr(34)}{src}{chr(34)}>" if src else ""}'
                  f'<div class="kws">{chips([k for k in kws if k])}</div></div><div class="pn">{full(p["name"])}</div>'
                  f'<div class="ps">{esc(p.get("skill", ""))}</div>{ego}</div>')
    # 시작 기프트: start + start_label (한 묶음) 또는 start_groups [{label, gifts}] (여러 묶음)
    groups = spec.get('start_groups') or [{'label': f'시작 기프트 ({spec.get("start_label", "")})', 'gifts': spec.get('start', [])}]
    n = sum(len(g['gifts']) for g in groups)
    size = 100 if n <= 4 else 76 if n <= 6 else 62
    start = ''.join(f'<div><div class="lbl">{esc(g["label"])}</div><div class="start">'
                    + ''.join(f'<div class="g" style="width:{size + 22}px">{frame(x, size)}<div class="nm">{esc(x)}</div></div>' for x in g['gifts'])
                    + '</div></div>' for g in groups)
    notes = ''.join(f'<li>{esc(n)}</li>' for n in spec.get('notes', []))
    # 아래 줄: 대기 인격 · 먼저 만들 합성 · 상점에서 살 것
    more = ''
    if spec.get('bench'):
        more += '<div><div class="lbl">대기 (왼쪽부터 ' + str(len(spec['team']) + 1) + '번)</div><div class="row">'
        more += ''.join(f'<div class="bn"><img src="{asset("인격", b)}"><div class="nm">{esc(b)}</div></div>' for b in spec['bench']) + '</div></div>'
    if spec.get('crafts'):
        more += f'<div><div class="lbl">{esc(spec.get("crafts_label", "먼저 만들 합성"))}</div><div class="row">{route_items(spec["crafts"])[0]}</div></div>'
    for g in spec.get('shop_groups', []):
        more += (f'<div><div class="lbl">{esc(g["label"])}</div><div class="start">'
                 + ''.join(f'<div class="g">{frame(x, 46)}<div class="nm">{esc(x)}</div></div>' for x in g['gifts']) + '</div></div>')
    tight = '<style>.pc .art{height:190px} .pc .pn{height:50px} .pc .ps{height:30px} .pc .pe{height:24px} .below{margin-top:14px}</style>' if more else ''
    # 12명(대기 포함)처럼 칸이 좁으면 일러스트 아래쪽 이름 글자가 보이지 않게 낮게 자르고 키워드 칩을 줄인다
    narrow = ('<style>.pc .art{height:106px} .pc .kws{left:3px;bottom:4px;gap:2px} .pc .kws *{white-space:nowrap;font-size:8px;padding:1px 4px}'
              '.pc .pn{font-size:12px;height:62px;padding:0 2px} .pc .pn small{font-size:9.5px;letter-spacing:-.3px} .pc .ps{font-size:15px}</style>') if len(spec['team']) > 8 else ''
    body = (narrow + tight + head(spec, '편성 / 교체 스킬 / 시작 기프트', spec.get('team_memo', ''))
            + f'<div class="team">{cells}</div><div class="below"><div class="sgs">{start}</div><ul class="notes">{notes}</ul></div>'
            + (f'<div class="more">{more}</div>' if more else ''))
    return page(spec, body, legend=False)

def slide_route(spec):
    cols = [c for s in spec['sections'] if not s.get('extreme') for c in s['cols']]
    out, hmax = [], 0
    for c in cols:
        items, h = route_items(c.get('items', []), c.get('compact', False))
        sub = c.get('sub', '')
        if c.get('alt'):      # 같은 층의 다른 선택지: 작은 카드 + 기프트
            ai, ah = route_items(c['alt'].get('items', []))
            items += (f'<div style="text-align:center;font-size:11px;font-weight:800;color:#555;line-height:16px">{esc(c["alt"].get("label", "또는"))}</div>'
                      f'<div style="display:flex;justify-content:center">{pack(c["alt"]["pack"], 74)}</div>{ai}')
            h += 16 + round(74 * 600 / 325) + ah + GAP * 3
        out.append(f'<div class="col"><div class="tag">{esc(c["floor"])}</div>{pack(c["pack"], CARD_W, sub=sub)}'
                   f'<div class="items{" sub" if sub else ""}">{items}</div></div>')
        hmax = max(hmax, TAG_H + 6 + CARD_H + (22 if sub else 8) + h)
    total = 26 + 84 + hmax + 26
    if total > SH: print(f'!! 등반 루트가 {total - SH}px 넘쳐요. 선택 기프트를 줄이세요.')
    return page(spec, head(spec, '등반 루트', spec.get('route_memo', '')) + f'<div class="route">{"".join(out)}</div>', ncol=len(cols))

def slide_ext(spec):
    cols = [c for s in spec['sections'] if s.get('extreme') for c in s['cols']]
    out = []
    for c in cols:
        gs = ''.join(gift(i, 'big', 66) for i in c.get('items', []) if 'g' in i)
        out.append(f'<div class="ecol"><div class="tag">{esc(c["floor"])}</div>{pack(c["pack"], 150, ext=not c.get("hard"), sub=c.get("sub", ""))}'
                   f'<div class="items{" sub" if c.get("sub") else ""}"><div class="erow">{gs}</div></div></div>')
    return page(spec, head(spec, '익스트림 등반 루트', spec.get('ext_memo', '')) + f'<div class="ext">{"".join(out)}</div>')

def slide_keyword(spec):
    groups = spec['by_keyword']
    wide = lambda i: len(i['g']) > 14      # 이름이 아주 길면 두 칸
    hs = [-(-sum(1 + wide(i) for i in g['items']) // KG_N) * KG_H + 5 + KG_GAP for g in groups]
    cut = min(range(1, len(groups) + 1), key=lambda i: max(sum(hs[:i]), sum(hs[i:])))   # 순서는 그대로 두 단으로
    over = 26 + 84 - 6 + max(sum(hs[:cut]), sum(hs[cut:])) + 26 - SH
    if over > 0: print(f'!! 속성별 기프트가 {over}px 넘쳐요.')
    def group(g):
        cells = ''
        for i in g['items']:
            span = " style='grid-column:span 2'" if wide(i) else ''
            at = f'<span class="at">{esc(i["at"])}</span>' if i.get('at') else ''
            cells += (f'<div class="g{" opt" if i.get("opt") else ""}"{span}>{at}{frame(i["g"], 38)}'
                      f'<div class="nm">{esc(i["g"])}</div></div>')
        parts = g['label'].split('·')
        label = '<br>'.join('<br>'.join(esc(p)) if len(parts) == 1 else esc(p) for p in parts)
        fs = '' if len(parts) == 1 else ';font-size:10px;letter-spacing:-1px;line-height:1.7'
        return (f'<div class="kwg"><div class="kwl" style="background:{KW.get(parts[0], "#444")}{fs}"><span>{label}</span></div>'
                f'<div class="kwi">{cells}</div></div>')
    cols = ''.join(f'<div>{"".join(group(g) for g in gs)}</div>' for gs in (groups[:cut], groups[cut:]))
    legend = ('<div class="lg">왼쪽 위 = 등급 · 오른쪽 위 꼬리표 = 얻는 곳 (층은 그 층 팩, 관측 · 합성 · 재료 · 축복 · 히든)'
              '<i class="bx" style="background:#ccc"></i>흐림 = 우선순위 낮음</div>')
    return page(spec, head(spec, '속성별 먹을 기프트', spec.get('kw_memo', '')) + f'<div class="kwcols">{cols}</div>' + legend, legend=False)

def browser():
    # 목록에 없는 곳(예: Linux의 playwright Chromium)이면 CHROME=<실행 파일 경로>로 알려 준다
    if os.environ.get('CHROME') and os.path.exists(os.environ['CHROME']): return os.environ['CHROME']
    for p in [r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe', r'C:\Program Files\Microsoft\Edge\Application\msedge.exe',
              r'C:\Program Files\Google\Chrome\Application\chrome.exe', '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
              '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge', '/usr/bin/google-chrome', '/usr/bin/chromium']:
        if os.path.exists(p): return p
    sys.exit('Edge/Chrome을 못 찾았어요')

def shoot(html, out):
    tmp = tempfile.mkdtemp()
    hp = os.path.join(tmp, 'slide.html'); open(hp, 'w', encoding='utf-8').write(html)
    extra = ['--no-sandbox'] if sys.platform.startswith('linux') else []
    subprocess.run([browser(), '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1.5', *extra,
                    f'--user-data-dir={tmp}', f'--window-size={SW},{SH}', f'--screenshot={out}', 'file:///' + hp.replace('\\', '/')],
                   check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)

def main():
    spec_path = sys.argv[1]
    spec = json.load(open(spec_path, encoding='utf-8'))
    name = os.path.splitext(os.path.basename(spec_path))[0]
    out_dir = os.path.join(V, '_첨부', '공략'); os.makedirs(out_dir, exist_ok=True)
    slides = [('1 편성', slide_team), ('2 등반 루트', slide_route)]
    if any(s.get('extreme') for s in spec['sections']): slides.append(('3 익스트림', slide_ext))
    if spec.get('by_keyword'): slides.append(('4 속성별 기프트', slide_keyword))
    for suffix, fn in slides:
        shoot(fn(spec), os.path.join(out_dir, f'{name} {suffix}.png'))
        print('만듦:', f'{name} {suffix}.png')

if __name__ == '__main__':
    main()
