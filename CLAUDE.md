# 림버스 거울 던전 공략 보관함

Obsidian 보관함. 림버스 컴퍼니 거울 던전 덱 공략을 한글로 정리한다.

## 먼저 읽을 것

- [GLOSSARY.md](GLOSSARY.md) — 용어 (덱, 공략, 스킬 구성, 풀가호, 노릴 기프트, 지뢰 테마팩 …). 새 은어가 나오면 여기에 추가한다.
- [docs/adr/](docs/adr/) — 결정 기록.
  - [0001](docs/adr/0001-atomic-notes-official-name-links.md) 원자 노트 + 공식명 링크
  - [0002](docs/adr/0002-season-8-only-and-own-notes-as-db.md) 시즌 8만, 우리 노트가 DB
  - [0003](docs/adr/0003-github-private-repo-no-notion.md) GitHub private repo로 보관, Notion 안 씀
  - [0004](docs/adr/0004-overlay-pure-rust-screen-only.md) 오버레이는 순수 Rust, 화면만 읽기
  - [0005](docs/adr/0005-no-injection-keep-window-capture-open.md) 게임에 DLL을 넣지 않고 창 캡처를 켜 두기
  - [0006](docs/adr/0006-embedded-sqlite.md) 데이터와 기록은 앱에 든 SQLite에
- 오버레이 앱(`overlay/`)을 고칠 땐 [docs/overlay-spec.md](docs/overlay-spec.md)(정한 것, 우선), [docs/overlay-design.md](docs/overlay-design.md), [overlay/README.md](overlay/README.md).
- 공략을 만들거나 고칠 땐 `limbus-guide` 스킬 ([.claude/skills/limbus-guide/SKILL.md](.claude/skills/limbus-guide/SKILL.md)).

## 폴더

| 폴더 | 내용 |
| --- | --- |
| `림버스/공략/` | `<덱> - <난이도>.md` (예: `정통 화진덱 - 15층`, `… - 하드 5층`). 한 페이지에서 다 보이게 |
| `림버스/에고기프트/` | 기프트 하나당 노트 하나 |
| `림버스/테마팩/` | 테마팩 노트 (사실만. 덱별 평가는 공략에) |
| `림버스/인격/` | 인격 노트 |
| `림버스/이벤트/` | 이벤트 선택지 노트 |
| `림버스/_첨부/기프트/`, `림버스/_첨부/인격/` | 아이콘 `<공식명>.webp` |
| `림버스/_첨부/공략/` | 공략표 그림 `<덱> - <난이도> 1 편성.png` · `2 등반 루트.png` · `3 익스트림.png` (`route_png.py`로 생성) |
| `림버스/조합표.base` | Obsidian Bases 조합표 뷰 |
| `overlay/` | 거울 던전 오버레이 앱 「메피스토펠레스」 (앱과 도구는 `overlay/blood`의 Blood. `overlay/crates`는 예전 Rust판). 노트가 아니라 코드. 공략을 고치면 `overlay/guides/*.toml`도 고치고 `packer`로 다시 묶는다 |

## 규칙

- **이름**: 파일명과 링크 대상은 한글 공식명만. 약칭은 frontmatter `aliases`에. 영어명은 쓰지 않는다. **인격은 본문·표·그림에서도 줄임말 없이 공식명만** 쓴다 (원글 제목·원문 인용은 예외).
- **문법 (GitHub·Obsidian 공용)**: 본문 링크는 `[약칭](../에고기프트/공식명.md)`, 그림은 `![40](../_첨부/기프트/공식명.webp)`, 콜아웃은 `> [!NOTE]`·`TIP`·`IMPORTANT`·`WARNING`·`CAUTION` 대문자에 제목은 다음 줄 `> **제목**`. frontmatter 링크만 `[[공식명]]`. `[[ ]]`로 써도 커밋 전에 `python3 -I .claude/skills/limbus-guide/scripts/obsidian_to_gfm.py`를 돌리면 바뀌고 깨진 링크도 알려준다.
- **파일명 금지 문자**: `:` → 전각 `：`.
- **시즌**: 거울 던전 8 「시지프의 거울」 데이터만. 옛 값은 노트 `## 변경 이력`에 한 줄.
- **노트는 필요할 때만** 만든다 (공략에 처음 나올 때).
- **주 공략글**: 사용자가 준 URL·파일이 우선. 없으면 현재 시즌의 가장 비슷한 글. 글끼리 갈리는 곳(편성·순서·스킬 구성·관측·팩)은 **하나로 정하고** 정한 까닭을 `왜 이 길인가` 절에 남긴다. 고를 거리를 나란히 두지 않는다. 공식명·등급·조합식·등장 층은 나무위키로 검증한다.
- **모르는 것**: 추측해서 링크하지 않는다. `> [!WARNING]` + `> **미확인**` 콜아웃에 후보를 적고 사용자에게 묻는다.
- **조회**: 나무위키·아카라이브는 WebFetch가 막혀 있으니 내장 브라우저를 쓴다.
- **아이콘 다운로드**는 상시 허용 (나무위키 이미지, `Referer: https://namu.wiki/` 헤더 필요).
- **공개 대비**: 게임 이미지 저작권·나무위키 라이선스(CC BY-NC-SA 2.0 KR)·원글 처리 방침은 [NOTICE.md](NOTICE.md). 공략글 이미지는 저장하지 않고, 노트마다 `출처`를 남긴다.
- **보관**: 이 볼트는 GitHub public repo(`xmilex-git/limbus-vault`, 2026-12-09 public 전환)다. 고친 뒤 커밋·push는 사용자가 요청할 때만. Notion에는 올리지도 동기화하지도 않는다.
- 문체: 노트 본문은 짧은 해요체. 표·콜아웃 위주.
