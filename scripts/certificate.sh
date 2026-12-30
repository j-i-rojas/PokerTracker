#!/usr/bin/env bash
# Prints the SHA-256 digest of the certificate that phones expect, from README-DEV.md.
set -euo pipefail
cd "$(dirname "$0")/.."
expected=$(grep -xE ' *[0-9a-f]{64}' README-DEV.md | tr -d ' ' || true)
[[ $(wc -w <<<"$expected") == 1 ]] || {
    echo "README-DEV.md must have the SHA-256 digest of the certificate exactly once, alone on a line
of 64 small hexadecimal digits. Without it nothing tells whether phones will accept the
update. Restore the line from Git: git log -p README-DEV.md" >&2
    exit 1
}
echo "$expected"
