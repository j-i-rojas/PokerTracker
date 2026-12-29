#!/usr/bin/env bash
# Audits the Rust dependencies with cargo-deny, once for each target of deny.toml.
# In one go it would mix them: what a crate needs on Linux would count even if only
# the Android app has that crate. Needs cargo-deny and Python 3.11.
set -euo pipefail
cd "$(dirname "$0")/../.."
targets=$(python3 - <<'PYTHON'
import sys, tomllib
with open("deny.toml", "rb") as file:
    targets = tomllib.load(file).get("graph", {}).get("targets")
if not (isinstance(targets, list) and targets and all(isinstance(t, str) and t.strip() for t in targets)):
    sys.exit("deny.toml must list its targets, by name.")
print(*targets, sep="\n")
PYTHON
) || { echo "Can't tell which targets to audit." >&2; exit 1; }

failed=()
while read -r target; do
    echo "== $target"
    cargo deny --locked --target "$target" check advisories licenses bans sources </dev/null ||
        failed+=("$target")
done <<<"$targets"
if ((${#failed[@]})); then
    echo "The dependencies are not fine for: ${failed[*]}" >&2
    exit 1
fi
echo "The dependencies are fine for every target."
