#!/usr/bin/env bash
set -eu
umask 077
dir="${RACE_KEY_DIR:-$HOME/.config/lets-race}"
mkdir -p "$dir"
cd "$dir"
test ! -e preview.jks && test ! -e password || { echo "Signing files exist"; exit 1; }
openssl rand -hex 32 > password
keytool -genkeypair -keystore preview.jks -alias preview -keyalg RSA -keysize 3072 \
  -validity 10000 -storepass:file password -dname "CN=Lets Race Preview"
