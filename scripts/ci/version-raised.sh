#!/usr/bin/env bash
# Says whether a version is higher than the last stable release.
# `version-raised.sh <new> <last-or-empty>`
set -euo pipefail
[[ $# == 2 ]] || { echo "Usage: $0 <new> <last-or-empty>" >&2; exit 2; }
new=$1 last=$2

refuse() {
    echo "Refused: $*" >&2
    exit 1
}

# Android's number has three digits for each of the last two parts.
form='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,2})$'
[[ $new =~ $form ]] || refuse "the version must be like 1.2.3, with the last two parts under 1000, not \"$new\"."
new_code=$((BASH_REMATCH[1] * 1000000 + BASH_REMATCH[2] * 1000 + BASH_REMATCH[3]))
if [[ -z $last ]]; then
    echo "$new is the first stable release."
    exit
fi
[[ $last =~ $form ]] || refuse "the last stable release has a version that can't be compared: \"$last\"."
last_code=$((BASH_REMATCH[1] * 1000000 + BASH_REMATCH[2] * 1000 + BASH_REMATCH[3]))
((new_code > last_code)) || refuse "raise the version in src-tauri/tauri.conf.json: $new is not higher than $last."
echo "$new is higher than $last."
