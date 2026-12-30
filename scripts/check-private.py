#!/usr/bin/env python3
"""Fails if a file has the home folder, the login name or a /home/ path in it.
On GitHub's machines the login name alone is let through.

Takes files and folders. Looks inside the files that an APK or another zip
holds, uncompressed, and also at their names.
"""

import getpass
import io
import os
import sys
import zipfile
from pathlib import Path

repo = str(Path(__file__).resolve().parent.parent)
private = {str(Path.home()), repo, "/home/", "/Users/"}
# The build machine's login name is `runner`, an ordinary word that code has too.
if os.environ.get("GITHUB_ACTIONS") != "true":
    private.add(getpass.getuser())
# Android's own files may have two bytes for each letter.
needles = {text: [text.lower().encode(code) for code in ("utf-8", "utf-16-le")] for text in private}
found = []
count = 0


def search(name, data):
    global count
    count += 1
    low = data.lower()
    for text, forms in needles.items():
        times = sum(low.count(form) for form in forms)
        if times or text.lower() in os.path.basename(name).lower():
            found.append(f"{name}: {times} times {text}")
    if data[:4] == b"PK\x03\x04":
        with zipfile.ZipFile(io.BytesIO(data)) as inner:
            for entry in inner.infolist():
                search(f"{name} > {entry.filename}", inner.read(entry))


for start in map(Path, sys.argv[1:]):
    files = [path for path in start.rglob("*") if path.is_file()] if start.is_dir() else [start]
    if not files:
        sys.exit(f"There are no files in {start}")
    for path in files:
        search(str(path), path.read_bytes())

if found or not count:
    print("Private paths or names of this computer:", *found, sep="\n  ", file=sys.stderr)
    sys.exit(1)
print(f"No private paths or names in {count} files.")
