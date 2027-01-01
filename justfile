# 거울 던전 오버레이 「메피스토펠레스」 만들기·실행·시험.
# 데이터 묶음에는 Blood가 필요하고(overlay/blood/README.md), 앱·시험 묶음은 예전 Rust판을 쓴다.
# 저장소 어디에서든 `just`만 치면 목록이 나옴. 설치: winget install Casey.Just

set working-directory := 'overlay'
set windows-shell := ['pwsh.exe', '-NoLogo', '-NoProfile', '-Command']

built := env('CARGO_TARGET_DIR', 'target') / 'release'
new := 'target/release/mephistopheles-new.exe'
captures := env('USERPROFILE', '.') / 'limbus-captures'

[private]
default:
    @just --list --unsorted

# 앱 빌드. target/release/mephistopheles.exe
[group('앱')]
build:
    cargo build --release -p app

# 빌드하고 실행. 이미 켜져 있으면 restart 쓸 것
[group('앱')]
run *args: build
    Start-Process '{{ built }}/mephistopheles.exe' {{ if args == '' { '' } else { "-ArgumentList '" + args + "'" } }}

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
    New-Item -ItemType Directory -Force target/release | Out-Null
    Remove-Item target/release/*.old.exe -ErrorAction Ignore; exit 0
    if (Test-Path {{ new }}) { Move-Item {{ new }} "target/release/$(Get-Date -Format yyyyMMdd-HHmmss).old.exe" }
    Copy-Item '{{ built }}/mephistopheles.exe' {{ new }}

# 릴리스에 올릴 실행 파일. PC 경로(사용자 이름)를 지우고 target/dist/release에 만듦
[group('앱')]
dist:
    cargo build --release --locked -p app --target-dir target/dist --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$env:USERPROFILE=~', '--remap-path-prefix=$((Get-Location).Path)=.']"

# 시험 전부
[group('시험')]
test:
    cargo test --release

# 코드 모양 맞추기
[group('시험')]
fmt:
    cargo fmt

# clippy
[group('시험')]
lint:
    cargo clippy --release --all-targets

# 커밋 전에 볼 것 전부: 모양, clippy, 시험
[group('시험')]
check: && lint test
    cargo fmt --check

# 모은 화면을 다시 읽어 정답률 재기. 예: just replay 20261225-124338
[group('시험')]
replay folder *ids:
    cargo run --release -p replay -- '{{ captures / folder }}' {{ ids }}

# 캡처 한 장에 추천을 그려 봄. 경로는 절대 경로나 overlay/ 기준. 예: just preview C:/a.png C:/b.png 르누아르 3 "만화경;담요"
[group('시험')]
preview png out deck floor='1' gifts='':
    cargo run --release -p app --example preview -- '{{ png }}' '{{ out }}' '{{ deck }}' {{ floor }} 추천 '{{ gifts }}'

# 지금 게임 화면을 PNG로 저장. 저장소 밖의 절대 경로로. 예: just snap C:/a.png
[group('시험')]
snap out:
    cargo run --release -p platform --example snap -- '{{ out }}'

# 공략·표를 앱용 묶음(pack/)으로 만들기
[group('데이터')]
pack:
    cd blood; blood run packer.main

# pack/이 최신인지만 보기
[group('데이터')]
pack-check:
    cd blood; blood run packer.main -- --check

# 공략에서 비어 있는 칸 보기. 예: just gaps 르누아르
[group('데이터')]
gaps deck='':
    cd blood; blood run packer.main -- --gaps '{{ deck }}'

# 화면 수집 도구. 인식률 높일 화면을 모을 때만
[group('데이터')]
collect:
    cd blood; blood run collector.main
