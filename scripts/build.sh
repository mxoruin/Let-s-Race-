#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
: "${BUILD_NUMBER:?Provide an increasing positive BUILD_NUMBER}"
export BUILD_NUMBER
keydir="${RACE_KEY_DIR:-$HOME/.config/lets-race}"
apk=dist/release/lets-race-release.apk
cargo test --locked -p game_core
cargo ndk -t arm64-v8a -p 29 -o android/app/src/main/jniLibs build --locked -p game_app --lib --release
(cd android && ./gradlew :app:assembleRelease)
mkdir -p dist/release
unsigned=android/app/build/outputs/apk/release/app-release-unsigned.apk
# Explicit opt-in only. This preview credential is extractable from the APK.
if [[ ${INJECT_PREVIEW_TOKEN:-0} == 1 ]]; then
    cp "$unsigned" dist/preview-unsigned.apk
    unsigned=dist/preview-unsigned.apk
    python3 -c 'import sys,zipfile
with zipfile.ZipFile(sys.argv[1],"a") as apk:
    apk.write(sys.argv[2],"assets/asset-token")' "$unsigned" "$keydir/asset-token"
fi
zipalign -P 16 -f 4 "$unsigned" dist/aligned.apk
# Request both signature blocks even when the app manifest targets API 29+.
# The verifier range here does not change the manifest's minimum Android version.
apksigner sign --min-sdk-version 24 --v1-signing-enabled false \
    --v2-signing-enabled true --v3-signing-enabled true \
    --ks "$keydir/preview.jks" --ks-pass "file:$keydir/password" --out "$apk" dist/aligned.apk
apksigner verify --min-sdk-version 24 --verbose "$apk"
apksigner verify "$apk"
unzip -tq "$apk"
zipalign -c -P 16 4 "$apk"
test "$(stat -c%s "$apk")" -lt 100000000
unzip -Z1 "$apk" | grep -Fx lib/arm64-v8a/libgame_app.so
sha256sum "$apk"
