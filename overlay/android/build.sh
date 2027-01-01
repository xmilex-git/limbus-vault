#!/bin/bash
# 폰 앱을 만든다. 필요한 것: blood, JDK 21, gradle, Android SDK와 NDK(ANDROID_HOME, ANDROID_NDK_HOME).
set -euo pipefail
cd "$(dirname "$0")/.."
if [ ! -f phone/c/sqlite3.c ]; then
    t=$(mktemp -d)
    curl -fsSL -o "$t/s.zip" "https://www.sqlite.org/2026/sqlite-amalgamation-3550000.zip"
    echo "c3408626159420e3096ff78825648787eb92e3e1250ecbae1ea096cfeb1fd782  $t/s.zip" | shasum -a 256 -c - >/dev/null
    unzip -qoj "$t/s.zip" '*/sqlite3.c' '*/sqlite3.h' -d phone/c
    rm -r "$t"
fi
m=android/app/src/main
mkdir -p $m/jniLibs/arm64-v8a $m/assets
blood build phone --target android-arm64 --emit cdylib -o $m/jniLibs/arm64-v8a/libphone.so
cp pack/head pack/data.db pack/icons.bin data/cards.bin data/titles.bin $m/assets/
gradle -q -p android "${1:-assembleRelease}"
ls -l android/app/build/outputs/apk/*/*.apk
