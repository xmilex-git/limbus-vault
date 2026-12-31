# 메피스토펠레스 (Blood판)

`overlay/crates/app`을 [Blood](https://github.com/anomalyco/blood) 0.0.28로 다시 쓴 것. 공략 묶음(`../pack`)을 만드는
도구와 화면 수집 도구는 Rust 쪽에 그대로 있다.

## 만들기

Windows x64, Blood 0.0.28, Clang 16 이상과 `lld-link.exe`, Visual Studio Build Tools(C++), Windows SDK, Python 3.
이 폴더에서 PowerShell로:

```powershell
$env:BLOOD_CPU = "x86-64-v2"   # 빼면 AVX2가 있는 PC에서만 켜진다
blood pkg lock
blood test
blood build app.main.main -o mephistopheles.exe
python tools/attach_pack.py mephistopheles.exe ..\mephistopheles.exe ..\pack ..\data
```

마지막 줄이 데이터를 붙인 배포용 파일을 만든다. 붙이지 않은 파일은 `--pack ..\pack`으로 켠다.

`tools/`의 `replay`, `preview`, `home`은 따로 만든다. `package.blood`의 `entry`를 `tools.replay.main`처럼 바꾸고
같은 이름으로 `blood build`한다.

## Rust판과 비교

`replay`의 결과를 `tools/compare_replay.py rust.txt blood.txt`로 비교한다. 모은 화면 373장에서 모두 같았다.
