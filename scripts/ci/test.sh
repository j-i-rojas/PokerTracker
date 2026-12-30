#!/usr/bin/env bash
# Tests the rules that pull requests must follow, and Deploy. Run by scripts/check.sh.
set -euo pipefail
cd "$(dirname "$0")"

failed=
expect() {
    local wanted=$1 got=0 output
    shift
    output=$("./$@" 2>&1) || got=$?
    if [[ $got != "$wanted" || -z $output ]]; then
        echo "FAILED: $* should exit $wanted and say why, but it exits $got: $output" >&2
        failed=yes
    fi
}
ok() { expect 0 "$@"; }
bad() { expect 1 "$@"; }

ok  branch-path.sh cash-out    dev         me/app me/app
ok  branch-path.sh cash-out    dev         you/app me/app   # outsiders may propose to dev
ok  branch-path.sh dev         pre-release me/app me/app
ok  branch-path.sh pre-release main        me/app me/app
bad branch-path.sh main        dev         me/app me/app
bad branch-path.sh pre-release dev         me/app me/app
bad branch-path.sh cash-out    pre-release me/app me/app
bad branch-path.sh dev         main        me/app me/app
bad branch-path.sh dev         pre-release you/app me/app   # a fork's branch
bad branch-path.sh pre-release main        you/app me/app
bad branch-path.sh ""          pre-release ""     me/app    # a deleted fork
bad branch-path.sh cash-out    other       me/app me/app

ok  version-raised.sh 0.2.0 ""
ok  version-raised.sh 0.10.0 0.9.9
ok  version-raised.sh 1.0.0 0.99.99
bad version-raised.sh 0.2.0 0.2.0
bad version-raised.sh 0.1.9 0.2.0
bad version-raised.sh 0.3.0-pre.1 0.2.0
bad version-raised.sh "" 0.2.0
bad version-raised.sh 0.3.0 nonsense
bad version-raised.sh 0.1000.0 0.2.0     # Android's number would mix with the next part

# The checks that look at every open pull request with the same commit, with a `gh`
# that answers from here: LIVE is this pull request as GitHub has it now, PULLS all the
# open ones, TAGS the stable releases. GH_FAILS is the one that gets no answer.
fake=$(mktemp -d)
trap 'rm -rf "$fake"' EXIT
cat >"$fake/gh" <<'GH'
#!/usr/bin/env bash
case "$*" in
    "api repos/me/app/pulls/7 "*) asked=live answer=$LIVE ;;
    "api "*"repos/me/app/pulls?"*) asked=list answer=$PULLS ;;
    "release list "*) asked=release ;;
    *) echo "gh: unexpected: $*" >&2; exit 1 ;;
esac
[[ ${GH_FAILS:-} != "$asked" ]] || { echo "gh: no answer" >&2; exit 1; }
if [[ $asked == release ]]; then
    printf '%s' "${TAGS:-}"
else
    while [[ $1 != --jq ]]; do shift; done
    jq -r "$2" <<<"$answer"
fi
GH
chmod +x "$fake/gh"
# pull <number> <commit> <head> <base> <head repository, or nothing if deleted>
pull() {
    jq -nc '$ARGS.positional as [$number, $sha, $head, $base, $repo]
        | {number: $number | tonumber, base: {ref: $base}, head: {sha: $sha, ref: $head,
            repo: (if $repo == "" then null else {full_name: $repo} end)}}' --args "$@"
}
# on <exit code> <words it must say> <head> <base> <head repository> <script>, for a run
# of number 7. GitHub has the same now, unless `live` says otherwise.
on() {
    local wanted=$1 words=$2 got=0 output now
    now=${live-$(pull 7 abc "$3" "$4" "$5")}
    output=$(PATH="$fake:$PATH" LIVE=$now PULLS="[$pulls]" REPO=me/app NUMBER=7 SHA=abc \
        HEAD=$3 BASE=$4 HEAD_REPO=$5 "./$6" 2>&1) || got=$?
    if [[ $got != "$wanted" || $output != *"$words"* ]]; then
        echo "FAILED: $6 for $3 into $4 of \"$5\" should exit $wanted and say \"$words\"," \
            "but it exits $got: $output" >&2
        failed=yes
    fi
}
another="close #8, and run this check again"

