#!/usr/bin/env bash
# Says whether Deploy may publish this commit: its tag isn't in use, for stable its
# version is higher than the last one, and for PRE it isn't lower than the last PRE's.
# Reads the GITHUB_ variables of the run.
set -euo pipefail
cd "$(dirname "$0")"
: "${GITHUB_REPOSITORY:?}" "${GITHUB_SHA:?}" "${GITHUB_REF_NAME:?}" "${GITHUB_RUN_NUMBER:?}"

refuse() {
    echo "Refused: $*" >&2
    exit 1
}
names=$(./release-tag.sh "$GITHUB_REF_NAME" "$GITHUB_RUN_NUMBER")
export TAG=${names% *}

published=$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" --jq '
    .[] | select(.draft | not) | "\(.tag_name) \(.prerelease)"')
! grep -qE "^${TAG//./\\.} " <<<"$published" ||
    refuse "$TAG is published already. To publish something else, raise the version in src-tauri/tauri.conf.json."
if [[ $GITHUB_REF_NAME == main ]]; then
    # Also when an old run is run again: it would take the place of a newer app.
    last=$(sed -n 's/^v\(.*\) false$/\1/p' <<<"$published" | sort -V | tail -n 1)
    ./version-raised.sh "${TAG#v}" "$last"
else
    # The app offers the highest version, so a PRE below the last one would reach nobody.
    version=${TAG#v}
    version=${version%-pre.*}
    last=$(sed -n 's/^v\([0-9.]*\)-pre\.[0-9]* true$/\1/p' <<<"$published" | sort -V | tail -n 1)
    [[ $(printf '%s\n' "$last" "$version" | sort -V | tail -n 1) == "$version" ]] ||
        refuse "no phone would offer $TAG, because a PRE of $last is published. To publish, raise the version in src-tauri/tauri.conf.json."
fi
# A run that failed at the very end leaves its tag, on this same commit.
tagged=$(gh api --paginate "repos/$GITHUB_REPOSITORY/git/matching-refs/tags/$TAG" --jq '
    .[] | select(.ref == "refs/tags/" + env.TAG) | .object.sha')
[[ -z $tagged || $tagged == "$GITHUB_SHA" ]] || refuse "the tag $TAG is there already, on another commit.
If something was published with it, raise the version in src-tauri/tauri.conf.json. If nothing
was, you can also delete the tag, and run this again: git push origin :refs/tags/$TAG"
echo "$TAG is free."
