#!/usr/bin/env bash
# The check `Version`: if this commit is proposed to `main`, its version is higher than
# the last stable release. Reads what same-commit.sh does.
set -euo pipefail
cd "$(dirname "$0")"
pulls=$(./same-commit.sh)
number=$(awk -F '\t' '$3 == "main" && !found { print $1; found = 1 }' <<<"$pulls")
if [[ -z $number ]]; then
    echo "Only changes to main need a higher version."
    exit
fi
tags=$(gh release list --exclude-drafts --exclude-pre-releases --limit 1000 \
    --json tagName --jq '.[].tagName')
last=$(sort -V <<<"$tags" | tail -n 1)
./version-raised.sh "$(jq -r .version ../../src-tauri/tauri.conf.json)" "${last#v}" && exit
[[ $number == "$NUMBER" ]] ||
    echo "It is pull request #$number, with the same commit, that goes into main: close #$number, and run this check again." >&2
exit 1
