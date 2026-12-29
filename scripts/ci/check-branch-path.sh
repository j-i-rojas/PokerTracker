#!/usr/bin/env bash
# The check `Branch path`: every open pull request with this commit follows the path.
# Reads what same-commit.sh does.
set -euo pipefail
cd "$(dirname "$0")"
pulls=$(./same-commit.sh)
while IFS=$'\t' read -r number head base head_repo; do
    ./branch-path.sh "$head" "$base" "$head_repo" "$REPO" && continue
    [[ $number == "$NUMBER" ]] ||
        echo "That is pull request #$number, which has the same commit: close #$number, and run this check again." >&2
    exit 1
done <<<"$pulls"
