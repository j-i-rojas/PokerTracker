# Poker Tracker: developer notes

How to build, test, change and publish the app. What it does and how to use it is in
[README.md](README.md).

Rust, Tauri 2 and Leptos, for Android only:

| Folder | What is in it |
|---|---|
| `crates/core` | The rules: games, counts, cash-outs, tourneys and results. No screens and no storage |
| `crates/store` | Saves the data on the phone, in SQLite |
| `crates/update` | Decides whether a release on GitHub is newer |
| `crates/tv` | The messages from the app to the TV's page |
| `ui` | The screens, in Leptos, which run as WebAssembly in Android's WebView |
| `tv` | The page that a TV shows, also in Leptos: see [The TV](#the-tv) |
| `src-tauri` | The Android app around them: files, links and the network |
| `e2e` | Tests that drive the app on an emulator |
| `scripts` | Checks, builds and publishing |
| `docs/screenshots` | The pictures in README.md |

## Setup (Linux)

Rust comes from [rustup](https://rustup.rs); `rust-toolchain.toml` picks the
version and targets.

```sh
cargo install --locked trunk@0.22.3 tauri-cli@2.13.1
```

You also need JDK 21 and the Android SDK, with Google's
[command-line tools](https://developer.android.com/studio#command-line-tools-only)
in `$ANDROID_HOME/cmdline-tools/latest`:

```sh
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
    "platform-tools" "emulator" "ndk;29.0.14206865" \
    "system-images;android-36;google_apis_playstore;x86_64"
```

This downloads about 3 GB and accepts the SDK license without asking. Newer
command-line tools call `sdkmanager` deprecated, but it works. Gradle downloads
the SDK platform and build tools it needs on the first build.

### Environment

The build needs these variables:

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
export NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
export JAVA_HOME="/usr/lib/jvm/<your JDK 21>"
```

`. scripts/env.sh` sets whichever of them are unset, finding the JDK from the
`java` on your `PATH`. The commands below assume you ran it.

### Emulator

```sh
"$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd -n poker_beta \
    -k "system-images;android-36;google_apis_playstore;x86_64" -d pixel_6
```

## Run on the emulator

```sh
"$ANDROID_HOME/emulator/emulator" -avd poker_beta &
# No display: add -no-window -no-audio -gpu swiftshader_indirect

"$ANDROID_HOME/platform-tools/adb" wait-for-device
cargo tauri android build --debug --apk --target x86_64
"$ANDROID_HOME/platform-tools/adb" install -r \
    src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
"$ANDROID_HOME/platform-tools/adb" shell am start -n io.pokertracker.mobile/.MainActivity
```

`wait-for-device` returns before Android has finished booting; if the install
fails, wait until `adb shell getprop sys.boot_completed` prints `1`.

Screenshot: `adb exec-out screencap -p > screen.png`.

To run the PRE app, which installs beside the other, add to the build command
`--config '{"version":"0.2.0-pre.1","bundle":{"android":{"versionCode":1}}}'`
and start it with
`adb shell am start -n io.pokertracker.mobile.pre/io.pokertracker.mobile.MainActivity`.
A version with `-pre.` in it is all that makes a build PRE. Both builds are written
to the same file, so install one before you build the other.

## Checks

Run before every commit:

```sh
scripts/check.sh
```

It tests the rules for pull requests and for publishing, checks formatting, runs Clippy with warnings as errors (the UI for
WebAssembly, the app for Android) and tests every crate but the app. It needs `jq` and
Python 3.11 or newer. The app
crate is never built for the desktop, so it needs no webkit2gtk. A new crate
goes in both `members` and `default-members` in `Cargo.toml`.

### End-to-end tests

These drive the debug build on the `poker_beta` emulator, through the page
inside the app. They need Node 20 or newer and no browser.

```sh
(cd e2e && npm ci)   # once
```

Start the emulator, build and install the app as above, then run the scripts:

```sh
node e2e/full-night.mjs    # a whole night, then the app is uninstalled and the data imported
node e2e/start.mjs    # also what shows when the app can't start
node e2e/players.mjs
node e2e/cash.mjs
node e2e/cash-out.mjs    # also uses Android's file pickers and its Downloads folder
node e2e/tourneys.mjs
node e2e/elimination.mjs    # takes minutes: it leaves a clock running for 70 seconds
node e2e/updates.mjs    # plays GitHub, and takes a minute: some answers never come
node e2e/transfer.mjs    # uses Android's file pickers and its Downloads folder
node e2e/sheets.mjs    # or some of its cases: node e2e/sheets.mjs blankAmount
node e2e/cast.mjs    # the Cast button and its bar, with a stand-in for the TV
```

Each ends with `passed`, or fails at the step that went wrong or as soon as the
page throws an error. They **erase the app's data** first, so they refuse any
device but that emulator.

They keep the app off the network, so nothing depends on what is really published. To let
it back in, restart the emulator, or run `adb shell cmd connectivity
set-package-networking-enabled true io.pokertracker.mobile`.

They drive the stable app. For a debug build of PRE, name it:
`APP_PACKAGE=io.pokertracker.mobile.pre node e2e/updates.mjs`, which then runs PRE's own
cases too.

`node e2e/tv.mjs` is the exception: it tests the TV's page, which it builds by itself, in the
Chrome of this computer. It needs no emulator, and leaves pictures of the screens in
`e2e/shots`.

"Connecting to the app's page again" is harmless: now and then the first try gets
no answer.

If a build can't find an icon or another resource that is there, delete
`src-tauri/gen/android/app/build` and build again.

## The TV

The Cast button shows an elimination or the stats of a cash tourney on a TV with Google
Cast. The TV opens our page, `tv`, from the internet, and the app sends it what to show. The
page keeps the clock by itself, so it goes on when the phone sleeps or leaves. Why it is
made this way is in
[the design](docs/superpowers/specs/2026-12-31-tv-cast-design.md).

| Part | What it does |
|---|---|
| `ui/src/tv_screen.rs` | Makes what the TV shows from the saved data |
| `ui/src/cast.rs` | Decides when to send it |
| `Cast.kt` | Connects to the TV with Google's library, and goes back to it after a lost connection. It knows nothing of poker |
| `crates/tv` | The messages between the two |
| `tv/cast.js` | Receives them on the TV |

Which page a TV opens is set in the [Cast console](https://cast.google.com/publish) of the
owner's account, by an ID that is in the app's `build.gradle.kts`:

| App | ID | Page |
|---|---|---|
| Poker Tracker, also its debug build | `0E32A4C9` | `https://j-i-rojas.github.io/PokerTracker/tv/` |
| Poker Tracker PRE | `65600B24` | `https://j-i-rojas.github.io/PokerTracker/tv-pre/` |

Until Google has published an ID, only TVs registered in the console by their serial number
find it. A TV learns that only when it restarts.

**The page must understand every app that is out,** because phones update later than it
does. `crates/tv/tests/data` has messages of each version, and a test reads them all. Never
change or delete those: add new ones. The start of `crates/tv/src/lib.rs` says when a change needs
a new version.

Deploy puts the pages online on the branch `gh-pages`, in `tv/` and `tv-pre/`. Don't change
that branch by hand. The first PRE also fills `tv/`, so that Google can look at the page
before the first stable app that opens it.

To see the page without a TV, run `trunk serve` in `tv` and open `http://localhost:1421`. In
the browser's console, `phoneSays(text)` takes a message, such as the files in
`crates/tv/tests/data`. To try a page on a real TV before it is published, serve `tv/dist` from
this computer, such as with `python3 -m http.server 8123 --directory tv/dist`, and give PRE's
ID in the console the address `http://<this computer>:8123/`. Put the right one back
afterwards.

**Before each release that touches casting,** try it with PRE on a real TV:

1. Cast a running elimination, lock the phone for 25 minutes, and hear each level.
2. Unlock it: it goes back to the TV by itself, and Knock out shows there. Change the phone's
   text size, go back to the app, and Knock out still shows there.
3. Start YouTube on the TV: the phone's bar goes, and the phone doesn't take the TV back.
4. Cast from a second phone: the first one's bar goes.
5. Finish the elimination, undo the last knockout, and finish it again.
6. Show the ranking, then the awards, then Stop: the TV goes back to its home screen.

## Changes

Every change goes through pull requests, merged with merge commits:

```
any branch → dev → pre-release → main
```

A merge into `pre-release` publishes a new Poker Tracker PRE, and one into `main` a new
Poker Tracker for all users: see [Publishing](#publishing).

`dev` takes any branch, also from a fork. `pre-release` takes only `dev`, and `main`
only `pre-release`, both of this repository. Rulesets on GitHub hold for everyone, the
owner too: no pushing straight to the three, and no merging until every check below
passes. The path itself is one of those checks. Never merge `pre-release` or `main`
back into `dev`, least of all before its Deploy has passed: running that Deploy again
would be refused.

GitHub keeps checks by commit, so `Branch path` and `Version` look at every open pull
request with the same commit. If another one breaks the rules, they name it: close it,
and run the failed check again.

**The checks don't stop everything:**

- A pull request can change the workflows and scripts that check it, and so pass.
- Green checks can come from another pull request with the same commit, when this one
  started no run of its own. That happens when a fork's run waits for approval, or when
  the pull request has a merge conflict and later loses it because its base moved.

So before you merge into `pre-release` or `main`, look at:

1. The source: `dev` for `pre-release`, `pre-release` for `main`, and from this
   repository, not from a fork.
2. The checks: open the Build and Security runs, and see that they ran for this very
   pull request, by its number, after its last change.
3. The changed files: read every change in the folders `.github` and `scripts`, and to
   `deny.toml`, `.gitleaks.toml`, `.gitleaksignore` and `zizmor.yml`, wherever it is. The
   last two don't exist now, and can silence a scanner if someone adds them.

The checks run on GitHub for each pull request, without the signing key:

| Check | What it does |
|---|---|
| `Branch path` | The path above |
| `Checks` | `scripts/check.sh` |
| `Debug app` | Builds the debug app for emulators and phones, and the TV's page. The run keeps the app for 7 days, as `poker-tracker-debug` |
| `Version` | For `main`, the version must be higher than the last stable release |
| `Dependencies` | cargo-deny, run by `scripts/ci/dependencies.sh`, looks for known vulnerabilities, abandoned crates, licenses that don't fit ours and unknown sources; `npm audit` does it for the test dependencies |
| `Secrets` | gitleaks looks for keys and passwords in every commit, and a search by name for key files |
| `Workflows` | zizmor looks for unsafe settings in the actions. Medium and above fail |
| `CodeQL` | Looks for risky code in Rust, JavaScript and the actions. Serious alerts block the merge. On pull requests it reports only on changed lines, so see also its weekly run |

The last four are in `security.yml` and also run every week on `main`. The others are
in `build.yml`.

CodeQL doesn't cover Kotlin, because that needs a build. So changes to the app's two
Kotlin files, `MainActivity.kt` and `Cast.kt`, and to the Gradle scripts have to be read with
care.
Nor does it cover the shell and Python scripts.

**When an audit finds something,** update or change the code. Accept a finding only if
it can't affect the app, in the file of its tool and with the reason:

- `deny.toml`: `ignore` for advisories, `allow` or `exceptions` for licenses.
- `.gitleaks.toml`: an allowlist, as narrow as possible. For a real key that isn't
  enough: it has to be replaced, because the history is public.
- `.github/zizmor.yml`, which doesn't exist until it is needed.
- For CodeQL, dismiss the alert on GitHub with the reason.

The versions of the tools are in `scripts/ci/setup-android.sh` and the workflows,
each with its checksum, and actions are pinned to a commit. When you raise Trunk, the
Tauri CLI or the NDK, change this file too; `scripts/check.sh` compares the first two.

## Release

Friends get release builds only, never debug builds. The two are signed with
different keys, so one can't replace the other: Android makes you uninstall first,
and that erases the data. For the same reason, don't put a debug build on a phone
with real history.

There are two apps from the same code: Poker Tracker, and Poker Tracker PRE with a
purple icon and "Poker PRE" under it, for trying changes. Each has its own data.

### Publishing

GitHub builds, signs and publishes both apps by itself, in the action Deploy
(`.github/workflows/deploy.yml`):

| Merge | What it publishes |
|---|---|
| `dev` into `pre-release` | Poker Tracker PRE, such as `v0.2.0-pre.14`, marked as a pre-release. The last number is that of the Deploy run |
| `pre-release` into `main` | Poker Tracker, such as `v0.2.0`. **All users are told about it** |

So to publish:

1. Raise `version` in `src-tauri/tauri.conf.json` on a working branch, with everything else
   that goes in the release, and take it to `dev`. Each stable release needs a higher
   version than the last; PRE builds may share one. See
   [Building it by hand](#building-it-by-hand) for how to number it.
2. Merge `dev` into `pre-release`, and wait for Deploy. Try PRE on a phone.
3. Run the end-to-end tests, and merge `pre-release` into `main` when everyone may have it.

Before Deploy touches the signing key, it runs `scripts/check.sh` again and refuses:

- what didn't come through `dev`, and for `main` also through `pre-release`. This looks at
  every merge in the branch, because what was refused once would go out with the next one.
  Each must hold only what Git makes of the two sides, without a conflict.
  To get out of that, take those same commits through `dev` too, and undo there what you
  don't want;
- a version that is published already, for stable one that isn't higher than the last, and
  for PRE one that is lower than the last PRE's, because no phone would offer it.

Then one job after another, each on a new machine:

| Job | What it does | Signing key |
|---|---|---|
| Unsigned app | `scripts/release.sh --unsigned` builds the app, with all the code from outside that this takes | No |
| Signed app | `zipalign` and `apksigner` sign it. Nothing else runs there | **Yes** |
| Check the signed app | `scripts/check-apk.sh`, the same checks as when you build by hand | No |
| Page for the TV | Builds `tv`, beside the jobs above | No |
| Publish the page for the TV | `scripts/ci/publish-tv.sh` puts it online, on the branch `gh-pages` | No |
| Publish | Uploads the APK and its SHA-256 to a draft, compares them with what was checked, and only then publishes. Only this one and the last can change something on GitHub | No |

Each checks the SHA-256 of what it gets. If anything fails, users see nothing. Run the
failed jobs again, which replaces the draft; after a day, run all of them, because the APKs
between the jobs are gone. If it says that GitHub didn't let it make the tag, make it by
hand as it says, and run the job again. If it won't publish the finished draft either,
publish it yourself with the command that it prints. On the website that is: edit the
draft, tick "Set as a pre-release" for PRE or "Set as the latest release" for stable, and
publish. With other marks the app doesn't find it. A bad release can't be taken back from phones that
have it: publish a higher version.

A failed PRE that you don't run again leaves its draft, which only you see: delete it on the
releases page.

Deploys of one branch wait for each other. If several wait, only the newest runs. Don't
rename `deploy.yml`: GitHub would count its runs from 1 again, and phones refuse a PRE with
a lower number than theirs.

The key is in the secrets of the GitHub environment `release`, which only `pre-release` and
`main` may use:

| Secret | What it is |
|---|---|
| `KEYSTORE_BASE64` | The file `release.jks`, in base64 |
| `KEYSTORE_PASSWORD` | `storePassword`, as Java reads it: without the backslashes that the file may need |

`keyAlias` isn't needed, because `apksigner` takes the only key there is. If the file had
more than one, it would refuse.

The files on the owner's computer and their backups stay the originals: GitHub never shows
a secret again. Give a secret to `gh secret set <name> --env release` through a pipe, never
as an argument, and never print it.

### Building it by hand

Deploy does this by itself. By hand it also works, with the key on your computer.

1. Raise `version` in `src-tauri/tauri.conf.json`, such as from 0.1.0 to 0.1.1.
   Android compares a number made from it (0.1.1 is 1001, and 1.2.3 is 1002003),
   and refuses to install one lower than the phone has. So never go back, and keep
   the last two parts under 1000.
2. Run `scripts/check.sh` and the end-to-end tests.
3. Commit the new version, with everything else that goes in the release.
4. Run `scripts/release.sh`. It needs Python 3.11 or newer, and refuses to start with uncommitted
   changes. It builds the APK for all phones, checks it, and leaves it in
   `target/release-apk/poker-tracker.apk`, with its SHA-256 in `poker-tracker.apk.sha256`
   beside it. It also prints its path, version, SHA-256 and commit. If a check fails,
   it leaves no APK.

   `scripts/release.sh pre 14` does the same for the PRE app, as version `0.2.0-pre.14`
   in `target/release-apk/poker-tracker-pre.apk`. The number is Android's build number
   of that app, so give each PRE build a higher one than the last. Put such a build on the
   emulator only: Deploy counts its PRE builds from 1, and a phone that has a higher number
   refuses them.

   It checks that, with `scripts/check-apk.sh`, which also takes a finished APK:

   - it has the ID, names, icon and version of the app asked for;
   - it is signed with the certificate that has this SHA-256 digest, because phones
     that have the app refuse any other:

     ```
     b85d914ffff500a487419794e40f594c63746195bca008337ab8a9dcd4973e64
     ```

   - its only permissions are these:
     - `INTERNET`, for asking about updates and for Google Cast,
     - `ACCESS_LOCAL_NETWORK`, to find TVs on the Wi-Fi. Android 17 and newer ask the user,
       the first time they tap the Cast button,
     - `ACCESS_NETWORK_STATE`, with which Google's library knows when there is Wi-Fi,
     - one that Android's own library adds for messages inside the app;
   - it is signed in the way v2 alone, the one for Android 7 and newer;
   - it can't be debugged and isn't backed up by Android;
   - it runs on phones that need libraries aligned to 16 KB;
   - neither it nor the page inside it has your login name or folders in it.

5. Try the update on one phone that has the previous release. **If that phone has real
   history, first export the data there,** and keep the file somewhere else: Android
   refuses to go back to the older version. Install the new one over it, look at your
   games, and only then send it to anyone.

Never change `identifier` in `tauri.conf.json`: phones would see another app, without
the data. Nor rename the repository or the GitHub account: installed apps accept only
addresses of `github.com/j-i-rojas/PokerTracker`, so they would ignore every release,
while publishing seemed to work.

### Google's registration, in 2027

Google says it will extend its developer verification to all countries during 2027, with
no exact date. After that, phones block installing **and updating** apps whose developer
hasn't registered them, unless the user goes through a one-time setup with a one-day
wait. So this must be done early in 2027, by the owner, the only one who can:

- A free account covers 50 devices and needs no government ID, but each phone must be
  authorized. A full account costs $25 and needs ID.
- Register both `io.pokertracker.mobile` and `io.pokertracker.mobile.pre`, with the
  certificate of our key, whose SHA-256 digest is under [Release](#release).

### The signing key

Release builds are signed with a key that is not in this repository:

- `~/.config/poker-tracker/release.jks`: the key.
- `~/.config/poker-tracker/keystore.properties`: how to open it. The build needs all
  three lines: `storeFile` (the name of the key's file), `storePassword` and
  `keyAlias`. The password alone is not enough.

**Back up both files now.** Copy the whole folder to at least two places that are not
this computer, such as a USB stick at home and a password manager that stores files.
Keep them private: whoever has both can make updates that phones accept as yours.

The source is on GitHub, so it isn't lost with this computer. The key is only where you
keep it: GitHub's copy, in its secrets, can't be read back.

To build on another computer:

1. Bring the repository, and follow [Setup](#setup-linux).
2. Make the folder and put both files in it, readable only by you:

   ```sh
   mkdir -p -m 700 ~/.config/poker-tracker
   cp <your backup>/release.jks <your backup>/keystore.properties ~/.config/poker-tracker/
   chmod 600 ~/.config/poker-tracker/*
   ```

3. Run `scripts/release.sh`, which checks that it is the same key. Doing this once
   also proves that your backups work.

If the key or its password is lost, nobody can recover it, and the installed apps can
never be updated again. A new key means that everyone has to export their data,
uninstall the app, install the new one and import. Whoever uninstalls without exporting
loses everything. So if a build says that the key is missing, look for the backup, and
don't make a new key. Debug builds and `scripts/check.sh` don't need it.

### Icon

`src-tauri/icons/icon.svg` is the drawing. Android 8 and newer use the same shapes from
`ic_launcher_foreground.xml` and `ic_launcher_monochrome.xml` in the Android project's
`res/drawable`. The bitmaps in `res/mipmap-*` are for Android 7. The PRE app's icons,
`ic_launcher_pre*`, are the same ones on purple instead of green, so change both.
