#!/usr/bin/env bash
# Says whether what was pushed to `pre-release` or `main` came through
# dev -> pre-release -> main. `came-through.sh <branch> <commit>`
# Deploy runs it before anything that can read the signing key. It needs the whole
# history and every branch.
set -euo pipefail
[[ $# == 2 ]] || { echo "Usage: $0 <branch> <commit>" >&2; exit 2; }
branch=$1 commit=$2

refuse() {
    echo "Refused: $*" >&2
    exit 1
}
again="Nothing is published from $branch until that change has gone through dev as well."

# through <commit> <branch> <source>: from that commit back to where the branch left its
# source, everything is a merge of the source. Not only the last one: what was refused
# before is still in the branch, and would go out with the next merge.
through() {
    local at=$1 parents
    git rev-parse --verify --quiet "origin/$3^{commit}" >/dev/null || refuse "there is no origin/$3 here."
    while
        read -ra parents <<<"$(git show --no-patch --format=%P "$at")"
        [[ ${#parents[@]} == 2 ]] || refuse "$at in $2 is not a merge of $3. $again"
        git merge-base --is-ancestor "${parents[1]}" "origin/$3" ||
            refuse "$at in $2 merges ${parents[1]}, which isn't in $3. $again"
        at=${parents[0]}
        ! git merge-base --is-ancestor "$at" "origin/$3"
    do :; done
}

[[ $(git rev-parse --is-shallow-repository) == false ]] || refuse "this needs the whole history."
case $branch in
    pre-release) through "$commit" pre-release dev ;;
    main)
        through "$commit" main pre-release
        # And what it merges had come into pre-release in the right way.
        through "$(git rev-parse "$commit^2")" pre-release dev
        ;;
    *) refuse "there is no rule for publishing from $branch." ;;
esac
[[ $branch == main ]] && from=pre-release || from=dev
echo "$commit came through $from."
