#!/usr/bin/env bash
# Tests what Deploy does, without GitHub and without the real key. Run by test.sh.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=me GIT_AUTHOR_EMAIL=me@localhost
export GIT_COMMITTER_NAME=me GIT_COMMITTER_EMAIL=me@localhost
failed=
fail() {
    echo "FAILED: $*" >&2
    failed=yes
}
# expect <exit code> <words it must say> <command...>
expect() {
    local wanted=$1 words=$2 got=0
    shift 2
    output=$("$@" 2>&1) || got=$?
    [[ $got == "$wanted" && $output == *"$words"* ]] ||
        fail "$name: should exit $wanted and say \"$words\", but it exits $got: $output"
}

# Only what came through the branches ----------------------------------------

git init -q -b dev "$scratch/path"
cd "$scratch/path"
commit() { git commit -q --allow-empty -m "$1"; }
# Says where, or the same merge into two branches in one second is the same commit.
merge() { git merge -q --no-ff -m "merge $1 into $(git branch --show-current)" "$1"; }
# `came` checks the branch we are on, as it would be on GitHub.
came() {
    for branch in dev pre-release main; do
        git update-ref "refs/remotes/origin/$branch" "$branch"
    done
    expect "$1" "$2" "$here/came-through.sh" "$(git branch --show-current)" "$(git rev-parse HEAD)"
}
# The three branches start at the same commit.
restart() {
    git checkout -q -B dev "$(git rev-list --max-parents=0 HEAD)"
    git branch -q -f pre-release
    git branch -q -f main
}
commit start

name="nothing merged yet"
git branch pre-release; git branch main
git checkout -q pre-release
came 1 "not a merge"

name="the whole path, twice"
for n in 1 2; do
    git checkout -q dev; commit "work $n"
    git checkout -q pre-release; merge dev; came 0 "came through dev"
    git checkout -q main; merge pre-release; came 0 "came through pre-release"
done
name="dev moved on after the merge"
git checkout -q dev; commit later
git checkout -q pre-release; came 0 "came through dev"

name="another branch"
restart
git checkout -q -b other; commit stray
git checkout -q pre-release; merge other; came 1 "isn't in dev"
name="another branch, in main"
restart
git checkout -q -B other; commit stray
git checkout -q main; merge other; came 1 "isn't in pre-release"
name="dev straight into main"
restart
git checkout -q dev; commit work
git checkout -q main; merge dev; came 1 "isn't in pre-release"

name="a plain commit"
restart
git checkout -q pre-release; commit plain; came 1 "not a merge"
name="a squashed one"
restart
git checkout -q dev; commit one; echo two >file; git add file; commit two
git checkout -q pre-release; git merge -q --squash dev >/dev/null; commit squashed; came 1 "not a merge"
name="moved forward without a merge"
restart
git checkout -q dev; commit work
git checkout -q pre-release; git merge -q --ff-only dev; came 1 "not a merge"
name="three at once"
restart
git checkout -q dev; commit one
git checkout -q -B other pre-release; commit two
git checkout -q pre-release; git merge -q --no-ff -m three dev other >/dev/null; came 1 "not a merge"

# What was refused once stays in the branch, so later merges would publish it.
name="after another branch"
restart
git checkout -q -B other; commit stray
git checkout -q pre-release; merge other
git checkout -q dev; commit work
git checkout -q pre-release; merge dev; came 1 "isn't in dev"
name="after another branch, in main"
git checkout -q main; merge pre-release; came 1 "isn't in dev"
name="after a plain commit"
restart
git checkout -q pre-release; commit plain
git checkout -q dev; commit work
git checkout -q pre-release; merge dev; came 1 "not a merge"
name="the plain commit went through dev too"
git checkout -q dev; merge "$(git rev-parse pre-release^)"
git checkout -q pre-release; merge dev; came 0 "came through dev"

