# Poker Tracker

An offline Android app that records cash poker nights and elimination tourneys.
Rust, Tauri 2 and Leptos. Design and plan are in `docs/superpowers/`.

To install the app on a phone, see [For players](#for-players). The rest is for
whoever builds it.

## For players

You need Android 7 or newer and the file `poker-tracker.apk`. The app works
without internet, and your data stays on your phone.

**Install.** Open the file on the phone. Android warns about apps from outside
the Play Store: follow its link to Settings, allow the app you opened the file
with (such as Files or your browser) to install unknown apps, and go back.
Play Protect may also say that it doesn't know the developer. Only go on if you
got the file from someone you trust. Afterwards you can turn that permission off
again.

**Update.** Open the new file the same way and choose Update. Your data stays.
**Don't uninstall the app first: that erases your data.** If Android says that the
app was not installed, the file is older than your version or is not from the same
source. Leave the app as it is, and ask whoever gave you the file.

**Keep a copy of your data.** It is only on your phone. Now and then, open
Settings, tap Export data, and then Share file to send it somewhere else.

**Move to another phone.**

1. On the old phone, open Settings, tap Export data, and save the file.
2. Tap Share file and send it to the new phone.
3. Install the app on the new phone.
4. There, open Settings, tap Import data, pick the file, check what is in it, and
   tap Import this file. It replaces whatever that phone had in the app.
5. Check your games on the new phone before you remove anything from the old one.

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

## Checks

Run before every commit:

```sh
scripts/check.sh
```

It checks formatting, runs Clippy with warnings as errors (the UI for
WebAssembly, the app for Android) and tests every crate but the app. The app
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
node e2e/players.mjs
node e2e/cash.mjs
node e2e/tourneys.mjs
node e2e/elimination.mjs    # takes minutes: it leaves a clock running for 70 seconds
node e2e/transfer.mjs    # uses Android's file pickers and its Downloads folder
node e2e/sheets.mjs    # or some of its cases: node e2e/sheets.mjs blankAmount
```

Each ends with `passed`, or fails at the step that went wrong or as soon as the
page throws an error. They **erase the app's data** first, so they refuse any
device but that emulator.

"Connecting to the app's page again" is harmless: now and then the first try gets
no answer.

If a build can't find an icon or another resource that is there, delete
`src-tauri/gen/android/app/build` and build again.

## Release

Friends get release builds only, never debug builds. The two are signed with
different keys, so one can't replace the other: Android makes you uninstall first,
and that erases the data. For the same reason, don't put a debug build on a phone
with real history.

1. Raise `version` in `src-tauri/tauri.conf.json`, such as from 0.1.0 to 0.1.1.
   Android compares a number made from it (0.1.1 is 1001, and 1.2.3 is 1002003),
   and refuses to install one lower than the phone has. So never go back, and keep
   the last two parts under 1000.
2. Run `scripts/check.sh` and the end-to-end tests.
3. Build:

   ```sh
   cargo tauri android build --apk \
       --target aarch64 --target armv7 --target x86_64
   ```

   This makes
   `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk`,
   for all phones.
4. Check who signed it:

   ```sh
   "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs \
       src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
   ```

   The certificate's SHA-256 digest must be exactly this. If it is not, phones that
   have the app will refuse the update:

   ```
   b85d914ffff500a487419794e40f594c63746195bca008337ab8a9dcd4973e64
   ```

5. Install it over the previous release on one phone, and look at your games, before
   you send it to anyone. Send it as `poker-tracker.apk`.

Never change `identifier` in `tauri.conf.json`: phones would see another app, without
the data.

### The signing key

Release builds are signed with a key that is not in this repository:

- `~/.config/poker-tracker/release.jks`: the key.
- `~/.config/poker-tracker/keystore.properties`: its password.

**Back up both files now.** Copy the whole folder to at least two places that are not
this computer, such as a USB stick at home and a password manager that stores files.
Keep them private: whoever has both can make updates that phones accept as yours.

To build on another computer, put both files in the same folder there, and allow only
your user to read them (`chmod 700` for the folder and `600` for the files). Then
build, and check the digest above. Doing that once also proves that the backup works.

If the key or its password is lost, nobody can recover it, and the installed apps can
never be updated again. A new key means that everyone has to export their data,
uninstall the app, install the new one and import. Whoever uninstalls without exporting
loses everything. So if a build says that the key is missing, look for the backup, and
don't make a new key. Debug builds and `scripts/check.sh` don't need it.

### Icon

`src-tauri/icons/icon.svg` is the drawing. Android 8 and newer use the same shapes from
`ic_launcher_foreground.xml` and `ic_launcher_monochrome.xml` in the Android project's
`res/drawable`. The bitmaps in `res/mipmap-*` are for Android 7.
