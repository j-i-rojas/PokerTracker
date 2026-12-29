# Poker Tracker

An offline Android app that records cash poker nights and elimination tourneys.
Rust, Tauri 2 and Leptos. Design and plan are in `docs/superpowers/`.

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

Gradle downloads the SDK platform and build tools it needs on the first build,
once the SDK licenses are accepted.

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
