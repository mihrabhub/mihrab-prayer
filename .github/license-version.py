#!/usr/bin/env python3
"""Raises the license version whenever the license text changes.

LICENSE ("Version X.Y" on its own line) and LICENSE_AR.md ("الإصدار X.Y") carry the same version. When a push
changes the text of either file (anything but the version lines) and leaves the version as it was, both files get
the next minor version (X.Y -> X.(Y+1)). A push that raises the version itself (for example to a new major) is kept.

Usage: python3 .github/license-version.py BEFORE AFTER   (the push's commits; BEFORE may be all zeros)
Prints the new version when it rewrote the files, nothing otherwise.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILES = {"LICENSE": re.compile(r"^Version (\d+)\.(\d+)[ \t]*$", re.M), "LICENSE_AR.md": re.compile(r"^الإصدار (\d+)\.(\d+)[ \t]*$", re.M)}


def at(commit, path):
    if not commit or set(commit) == {"0"}:
        return None
    r = subprocess.run(["git", "show", f"{commit}:{path}"], cwd=ROOT, capture_output=True)
    return r.stdout.decode("utf-8").replace("\r\n", "\n") if r.returncode == 0 else None


def version(text, pattern):
    m = pattern.search(text or "")
    return (int(m.group(1)), int(m.group(2))) if m else None


def main():
    before, after = sys.argv[1], sys.argv[2]
    changed, bumped, current = False, False, None
    for path, pattern in FILES.items():
        old, new = at(before, path), at(after, path)
        if old is None or new is None:
            continue
        if version(new, pattern) != version(old, pattern):
            bumped = True
        if pattern.sub("", old) != pattern.sub("", new):
            changed = True
        current = max(filter(None, [current, version(new, pattern)]), default=None)
    if not changed or bumped or current is None:
        return
    nxt = f"{current[0]}.{current[1] + 1}"
    for path, pattern in FILES.items():
        file = ROOT / path
        if not file.exists():
            continue
        text = file.read_text(encoding="utf-8")
        label = "Version" if path == "LICENSE" else "الإصدار"
        file.write_text(pattern.sub(f"{label} {nxt}", text, count=1), encoding="utf-8", newline="")
    print(nxt)


if __name__ == "__main__":
    main()
