# Android build environment. Source it: `. scripts/env.sh`
# Values already set in your shell win.
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/29.0.14206865}"
if [ -z "${JAVA_HOME:-}" ]; then
    if java=$(command -v java); then
        JAVA_HOME=$(dirname "$(dirname "$(readlink -f "$java")")")
        export JAVA_HOME
    else
        echo "scripts/env.sh: there is no java on your PATH. Install JDK 21, or set JAVA_HOME." >&2
    fi
    unset java
fi
