#!/usr/bin/env bash
# Publishes the APK and its SHA-256 as a GitHub release. `publish.sh <folder> <sum>`,
# where the folder has the signed APK alone, and the sum is what its SHA-256 should be.
# Users see it only at the last step, when GitHub has both files. If anything fails
# before, there is only a draft, which the next try replaces.
# Reads the GITHUB_ variables of the run, and GH_TOKEN.
set -euo pipefail
[[ $# == 2 ]] || { echo "Usage: $0 <folder with the APK> <its SHA-256>" >&2; exit 2; }
folder=$(realpath "$1") sum=$2
cd "$(dirname "$0")"

fail() {
    echo "NOT PUBLISHED: $*" >&2
    exit 1
}
./check-tag.sh
names=$(./release-tag.sh "$GITHUB_REF_NAME" "$GITHUB_RUN_NUMBER")
read -r tag apk <<<"$names"
export TAG=$tag
api=repos/$GITHUB_REPOSITORY
version=${tag#v}

[[ $(ls -A "$folder") == "$apk" ]] || fail "$folder should have $apk, and nothing else"
[[ $(sha256sum <"$folder/$apk") == "$sum  -" ]] || fail "$apk has another SHA-256 than the one that was checked"
files=$(mktemp -d)
trap 'rm -rf "$files"' EXIT
cp "$folder/$apk" "$files/"
echo "$sum  $apk" >"$files/$apk.sha256"

if [[ $GITHUB_REF_NAME == main ]]; then
    title="Poker Tracker $version" pre=false mark=()
    about="Poker Tracker records cash poker nights and elimination tourneys, on Android 7 or newer."
else
    title="Poker Tracker PRE $version" pre=true mark=(--prerelease)
    about="**This is a pre-release: it may break and lose what you record in it.** It is a separate app,
Poker Tracker PRE, which installs beside Poker Tracker and has its own data. Record real
nights in Poker Tracker."
fi
notes="$about

**Install or update:** download \`$apk\` below, open it on the phone, and choose Install or
Update. Your data stays when you update. Don't uninstall the app first: that erases it.
[More help](https://github.com/$GITHUB_REPOSITORY/blob/$tag/README.md#for-players)

SHA-256 of \`$apk\`:

\`\`\`
$sum
\`\`\`"

drafts() {
    gh api --paginate "$api/releases?per_page=100" --jq '
        .[] | select(.draft and .tag_name == env.TAG) | .id'
}
old=$(drafts)
for id in $old; do
    echo "Removing the draft that a failed run left."
    gh api --method DELETE "$api/releases/$id" --silent
done

# Without `--target`: GitHub refuses this token a release whose commit has other
# workflows than `main`, unless its tag is there. So the tag is made below, and the
# draft doesn't say yet which commit it is.
gh release create "$tag" "$files/$apk" "$files/$apk.sha256" --repo "$GITHUB_REPOSITORY" \
    --draft "${mark[@]}" --title "$title" --notes-file - <<<"$notes"

# GitHub's list can be a little late.
for _ in {1..10}; do
    id=$(drafts)
    [[ -z $id ]] || break
    sleep 3
done
[[ $id =~ ^[0-9]+$ ]] || fail "there should be one draft of $tag, but there is: ${id:-none}"

# What GitHub has is what was built.
copy=$files/copy
assets=$(gh api "$api/releases/$id" --jq '.assets | sort_by(.name)[] | "\(.id) \(.name) \(.state)"')
[[ $(cut -d' ' -f2- <<<"$assets") == "$apk uploaded"$'\n'"$apk.sha256 uploaded" ]] ||
    fail "the draft should have $apk and $apk.sha256, but it has: $assets"
while read -r asset file _; do
    gh api -H "Accept: application/octet-stream" "$api/releases/assets/$asset" </dev/null >"$copy"
    cmp "$copy" "$files/$file" || fail "GitHub has another $file than the one that was built"
done <<<"$assets"

git -c credential.helper= -c credential.helper='!gh auth git-credential' \
    push "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY" "$GITHUB_SHA:refs/tags/$tag" ||
    fail "GitHub didn't let this run make the tag. If it won't when you run it again, make the tag
yourself and then run this job again: git push origin $GITHUB_SHA:refs/tags/$tag"

latest=true
[[ $pre == false ]] || latest=false
if ! gh api --method PATCH "$api/releases/$id" -F draft=false -F prerelease=$pre -f make_latest=$latest --silent; then
    # Its answer can get lost after it has published.
    draft=$(gh api "$api/releases/$id" --jq .draft) || draft=
    case $draft in
        false) echo "GitHub gave no good answer, but $tag is published." ;;
        true) fail "GitHub refused or didn't answer. The draft is ready, with both files and its tag. Run this
job again. If GitHub refuses again, publish the draft yourself, with exactly these marks, which
the app needs: gh release edit $tag --repo $GITHUB_REPOSITORY --draft=false --prerelease=$pre --latest=$latest" ;;
        *)
            fail "GitHub refused or didn't answer, and doesn't say whether $tag is published. Look at the
releases page: if it is still a draft, run this job again."
            ;;
    esac
fi

# As the app sees it.
place=releases/latest
[[ $pre == false ]] || place=releases/tags/$tag
url=https://github.com/$GITHUB_REPOSITORY/releases/download/$tag/$apk
for _ in {1..10}; do
    seen=$(gh api "$api/$place" --jq '
        "\(.tag_name) \(.prerelease) \(.assets[] | select(.name | endswith(".apk")) | .browser_download_url)"') || seen=
    [[ $seen != "$tag $pre $url" ]] || break
    sleep 3
done
[[ $seen == "$tag $pre $url" ]] || {
    echo "$tag IS PUBLISHED, but the app may not find it. GitHub shows: ${seen:-nothing}" >&2
    exit 1
}
echo "Published: $url"
echo "SHA-256 $sum"
