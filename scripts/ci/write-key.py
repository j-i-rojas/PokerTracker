#!/usr/bin/env python3
"""Writes the signing key and its password from the secrets in the environment into a new
folder, for sign-apk.sh. `write-key.py <folder>`"""

import base64
import os
import sys
from pathlib import Path


def refuse(why):
    # Never with a value in it: anyone can read the log.
    sys.exit(f"Refused: {why}")


def secret(name):
    value = os.environb.get(name.encode(), b"")
    if not value:
        refuse(f"the secret {name} is missing. It belongs in the environment `release`.")
    return value


def write(path, data):
    with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as file:
        file.write(data)


password = secret("KEYSTORE_PASSWORD")
if any(byte < 32 for byte in password):
    refuse("KEYSTORE_PASSWORD has a line break or another control character in it.")
try:
    key = base64.b64decode(b"".join(secret("KEYSTORE_BASE64").split()), validate=True)
except ValueError:
    refuse("KEYSTORE_BASE64 is not base64.")
# How the two kinds of key files begin, JKS and PKCS #12.
if not key.startswith((b"\xfe\xed\xfe\xed", b"\x30")):
    refuse("KEYSTORE_BASE64 is not a key file.")

folder = Path(sys.argv[1])
try:
    folder.mkdir(mode=0o700)
except FileExistsError:
    refuse(f"{folder} is there already.")
write(folder / "release.jks", key)
write(folder / "password", password)
print("The signing key is ready.")