name="a merge that holds something else"
restart
git checkout -q dev; commit work
git checkout -q pre-release; git merge -q --no-ff --no-commit dev >/dev/null 2>&1
echo stray >stray; git add stray; commit "merge dev"; came 1 "holds something else"
git checkout -q dev; commit more
git checkout -q pre-release; merge dev; came 1 "holds something else"
git checkout -q main; merge pre-release; came 1 "holds something else"
name="a merge in main that holds something else"
restart
git checkout -q dev; commit work
git checkout -q pre-release; merge dev
git checkout -q main; git merge -q --no-ff --no-commit pre-release >/dev/null 2>&1
echo stray >stray; git add stray; commit "merge pre-release"; came 1 "holds something else"
name="files changed on both sides"
restart
echo dev >one; git add one; commit one
git checkout -q pre-release; merge dev; came 0 "came through dev"
name="a conflict"
restart
git checkout -q -B other; echo a >both; git add both; commit a
git checkout -q dev; echo b >both; git add both; commit b
git checkout -q pre-release; merge other
git merge dev >/dev/null 2>&1 || true
echo c >both; git add both; commit "merge dev"; came 1 "conflict"

# The newest commit of dev, and of pre-release, is a merge as well: of a pull request.
# work <name>: such a pull request into dev
work() {
    git checkout -q -B "$1" dev; echo "$1" >"$1"; git add "$1"; commit "$1"
    git checkout -q dev; merge "$1"
}
name="the whole path, with pull requests into dev"
restart
for n in 1 2; do
    work "change$n"
    git checkout -q pre-release; merge dev; came 0 "came through dev"
    git checkout -q main; merge pre-release; came 0 "came through pre-release"
done
name="two merges into pre-release for one into main"
work change3; git checkout -q pre-release; merge dev; came 0 "came through dev"
work change4; git checkout -q pre-release; merge dev; came 0 "came through dev"
git checkout -q main; merge pre-release; came 0 "came through pre-release"
name="dev's newest, pushed to pre-release"
work change5
git checkout -q pre-release; git merge -q --ff-only dev 2>/dev/null || git reset -q --hard dev
came 1 "is in dev itself"
name="pre-release's newest, pushed to main"
restart
work change1; git checkout -q pre-release; merge dev
git checkout -q main; git merge -q --ff-only pre-release; came 1 "is in pre-release itself"
name="dev straight into main, after pre-release has it"
restart
work change1; git checkout -q pre-release; merge dev
git checkout -q main; merge dev; came 1 "Nothing is published from main"
[[ $output == *"is in dev itself"* ]] || fail "$name: it doesn't say what is wrong: $output"
name="something stray in pre-release"
restart
git checkout -q -B other; echo stray >stray; git add stray; commit stray
git checkout -q pre-release; merge other; came 1 "isn't in dev"
work change1; git checkout -q pre-release; merge dev; came 1 "isn't in dev"
name="that, pushed to main"
git checkout -q main; git merge -q --ff-only pre-release; came 1 "is in pre-release itself"
name="that, merged into main"
git reset -q --hard "$(git rev-list --max-parents=0 HEAD)"
merge pre-release; came 1 "isn't in dev"
name="that, deeper"
work change2; git checkout -q pre-release; merge dev
git checkout -q main; merge pre-release; came 1 "isn't in dev"
name="the stray one straight into main"
git reset -q --hard "$(git rev-list --max-parents=0 HEAD)"
merge other; came 1 "not a merge"

name="another branch's rule"
expect 1 "no rule" "$here/came-through.sh" dev HEAD
name="without the history of dev"
git update-ref -d refs/remotes/origin/dev
expect 1 "origin/dev" "$here/came-through.sh" pre-release HEAD
name="only the newest commit"
git clone -q --depth 1 --no-single-branch "file://$scratch/path" "$scratch/shallow"
cd "$scratch/shallow"
expect 1 "whole history" "$here/came-through.sh" pre-release HEAD
cd "$here"

# Signing --------------------------------------------------------------------

