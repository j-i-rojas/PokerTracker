#!/usr/bin/env bash
# Prints the head, base and head repository of every open pull request with this one's
# commit, separated by tabs. GitHub keeps checks by commit and counts only the newest of
# each name, so one that passes for `dev` would also let the same commit into `main`.
# Reads REPO, SHA, HEAD, BASE and HEAD_REPO from the environment.
set -euo pipefail
: "${REPO:?}" "${SHA:?}" "${HEAD:?}" "${BASE:?}"
{
    printf '%s\t%s\t%s\n' "$HEAD" "$BASE" "${HEAD_REPO:-}"
    gh api --paginate "repos/$REPO/pulls?state=open&per_page=100" --jq '
        .[] | select(.head.sha == env.SHA)
        | select(.base.ref | IN("dev", "pre-release", "main"))
        | [.head.ref, .base.ref, .head.repo.full_name // ""] | join("\t")'
} | sort -u
