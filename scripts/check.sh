#!/usr/bin/env bash
# Format, lint and test checks. Run before every commit.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/env.sh

scripts/ci/test.sh
cargo fmt --all --check

# Host checks cover every crate except the app (no desktop webkit) and the two
# pages (wasm only). There may be none yet.
host=()
members=$(cargo tree --workspace --depth 0 --prefix none | awk 'NF { print $1 }')
for crate in $members; do
    case $crate in
        poker-tracker | tv-page | ui) ;;
        *) host+=(-p "$crate") ;;
    esac
done
if ((${#host[@]})); then
    cargo clippy "${host[@]}" --all-targets -- -D warnings
    cargo test "${host[@]}"
fi

cargo clippy -p ui -p tv-page --target wasm32-unknown-unknown -- -D warnings
# Their logic that needs no page is tested on the host.
cargo test -p ui -p tv-page

# The app crate is linted for Android, using the NDK compiler for C code.
toolchain="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
[[ -d $toolchain ]] || { echo "NDK not found at $NDK_HOME" >&2; exit 1; }
# tauri refuses to compile without the frontend folder, even just to lint.
mkdir -p ui/dist
CC_x86_64_linux_android="$toolchain/x86_64-linux-android24-clang" \
    AR_x86_64_linux_android="$toolchain/llvm-ar" \
    CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang" \
    cargo clippy -p poker-tracker --target x86_64-linux-android --all-targets -- -D warnings

echo "All checks passed."
