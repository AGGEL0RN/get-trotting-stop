#!/usr/bin/env python3
"""Stamp Cargo.toml with the version selected for a GitHub release."""

from pathlib import Path
import re
import sys

if len(sys.argv) != 2:
    raise SystemExit("Usage: python scripts/set_version.py vMAJOR.MINOR.PATCH")

raw_version = sys.argv[1].strip()
match = re.fullmatch(r"v?(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", raw_version)
if not match:
    raise SystemExit(f"Invalid release version: {raw_version!r}")

version = ".".join(match.groups())
manifest = Path("Cargo.toml")
content = manifest.read_text(encoding="utf-8")
updated, count = re.subn(
    r'(?m)^version\s*=\s*"[^"]+"\s*$',
    f'version = "{version}"',
    content,
    count=1,
)
if count != 1:
    raise SystemExit("Could not find the package version in Cargo.toml")

manifest.write_text(updated, encoding="utf-8", newline="\n")
print(f"Application version set to {version}")
