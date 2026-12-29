#!/usr/bin/env bash
# Says whether a pull request follows any branch -> dev -> pre-release -> main.
# `branch-path.sh <head> <base> <head-repo> <base-repo>`
# The repositories matter because a fork can call its branch `dev` too.
set -euo pipefail
[[ $# == 4 ]] || { echo "Usage: $0 <head> <base> <head-repo> <base-repo>" >&2; exit 2; }
head=$1 base=$2 head_repo=$3 base_repo=$4

refuse() {
    echo "Refused: $*" >&2
    exit 1
}

case $base in
    dev)
        # Those two only move forward: nothing comes back from them.
        [[ $head_repo != "$base_repo" || ($head != pre-release && $head != main) ]] ||
            refuse "$head doesn't go back into dev. Use a working branch."
        ;;
    pre-release | main)
        from=dev
        [[ $base == pre-release ]] || from=pre-release
        [[ $head == "$from" ]] || refuse "$base takes changes only from $from, not from $head."
        [[ $head_repo == "$base_repo" ]] ||
            refuse "$base takes changes only from $from of $base_repo, not of ${head_repo:-a deleted fork}."
        ;;
    *) refuse "there is no rule for changes into $base." ;;
esac
echo "$head may go into $base."
