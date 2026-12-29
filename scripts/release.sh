#!/usr/bin/env bash
# Builds the APK for friends and checks it. If a check fails, there is no APK.
# `release.sh` builds the stable app, and `release.sh pre <number>` the PRE one.
# With `--unsigned` before those, it needs no signing key and leaves an APK that no phone
# takes. Deploy signs that one where nothing else runs, and then checks it.
set -euo pipefail
unsigned=
if [[ ${1:-} == --unsigned ]]; then
    unsigned=yes
    shift
fi
cd "$(dirname "$0")/.."
. scripts/env.sh
plan=$(scripts/app-plan.py "$@") || exit 2
{ read -r id; read -r code; read -r version; read -r config; } <<<"$plan"

out=src-tauri/gen/android/app/build/outputs/apk/universal/release
apk=$out/app-universal-release${unsigned:+-unsigned}.apk
# Gradle names both apps' APKs alike, so each is copied to its own name.
name=poker-tracker${1:+-pre}.apk
folder=release-apk
[[ ! $unsigned ]] || folder=unsigned-apk
final=target/$folder/$name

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
scripts/certificate.sh >/dev/null || fail "see above"

scratch=$(mktemp -d)
passed=
finish() {
    rm -rf "$scratch"
    # Nor one of an earlier build, which has the same name.
    [[ $passed ]] || rm -f "$out"/*.apk "$final" "$final.sha256"
}
trap finish EXIT

rm -f "$out"/*.apk
RELEASE_SCRIPT=1 UNSIGNED_RELEASE=$unsigned cargo tauri android build --apk --config "$config" \
    --target aarch64 --target armv7 --target x86_64
[[ -f $apk ]] || fail "the build made no $apk"
# Checked and kept is this copy, which another build can't replace.
cp "$apk" "$scratch/$name"
apk=$scratch/$name

if [[ $unsigned ]]; then
    # The page is compressed inside the libraries, so its files are searched here. All
    # the other checks are for the signed file.
    python3 scripts/check-private.py "$apk" ui/dist || fail "see above"
else
    python3 scripts/check-private.py ui/dist || fail "see above"
    scripts/check-apk.sh "$apk" "$@" || exit 1
fi

check_committed "these files changed during the build. Run it again:"
mkdir -p "${final%/*}"
cp "$apk" "$final"
sum=$(sha256sum "$final" | cut -d' ' -f1)
echo "$sum  $name" >"$final.sha256"
passed=yes
[[ ! $unsigned ]] || echo "NOT SIGNED, so no phone takes it."
echo "$PWD/$final"
echo "$id $version, build $code"
echo "Commit $commit"
echo "$(stat -c %s "$final") bytes, SHA-256 $sum"
