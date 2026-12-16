#!/usr/bin/env python3
"""One source of truth for the license: LICENSE and LICENSE_AR.md at the repository root.

  python scripts/license.py gate            fail if the repository holds any other copy, or a manifest points elsewhere
  python scripts/license.py sync DIR...     copy both files into each package directory before it is built
  python scripts/license.py verify FILE...  fail unless each built package (.crate .tgz .tar.gz .whl .zip) or folder
                                            carries a LICENSE identical to the root one

Every release job runs sync before packaging and verify before uploading, so no package can ship without the
license or with an old copy of it.
"""
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILES = ("LICENSE", "LICENSE_AR.md")


def digest(data: bytes) -> str:
    # Line endings do not change the text: a checkout on Windows must not fail the check.
    return hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()


TRUTH = {name: digest((ROOT / name).read_bytes()) for name in FILES}


def fail(msg: str) -> None:
    print(f"::error::{msg}")
    sys.exit(1)


def gate() -> None:
    tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    extra = [p for p in tracked if re.fullmatch(r"(?i)licen[cs]e([._-].*)?(\.(md|txt))?", Path(p).name) and not p.endswith(".py") and p not in FILES]
    if extra:
        fail(f"license copies must not be committed, the root files are the only source: {', '.join(extra)}")

    # Every manifest must name the license file that sync puts next to it.
    rules = {
        "Cargo.toml": r'^license-file\s*=\s*"LICENSE"\s*$',
        "bindings/mobile/Cargo.toml": r'^license-file\s*=\s*"\.\./\.\./LICENSE"\s*$',
        "bindings/python/Cargo.toml": r'^license-file\s*=\s*"LICENSE"\s*$',
        "bindings/wasm/Cargo.toml": r'^license-file\s*=\s*"LICENSE"\s*$',
        "bindings/python/pyproject.toml": r'^license-files\s*=\s*\["LICENSE",\s*"LICENSE_AR\.md"\]\s*$',
    }
    for path, pattern in rules.items():
        if not re.search(pattern, (ROOT / path).read_text(encoding="utf-8"), re.M):
            fail(f"{path}: license field must match {pattern}")
    pkg = json.loads((ROOT / "bindings/wasm/package.json").read_text(encoding="utf-8"))
    if pkg.get("license") != "SEE LICENSE IN LICENSE":
        fail('bindings/wasm/package.json: "license" must be "SEE LICENSE IN LICENSE"')

    # One version everywhere, so a release never mixes license texts across versions.
    versions = {
        "Cargo.toml": re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1],
        "bindings/python/pyproject.toml": re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "bindings/python/pyproject.toml").read_text(encoding="utf-8"), re.M)[1],
        "bindings/wasm/package.json": pkg["version"],
        "bindings/dart/pubspec.yaml": re.search(r"^version:\s*(\S+)", (ROOT / "bindings/dart/pubspec.yaml").read_text(encoding="utf-8"), re.M)[1],
    }
    for sub in ("mobile", "python", "wasm"):
        text = (ROOT / f"bindings/{sub}/Cargo.toml").read_text(encoding="utf-8")
        versions[f"bindings/{sub}/Cargo.toml"] = re.search(r'^version\s*=\s*"([^"]+)"', text, re.M)[1]
    if len(set(versions.values())) != 1:
        fail("versions differ: " + ", ".join(f"{k}={v}" for k, v in versions.items()))
    print(f"license gate passed: one license source, version {next(iter(versions.values()))} everywhere")


def sync(dirs) -> None:
    for d in dirs:
        target = ROOT / d
        for name in FILES:
            (target / name).write_bytes((ROOT / name).read_bytes())
        print(f"license copied into {d}")


def members(path: Path):
    """Yield (name, bytes) for every file inside a built package."""
    if path.is_dir():
        for p in path.rglob("*"):
            if p.is_file():
                yield p.relative_to(path).as_posix(), p.read_bytes()
    elif path.suffix in (".whl", ".zip"):
        with zipfile.ZipFile(path) as z:
            for n in z.namelist():
                if not n.endswith("/"):
                    yield n, z.read(n)
    else:  # .crate, .tgz, .tar.gz
        with tarfile.open(path, "r:gz") as t:
            for m in t.getmembers():
                if m.isfile():
                    yield m.name, t.extractfile(m).read()


def verify(paths) -> None:
    for raw in paths:
        path = Path(raw)
        found = {}
        for name, data in members(path):
            base = name.rsplit("/", 1)[-1]
            if base in FILES:
                found.setdefault(base, []).append((name, digest(data)))
        if "LICENSE" not in found:
            fail(f"{path.name}: no LICENSE inside the package")
        for base, entries in found.items():
            for name, h in entries:
                if h != TRUTH[base]:
                    fail(f"{path.name}: {name} differs from the root {base}")
        print(f"{path.name}: license present and identical ({', '.join(sorted(found))})")


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "gate":
        gate()
    elif cmd == "sync" and args:
        sync(args)
    elif cmd == "verify" and args:
        verify(args)
    else:
        sys.exit(__doc__)
