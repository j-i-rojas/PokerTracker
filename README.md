# Poker Tracker

An Android app that records cash poker nights and elimination tourneys. It works
offline; the internet is only for asking whether there is a newer version.
Rust, Tauri 2 and Leptos. Design and plan are in `docs/superpowers/`.

To install the app on a phone, see [For players](#for-players). The rest is for
whoever builds it.

## For players

You need the file `poker-tracker.apk`, which is at
[the latest release](https://github.com/j-i-rojas/PokerTracker/releases/latest), Android 7
or newer, and version 96 or newer
of Android System WebView, the part of Android that shows the app. Only Android 16
has been tested, on an emulator with WebView 133. Your data stays on your phone.

**What it uses the internet for.** Each time the app is loaded it asks GitHub, where it
is published, whether there is a newer version, and Settings asks when you tap one of its
downloads. It sends nothing about you or your games. GitHub sees the request and your
internet address, as with any website. Everything else works without internet, and
without an answer the app says nothing and goes on.

**Who needs it.** Only the host: one person records the game for everyone. Two
people's histories can't be combined, because importing a file replaces what the
phone has. So agree on one record keeper, and if that changes, move the data as
described below.

**Install.** Open the file on the phone. Android warns about apps from outside
the Play Store: follow its link to Settings, allow the app you opened the file
with (such as Files or your browser) to install unknown apps, and go back.
Play Protect may also say that it doesn't know the developer. Only go on if you
got the file from someone you trust. Afterwards you can turn that permission off
again.

**Update.** When there is a newer version, the app says so on its main screens, never
inside a game. Tap Download, and your browser gets the file; open it and choose Update.
Your data stays. The browser may show a blank page after downloading, sometimes with
"File downloaded" and Open over it. The file is also in the browser's menu, under
Downloads. The first time, Chrome may ask questions of its own before it downloads
anything, and Android may not let the browser install the file: follow its link to
Settings, allow the browser to install unknown apps, go back, and open the file again.
Tapping Later hides the notice until the app is loaded again. A file that someone gave
you is opened the same way. Version 0.1.0 has no such notice: get the file from
[the latest release](https://github.com/j-i-rojas/PokerTracker/releases/latest).

**Don't uninstall the app first: that erases your data.** If Android says that the
app was not installed, the file is older than your version or is not from the same
source. Leave the app as it is, and ask whoever gave you the file.

**Try what comes next.** In Settings, Try the pre-release downloads Poker Tracker PRE, a
separate app with a purple icon and PRE beside its titles. New things are tested there,
so it may break and lose what you record in it. It has its own data, and Poker Tracker
and its history stay as they are: record real nights there. To try PRE with your games,
export them in Poker Tracker and import the file in PRE.

**Go back from PRE.** Just open Poker Tracker. You can uninstall PRE, which erases only
what you recorded in it. To take games with you, export them in PRE and import the file
in Poker Tracker. That replaces everything Poker Tracker has, and works only if its
version can already read them. If you no longer have Poker Tracker, PRE's Settings has
Download the stable app.

**From 2027, Android asks for more.** Google says that during 2027 phones everywhere will
start to block installing **and updating** apps whose developer hasn't registered them
with Google. It hasn't given an exact date. If this app isn't registered by then, you
have to go through a setup on the phone once, with a wait of one day. What you recorded
stays on the phone either way; don't uninstall the app.

**If it says "Poker Tracker couldn't start",** or the screen stays empty for more
than 15 seconds, don't uninstall it: your data is still there. In the Play Store,
update Android System WebView and Chrome. Then close the app and open it again. If
that doesn't help, ask whoever gave you the file.

**When someone leaves a cash game early.** Tap the player, then Cash out, and count their
chips. The game then lists what the bank sends them: tick it once the money is sent. They
can buy in again later, and the app then says only what is still to be sent, or what to
ask back.

If the bank leaves, someone else has to take over. Tap the bank, then Cash out, count
their chips and pick the new bank. The app says how much the old bank keeps and how much
they send to the new one. Send it first, then tap Money sent. If the bank isn't playing,
Hand over the bank does the same without chips.

Everything can be undone while the game is open: a cash-out by tapping the player, a payment
by unticking it, and the latest bank transfer with the Undo beside it. What came before a
transfer can't change until that transfer is undone, and what a player did after a
cash-out has to be undone before it. If the game is closed, tap Reopen game first. The app
moves no money; it only says who sends how much to whom.

**Keep a copy of your data.** It is only on your phone. Now and then, open
Settings, tap Export data, and then Share file to send it somewhere else.

**Move to another phone.**

1. On the old phone, open Settings, tap Export data, and save the file.
2. Tap Share file and send it to the new phone.
3. Install the app on the new phone.
4. There, open Settings, tap Import data, pick the file, check what is in it, and
   tap Import this file. It replaces whatever that phone had in the app.
5. Check your games on the new phone before you remove anything from the old one.
   From then on, record on one phone only.

**Imported the wrong file?** The app keeps what the phone had before as the previous
data. In Settings, tap Restore previous data: the two change places, and you can
change them back the same way. Only one set is kept, so the next import replaces it,
and the app warns you first. An app without players and games has nothing to keep.
The previous data is on the phone too: it is no substitute for an exported file.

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

"Connecting to the app's page again" is harmless: now and then the first try gets
no answer.

If a build can't find an icon or another resource that is there, delete
`src-tauri/gen/android/app/build` and build again.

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
| `Debug app` | Builds the debug app for emulators and phones. The run keeps it for 7 days, as `poker-tracker-debug` |
| `Version` | For `main`, the version must be higher than the last stable release |
| `Dependencies` | cargo-deny, run by `scripts/ci/dependencies.sh`, looks for known vulnerabilities, abandoned crates, licenses that don't fit ours and unknown sources; `npm audit` does it for the test dependencies |
| `Secrets` | gitleaks looks for keys and passwords in every commit, and a search by name for key files |
| `Workflows` | zizmor looks for unsafe settings in the actions. Medium and above fail |
| `CodeQL` | Looks for risky code in Rust, JavaScript and the actions. Serious alerts block the merge. On pull requests it reports only on changed lines, so see also its weekly run |

The last four are in `security.yml` and also run every week on `main`. The others are
in `build.yml`.

CodeQL doesn't cover Kotlin, because that needs a build. So changes to the app's one
Kotlin file, `MainActivity.kt`, and to the Gradle scripts have to be read with care.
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
| Publish | Uploads the APK and its SHA-256 to a draft, compares them with what was checked, and only then publishes. The only one that can change something on GitHub | No |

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

   - its only permissions are the internet, for asking about updates, and one that
     Android's own library adds for messages inside the app;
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

## License

[PolyForm Noncommercial 1.0.0](LICENSE): you may use, change and share this code for
any noncommercial purpose, if you keep the license and its notice. Commercial use is
not allowed, so this is "source-available" rather than open source. The font and the
libraries the app uses keep their own licenses; the font's is in `ui/assets/fonts/OFL.txt`.
