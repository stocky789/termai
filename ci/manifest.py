#!/usr/bin/env python3
"""Writes latest.json, the update manifest the app and the install scripts read.

    ci/manifest.py <dist folder> <version> <build> <notes.md> <repo>   > latest.json

Each release file is listed under a fixed key (src/update.rs Install::asset_key) with its
download address, size and SHA-256. The release workflow signs the output (latest.json.sig).
"""
import datetime
import hashlib
import json
import os
import sys

dist, version, build, notes_file, repo = sys.argv[1:6]

# key -> file name in the release.
FILES = {
    "windows-x86_64-exe": f"termai-{version}-windows-x86_64.exe",
    "windows-x86_64-zip": f"termai-{version}-windows-x86_64.zip",
    "windows-aarch64-exe": f"termai-{version}-windows-aarch64.exe",
    "windows-aarch64-zip": f"termai-{version}-windows-aarch64.zip",
    "linux-x86_64-bin": f"termai-{version}-linux-x86_64",
    "linux-x86_64-tar": f"termai-{version}-linux-x86_64.tar.gz",
    "linux-x86_64-appimage": f"TermAI-{version}-x86_64.AppImage",
    "linux-x86_64-deb": f"termai_{version}-1_amd64.deb",
    "linux-x86_64-rpm": f"termai-{version}-1.x86_64.rpm",
    "linux-x86_64-arch": f"termai-{version}-1-x86_64.pkg.tar.zst",
}

assets = {}
for key, name in FILES.items():
    path = os.path.join(dist, name)
    if not os.path.isfile(path):
        sys.exit(f"manifest.py: {name} is missing from {dist}")
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    assets[key] = {
        "name": name,
        "url": f"https://github.com/{repo}/releases/download/v{version}/{name}",
        "sha256": h.hexdigest(),
        "size": os.path.getsize(path),
    }

with open(notes_file, encoding="utf-8") as f:
    notes = f.read().strip()

json.dump(
    {
        "version": version,
        "build": int(build),
        "date": datetime.date.today().isoformat(),
        "notes": notes,
        "url": f"https://github.com/{repo}/releases/tag/v{version}",
        "assets": assets,
    },
    sys.stdout,
    indent=2,
)
sys.stdout.write("\n")
