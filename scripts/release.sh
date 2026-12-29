#!/usr/bin/env bash
# Builds the APK for friends and checks it. If a check fails, there is no APK.
# `release.sh` builds the stable app, and `release.sh pre <number>` the PRE one.
set -euo pipefail
number=
if (($#)); then
    if [[ $# != 2 || $1 != pre || ! $2 =~ ^[1-9][0-9]*$ ]]; then
        echo "Usage: $0 [pre <number>], where the number is a whole one above zero." >&2
        exit 2
    fi
    number=$2
fi
cd "$(dirname "$0")/.."
. scripts/env.sh

out=src-tauri/gen/android/app/build/outputs/apk/universal/release
apk=$out/app-universal-release.apk
tools=$ANDROID_HOME/build-tools/36.0.0
readelf=$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf
# Gradle names both apps' APKs alike, so each is copied to its own name.
name=poker-tracker${number:+-pre}.apk
final=target/release-apk/$name

fail() {
    echo "NOT A RELEASE: $*" >&2
    exit 1
}

# A run that fails, however early, leaves no APK of an earlier one.
rm -f "$final" "$final.sha256"

# Before anything is built. The result must be what a commit has.
commit=$(git rev-parse HEAD) || fail "this is not a Git repository"
check_committed() {
    local changes
    changes=$(git status --porcelain) || fail "Git can't tell whether there are changes"
    [[ -z $changes ]] || fail "$1"$'\n'"$changes"
    [[ $(git rev-parse HEAD) == "$commit" ]] || fail "another commit was made during the build. Run it again"
}
check_committed "commit or remove these changes first:"
expected=$(grep -xE ' *[0-9a-f]{64}' README.md | tr -d ' ' || true)
[[ $(wc -w <<<"$expected") == 1 ]] ||
    fail "README.md must have the SHA-256 digest of the certificate exactly once, alone on a line
of 64 small hexadecimal digits. Without it nothing tells whether phones will accept the
update. Restore the line from Git: git log -p README.md"

scratch=$(mktemp -d)
passed=
finish() {
    rm -rf "$scratch"
    # Nor one of an earlier build, which has the same name.
    [[ $passed ]] || rm -f "$out"/*.apk "$final" "$final.sha256"
}
trap finish EXIT

# What this app should be. The other one's finished APK is left alone.
plan=$(python3 - "$number" <<'PYTHON'
import json, re, sys
number = sys.argv[1]
version = json.load(open("src-tauri/tauri.conf.json"))["version"]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    sys.exit(f"The version in tauri.conf.json must be like 1.2.3, not {version}")
major, minor, patch = map(int, version.split("."))
app, label, config = "io.pokertracker.mobile", "Poker Tracker", {}
launcher, icon = label, "ic_launcher"
code = major * 1_000_000 + minor * 1_000 + patch
if number:
    app, label, code = f"{app}.pre", f"{label} PRE", int(number)
    launcher, icon = "Poker PRE", "ic_launcher_pre"
    version = f"{version}-pre.{number}"
    config = {"version": version, "bundle": {"android": {"versionCode": code}}}
print(app, code, version, json.dumps(config, separators=(",", ":")), label, launcher, icon, sep="\n")
PYTHON
) || fail "see above"
{ read -r id; read -r code; read -r version; read -r config; read -r label; read -r launcher; read -r icon; } <<<"$plan"

rm -f "$out"/*.apk
RELEASE_SCRIPT=1 cargo tauri android build --apk --config "$config" \
    --target aarch64 --target armv7 --target x86_64
[[ -f $apk ]] || fail "the build made no $apk"
# Checked and kept is this copy, which another build can't replace.
cp "$apk" "$scratch/$name"
apk=$scratch/$name

echo "Checking the APK."
# The page is compressed inside the libraries, so its files are searched before.
python3 scripts/check-private.py "$apk" ui/dist || fail "see above"

signed=$("$tools/apksigner" verify --min-sdk-version 24 --print-certs "$apk") || fail "its signature is not valid"
[[ $(grep -c 'certificate SHA-256 digest' <<<"$signed") == 1 && $signed == *"SHA-256 digest: $expected"* ]] ||
    fail "it is signed with another key than the one in README.md. Phones would refuse it"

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
[[ $permissions == "uses-permission: name='android.permission.INTERNET'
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

check_committed "these files changed during the build. Run it again:"
mkdir -p "${final%/*}"
cp "$apk" "$final"
sum=$(sha256sum "$final" | cut -d' ' -f1)
echo "$sum  $name" >"$final.sha256"
passed=yes
echo "Version, signature, manifest and alignment are right."
echo "$PWD/$final"
echo "${wanted#package: }"
echo "Commit $commit"
echo "$(stat -c %s "$final") bytes, SHA-256 $sum"
