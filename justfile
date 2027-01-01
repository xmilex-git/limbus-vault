# 거울 던전 오버레이 「메피스토펠레스」 만들기·실행·시험.
# Blood 0.0.28 필요 (overlay/README.md).
# 저장소 어디에서든 `just`만 치면 목록이 나옴. 설치: winget install Casey.Just

set working-directory := 'overlay'
set windows-shell := ['pwsh.exe', '-NoLogo', '-NoProfile', '-Command']

new := 'dist/mephistopheles-new.exe'
# 빼면 AVX2가 있는 PC에서만 켜지는 파일이 나옴
export BLOOD_CPU := 'x86-64-v2'
captures := env('USERPROFILE', '.') / 'limbus-captures'

[private]
default:
    @just --list --unsorted

# 앱 빌드. 데이터까지 붙인 dist/mephistopheles.exe. 릴리스에도 이 파일을 올림
[group('앱')]
build:
    New-Item -ItemType Directory -Force dist | Out-Null
    blood build mephistopheles.main -o dist/plain.exe
    python tools/attach_pack.py dist/plain.exe dist/mephistopheles.exe pack data

# 빌드하고 실행. 이미 켜져 있으면 restart 쓸 것
[group('앱')]
run *args: build
    Start-Process 'dist/mephistopheles.exe' {{ if args == '' { '' } else { "-ArgumentList '" + args + "'" } }}

# 켜져 있는 앱 끄기
[group('앱')]
stop:
    Get-Process mephistopheles, mephistopheles-new -ErrorAction Ignore | Stop-Process; exit 0

# 끄고 새로 빌드해서 다시 실행
[group('앱')]
restart *args: stop (run args)

# mephistopheles-new.exe만 새것으로 바꿈. 켜 둔 앱은 그대로고 다음에 켤 때부터 적용
[group('앱')]
new: build
    Remove-Item dist/*.old.exe -ErrorAction Ignore; exit 0
    if (Test-Path {{ new }}) { Move-Item {{ new }} "dist/$(Get-Date -Format yyyyMMdd-HHmmss).old.exe" }
    Copy-Item 'dist/mephistopheles.exe' {{ new }}

# 시험 전부
[group('시험')]
test:
    blood test

# 커밋 전에 볼 것 전부: 검사, 시험
[group('시험')]
check: && test
    blood --all-errors check

# 모은 화면을 다시 읽어 정답률 재기. 번호는 쉼표로. 예: just replay 20261225-124338 0012,0044
[group('시험')]
replay folder ids='':
    New-Item -ItemType Directory -Force dist | Out-Null
    blood build replay.main -o dist/replay.exe
    Start-Process -Wait dist/replay.exe -ArgumentList 'dist/replay.txt', '"{{ captures / folder }}"', 'pack', '{{ ids }}'
    Get-Content -Encoding utf8 dist/replay.txt

# 캡처 한 장에 추천을 그려 봄. 경로는 절대 경로나 overlay/ 기준. 예: just preview C:/a.png C:/b.png 르누아르 3 "만화경;담요"
[group('시험')]
preview png out deck floor='1' gifts='':
    New-Item -ItemType Directory -Force dist | Out-Null
    blood run preview.main -- dist/preview.txt '{{ png }}' '{{ out }}' '{{ deck }}' pack {{ floor }} 추천 '{{ gifts }}'

# 지금 게임 화면을 PNG로 저장. 저장소 밖의 절대 경로로. 예: just snap C:/a.png
[group('시험')]
snap out:
    blood run snap.main -- '{{ out }}'

# 공략·표를 앱용 묶음(pack/)으로 만들기
[group('데이터')]
pack:
    blood run packer.main

# pack/이 최신인지만 보기
[group('데이터')]
pack-check:
    blood run packer.main -- --check

# 공략에서 비어 있는 칸 보기. 예: just gaps 르누아르
[group('데이터')]
gaps deck='':
    blood run packer.main -- --gaps '{{ deck }}'

# 화면 수집 도구. 인식률 높일 화면을 모을 때만
[group('데이터')]
collect:
    blood run collector.main
