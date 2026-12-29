#!/usr/bin/env bash
# Downloads an archive, checks its SHA-256, and puts one program of it on the PATH
# of the steps that follow. Only for GitHub's machines.
# `download.sh <url> <sha256> <path of the program in the archive>`
set -euo pipefail
[[ $# == 3 ]] || { echo "Usage: $0 <url> <sha256> <path of the program>" >&2; exit 2; }
url=$1 sum=$2 program=$3

folder=$(mktemp -d "$RUNNER_TEMP/download.XXXXXX")
curl --proto '=https' --proto-redir '=https' --retry 3 -sSfL -o "$folder/archive.tar.gz" "$url"
echo "$sum  $folder/archive.tar.gz" | sha256sum --check --quiet
tar -xzf "$folder/archive.tar.gz" -C "$folder" "$program"
mkdir -p "$RUNNER_TEMP/tools"
mv "$folder/$program" "$RUNNER_TEMP/tools/"
rm -r "$folder"
echo "$RUNNER_TEMP/tools" >>"$GITHUB_PATH"
echo "${program##*/} is ready: $url"
