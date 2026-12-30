#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
package=io.letsrace.game
adb install --no-incremental -r dist/release/lets-race-release.apk
adb shell am start -S -W -n "$package/.RaceActivity"
pid=$(adb shell pidof "$package")
for step in {1..10}; do
    sleep 1
    test "$(adb shell pidof "$package")" = "$pid"
done
adb exec-out screencap -p >dist/launch.png
echo "Process $pid stayed alive. Inspect dist/launch.png for rendering."
