# NOTICE

이 저장소는 **림버스 컴퍼니(Limbus Company) 거울 던전 비공식 팬 공략**이에요. Project Moon과 관련이 없고, 비영리로 운영해요.

## 게임 자료

- 게임 이름, 인격·E.G.O 기프트·테마팩 이름, 그리고 `림버스/_첨부/` 아래의 아이콘 이미지 저작권은 **Project Moon**에 있어요.
- 이미지는 공략 설명을 위해 작게(64px) 줄여서 비영리로만 써요.
- `림버스/_첨부/공략/`의 공략표 그림은 테마팩 카드·인격 일러스트·기프트 아이콘을 줄여 모아 만든 거예요 (1920×1080 한 장 안에 카드 약 150~225px, 일러스트 약 300px). 재료로 쓴 원본 크기 그림은 저장소에 올리지 않아요. 테마팩 카드는 [Limbus Company Wiki](https://limbuscompany.wiki.gg/wiki/List_of_Floor_Themes)에 실린 것을 참고했어요.
- 권리자가 삭제를 요청하면 바로 내려요. 저장소 이슈로 알려 주세요.

- 오버레이 앱이 받는 `overlay/pack/`과 앱 실행 파일에는 위 아이콘(56px 안팎), 줄인 공략표 그림, 테마팩·화면 제목을 알아보는 특징값이 들어 있어요. 이것도 비영리로만 써요.
- 오버레이 앱의 이름과 아이콘(`overlay/crates/app/logo.png`, `icon.ico`)은 게임에 나오는 버스 **메피스토펠레스**에서 왔어요. 이름과 그림의 권리는 Project Moon에 있고, 그림은 [나무위키 문서](https://namu.wiki/w/메피스토펠레스(Project%20Moon%20세계관))에 실린 것이에요. 공식 앱이 아니에요.

## 나무위키에서 가져온 내용

- 기프트·테마팩·인격 노트와 공략 일부는 [나무위키](https://namu.wiki/) 문서를 참고하거나 일부 인용했어요. 각 노트의 `출처` 항목에 원문 링크가 있어요.
- 나무위키에서 온 부분은 원문 라이선스인 [CC BY-NC-SA 2.0 KR](https://creativecommons.org/licenses/by-nc-sa/2.0/kr/)을 따라요. 같은 조건(출처 표시, 비영리, 동일조건변경허락)으로 이용할 수 있어요.

## Limbus Company Wiki에서 가져온 수치

- 인격 스킬의 죄악 속성·위력·코인 수(`overlay/data/identities.tsv`), 이벤트 판정의 목표치와 인격 보정(`overlay/data/events.tsv`, `groups.tsv`)은 [Limbus Company Wiki](https://limbuscompany.wiki.gg/)에 적힌 수치를 참고했어요. 문장은 옮기지 않았어요.

## 커뮤니티 공략글

- 덱 편성, 루트, 스킬 구성은 아카라이브·디시인사이드 공략글을 바탕으로 다시 정리했어요. 원글 링크는 각 공략 노트의 `출처`에 있어요.
- 원글 문장과 이미지는 옮겨 싣지 않았어요. 원글 작성자가 삭제를 원하면 저장소 이슈로 알려 주세요.

## 그 외

- `overlay/`의 코드는 [MIT](overlay/LICENSE)예요. `overlay/data/`, `overlay/guides/`, `overlay/pack/`에 든 이름·글·그림은 코드가 아니라서 위 조건을 따라요.
- 앱은 [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark)(MIT)와 Microsoft의 [windows-rs](https://github.com/microsoft/windows-rs)(MIT 또는 Apache-2.0), [rusqlite](https://github.com/rusqlite/rusqlite)(MIT)와 [SQLite](https://sqlite.org/)(퍼블릭 도메인)를 써요.
- 추천에 두르는 유리 고리(`overlay/crates/platform/src/crystal.rs`)는 [Originkit의 Glass Icon](https://www.originkit.dev/components/glass-icon)을 보고 같은 느낌이 나게 Rust로 새로 짠 거예요. 원본 코드는 저장소에 넣지 않았어요.
- 위에 해당하지 않는 정리 문구와 스크립트(`.claude/`)는 이 저장소 작성자의 것이에요. 나무위키 인용과 섞인 노트는 CC BY-NC-SA 2.0 KR로 함께 이용할 수 있어요.