pulls=$(pull 7 abc cash-out dev me/app)
on 0 "may go into dev" cash-out dev me/app check-branch-path.sh
# A shared commit, whichever of the two is checked.
pulls+=,$(pull 8 abc cash-out pre-release me/app)
on 1 "$another" cash-out dev me/app check-branch-path.sh
pulls=$(pull 8 abc cash-out dev me/app)
on 1 "pre-release takes changes only from dev" cash-out pre-release me/app check-branch-path.sh
# Other commits, and branches without rules, don't matter.
pulls=$(pull 8 def cash-out pre-release me/app),$(pull 9 abc cash-out other me/app)
on 0 "may go into dev" cash-out dev me/app check-branch-path.sh
# This one was just moved to another branch, and GitHub's list is late.
pulls=$(pull 7 abc cash-out pre-release me/app)
on 0 "may go into dev" cash-out dev me/app check-branch-path.sh
# Deleted forks.
pulls=$(pull 8 abc dev pre-release "")
on 1 "$another" cash-out dev me/app check-branch-path.sh
pulls=
on 1 "a deleted fork" dev pre-release "" check-branch-path.sh
on 0 "may go into dev" cash-out dev "" check-branch-path.sh
# Without an answer there is no pass.
for script in check-branch-path.sh check-version.sh; do
    GH_FAILS=live on 1 "can't read pull request #7" cash-out dev me/app "$script"
    GH_FAILS=list on 1 "no answer" cash-out dev me/app "$script"
    for live in "" "<html>Sign in</html>" "{}" null; do
        on 1 "#7" cash-out dev me/app "$script"
    done
    # An old run says `dev`, but the pull request isn't like that any more.
    for live in "$(pull 7 abc cash-out main me/app)" "$(pull 7 def cash-out dev me/app)" \
        "$(pull 7 abc cash-out dev you/app)" "$(pull 7 abc cash-out dev "")"; do
        on 1 "#7 changed since this run started. Use its newest run" cash-out dev me/app "$script"
    done
    unset live
done
GH_FAILS=release on 1 "no answer" pre-release main me/app check-version.sh

on 0 "Only changes to main" cash-out dev me/app check-version.sh
on 0 "first stable release" pre-release main me/app check-version.sh
TAGS=$'v0.0.9\nv0.0.10\n' on 0 "is higher than 0.0.10" pre-release main me/app check-version.sh
TAGS=v999.0.0 on 1 "raise the version" pre-release main me/app check-version.sh
pulls=$(pull 8 abc cash-out main me/app)
TAGS=v999.0.0 on 1 "$another" cash-out dev me/app check-version.sh

# The audit of the dependencies, with a `cargo` that lists the targets it is run for and
# fails for those in BAD.
cat >"$fake/cargo" <<'CARGO'
#!/usr/bin/env bash
[[ "$*" == "deny --locked --target $4 check advisories licenses bans sources" ]] || exit 9
echo "$4" >>"$ASKED"
[[ " ${BAD:-} " != *" $4 "* ]]
CARGO
chmod +x "$fake/cargo"
mkdir -p "$fake/repo/scripts/ci"
cp dependencies.sh "$fake/repo/scripts/ci/"
# audit <exit code> <targets it must run for> <what deny.toml says>
audit() {
    local wanted=$1 targets=$2 got=0 output asked
    printf '%s\n' "$3" >"$fake/repo/deny.toml"
    : >"$fake/asked"
    output=$(PATH="$fake:$PATH" ASKED=$fake/asked "$fake/repo/scripts/ci/dependencies.sh" 2>&1) || got=$?
    asked=$(xargs <"$fake/asked")
    if [[ $got != "$wanted" || $asked != "$targets" ]]; then
        echo "FAILED: dependencies.sh with $3 should exit $wanted after \"$targets\"," \
            "but it exits $got after \"$asked\": $output" >&2
        failed=yes
    fi
}
three='graph.targets = ["one", "two", "three"]'
audit 0 "one two three" "$three"
BAD=one audit 1 "one two three" "$three"
BAD="two three" audit 1 "one two three" "$three"
for list in '' 'graph.targets = []' 'graph.targets = "one"' 'graph.targets = [""]' \
    'graph.targets = [{ triple = "one" }]' 'graph.targets = ["one"'; do
    audit 1 "" "$list"
done

# The app takes what Deploy publishes: a change to the names on one side alone fails here.
for branch in main pre-release; do
    names=$(./release-tag.sh "$branch" 14)
    read -r tag apk <<<"$names"
    channel=stable
    [[ $branch == main ]] || channel=pre
    cargo run -q -p poker-update --example accepts -- "$channel" "$tag" "$apk" ||
        { echo "FAILED: the app doesn't take $tag with $apk, which Deploy publishes from $branch" >&2; failed=yes; }
done

# The versions that GitHub's machines install are the ones people install by hand.
for tool in trunk tauri-cli; do
    version=$(grep -oE "$tool@[0-9.]+" ../../README-DEV.md | cut -d@ -f2)
    [[ $version ]] && grep -qE "/(tauri-cli-)?v${version//./\\.}/" setup-android.sh ||
        { echo "FAILED: setup-android.sh doesn't install the $tool of README-DEV.md" >&2; failed=yes; }
done
bindgen=$(grep -A1 '^name = "wasm-bindgen"$' ../../Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
grep -qF "bindgen=wasm-bindgen-$bindgen-" setup-android.sh ||
    { echo "FAILED: setup-android.sh doesn't install the wasm-bindgen of Cargo.lock" >&2; failed=yes; }

[[ ! $failed ]] || exit 1
echo "The pull request rules work."
./test-deploy.sh
