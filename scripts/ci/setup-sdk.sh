#!/usr/bin/env bash
# Picks the JDK and installs the parts of the Android SDK that our scripts use. That is
# enough for check-apk.sh. Only for GitHub's machines.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${ANDROID_HOME:?}" "${JAVA_HOME_21_X64:?}" "${GITHUB_ENV:?}"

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
