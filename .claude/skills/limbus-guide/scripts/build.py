import os, sys, json, subprocess, urllib.request
D = os.path.dirname(os.path.abspath(__file__))
exec(open(os.path.join(D,'gifts.py')).read()); exec(open(os.path.join(D,'packs.py')).read()); exec(open(os.path.join(D,'others.py')).read())
V = '/Users/song/DEV/MDs/MDs/림버스'
TODAY='2026-12-09'; SEASON='거울 던전 8 「시지프의 거울」'
for sub in ['에고기프트','테마팩','인격','이벤트','_첨부/기프트','_첨부/인격']: os.makedirs(os.path.join(V,sub), exist_ok=True)
ROMAN={1:'Ⅰ',2:'Ⅱ',3:'Ⅲ',4:'Ⅳ',5:'Ⅴ'}
def L(n, pool):  # 노트가 있으면 링크, 없으면 평문
    return f'[[{n}]]' if n in pool else n
def ylist(items): return '[' + ', '.join(json.dumps(x, ensure_ascii=False) for x in items) + ']'
def fm(d):
    out=['---']
    for k,v in d.items():
        if isinstance(v,bool): v='true' if v else 'false'
        elif isinstance(v,list): v=ylist(v)
        elif v is None: v=''
        else: v=json.dumps(v, ensure_ascii=False) if any(c in str(v) for c in ':#[]{},') else v
        out.append(f'{k}: {v}')
    out.append('---'); return '\n'.join(out)
ALL = set(G)|set(P)|set(I)|set(E)
# 역참조: 이 기프트를 재료로 쓰는 조합
used_in={}
for n,x in G.items():
    for r in x['recipe']: used_in.setdefault(r,[]).append(n)
def obs(x):
    if x.get('obs'): return x['obs']
    if x['grade']>3 or x['recipe'] or x['ext']: return '아니오'
    if x['hard'] or x['packs']: return '미확인'
    return '예'
# 아이콘
def fetch(url, path):
    if os.path.exists(path) and os.path.getsize(path)>0: return True
    try:
        req=urllib.request.Request(url, headers={'Referer':'https://namu.wiki/','User-Agent':'Mozilla/5.0'})
        data=urllib.request.urlopen(req, timeout=20).read()
        open(path,'wb').write(data); return True
    except Exception as e:
        print('ICON FAIL', path, e); return False
for n,x in G.items():
    ok=fetch('https://i.namu.wiki/i/'+x['icon'], f'{V}/_첨부/기프트/{n}.webp')
    tags=[]
    if x['hard']: tags.append('하드전용')
    if x['ext']: tags.append('익스트림전용')
    if x['recipe']: tags.append('합성')
    d={'aliases':x['aliases'],'키워드':x['kw'],'등급':x['grade'],'하드전용':x['hard'],'익스트림전용':x['ext'],
       '관측가능':obs(x),'구매가능':x['buy'],'한정테마팩':[L(p,ALL) for p in x['packs']],
       '조합재료':[L(r,ALL) for r in x['recipe']],'조합방식':x['combo'] or '','아이콘':f'[[{n}.webp]]',
       '시즌':SEASON,'확인일':TODAY,'출처':PAGES[x['page']],'tags':['림버스/기프트']}
    badge=' · '.join([f"{x['kw']} {ROMAN[x['grade']]}"]+tags)
    body=[fm(d),'',f'# {n}','',f'![[{n}.webp|64]]','',f'> [!info] {badge}']
    if x['packs']: body.append('> 한정 테마팩: '+', '.join(L(p,ALL) for p in x['packs']))
    body+=['','## 효과 요약','',x['eff'],'','> [!note] 기본(강화 전) 효과 기준 요약이에요. 강화 단계별 수치는 나무위키를 보세요.','','## 획득','']
    how=[]
    if x['how']: how.append('- '+x['how'])
    if x['packs']: how.append('- 한정 테마팩: '+', '.join(L(p,ALL) for p in x['packs']))
    if not x['buy']: how.append('- 상점 구매 불가')
    if not how: how.append('- 상점 / 전투 보상 / 키워드 리롤')
    body+=how
    if x['recipe'] or n in used_in:
        body+=['','## 합성','']
        if x['recipe']:
            body.append(f"- 조합식 ({x['combo']}): "+' + '.join(L(r,ALL) for r in x['recipe']))
        if n in used_in:
            body.append('- 이 기프트를 재료로 쓰는 조합: '+', '.join(f'[[{u}]]' for u in used_in[n]))
    body+=['','## 변경 이력','','- 시즌 8 기준으로 처음 기록 ('+TODAY+')','']
    open(f'{V}/에고기프트/{n}.md','w').write('\n'.join(body))
