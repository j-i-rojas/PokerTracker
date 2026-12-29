#!/usr/bin/env bash
# Builds the APK for friends and checks it. If a check fails, there is no APK.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/env.sh

out=src-tauri/gen/android/app/build/outputs/apk/universal/release
apk=$out/app-universal-release.apk
tools=$ANDROID_HOME/build-tools/36.0.0
readelf=$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf

fail() {
    echo "NOT A RELEASE: $*" >&2
    exit 1
}
scratch=$(mktemp -d)
passed=
finish() {
    rm -rf "$scratch"
    # Nor one of an earlier build, which has the same name.
    [[ $passed ]] || rm -f "$out"/*.apk
}
trap finish EXIT

rm -f "$out"/*.apk
RELEASE_SCRIPT=1 cargo tauri android build --apk \
    --target aarch64 --target armv7 --target x86_64
[[ -f $apk ]] || fail "the build made no $apk"

echo "Checking the APK."
# The page is compressed inside the libraries, so its files are searched before.
python3 scripts/check-private.py "$apk" ui/dist || fail "see above"

signed=$("$tools/apksigner" verify --min-sdk-version 24 --print-certs "$apk") || fail "its signature is not valid"
expected=$(grep -xE ' *[0-9a-f]{64}' README.md | tr -d ' ')
[[ $(wc -w <<<"$expected") == 1 ]] || fail "README.md must have the digest of the certificate once"
[[ $(grep -c 'certificate SHA-256 digest' <<<"$signed") == 1 && $signed == *"SHA-256 digest: $expected"* ]] ||
    fail "it is signed with another key than the one in README.md. Phones would refuse it"

about=$("$tools/aapt2" dump badging "$apk")
wanted=$(python3 - <<'PYTHON'
import json
version = json.load(open("src-tauri/tauri.conf.json"))["version"]
major, minor, patch = map(int, version.split("."))
code = major * 1_000_000 + minor * 1_000 + patch
print(f"package: name='io.pokertracker.mobile' versionCode='{code}' versionName='{version}'")
PYTHON
)
[[ $about == "$wanted "* ]] || fail "it should be $wanted, but it is ${about%%$'\n'*}"

permissions=$("$tools/aapt2" dump permissions "$apk" | grep '^uses-permission' || true)
[[ $permissions == "uses-permission: name='io.pokertracker.mobile.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'" ]] ||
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

passed=yes
echo "Version, signature, manifest and alignment are right."
echo "$PWD/$apk"
echo "${wanted#package: }"
echo "$(stat -c %s "$apk") bytes, SHA-256 $(sha256sum "$apk" | cut -d' ' -f1)"