# key <exit code> <words> <base64> <password>, into a folder of its own
keys=0
key() {
    keys=$((keys + 1))
    folder=$scratch/key$keys
    expect "$1" "$2" env KEYSTORE_BASE64="$3" KEYSTORE_PASSWORD="$4" "$here/write-key.py" "$folder"
}
{ printf '\xfe\xed\xfe\xed'; head -c 3000 /dev/urandom; } >"$scratch/made-up.jks"
made_up=$(base64 "$scratch/made-up.jks") # in lines, as base64 prints it

name="a password with everything"
password=' p#a:s=s\w!"$x`id` %s'"'"' \'
key 0 "ready" "$made_up" "$password"
[[ $output != *"$password"* ]] || fail "$name is in the output: $output"
cmp "$folder/release.jks" "$scratch/made-up.jks" || fail "the key changed"
[[ $(<"$folder/password") == "$password" ]] || fail "the password changed"
modes=$(cd "$folder" && stat -c '%a %n' . -- *)
[[ $modes == $'700 .\n600 password\n600 release.jks' ]] || fail "others can read the key: $modes"
name="a key that is there already"
expect 1 "already" env KEYSTORE_BASE64="$made_up" KEYSTORE_PASSWORD=other "$here/write-key.py" "$folder"
[[ $(<"$folder/password") == "$password" ]] || fail "$name was replaced"

name="a secret is missing"
key 1 "KEYSTORE_BASE64" "" pass
key 1 "KEYSTORE_PASSWORD" "$made_up" ""
name="not a key"
key 1 "KEYSTORE_BASE64" "not base64!" pass
key 1 "KEYSTORE_BASE64" "$(base64 <<<hello)" pass
name="a password of two lines"
key 1 "KEYSTORE_PASSWORD" "$made_up" $'secret-one\nsecret-two'
[[ $output != *secret-* ]] || fail "$name is in the output: $output"
[[ ! -e $folder ]] || fail "$name: something was written"

