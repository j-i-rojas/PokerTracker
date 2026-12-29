#!/usr/bin/env bash
# Tests the rules that pull requests must follow. Run by scripts/check.sh.
set -euo pipefail
cd "$(dirname "$0")"

failed=
expect() {
    local wanted=$1 got=0 output
    shift
    output=$("./$@" 2>&1) || got=$?
    if [[ $got != "$wanted" || -z $output ]]; then
        echo "FAILED: $* should exit $wanted and say why, but it exits $got: $output" >&2
        failed=yes
    fi
}
ok() { expect 0 "$@"; }
bad() { expect 1 "$@"; }

ok  branch-path.sh cash-out    dev         me/app me/app
ok  branch-path.sh cash-out    dev         you/app me/app   # outsiders may propose to dev
ok  branch-path.sh dev         pre-release me/app me/app
ok  branch-path.sh pre-release main        me/app me/app
bad branch-path.sh main        dev         me/app me/app
bad branch-path.sh pre-release dev         me/app me/app
bad branch-path.sh cash-out    pre-release me/app me/app
bad branch-path.sh dev         main        me/app me/app
bad branch-path.sh dev         pre-release you/app me/app   # a fork's branch
bad branch-path.sh pre-release main        you/app me/app
bad branch-path.sh ""          pre-release ""     me/app    # a deleted fork
bad branch-path.sh cash-out    other       me/app me/app

ok  version-raised.sh 0.2.0 ""
ok  version-raised.sh 0.10.0 0.9.9
ok  version-raised.sh 1.0.0 0.99.99
bad version-raised.sh 0.2.0 0.2.0
bad version-raised.sh 0.1.9 0.2.0
bad version-raised.sh 0.3.0-pre.1 0.2.0
bad version-raised.sh "" 0.2.0
bad version-raised.sh 0.3.0 nonsense
bad version-raised.sh 0.1000.0 0.2.0     # Android's number would mix with the next part

# The versions that GitHub's machines install are the ones people install by hand.
for tool in trunk tauri-cli; do
    version=$(grep -oE "$tool@[0-9.]+" ../../README.md | cut -d@ -f2)
    [[ $version ]] && grep -qE "/(tauri-cli-)?v${version//./\\.}/" setup-android.sh ||
        { echo "FAILED: setup-android.sh doesn't install the $tool of README.md" >&2; failed=yes; }
done
bindgen=$(grep -A1 '^name = "wasm-bindgen"$' ../../Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
grep -qF "bindgen=wasm-bindgen-$bindgen-" setup-android.sh ||
    { echo "FAILED: setup-android.sh doesn't install the wasm-bindgen of Cargo.lock" >&2; failed=yes; }

[[ ! $failed ]] || exit 1
echo "The pull request rules work."
