#!/usr/bin/env bash
# Puts the TV's page online, on the branch `gh-pages`, which GitHub Pages shows.
# `publish-tv.sh <pre-release|main> <folder with the page>`. The stable app's page is in
# `tv/`, and that of PRE in `tv-pre/`: each branch changes only its own.
# Reads the GITHUB_ variables of the run, and GH_TOKEN.
set -euo pipefail
[[ $# == 2 ]] || { echo "Usage: $0 <pre-release|main> <folder with the page>" >&2; exit 2; }
branch=$1 page=$2

fail() {
    echo "NOT PUBLISHED: $*" >&2
    exit 1
}
case $branch in
    main) place=tv ;;
    pre-release) place=tv-pre ;;
    *) fail "the page of $branch has no place. Only main and pre-release do" ;;
esac
[[ -f $page/index.html ]] || fail "there is no $page/index.html"
page=$(realpath "$page")
compgen -G "$page/*.wasm" >/dev/null || fail "$page has no .wasm, so it isn't the page"
links=$(find "$page" -type l)
[[ -z $links ]] || fail "the page may not have a link in it: $links"

url=$GITHUB_SERVER_URL/$GITHUB_REPOSITORY
site=$(mktemp -d)
trap 'rm -rf "$site"' EXIT
git init -q "$site"
cd "$site"
# `git` with the token of the run, and as the user that GitHub's own actions have.
online() { git -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"; }
export GIT_AUTHOR_NAME="github-actions[bot]" GIT_COMMITTER_NAME="github-actions[bot]"
export GIT_AUTHOR_EMAIL="41898282+github-actions[bot]@users.noreply.github.com"
export GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL

put() {
    rm -rf "${site:?}/$1"
    cp -R "$page" "$site/$1"
}

# The Deploy of the other branch may publish its page in between.
for _ in {1..5}; do
    there=$(online ls-remote --heads "$url" refs/heads/gh-pages) || fail "GitHub doesn't answer"
    if [[ $there ]]; then
        online fetch -q --depth 1 "$url" refs/heads/gh-pages
        git checkout -q -f -B gh-pages FETCH_HEAD
    else
        git checkout -q --orphan gh-pages
    fi
    put "$place"
    # Google wants to see the stable page before the first stable app that has it.
    [[ $branch == main || -f tv/index.html ]] || put tv
    # Or GitHub would leave out some files.
    touch .nojekyll
    git add --all --force
    if git diff --cached --quiet; then
        echo "This page is already in $place/."
        exit 0
    fi
    git commit -q -m "The TV's page, from $branch ${GITHUB_SHA:0:7}"
    if online push -q "$url" gh-pages:refs/heads/gh-pages; then
        echo "Published in $place/."
        exit 0
    fi
    sleep 1
done
fail "GitHub refused the page. Run this job again."
