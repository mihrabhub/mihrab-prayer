#!/usr/bin/env python3
"""Apple packages made without a Mac: assemble the Swift XCFramework, and check cross-compiled Apple binaries.

  python3 scripts/apple.py xcframework OUT.xcframework --headers DIR ios=LIB.a ios-simulator=LIB.a macos=LIB.a
  python3 scripts/apple.py check PLATFORM FILE...      (PLATFORM: macos, ios or ios-simulator; FILE: .dylib .so .a .whl)

`check` fails unless every Mach-O image is arm64 for that platform and, for a linked library, uses nothing but
system libraries and carries a code signature that matches its contents (arm64 macOS refuses to load it otherwise).
"""
import hashlib
import plistlib
import shutil
import struct
import sys
import zipfile
from pathlib import Path

PLATFORMS = {"macos": 1, "ios": 2, "ios-simulator": 7}
SLICES = {
    "ios": ("ios-arm64", "ios", None),
    "ios-simulator": ("ios-arm64-simulator", "ios", "simulator"),
    "macos": ("macos-arm64", "macos", None),
}


def fail(msg):
    sys.exit(f"::error::{msg}")


def xcframework(out, headers, libs):
    shutil.rmtree(out, ignore_errors=True)
    entries = []
    for kind, lib in libs:
        ident, platform, variant = SLICES[kind]
        folder = out / ident
        (folder / "Headers").mkdir(parents=True)
        shutil.copy(lib, folder / lib.name)
        for h in headers.glob("*.h"):
            shutil.copy(h, folder / "Headers" / h.name)
        # Clang only finds a module map under this name.
        maps = list(headers.glob("*.modulemap"))
        if len(maps) != 1:
            fail(f"expected one module map in {headers}, found {len(maps)}")
        shutil.copy(maps[0], folder / "Headers" / "module.modulemap")
        entry = {
            "BinaryPath": lib.name,
            "HeadersPath": "Headers",
            "LibraryIdentifier": ident,
            "LibraryPath": lib.name,
            "SupportedArchitectures": ["arm64"],
            "SupportedPlatform": platform,
        }
        if variant:
            entry["SupportedPlatformVariant"] = variant
        entries.append(entry)
    info = {"AvailableLibraries": entries, "CFBundlePackageType": "XFWK", "XCFrameworkFormatVersion": "1.0"}
    (out / "Info.plist").write_bytes(plistlib.dumps(info))
    print(f"{out.name}: {', '.join(e['LibraryIdentifier'] for e in entries)}")


def images(name, data):
    """Yield (name, bytes) for each Mach-O image in a library, static archive or wheel."""
    if name.endswith(".whl"):
        with zipfile.ZipFile(name) as z:
            for n in z.namelist():
                if n.endswith((".so", ".dylib")):
                    yield n, z.read(n)
    elif data[:8] == b"!<arch>\n":
        pos = 8
        while pos + 60 <= len(data):
            head = data[pos:pos + 60]
            size, label, start = int(head[48:58]), head[:16].decode().strip(), pos + 60
            body = data[start:start + size]
            if label.startswith("#1/"):
                body = body[int(label[3:]):]
            if body[:4] == b"\xcf\xfa\xed\xfe":
                yield f"{name}({label})", body
            pos = start + size + size % 2
    else:
        yield name, data


def check_signature(name, data, off):
    magic, _, count = struct.unpack_from(">III", data, off)
    if magic != 0xFADE0CC0:
        fail(f"{name}: bad signature block")
    for i in range(count):
        kind, rel = struct.unpack_from(">II", data, off + 12 + 8 * i)
        if kind != 0:
            continue
        cd = off + rel
        hash_off = struct.unpack_from(">I", data, cd + 16)[0]
        slots, limit = struct.unpack_from(">II", data, cd + 28)
        hash_size, hash_type, _, page_bits = struct.unpack_from("BBBB", data, cd + 36)
        if (hash_size, hash_type) != (32, 2):
            fail(f"{name}: signature is not SHA-256")
        page = 1 << page_bits
        for s in range(slots):
            want = data[cd + hash_off + 32 * s:cd + hash_off + 32 * (s + 1)]
            if hashlib.sha256(data[s * page:min((s + 1) * page, limit)]).digest() != want:
                fail(f"{name}: signature does not match the contents (page {s})")
        return slots
    fail(f"{name}: no code directory")


def check(platform, files):
    for file in files:
        count = 0
        for name, data in images(str(file), file.read_bytes()):
            magic, cpu, _, filetype, ncmds = struct.unpack_from("<IIIII", data)
            if magic != 0xFEEDFACF or cpu != 0x0100000C:
                fail(f"{name}: not an arm64 Mach-O file")
            pos, target, signed, libs = 32, None, None, []
            for _ in range(ncmds):
                cmd, size = struct.unpack_from("<II", data, pos)
                if cmd == 0x32:  # LC_BUILD_VERSION
                    target = struct.unpack_from("<I", data, pos + 8)[0]
                elif cmd == 0x1D:  # LC_CODE_SIGNATURE
                    signed = check_signature(name, data, struct.unpack_from("<I", data, pos + 8)[0])
                elif cmd in (0xC, 0x80000018):  # LC_LOAD_DYLIB, LC_LOAD_WEAK_DYLIB
                    at = pos + struct.unpack_from("<I", data, pos + 8)[0]
                    libs.append(data[at:data.index(b"\0", at)].decode())
                pos += size
            if target is not None and target != PLATFORMS[platform]:
                fail(f"{name}: built for platform {target}, not {platform}")
            if filetype != 1:  # linked image, not an object file
                if target is None or signed is None:
                    fail(f"{name}: no platform or no code signature")
                foreign = [x for x in libs if not x.startswith(("/usr/lib/", "/System/"))]
                if foreign:
                    fail(f"{name}: depends on {foreign}")
                print(f"{name}: arm64 {platform}, signature valid ({signed} pages), uses {', '.join(libs)}")
            count += 1
        if not count:
            fail(f"{file}: no Mach-O image inside")
        print(f"{file.name}: {count} image(s) checked for {platform}")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["xcframework"] and len(a) > 4 and a[2] == "--headers":
        xcframework(Path(a[1]), Path(a[3]), [(k, Path(p)) for k, p in (x.split("=", 1) for x in a[4:])])
    elif a[:1] == ["check"] and len(a) > 2 and a[1] in PLATFORMS:
        check(a[1], [Path(p) for p in a[2:]])
    else:
        sys.exit(__doc__)
