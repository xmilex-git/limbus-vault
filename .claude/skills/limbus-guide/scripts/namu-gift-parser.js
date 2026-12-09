// 나무위키 E.G.O 기프트 문서(기본 7키워드 / 7키워드 외 / 특정 테마팩 전용)에서 기프트 정보를 뽑는다.
// 쓰기 (javascript_tool): 아래 전체를 붙여 실행. 앞에 옵션을 둘 수 있다.
//   window.__NEED=['진혼','피안개'];  // 이 이름만 (없으면 전부)
//   window.__BRIEF=true;              // 이름|등급|키워드|태그|조합식 한 줄씩 (긴 JSON 대신)
// 결과는 localStorage['namuGifts:'+문서제목]에도 저장된다.
(()=>{
const NEED=(window.__NEED&&new Set(window.__NEED))||null;
const raw=document.body.textContent.replace(/<\/?noscript>/g,'');
const icons={};
document.querySelectorAll('img[alt]').forEach(im=>{const a=im.getAttribute('alt').replace(/^림버스(컴퍼니)? /,'').trim();const s=im.getAttribute('data-src')||im.getAttribute('src');if(s&&s.includes('i.namu.wiki')&&!icons[a])icons[a]=(s.startsWith('//')?'https:':'')+s;});
raw.replace(/<img[^>]*src='([^']+)'[^>]*alt='([^']*)'/g,(m,s,a)=>{a=a.replace(/^림버스(컴퍼니)? /,'').trim();if(!icons[a])icons[a]='https:'+s;return m;});
const c=raw.replace(/<img[^>]*>/g,'|');
const chunks=c.split('기프트 상세 정보');
const out={};
for(let i=1;i<chunks.length;i++){
 const head=chunks[i-1].slice(-200);
 const m=head.match(/(Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ|EX)\s+([^|]+?)\|\s*([^|\s]+?)\|\s*(\d+|-)?([^|]*)$/)
   ||head.match(/(Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ|EX)\s+([^|]+?)(범용)\|\s*(\d+|-)?([^|]*)$/);  // 범용은 키워드 아이콘이 없어 이름에 붙음
 if(!m) continue;
 const name=m[2].trim(); if(NEED&&!NEED.has(name)) continue;
 const body=chunks[i].split(/\|\|\s*(?:Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ|EX)\s/)[0].slice(0,4000);  // 길면 정규식이 느려짐
 const g=(re)=>{const r=body.match(re);return r?r[1].trim():null};
 const eff=g(/효과(?:기본 효과)?(.+?)(?:\+|언어별 표기)/s);
 const after=body.split('언어별 표기')[1]||'';
 const how=(after.match(/[^.。]*(?:획득|등장|선택 시|보상)[^.。]*\./g)||[]).slice(0,3).join(' ').slice(0,400);
 out[name]={grade:m[1],kw:m[3],price:m[4]||null,tags:m[5].replace(/\[[^\]]*\]/g,'').trim(),
  recipe:g(/조합식(.+?)(?:첫 등장|등급)/s),first:g(/첫 등장(.+?)강화 여부/s),enh:g(/강화 여부(\S{2})/),
  eff:eff?eff.slice(0,350):null,how,icon:icons[name]||null};
}
try{localStorage.setItem('namuGifts:'+document.title,JSON.stringify(out));}catch(e){}
if(window.__BRIEF) return Object.keys(out).length+'\n'+Object.entries(out).map(([k,v])=>[k,v.grade,v.kw,v.tags,(v.recipe||'').slice(0,80)].join('|')).join('\n');
return JSON.stringify({page:document.title,n:Object.keys(out).length,out});
})()
