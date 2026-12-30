#!/bin/sh
# Tauri runs this before each build, to stop a release early that has no signing
# key or skips the checks of `release.sh`. Gradle checks the key too, but only after
# minutes of compiling Rust.
set -eu
cd "$(dirname "$0")"
key="$HOME/.config/poker-tracker"
if [ "${TAURI_ENV_DEBUG:-false}" != true ]; then
    # Only `release.sh --unsigned` sets it.
    if [ "${UNSIGNED_RELEASE:-}" != yes ] &&
        ! { [ -f "$key/release.jks" ] && [ -f "$key/keystore.properties" ]; }; then
        cat no-signing-key.txt >&2
        exit 1
    fi
    if [ -z "${RELEASE_SCRIPT:-}" ]; then
        echo "Build releases with scripts/release.sh, which also checks them." >&2
        exit 1
    fi
fi
cd ../ui
exec trunk build --release
