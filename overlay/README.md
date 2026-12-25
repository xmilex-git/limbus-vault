# 거던 길잡이

림버스 컴퍼니 거울 던전 위에 뜨는 공략 안내 앱. 순수 Rust, 설치 없음, 실행 파일 하나(`geodeon.exe`).

- 편성 화면을 읽고 맞는 공략 추천. 고르는 것은 사용자
- 테마팩·기프트·상점·합성·이벤트 화면에서 공략에 필요한 것에 표시
- 공략 글을 표·그림째로 앱 안에서 읽기
- 화면만 봄. 게임 메모리 읽기, 자동 클릭, 게임 파일 수정, 사용 기록 전송 없음

정한 것은 [docs/overlay-spec.md](../docs/overlay-spec.md), 동작과 이유는 [docs/overlay-design.md](../docs/overlay-design.md), 용어는 [GLOSSARY.md](../GLOSSARY.md).

## 쓰는 법

1. `geodeon.exe` 실행. 본 창과 알림 영역 아이콘이 뜸
2. 림버스 실행. **한국어, 창 모드나 테두리 없는 전체 화면** 권장
3. 거울 던전 편성 화면을 열면 추천 공략 최대 3개가 뜸. 하나 누르면 끝
4. 본 창은 닫아도 됨. 알림 영역에 남고 아이콘을 누르면 다시 열림

| 표시 | 뜻 |
| --- | --- |
| `S` | 공략 필수 |
| `A` | 합성 재료, 이번 층에 가야 할 팩 |
| `B` | 노릴 기프트 |
| `C` (점선) | 공략에는 없지만 덱에 맞음 |
| `✕` | 피하기 |
| `?` | 확실히 못 읽음 |
| `추천` | 그 화면에서 제일 나은 것 하나 |

- **Ctrl+Shift+G**: 표시와 띠 숨기기·보이기. 설정에서 변경 가능
- 띠를 누르면 이번 층 팩, 노릴 기프트, 합성 진행이 펼쳐짐. 끌어서 이동 가능
- 층이나 가진 기프트가 틀리면 띠나 「이번 등반」에서 고침
- 추천이 틀리면 「잘못 읽음」. 게임 화면과 읽은 결과가 **이 PC에만** 저장됨
- 전투 중이거나 다른 창이 앞에 있으면 숨음
- 오버레이는 화면 캡처에 안 찍힘. 찍어야 하면 설정에서 켬

### 공략 글 보기

공략을 고르고 위쪽 `공략 글`을 누르면 보관함의 원본 글이 표·아이콘·공략표 그림까지 그대로 뜸.

- 위쪽 단추로 절 이동, 공략표를 누르면 크게 보기 (마우스로 이동, Esc로 닫기)
- 기프트·팩 이름에 마우스를 올리면 설명. 인터넷 링크는 브라우저로 열림

### 알려진 한계

- 21:9보다 더 납작한 창(예: 2504×943)에서는 테마팩·이벤트를 못 읽음
- 실제 와이드 모니터 전체 화면과 독점 전체 화면은 **미확인**
- 거울 던전 8 「시지프의 거울」만 지원

## 재어 본 것

2026-12-25, Ryzen 5 9600X, 2560×1440. CPU는 코어 하나 기준.

| 상황 | CPU | 메모리(전용) |
| --- | --- | --- |
| 게임 없음, 본 창 닫음 | 0.0% | 2.7MB |
| 선택 화면이 멈춰 있음 | 1.9% | 26.5MB |
| 계속 움직이는 전투 | 2.0% | 4.5MB |
| 본 창 열어 둠 | 0.6% | 32MB |
| 공략 글 읽는 중 (가만히) | 0.0% | 55~70MB |
| 공략 글 굴리는 중 | 37% | 55~70MB |
| 공략 글 본 뒤 본 창 닫음 | – | 12.6MB |

모은 실제 화면 335장으로 다시 읽은 결과:

| 항목 | 맞음 | 틀림 | `?` |
| --- | --- | --- | --- |
| 화면 종류 | 334 | 1 (지도를 못 알아봄) | – |
| 이름 1,894개 | 1,820 | 0 | 74 |

한 장 읽는 시간은 1~112ms. 이 화면들은 읽는 규칙을 맞출 때도 쓴 것이라, 처음 보는 화면에서는 이보다 낮을 수 있음.

## 데이터

원본은 보관함의 글 파일. 묶는 도구(`packer`)가 앱용 묶음 `pack/`을 만듦.

