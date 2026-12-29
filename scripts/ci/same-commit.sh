#!/usr/bin/env bash
# Prints this pull request and every other open one with the same commit: number, head,
# base and head repository, separated by tabs. GitHub keeps checks by commit and counts
# only the newest of each name, so one that passes for `dev` would also let the same
# commit into `main`.
# Reads REPO, NUMBER, SHA, HEAD, BASE and HEAD_REPO from the environment, which are what
# the pull request was when the run started. Fails if it isn't that any more: an old run
# can be run again after the pull request was moved to another branch.
set -euo pipefail
: "${REPO:?}" "${NUMBER:?}" "${SHA:?}" "${HEAD:?}" "${BASE:?}"
export NUMBER SHA

now=$(gh api "repos/$REPO/pulls/$NUMBER" --jq '
    [.head.sha, .base.ref, .head.repo.full_name // ""] | join("\t")') ||
    { echo "Refused: can't read pull request #$NUMBER from GitHub. Run this check again." >&2; exit 1; }
if [[ $now != "$SHA"$'\t'"$BASE"$'\t'"${HEAD_REPO:-}" ]]; then
    echo "Refused: pull request #$NUMBER changed since this run started. Use its newest run." >&2
    exit 1
fi

printf '%s\t%s\t%s\t%s\n' "$NUMBER" "$HEAD" "$BASE" "${HEAD_REPO:-}"
gh api --paginate "repos/$REPO/pulls?state=open&per_page=100" --jq '
    .[] | select(.head.sha == env.SHA and .number != (env.NUMBER | tonumber))
    | select(.base.ref | IN("dev", "pre-release", "main"))
    | [.number, .head.ref, .base.ref, .head.repo.full_name // ""] | join("\t")'
