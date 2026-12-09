(()=>{
const NEED=new Set(["융해된 파라핀","만년 동안 끓는 솥","요리 비법 전서","진혼","재에서 재로","먼지에서 먼지로","훔쳐온 불꽃","타오르는 지성","만년 화롯불","그을린 원반","제식 복장 - 리우 협회","편광","붉은색 넥타이","날개 모양 양초","점화 장갑","재점화 플러그","잔불","시험 추출 : 홍염살","로열 젤리 퍼퓸","지옥나비의 꿈","작열우모","울화통","불빛꽃","뜨거운 육즙 다리살","불타는 운명","부화하지 않은 불씨","업화 조각","연성진동","닉시 다이버전스","감합된 톱니바퀴","진실의 종","진원점","보석 진동자","흔들리는 술통","무진팔방종","극독성 외피","톱니바퀴 태엽","회중시계 : 타입 E","회중시계 : 타입 Y","회중시계: 타입 E","회중시계: 타입 Y","은빛 시계 케이스","녹슨 시계침","빛바랜 시계 케이스","에칭 시계침","상납된 시가","카포를 위하여","진동형 팔찌","잔향","시큼한 주향","생체 맹독 바이알","녹아내린 눈알","가장 낮은 별","본국검보","닳고 닳은 숫돌","붉은 색술","민무늬 코등이","잘려나간 기억","구멍난 기억","바스라진 기억","데스페라도","찢어진 밴돌리어","흑염 파이프","부치지 못한 편지","깨진 안경","해진 우산","생강꽃, 안경 그리고 전해진 편지","생강꽃 가지","고위험 작전용 장비","통상 작전용 장비","작전 승인 카드","달의 기억","타성 조각","프레스티지 카드","긴급 부여형 수사관 배지","백자연적","슬픈 봉제인형","기쁜 봉제인형","핏빛 갈기","탱고 닭양념장","날카로운 실과 바늘","박수 짝짝!","깨어질 화포","한 잔 더!","노이즈 섞인 무전기","귀신 들린 신발","얼어붙은 아우성","서릿발 발자국","부리 모양 목걸이","인연 얽힘"]);
const raw=document.body.textContent.replace(/<\/?noscript>/g,'');
const icons={};
document.querySelectorAll('img[alt]').forEach(im=>{const a=im.getAttribute('alt').replace(/^림버스(컴퍼니)? /,'');const s=im.getAttribute('data-src')||im.getAttribute('src');if(s&&s.includes('i.namu.wiki')&&!icons[a])icons[a]='https:'+s;});
raw.replace(/<img[^>]*src='([^']+)'[^>]*alt='([^']*)'/g,(m,s,a)=>{a=a.replace(/^림버스(컴퍼니)? /,'');if(!icons[a])icons[a]='https:'+s;return m;});
const c=raw.replace(/<img[^>]*>/g,'|');
const parts=c.split(/\|\|(?=(?:Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ|EX) )/);
const out={};
for(const p of parts){
 const m=p.match(/^(Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ|EX) (.+?)\|\s*(\S+?)\|\s*(\d+|-)?(.*?)기프트 상세 정보(.*)$/s); if(!m) continue;
 const name=m[2].trim(); if(!NEED.has(name)) continue;
 const body=m[6];
 const g=(re)=>{const r=body.match(re);return r?r[1].trim():null};
 const eff=g(/효과(?:기본 효과)?(.+?)(?:\+|언어별 표기)/s);
 const en=g(/언어별 표기\|\s*[^|]*\|\s*([^|]+?)\s*\|/);
 const after=body.split('언어별 표기')[1]||'';
 const how=(after.match(/[^.。]*(?:획득|등장|선택 시|보상)[^.。]*\./g)||[]).slice(0,3).join(' ').slice(0,400);
 out[name]={grade:m[1],kw:m[3],price:m[4]||null,tags:m[5].replace(/\[[^\]]*\]/g,'').trim(),
  recipe:g(/조합식(.+?)첫 등장/s),first:g(/첫 등장(.+?)강화 여부/s),enh:g(/강화 여부(\S{2})/),
  eff:eff?eff.slice(0,350):null,en,how,icon:icons[name]||null};
}
return JSON.stringify({page:document.title,n:Object.keys(out).length,out});
})()
