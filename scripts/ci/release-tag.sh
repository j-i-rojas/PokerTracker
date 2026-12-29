#!/usr/bin/env bash
# Prints the tag and the APK's name of what Deploy publishes from a branch.
# `release-tag.sh <branch> <number of the run>`
# The app looks for exactly these, in crates/update.
set -euo pipefail
[[ $# == 2 ]] || { echo "Usage: $0 <branch> <number of the run>" >&2; exit 2; }
version=$(jq -r .version "$(dirname "$0")/../../src-tauri/tauri.conf.json")
case $1 in
    main) echo "v$version poker-tracker.apk" ;;
    pre-release) echo "v$version-pre.$2 poker-tracker-pre.apk" ;;
    *) echo "Refused: nothing is published from $1." >&2; exit 1 ;;
esac