# The SDK's two tools, which only say what they were asked.
tools=$scratch/sdk/build-tools/36.0.0
mkdir -p "$tools" "$scratch/keys"
cat >"$tools/zipalign" <<'TOOL'
#!/usr/bin/env bash
echo "zipalign ${*:1:$#-2}" >>"$ASKED"
cp "${@: -2:1}" "${@: -1}"
TOOL
cat >"$tools/apksigner" <<'TOOL'
#!/usr/bin/env bash
echo "apksigner $*" >>"$ASKED"
echo signed >>"${@: -1}"
[[ ! ${REFUSES:-} ]]
TOOL
chmod +x "$tools"/*
# sign <exit code> <words> <sum> <file...>, the files that the build handed on
sign() {
    local code=$1 words=$2 sum=$3 file
    shift 3
    rm -rf "$scratch/unsigned" "$scratch/signed" "$scratch/asked" "$scratch/outputs"
    mkdir "$scratch/unsigned"
    for file; do echo app >"$scratch/unsigned/$file"; done
    expect "$code" "$words" env ANDROID_HOME="$scratch/sdk" ASKED="$scratch/asked" \
        GITHUB_OUTPUT="$scratch/outputs" \
        "$here/sign-apk.sh" "$scratch/unsigned" "$sum" "$scratch/keys" "$scratch/signed"
}
sum=$(sha256sum <<<app | cut -d' ' -f1)
name="signing"
sign 0 "signed" "$sum" poker-tracker-pre.apk
[[ $(<"$scratch/signed/poker-tracker-pre.apk") == $'app\nsigned' ]] || fail "$name: not what was handed on"
[[ $(<"$scratch/outputs") == "sum=$(sha256sum <"$scratch/signed/poker-tracker-pre.apk" | cut -d' ' -f1)" ]] ||
    fail "$name: the outputs are $(<"$scratch/outputs")"
[[ $(cut -d' ' -f1 "$scratch/asked" | xargs) == "zipalign apksigner" ]] || fail "$name: ran $(<"$scratch/asked")"
name="another file than was built"
sign 1 "SHA-256" "${sum/[0-9]/x}" poker-tracker.apk
sign 1 "SHA-256" "" poker-tracker.apk
[[ ! -e $scratch/asked ]] || fail "$name: ran $(<"$scratch/asked")"
name="not one APK"
sign 1 "one APK" "$sum"
sign 1 "one APK" "$sum" poker-tracker.apk more
sign 1 "one APK" "$sum" other.apk
name="the key doesn't open"
REFUSES=yes sign 1 "" "$sum" poker-tracker.apk
[[ ! -e $scratch/signed/poker-tracker.apk ]] || fail "$name: it left an APK"

# The release ---------------------------------------------------------------

# A copy of the scripts with a version of its own, in a repository whose GitHub is a
# folder. As on GitHub, only the newest commit is there.
server=$scratch/server/me/app
mkdir -p "$scratch/bin" "$scratch/work/scripts/ci" "$scratch/work/src-tauri"
cp ./*.sh "$scratch/work/scripts/ci/"
echo '{"version": "0.2.0"}' >"$scratch/work/src-tauri/tauri.conf.json"
cd "$scratch/work"
git init -q -b main .
git add .
commit older
older=$(git rev-parse HEAD)
commit newest
git clone -q --bare . "$server"
cd "$scratch"
rm -rf work
git clone -q --depth 1 "file://$server" work
sha=$(git -C work rev-parse HEAD)

# A `gh` that keeps the releases in a file, and answers as GitHub does: only published
# ones have an address with their tag. FAILS names what goes wrong.
cat >"$scratch/bin/gh" <<'GH'
#!/usr/bin/env python3
import hashlib, json, os, pathlib, shutil, subprocess, sys

state = pathlib.Path(os.environ["STATE"])
releases = json.loads((state / "releases.json").read_text())
fails = os.environ.get("FAILS", "")
args = sys.argv[1:]
WEB = "https://github.com/me/app/releases/download"

def log(text):
    with open(state / "log", "a") as file:
        print(text, file=file)

def stop(why, code=1):
    print("gh:", why, file=sys.stderr)
    sys.exit(code)

def save():
    (state / "releases.json").write_text(json.dumps(releases))

def tags():
    out = subprocess.run(
        ["git", "--git-dir", os.environ["SERVER"], "for-each-ref", "refs/tags",
         "--format=%(refname) %(objectname)"], check=True, capture_output=True, text=True).stdout
    return dict(line.split() for line in out.splitlines())

def take(name, more=False):
    found = []
    while name in args:
        at = args.index(name)
        found.append(args[at + 1])
        del args[at:at + 2]
    return found if more else (found or [None])[0]

def flag(name):
    there = name in args
    if there:
        args.remove(name)
    return there

def answer(value, jq):
    if value is None:
        stop("Not Found (HTTP 404)")
    text = json.dumps(value)
    if jq:
        text = subprocess.run(["jq", "-r", jq], input=text, check=True, capture_output=True, text=True).stdout
    sys.stdout.write(text)

def shown(release):
    tag = release["tag_name"] if not release["draft"] else "untagged-1"
    return {**release, "assets": [
        {**asset, "browser_download_url": f"{WEB}/{tag}/{asset['name']}"} for asset in release["assets"]]}

if args[:2] == ["release", "create"]:
    del args[:2]
    if fails == "create":
        stop("no answer")
    assert take("--repo") == "me/app", "another repository"
    assert flag("--draft"), "users would see it before its files"
    title, notes, pre = take("--title"), take("--notes-file"), flag("--prerelease")
    tag, *files = args
    assert files and not any(file.startswith("-") for file in args), args
    notes = sys.stdin.read() if notes == "-" else pathlib.Path(notes).read_text()
    release = {"id": 100 + len(list(state.glob("asset-*"))), "tag_name": tag, "draft": True,
               "prerelease": pre, "name": title, "body": notes, "assets": [], "latest": False}
    for file in files:
        if fails == "upload" and release["assets"]:
            break
        number = 1000 + len(list(state.glob("asset-*")))
        shutil.copy(file, state / f"asset-{number}")
        if fails == "damage":
            with open(state / f"asset-{number}", "ab") as copy:
                copy.write(b"x")
        release["assets"].append({"id": number, "name": os.path.basename(file), "state": "uploaded"})
    releases.insert(0, release)
    save()
    log(f"create {tag}")
    if fails == "upload":
        stop("upload failed")
elif args[0] == "api":
    del args[0]
    method, jq = take("--method") or "GET", take("--jq")
    accept, fields = take("-H"), dict(field.split("=", 1) for field in take("-F", True) + take("-f", True))
    flag("--paginate"), flag("--silent")
    [path] = args
    base = "repos/me/app/"
    assert path.startswith(base), path
    path = path[len(base):].split("?")[0]
    if path == "releases" and method == "GET":
        if fails == "list":
            stop("no answer")
        answer([shown(release) for release in releases], jq)
    elif path.startswith("git/matching-refs/tags/"):
        if fails == "tags":
            stop("no answer")
        start = "refs/" + path[len("git/matching-refs/"):]
        answer([{"ref": ref, "object": {"sha": sha}} for ref, sha in tags().items()
                if ref.startswith(start)], jq)
    elif path.startswith("releases/assets/"):
        assert accept == "Accept: application/octet-stream", accept
        sys.stdout.buffer.write((state / f"asset-{path.split('/')[-1]}").read_bytes())
    elif path == "releases/latest":
        answer(next((shown(r) for r in releases if r["latest"]), None), jq)
    elif path.startswith("releases/tags/"):
        tag = path.split("/")[-1]
        answer(next((shown(r) for r in releases if r["tag_name"] == tag and not r["draft"]), None), jq)
    else:
        release = next(r for r in releases if path == f"releases/{r['id']}")
        if method == "GET":
            if fails == "blind" and "publish " in (state / "log").read_text():
                stop("no answer")
            answer(shown(release), jq)
        elif method == "DELETE":
            assert release["draft"], "deletes a published release"
            releases.remove(release)
            save()
            log(f"delete {release['tag_name']}")
        else:
            assert method == "PATCH" and fields["draft"] == "false", (method, fields)
            # GitHub would make it, but on a commit with changed workflows it refuses.
            assert tags().get("refs/tags/" + release["tag_name"]) == os.environ["GITHUB_SHA"], "no tag"
            assert len(release["assets"]) == 2, "published without its files"
            log(f"publish {release['tag_name']}")
            if fails in ("publish", "blind"):
                stop("no answer")
            release["draft"] = False
            release["prerelease"] = fields["prerelease"] == "true"
            if fields["make_latest"] == "true":
                assert not release["prerelease"]
                for other in releases:
                    other["latest"] = other is release
            save()
            # It did it, but the answer got lost.
            if fails == "lost":
                stop("no answer")
else:
    stop(f"unexpected: {args}")
GH
printf '#!/bin/sh\n' >"$scratch/bin/sleep"
chmod +x "$scratch/bin"/*

# fresh <releases there are>: a GitHub without tags, and the files of a build.
fresh() {
    rm -rf "$scratch/state" "$scratch/files"
    mkdir "$scratch/state" "$scratch/files"
    echo "${1:-[]}" >"$scratch/state/releases.json"
    : >"$scratch/state/log"
    git --git-dir "$server" for-each-ref --format='delete %(refname)' refs/tags |
        git --git-dir "$server" update-ref --stdin
}
# built <apk>: what the job before leaves.
built() {
    echo "app $1" >"$scratch/files/$1"
    sum=$(sha256sum <"$scratch/files/$1" | cut -d' ' -f1)
}
# run <script> <branch> <exit code> <words> [arguments], as run number 14
run() {
    local script=$1 branch=$2 code=$3 words=$4
    shift 4
    expect "$code" "$words" env PATH="$scratch/bin:$PATH" STATE="$scratch/state" SERVER="$server" \
        GITHUB_SERVER_URL="file://$scratch/server" GITHUB_REPOSITORY=me/app GITHUB_SHA="$sha" \
        GITHUB_REF_NAME="$branch" GITHUB_RUN_NUMBER=14 GH_TOKEN=made-up \
        "$scratch/work/scripts/ci/$script" "$@"
}
publish() { run publish.sh "$1" "$2" "$3" "$scratch/files" "$sum"; }
# is <jq condition>: about the releases there are now
is() { jq -e "$1" "$scratch/state/releases.json" >/dev/null || fail "$name: not $1: $(<"$scratch/state/releases.json")"; }
did() { [[ $(xargs <"$scratch/state/log") == "$1" ]] || fail "$name: did $(<"$scratch/state/log")"; }
tag() { git --git-dir "$server" update-ref "refs/tags/$1" "$2"; }
# The rest of what `published` needs isn't looked at.
published() {
    jq -nc --arg tag "$1" --argjson pre "$2" --argjson draft "${3:-false}" '{id: 7, tag_name: $tag,
        draft: $draft, prerelease: $pre, assets: [], latest: false}'
}

name="stable"
fresh; built poker-tracker.apk
publish main 0 "/releases/download/v0.2.0/poker-tracker.apk"
did "create v0.2.0 publish v0.2.0"
is 'length == 1 and (.[0] | .tag_name == "v0.2.0" and .latest and (.draft or .prerelease | not))'
is '.[0].assets | map(.name) == ["poker-tracker.apk", "poker-tracker.apk.sha256"]'
is '.[0].name == "Poker Tracker 0.2.0" and (.[0].body | contains("break") | not)'
is ".[0].body | contains(\"$sum\") and contains(\"Your data stays\")"
is '.[0].body | contains("(https://github.com/me/app/blob/v0.2.0/README.md#install)")'
[[ $(git --git-dir "$server" rev-parse refs/tags/v0.2.0) == "$sha" ]] || fail "$name: the tag is on another commit"
name="stable, run again"
publish main 1 "is published already"

name="PRE"
fresh "[$(published v0.1.0 false | jq -c '.latest = true')]"; built poker-tracker-pre.apk
publish pre-release 0 "/releases/download/v0.2.0-pre.14/poker-tracker-pre.apk"
is 'length == 2 and (.[0] | .tag_name == "v0.2.0-pre.14" and .prerelease and (.draft or .latest | not))'
is '.[1].latest'
is '.[0].body | contains("(https://github.com/me/app/blob/v0.2.0-pre.14/README.md#install)")'
is '.[0].name == "Poker Tracker PRE 0.2.0-pre.14" and (.[0].body | contains("may break") and contains("separate app"))'

name="PRE doesn't stop its stable"
fresh "[$(published v0.2.0-pre.3 true)]"; built poker-tracker.apk
tag v0.2.0-pre.3 "$older"
publish main 0 "v0.2.0"

# Published before, or something else has its tag.
for script in check-tag.sh publish.sh; do
    name="$script, published already"
    fresh "[$(published v0.2.0 false)]"; built poker-tracker.apk
    run "$script" main 1 "raise the version" "$scratch/files" "$sum"
    name="$script, a newer one is published"
    fresh "[$(published v0.3.0 false), $(published v0.1.0 false)]"; built poker-tracker.apk
    run "$script" main 1 "not higher than 0.3.0" "$scratch/files" "$sum"
    name="$script, a tag of another commit"
    fresh; built poker-tracker.apk
    tag v0.2.0 "$older"
    run "$script" main 1 "another commit" "$scratch/files" "$sum"
    [[ $output == *"raise the version"*"git push origin :refs/tags/v0.2.0"* ]] ||
        fail "$name: it doesn't say what to do: $output"
    for FAILS in list tags; do
        export FAILS
        name="$script, no answer about $FAILS"
        fresh; built poker-tracker.apk
        run "$script" main 1 "no answer" "$scratch/files" "$sum"
        did ""
    done
    unset FAILS
    name="$script, another branch"
    run "$script" dev 1 "nothing is published from dev" "$scratch/files" "$sum"
done
# The PRE app offers only the highest version, so a PRE below it would reach nobody.
for script in check-tag.sh publish.sh; do
    for last in v0.3.0-pre.9 v0.10.0-pre.1 v0.2.1-pre.2; do
        name="$script, PRE below $last"
        fresh "[$(published v0.1.0-pre.2 true), $(published "$last" true)]"; built poker-tracker-pre.apk
        run "$script" pre-release 1 "raise the version" "$scratch/files" "$sum"
        did ""
    done
done
name="a PRE of the same version as the last, or a higher one"
for last in v0.2.0-pre.3 v0.1.9-pre.40; do
    fresh "[$(published "$last" true)]"
    run check-tag.sh pre-release 0 "v0.2.0-pre.14 is free"
done
name="only published PREs hold one back"
fresh "[$(published v0.3.0-pre.9 true true), $(published v0.3.0 false)]"
run check-tag.sh pre-release 0 "v0.2.0-pre.14 is free"
name="a PRE doesn't hold a stable back"
fresh "[$(published v0.3.0-pre.9 true)]"
run check-tag.sh main 0 "v0.2.0 is free"

name="nothing in the way"
fresh "[$(published v0.1.0 false)]"
run check-tag.sh main 0 "v0.2.0 is free"
run check-tag.sh pre-release 0 "v0.2.0-pre.14 is free"

# Whatever fails, nobody sees a release, and running it again publishes it.
for FAILS in create upload damage publish; do
    export FAILS
    name="fails at $FAILS"
    fresh; built poker-tracker.apk
    publish main 1 ""
    is 'all(.[]; .draft)'
    unset FAILS
    name="$name, then again"
    publish main 0 "v0.2.0"
    is 'length == 1 and (.[0].draft | not)'
done
for branch in main pre-release; do
    name="GitHub refuses to publish, $branch"
    fresh; built "$([[ $branch == main ]] && echo poker-tracker.apk || echo poker-tracker-pre.apk)"
    FAILS=publish publish "$branch" 1 "The draft is ready"
    if [[ $branch == main ]]; then
        how="gh release edit v0.2.0 --repo me/app --draft=false --prerelease=false --latest=true"
    else
        how="gh release edit v0.2.0-pre.14 --repo me/app --draft=false --prerelease=true --latest=false"
    fi
    [[ $output == *"$how"* ]] || fail "$name: it doesn't say how: $output"
done
for branch in main pre-release; do
    name="published, but the answer got lost, $branch"
    fresh; built "$([[ $branch == main ]] && echo poker-tracker.apk || echo poker-tracker-pre.apk)"
    FAILS=lost publish "$branch" 0 "Published: "
    [[ $output != *"draft is ready"* ]] || fail "$name: it says that there is a draft: $output"
    is 'length == 1 and (.[0].draft | not)'
done
name="no word on whether it is published"
fresh; built poker-tracker.apk
FAILS=blind publish main 1 "whether v0.2.0 is published"
[[ $output != *"draft is ready"* ]] || fail "$name: it says that there is a draft: $output"
name="GitHub refuses the tag"
fresh; built poker-tracker.apk
printf '#!/bin/sh\necho "without workflows permission"; exit 1\n' >"$server/hooks/pre-receive"
chmod +x "$server/hooks/pre-receive"
publish main 1 "make the tag"
is 'all(.[]; .draft)'
rm "$server/hooks/pre-receive"
name="$name, and the owner makes it"
tag v0.2.0 "$sha"
publish main 0 "v0.2.0"
name="another draft"
fresh "[$(published v0.9.0 false true)]"; built poker-tracker.apk
publish main 0 "v0.2.0"
is 'length == 2'

name="the wrong app"
fresh; built poker-tracker-pre.apk
publish main 1 "poker-tracker.apk"
name="another sum"
fresh; built poker-tracker.apk
echo changed >>"$scratch/files/poker-tracker.apk"
publish main 1 "SHA-256"
name="a file too many"
fresh; built poker-tracker.apk
touch "$scratch/files/more"
publish main 1 "poker-tracker.apk"
did ""

# The TV's page -------------------------------------------------------------

# site <branch> <exit code> <words> [folder]
site() { run publish-tv.sh "$1" "$2" "$3" "$1" "${4:-$scratch/page}"; }
# page <text>: a page as Trunk leaves it, whose files have other names each time.
page() {
    rm -rf "$scratch/page"
    mkdir -p "$scratch/page/fonts"
    echo "page $1" >"$scratch/page/index.html"
    echo "code $1" >"$scratch/page/tv-page-$1_bg.wasm"
    echo font >"$scratch/page/fonts/Archivo.woff2"
}
in_site() { git --git-dir "$server" show "gh-pages:$1" 2>/dev/null; }
# has <folder> <text>: that page, and no file of another one
has() {
    local files
    files=$(git --git-dir "$server" ls-tree -r --name-only gh-pages "$1/" | xargs)
    [[ $files == "$1/fonts/Archivo.woff2 $1/index.html $1/tv-page-$2_bg.wasm" ]] ||
        fail "$name: $1 should have the files of $2, but it has: $files"
    [[ $(in_site "$1/index.html") == "page $2" ]] || fail "$name: $1 isn't $2"
}
commits() { git --git-dir "$server" rev-list --count gh-pages; }
no_site() { git --git-dir "$server" update-ref -d refs/heads/gh-pages; }

name="the first page is of PRE"
page one; site pre-release 0 "tv-pre"
has tv-pre one; has tv one
in_site .nojekyll >/dev/null || fail "$name: there is no .nojekyll"
name="the stable page alone"
page two; site main 0 "tv"
has tv two; has tv-pre one
name="the page of PRE alone"
page three; site pre-release 0 "tv-pre"
has tv two; has tv-pre three
name="the same page again"
before=$(commits)
site pre-release 0 "already"
[[ $(commits) == "$before" ]] || fail "$name: it makes another commit"
name="other branches stay"
[[ $(git --git-dir "$server" rev-parse main) == "$sha" ]] || fail "$name: main has moved"
name="the first page is the stable one"
no_site
page one; site main 0 "tv"
has tv one
[[ -z $(in_site tv-pre/index.html) ]] || fail "$name: PRE has a page too"

before=$(git --git-dir "$server" rev-parse gh-pages)
name="another branch"
page two; site dev 1 "dev"
name="no page"
page two; rm "$scratch/page/index.html"; site main 1 "index.html"
name="no code"
page two; rm "$scratch"/page/*.wasm; site main 1 ".wasm"
name="a link to elsewhere"
page two; ln -s /etc/hostname "$scratch/page/more"; site main 1 "link"
name="no folder"
site main 1 "index.html" "$scratch/nothing"
name="GitHub refuses the page"
page two
printf '#!/bin/sh\necho "refused"; exit 1\n' >"$server/hooks/pre-receive"
chmod +x "$server/hooks/pre-receive"
site main 1 "NOT PUBLISHED"
rm "$server/hooks/pre-receive"
[[ $(git --git-dir "$server" rev-parse gh-pages) == "$before" ]] || fail "after what was refused, the site has changed"
name="the other Deploy publishes at the same time"
# Once: the other page gets there first.
cat >"$server/hooks/pre-receive" <<HOOK
#!/bin/sh
rm "\$0"
unset GIT_QUARANTINE_PATH GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES
other=\$(git commit-tree -p gh-pages -m other "gh-pages^{tree}")
git update-ref refs/heads/gh-pages "\$other"
HOOK
chmod +x "$server/hooks/pre-receive"
site main 0 "tv"
has tv two
[[ $(git --git-dir "$server" log --format=%s gh-pages) == *other* ]] || fail "$name: the other one is lost"

[[ ! $failed ]] || exit 1
echo "Deploy's scripts work."