| 원본 | 묶음 |
| --- | --- |
| `data/*.tsv` (이름·조합식·선택지), `guides/*.toml` | `pack/data.tsv` |
| `림버스/_첨부/기프트/`, `data/titles.bin` | `pack/icons.bin` |
| `림버스/공략/*.md`와 그 안의 그림 | `pack/notes.bin` |

```powershell
cargo run --release -p packer
```

- 없는 공식명, 빈 조합식, 깨진 링크가 있으면 전부 적고 실패함
- `-- --check`는 `pack/`이 최신인지만 봄
- 앱은 켤 때 GitHub `main`의 `overlay/pack/`을 받아 봄. 실패하면 마지막 것, 그것도 없으면 실행 파일에 든 것 사용
- GitHub에서는 [overlay-pack](../.github/workflows/overlay-pack.yml) 작업이 보관함이 바뀔 때마다 `pack/`을 다시 만들어 **자동으로 커밋**함. push한 뒤에는 `git pull` 필요
- 그림을 줄일 때 반올림이 운영체제마다 조금 달라서, Windows에서 묶어 올려도 GitHub가 한 번 더 커밋할 수 있음. 내용은 같음

### 앱용 공략 파일

`guides/<덱> - <난이도>.toml`. 파일 이름은 `림버스/공략/`의 글과 같아야 함. 이름은 전부 공식명, 이유는 짧은 음슴체.

| 칸 | 내용 |
| --- | --- |
| `format`, `deck`, `level` | 1, 덱 이름, `15층` 같은 난이도 |
| `core`, `keywords` | 핵심 인격, 덱 키워드 |
| `start_keyword`, `start_gifts`, `notes` | 시작 키워드, 시작 기프트, 한 줄 메모들 |
| `[[member]]` | `name`, `skill`(S1-S2-S3), `bench = true`는 대기 |
| `[[plan]]` | 관측 안. `name`, `observe`, `why`. 여러 개면 사용자가 고름 |
| `[[pack]]` | `floors`(갈 수 있는 층), `best`(제일 좋은 층), `names`(팩 하나), `any`(아무 팩), `spare`(대체 팩), `plan`, `gifts`, `why` |
| `[[avoid_pack]]` | 지뢰 팩. `name`, `floors`, `why` |
| `[[gift]]` | `name`, `must = true`는 필수, `why` |
| `[[craft]]` | 만들 것. `to`, `must`, `plan`, `why` |
| `[[avoid]]`, `[[avoid_craft]]` | 먹지 말 것 `gifts`·`why`, 만들지 말 것 `to`·`why` |
| `[[event]]` | `name`, `step`, `pick`(선택지 문구의 일부), `why` |

## 만들기

Rust stable(`rustup`)과 Visual Studio 2022 Build Tools(MSVC x64, Windows 11 SDK) 필요.

```powershell
cargo build --release -p app
```

| 폴더 | 내용 |
| --- | --- |
| `crates/guide` | 데이터, 공략 찾기, 추천 규칙, 진행 기록, 글 해석. Windows 없이도 돌아감 |
| `crates/vision` | 화면 종류 판별, 이름 자리, 아이콘 비교 |
| `crates/platform` | 창 찾기, 캡처, OCR, 그리기, 유리, 내려받기 |
| `crates/app` | 앱 |
| `crates/packer` | 보관함 → 앱용 묶음 |
| `crates/replay` | 모은 화면을 다시 읽어 정답률 재기 |
| `crates/collector` | 화면 수집 도구 |

시험:

```powershell
cargo test --release
```

앱 시험용 옵션: `--exe <게임 실행 파일>`, `--folder <저장 폴더>`, `--offline`(내려받지 않음), `--tray`(본 창 없이 시작), `--visible`(캡처에 찍히게), `--behind`(게임이 뒤에 있어도 동작).

게임 없이 볼 때는 모은 화면을 차례로 보여 주는 가짜 게임 창(`--example fakegame`)과 그림으로 뽑는 미리보기(`-p app --example home`, `--example preview`)를 씀.

## 화면 수집 도구

인식률을 높일 화면을 모을 때만 씀.

```powershell
cargo run --release -p collector
```

- 림버스가 앞에 있을 때 처음 보는 화면이 멈추면 `%USERPROFILE%\limbus-captures\<시작 시각>\`에 PNG로 저장
- **Ctrl+Shift+F9**: 지금 화면 바로 저장
- 전투는 1분에 한 장, 한 번 실행에 4GB까지. 네트워크 기능 없음
- 모은 화면은 저장소에 넣지 않음

## 라이선스

코드는 [MIT](LICENSE). `data/`, `guides/`, `pack/`의 이름·글·그림은 MIT가 아니고 [NOTICE.md](../NOTICE.md)를 따름. 글 해석에 [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark)(MIT) 사용.
