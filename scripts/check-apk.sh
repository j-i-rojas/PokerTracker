#!/usr/bin/env bash
# Checks a signed APK, the very file that users get. `check-apk.sh <apk>` for the stable
# app, and `check-apk.sh <apk> pre <number>` for the PRE one. It doesn't build or sign:
# scripts/release.sh and Deploy both end with it.
set -euo pipefail
(($#)) || { echo "Usage: $0 <apk> [pre <number>]" >&2; exit 2; }
apk=$(realpath "$1")
shift
cd "$(dirname "$0")/.."
. scripts/env.sh
tools=$ANDROID_HOME/build-tools/36.0.0
readelf=$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf

fail() {
    echo "NOT A RELEASE: $*" >&2
    exit 1
}
expected=$(scripts/certificate.sh) || fail "see above"
plan=$(scripts/app-plan.py "$@") || fail "see above"
{ read -r id; read -r code; read -r version; read -r _; read -r label; read -r launcher; read -r icon; } <<<"$plan"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

echo "Checking the APK."
python3 scripts/check-private.py "$apk" || fail "see above"

signed=$("$tools/apksigner" verify --verbose --min-sdk-version 24 --print-certs "$apk") || fail "its signature is not valid"
[[ $(grep -c 'certificate SHA-256 digest' <<<"$signed") == 1 && $signed == *"SHA-256 digest: $expected"* ]] ||
    fail "it is signed with another key than the one in README-DEV.md. Phones would refuse it"
# The kind that Android 7 and newer read. Others would be a change in how it is signed.
kinds=$(sed -n 's/^Verified using \(v[0-9.]*\) scheme .*: true$/\1/p' <<<"$signed" | xargs)
[[ $kinds == v2 ]] || fail "it should be signed in the way v2 alone, but it is: ${kinds:-none}"

about=$("$tools/aapt2" dump badging "$apk")
wanted="package: name='$id' versionCode='$code' versionName='$version'"
[[ $about == "$wanted "* ]] || fail "it should be $wanted, but it is ${about%%$'\n'*}"
[[ $about == *$'\n'"application-label:'$label'"$'\n'* ]] || fail "its name should be $label"
grep -q "^launchable-activity: .* label='$launcher' " <<<"$about" ||
    fail "the launcher should call it $launcher"
# The build renames resource files, so the icon's file is looked up by its name.
shown=$(sed -n "s/^application: .* icon='\(.*\)'$/\1/p" <<<"$about")
files=$("$tools/aapt2" dump resources "$apk" |
    awk -v name="mipmap/$icon" '$1 == "resource" { ours = $3 == name } ours && $2 == "(file)" { print $3 }')
[[ $shown ]] && grep -qxF "$shown" <<<"$files" || fail "its icon should be $icon"

permissions=$("$tools/aapt2" dump permissions "$apk" | grep '^uses-permission' | sort || true)
[[ $permissions == "uses-permission: name='android.permission.ACCESS_LOCAL_NETWORK'
uses-permission: name='android.permission.ACCESS_NETWORK_STATE'
uses-permission: name='android.permission.INTERNET'
uses-permission: name='$id.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'" ]] ||
    fail "it has other permissions: $permissions"
manifest=$("$tools/aapt2" dump xmltree "$apk" --file AndroidManifest.xml)
[[ $manifest != *:debuggable* ]] || fail "it can be debugged"
[[ $manifest == *:allowBackup\(*\)=false* ]] || fail "allowBackup must be false"
[[ $manifest == *:usesCleartextTraffic\(*\)=false* ]] || fail "cleartext must be off"

# Newer phones may only load libraries aligned to 16 KB.
"$tools/zipalign" -c -P 16 4 "$apk" || fail "it is not aligned"
unzip -q "$apk" 'lib/*' -d "$scratch"
[[ $(ls "$scratch/lib" | xargs) == "arm64-v8a armeabi-v7a x86_64" ]] || fail "it is not for all phones"
for library in "$scratch"/lib/{arm64-v8a,x86_64}/*.so; do
    aligned=$("$readelf" -lW "$library" | awk '$1 == "LOAD" { print $NF }' | sort -u)
    [[ $aligned == 0x4000 ]] || fail "$library is aligned to $aligned"
done
echo "Version, signature, manifest and alignment are right."
echo "${wanted#package: }"
