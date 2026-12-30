#!/usr/bin/env bash
# Run from a reviewed commit. Only publish the APK built from that commit.
set -euo pipefail
cd "$(dirname "$0")/.."
test -z "$(git status --porcelain)" || { echo "Commit changes first"; exit 1; }
export BUILD_NUMBER="${1:?Usage: scripts/publish.sh BUILD_NUMBER}"
tag="v0.1.$BUILD_NUMBER"
commit=$(git rev-parse HEAD)
scripts/build.sh
scripts/smoke.sh
test "$commit" = "$(git rev-parse HEAD)"
test -z "$(git status --porcelain)"
git push origin "$commit:refs/heads/main"
gh release create "$tag" dist/release/lets-race-release.apk --target "$commit" --prerelease \
    --title "Let's Race $tag · Android preview" --notes-file CHANGELOG.md
