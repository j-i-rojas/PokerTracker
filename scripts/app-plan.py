#!/usr/bin/env python3
"""Prints what an app should be, one thing a line: its ID, build number, version, Tauri
settings, name, name in the launcher and icon. `app-plan.py` is about the stable app, and
`app-plan.py pre <number>` about the PRE one."""

import json
import re
import sys
from pathlib import Path

number = None
if len(sys.argv) > 1:
    if len(sys.argv) != 3 or sys.argv[1] != "pre" or not re.fullmatch(r"[1-9][0-9]*", sys.argv[2]):
        sys.exit("The app is either nothing, for stable, or `pre <number>`, a whole one above zero.")
    number = sys.argv[2]
settings = Path(__file__).resolve().parent.parent / "src-tauri" / "tauri.conf.json"
version = json.loads(settings.read_text())["version"]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    sys.exit(f"The version in tauri.conf.json must be like 1.2.3, not {version}")
major, minor, patch = map(int, version.split("."))
app, label, config = "io.pokertracker.mobile", "Poker Tracker", {}
launcher, icon = label, "ic_launcher"
code = major * 1_000_000 + minor * 1_000 + patch
if number:
    app, label, code = f"{app}.pre", f"{label} PRE", int(number)
    launcher, icon = "Poker PRE", "ic_launcher_pre"
    version = f"{version}-pre.{number}"
    config = {"version": version, "bundle": {"android": {"versionCode": code}}}
print(app, code, version, json.dumps(config, separators=(",", ":")), label, launcher, icon, sep="\n")
