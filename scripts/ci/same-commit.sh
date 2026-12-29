#!/usr/bin/env bash
# Prints this pull request and every other open one with the same commit: number, head,
# base and head repository, separated by tabs. GitHub keeps checks by commit and counts
# only the newest of each name, so one that passes for `dev` would also let the same
# commit into `main`.
# Reads REPO, NUMBER, SHA, HEAD, BASE and HEAD_REPO from the environment.
set -euo pipefail
: "${REPO:?}" "${NUMBER:?}" "${SHA:?}" "${HEAD:?}" "${BASE:?}"
export NUMBER SHA
printf '%s\t%s\t%s\t%s\n' "$NUMBER" "$HEAD" "$BASE" "${HEAD_REPO:-}"
gh api --paginate "repos/$REPO/pulls?state=open&per_page=100" --jq '
    .[] | select(.head.sha == env.SHA and .number != (env.NUMBER | tonumber))
    | select(.base.ref | IN("dev", "pre-release", "main"))
    | [.number, .head.ref, .base.ref, .head.repo.full_name // ""] | join("\t")'
