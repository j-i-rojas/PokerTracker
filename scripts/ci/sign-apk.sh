#!/usr/bin/env bash
# Signs the APK that another job built, with nothing but two of the Android SDK's tools:
# whatever runs beside the key could read it.
# `sign-apk.sh <folder with the APK> <its SHA-256> <folder of the key> <folder for the result>`
set -euo pipefail
[[ $# == 4 ]] || { echo "Usage: $0 <folder with the APK> <its SHA-256> <key's folder> <result's folder>" >&2; exit 2; }
from=$1 sum=$2 key=$3 to=$4
tools=${ANDROID_HOME:?}/build-tools/36.0.0

refuse() {
    echo "Refused: $*" >&2
    exit 1
}
name=$(ls -A "$from")
[[ $name == poker-tracker.apk || $name == poker-tracker-pre.apk ]] ||
    refuse "there should be one APK of ours in $from, but there is: ${name:-nothing}"
[[ $(sha256sum <"$from/$name") == "$sum  -" ]] || refuse "$name has another SHA-256 than the one that was built."

mkdir "$to"
"$tools/zipalign" -P 16 4 "$from/$name" "$to/$name"
# Signed as Gradle does it for Android 7 and newer. The key's name isn't given, because the
# file has only one. Which one it is, check-apk.sh sees.
"$tools/apksigner" sign --ks "$key/release.jks" --ks-pass "file:$key/password" \
    --v1-signing-enabled false --v2-signing-enabled true \
    --v3-signing-enabled false --v4-signing-enabled false \
    --alignment-preserved true "$to/$name" </dev/null || {
    rm "$to/$name"
    refuse "apksigner couldn't sign it. See above."
}
sum=$(sha256sum <"$to/$name" | cut -d' ' -f1)
echo "sum=$sum" >>"${GITHUB_OUTPUT:-/dev/null}"
echo "$name is signed: SHA-256 $sum"
