# 메피스토펠레스 (Blood)

앱과 도구를 [Blood](https://github.com/anomalyco/blood) 0.0.28로 짠 것. 명령은 모두 이 폴더에서 돌린다.

| 패키지 | 내용 | 돌아가는 곳 |
| --- | --- | --- |
| `sqlite` | 운영 체제에 든 SQLite | 어디서나 |
| `guide` | 공략 데이터, 추천 규칙, 진행 기록, 글 해석 | 어디서나 |
| `vision` | 화면 종류 판별, 이름 자리, 아이콘 비교, 새 화면 찾기 | 어디서나 |
| `win` | 창, 캡처, 글자 인식, 그리기, 내려받기 | Windows |
| `app` | 앱의 창과 표시 | Windows |
| `bin/mephistopheles` | 앱 프로그램 | Windows |
| `packer` | 보관함 → 앱용 묶음(`../pack`) | 어디서나 |
| `collector` | 화면 수집 도구 | Windows |
| `tools`, `bin/{replay,preview,home}` | 모은 화면으로 앱을 시험하는 도구 | Windows |

## 묶음 만들기

Blood 0.0.28과 Clang 16 이상. Linux는 `libsqlite3-dev`도.

```sh
blood run packer.main                 # ../pack을 새로 쓴다
blood run packer.main -- --check      # 최신인지만 본다
blood run packer.main -- --gaps 중지   # 공략에서 비어 있는 칸
blood test sqlite guide vision packer
```

## 앱과 Windows 도구 만들기

Windows x64, Blood 0.0.28, Clang 16 이상과 `lld-link.exe`, Visual Studio Build Tools(C++), Windows SDK, Python 3.

```powershell
$env:BLOOD_CPU = "x86-64-v2"   # 빼면 AVX2가 있는 PC에서만 켜진다
blood test
blood build mephistopheles.main -o mephistopheles.exe
python tools/attach_pack.py mephistopheles.exe ..\mephistopheles.exe ..\pack ..\data
blood build collector.main -o collector.exe
```

`attach_pack.py`가 데이터를 붙인 배포용 파일을 만든다. 붙이지 않은 파일은 `--pack ..\pack`으로 켠다.
`replay`, `preview`, `home`도 `blood build replay.main -o replay.exe`처럼 만든다.

## 화면 수집 도구

`collector.exe`를 켜면 알림 영역에 아이콘이 생긴다. 시험용 옵션: `--exe <실행 파일>`, `--out <폴더>`,
`--ignore-focus`(창이 앞에 없어도 찍음).

## Rust판과 비교

`replay`의 결과를 `tools/compare_replay.py rust.txt blood.txt`로 비교한다. 모은 화면 373장에서 모두 같았다.