# 테마팩
pack_events={'헬스 치킨':['탱고'],'LCB 정기검진':['글귀 이후'],'LCB 정기검진 BokGak':['글귀 이후'],'호박색 어스름의 시련':['알리우네']}
for n,(cat,nm,hd,ln,boss,ex,rw,al,diff) in P.items():
    d={'aliases':al,'분류':cat,'난이도':diff,'등장층_노멀':nm,'등장층_하드':hd,'층길이':ln,'히든':False,
       '보스':boss,'전용기프트':[L(g,ALL) for g in ex],'클리어보상':[L(g,ALL) for g in rw],
       '이벤트':[f'[[{e}]]' for e in pack_events.get(n,[])],'시즌':SEASON,'확인일':TODAY,
       '출처':'https://namu.wiki/w/Limbus%20Company/%EA%B1%B0%EC%9A%B8%20%EB%8D%98%EC%A0%84/%EA%B1%B0%EC%9A%B8%20%EB%8D%98%EC%A0%84%208','tags':['림버스/테마팩']}
    body=[fm(d),'',f'# {n}','',f'> [!info] {cat} · {diff}',f'> 등장 층: 노멀 {nm} / 하드 {hd} · 층 길이 {ln}','','## 보스','']+[f'- {b}' for b in boss]
    gifts=[g for g in ex if g in G]
    if ex:
        body+=['','## 전용 기프트','']
        if gifts: body+=[' '.join(f'![[{g}.webp|48]]' for g in gifts),'']
        body+=[f'- {L(g,ALL)}' for g in ex]
    if rw:
        body+=['','## 클리어 보상 (확정)','']+[f'- {L(g,ALL)}' for g in rw]
    if diff=='익스트림':
        body+=['','> [!note] 평행중첩 EXTREME 전용 팩이에요. 통상 기프트는 모두 등장해요. 정확한 등장 층(11~15층 중 어디)은 나무위키에 따로 적혀 있지 않아요.']
    if pack_events.get(n): body+=['','## 이벤트','']+[f'- [[{e}]]' for e in pack_events[n]]
    body+=['','> [!tip] 덱마다 이 팩에서 노리는 기프트와 평가는 각 공략 노트에 적어요.','']
    open(f'{V}/테마팩/{n}.md','w').write('\n'.join(body))
# 인격
for n,(sinner,aff,kw,al,icon) in I.items():
    has=False
    if icon: has=fetch('https://i.namu.wiki/i/'+icon, f'{V}/_첨부/인격/{n}.webp')
    d={'aliases':al,'수감자':sinner,'소속':aff,'키워드':kw,'아이콘':f'[[{n}.webp]]' if has else '','시즌':SEASON,'확인일':TODAY,
       '출처':'https://namu.wiki/w/%EC%83%88%EB%B2%BD%20%EC%82%AC%EB%AC%B4%EC%86%8C' if aff=='새벽 사무소' else ('https://namu.wiki/w/Limbus%20Company/%EC%9D%B8%EA%B2%A9%20%26%20E.G.O' if aff in ('중지','르누아르') else 'https://gall.dcinside.com/mgallery/board/view/?id=limbuscompany&no=373568'),'tags':['림버스/인격']}
    body=[fm(d),'',f'# {n}','']
    body+= [f'![[{n}.webp|64]]',''] if has else ['> [!warning] 미확인: 인격 아이콘을 아직 받지 못했어요.','']
    body+=[f'> [!info] {sinner} · {aff} · {kw}','','## 관련 기프트','']
    rel=[g for g,x in G.items() if aff in x['eff'] or n in x['eff']]
    body+=[f'- [[{g}]]' for g in rel] or ['- (아직 없음)']
    body+=['','## 쓰는 공략','','- 공략 노트의 백링크에서 확인해요.','']
    open(f'{V}/인격/{n}.md','w').write('\n'.join(body))
# 이벤트
unverified=set()
for n,(al,opts) in E.items():
    d={'aliases':al,'시즌':SEASON,'확인일':TODAY,'출처':'https://namu.wiki/w/Limbus%20Company/%EC%84%A0%ED%83%9D%EC%A7%80','tags':['림버스/이벤트']}
    body=[fm(d),'',f'# {n}','']
    if n in unverified: body+=['> [!warning] 미확인: 이벤트 공식명을 나무위키에서 아직 대조하지 못했어요. 사용자 클리어 기록의 표기를 그대로 썼어요.','']
    body+=['## 선택지','','| 번호 | 선택지 | 결과 |','| --- | --- | --- |']
    for no,txt,res in opts: body.append(f"| {no if no else '-'} | {txt} | {res} |")
    body+=['','> [!tip] 덱마다 고를 번호는 각 공략 노트의 선택지 정답표에 적어요.','']
    open(f'{V}/이벤트/{n}.md','w').write('\n'.join(body))
print('gifts',len(G),'packs',len(P),'ids',len(I),'events',len(E))
# GitHub·Obsidian 공용 문법으로 변환
import importlib.util as _u
_s=_u.spec_from_file_location('g', os.path.join(D,'obsidian_to_gfm.py')); _m=_u.module_from_spec(_s); _s.loader.exec_module(_m); _m.main()
