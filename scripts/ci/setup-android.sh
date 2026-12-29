#!/usr/bin/env bash
# Installs on GitHub's machines what README.md says to install by hand: Rust, the
# NDK, Trunk and the Tauri CLI. The machine already has the JDK and the Android SDK.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${ANDROID_HOME:?}" "${JAVA_HOME_21_X64:?}" "${GITHUB_ENV:?}" "${RUNNER_TEMP:?}"

# Reads rust-toolchain.toml.
rustup toolchain install

export JAVA_HOME=$JAVA_HOME_21_X64
unset NDK_HOME
. scripts/env.sh
ndk=${NDK_HOME##*/}
# It checks what it downloads, and does nothing if they are there. release.sh needs
# those build tools.
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --install "ndk;$ndk" "build-tools;36.0.0" < <(yes) >/dev/null
grep -qxF "Pkg.Revision = $ndk" "$NDK_HOME/source.properties"
{
    echo "JAVA_HOME=$JAVA_HOME"
    echo "NDK_HOME=$NDK_HOME"
} >>"$GITHUB_ENV"

github=https://github.com
scripts/ci/download.sh \
    "$github/trunk-rs/trunk/releases/download/v0.22.3/trunk-x86_64-unknown-linux-musl.tar.gz" \
    8c2ace46d7aac385096fee7e6905047a6b449b7917031f2b91e9a1caf437b827 trunk
scripts/ci/download.sh \
    "$github/tauri-apps/tauri/releases/download/tauri-cli-v2.13.1/cargo-tauri-x86_64-unknown-linux-gnu.tgz" \
    a7ce5f42f83c7c6d943b64497969a36d496ca7a10f5be1c4e231e4c29684a245 cargo-tauri

# Trunk downloads these two by itself, but doesn't check them. It uses the ones on
# the PATH if they are the versions it wants; if not, `TRUNK_OFFLINE` makes it fail.
# wasm-bindgen's version is the one in Cargo.lock.
bindgen=wasm-bindgen-0.2.131-x86_64-unknown-linux-musl
scripts/ci/download.sh \
    "$github/wasm-bindgen/wasm-bindgen/releases/download/0.2.131/$bindgen.tar.gz" \
    98086fb6ceb07d67906c476c7d1ea86fa1a0c6b8ccf5d1023acdaf7088fec862 "$bindgen/wasm-bindgen"
scripts/ci/download.sh \
    "$github/WebAssembly/binaryen/releases/download/version_131/binaryen-version_131-x86_64-linux.tar.gz" \
    b5bf1f0eaf17c63ee588ff7a5954dc8f6ce2c26989051c66f24dfe9ece3e46db binaryen-version_131/bin/wasm-opt
echo "TRUNK_OFFLINE=true" >>"$GITHUB_ENV"
