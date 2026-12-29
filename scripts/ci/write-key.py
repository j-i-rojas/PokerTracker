#!/usr/bin/env python3
"""Writes the signing key's two files, which README.md describes, from the secrets that
Deploy puts in the environment. Only for GitHub's machines."""

import base64
import os
import sys
from pathlib import Path


def refuse(why):
    # Never with a value in it: anyone can read the log.
    sys.exit(f"Refused: {why}")


def secret(name):
    value = os.environ.get(name, "")
    if not value:
        refuse(f"the secret {name} is missing. It belongs in the environment `release`.")
    return value


def line(name, value):
    """Every letter by its number, so that none means something else to Java."""
    try:
        data = value.encode("utf-16-be")
    except UnicodeEncodeError:
        refuse(f"{name} is not UTF-8.")
    return f"{name}=" + "".join(f"\\u{data[at:at + 2].hex()}" for at in range(0, len(data), 2)) + "\n"


def write(path, data):
    with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as file:
        file.write(data)


if os.environ.get("GITHUB_ACTIONS") != "true":
    refuse("this is only for GitHub's machines. README.md says how to bring the key to yours.")
password, alias = secret("KEYSTORE_PASSWORD"), secret("KEY_ALIAS")
for name, value in {"KEYSTORE_PASSWORD": password, "KEY_ALIAS": alias}.items():
    if any(ord(letter) < 32 for letter in value):
        refuse(f"{name} has a line break or another control character in it.")
try:
    key = base64.b64decode("".join(secret("KEYSTORE_BASE64").split()), validate=True)
except ValueError:
    refuse("KEYSTORE_BASE64 is not base64.")
# How the two kinds of key files begin, JKS and PKCS #12.
if not key.startswith((b"\xfe\xed\xfe\xed", b"\x30")):
    refuse("KEYSTORE_BASE64 is not a key file.")

folder = Path.home() / ".config" / "poker-tracker"
folder.parent.mkdir(exist_ok=True)
try:
    folder.mkdir(mode=0o700)
except FileExistsError:
    refuse(f"{folder} is there already.")
write(folder / "release.jks", key)
properties = {"storeFile": "release.jks", "storePassword": password, "keyAlias": alias}
write(folder / "keystore.properties", "".join(line(*item) for item in properties.items()).encode())
print("The signing key is ready.")
