#!/bin/sh
# Tauri runs this before each build. Gradle checks the signing key too, but only
# after minutes of compiling Rust.
set -eu
cd "$(dirname "$0")"
key="$HOME/.config/poker-tracker"
if [ "${TAURI_ENV_DEBUG:-false}" != true ] &&
    ! { [ -f "$key/release.jks" ] && [ -f "$key/keystore.properties" ]; }; then
    cat no-signing-key.txt >&2
    exit 1
fi
cd ../ui
exec trunk build --release
