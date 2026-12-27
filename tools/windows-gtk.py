#!/usr/bin/env python3
"""Cross-build against MSYS2 MINGW64 and stage a portable Windows GTK runtime.

Run prepare DEPS, then build with PKG_CONFIG_ALLOW_CROSS=1, PKG_CONFIG_PATH=''
and PKG_CONFIG_LIBDIR=DEPS/mingw64/lib/pkgconfig:DEPS/mingw64/share/pkgconfig
using an absolute DEPS path. Run bundle DEPS DIST with kotya.exe in DIST,
then pack DIST OUTPUT to generate the two launcher resources.
Requires Python 3.9+, curl, bsdtar, GNU objdump and glib-compile-schemas.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

LOCK = Path(__file__).with_suffix(".lock")
REPO = "https://repo.msys2.org/mingw/mingw64/"
PIXBUF = Path("lib/gdk-pixbuf-2.0/2.10.0")
# Relative records generated with the pinned gdk-pixbuf-query-loaders.exe.
LOADERS = r'''"lib\\gdk-pixbuf-2.0\\2.10.0\\loaders\\libpixbufloader-ico.dll"
"ico" 5 "gdk-pixbuf" "Windows icon" "LGPL"
"image/x-icon" "image/x-ico" "image/x-win-bitmap" "image/vnd.microsoft.icon" "application/ico" "image/ico" "image/icon" "text/ico" ""
"ico" "cur" ""
"  \001   " "zz znz" 100
"  \002   " "zz znz" 100

"lib\\gdk-pixbuf-2.0\\2.10.0\\loaders\\libpixbufloader-png.dll"
"png" 5 "gdk-pixbuf" "PNG" "LGPL"
"image/png" ""
"png" ""
"\211PNG\r\n\032\n" "" 100

"lib\\gdk-pixbuf-2.0\\2.10.0\\loaders\\pixbufloader_svg.dll"
"svg" 6 "gdk-pixbuf" "Scalable Vector Graphics" "LGPL"
"image/svg+xml" "image/svg" "image/svg-xml" "image/vnd.adobe.svg+xml" "text/xml-svg" "image/svg+xml-compressed" ""
"svg" "svgz" "svg.gz" ""
" <svg" "*    " 100
" <!DOCTYPE svg" "*             " 100

'''

# Only system imports may be omitted from the portable DLL set.
WINDOWS = set("""
    advapi32 bcrypt bcryptprimitives cfgmgr32 combase comctl32 comdlg32 crypt32 dnsapi
    dwmapi dwrite gdi32 gdiplus hid imm32 iphlpapi kernel32 msimg32 msvcrt
    ntdll ole32 oleaut32 opengl32 propsys rpcrt4 setupapi shcore shell32 shlwapi user32
    userenv usp10 uxtheme version winmm winspool ws2_32
""".split())


def prepare(deps):
    cache = deps / "packages"
    cache.mkdir(parents=True, exist_ok=True)

    def download(line):
        checksum, name, _source = line.split()
        path = cache / name
        candidate = path if path.is_file() else path.with_suffix(".part")
        if candidate != path:
            print("Fetching", name, flush=True)
            subprocess.run(["curl", "-fsSL", "--retry", "3", "--proto", "=https",
                            "-o", candidate, REPO + name], check=True)
        if hashlib.sha256(candidate.read_bytes()).hexdigest() != checksum:
            raise SystemExit(f"SHA256 mismatch in {candidate}")
        if candidate != path:
            candidate.replace(path)
        return path

    with ThreadPoolExecutor(6) as pool:
        for archive in pool.map(download, LOCK.read_text().splitlines()):
            subprocess.run(["bsdtar", "-xf", archive, "-C", deps, "mingw64"], check=True)

    prefix = deps / "mingw64"
    for pc in prefix.glob("*/pkgconfig/*.pc"):
        # Some MSYS2 packages hard-code libdir and includedir as well as prefix.
        pc.write_text(re.sub(r"(?<![\w/])/mingw64(?=/|$)", lambda _: str(prefix),
                             pc.read_text(), flags=re.MULTILINE))


def dlls(prefix, roots):
    available = {f.name.lower(): f for f in (prefix / "bin").glob("*.dll")}
    seen = set()
    while roots:
        path = roots.pop()
        if path in seen:
            continue
        seen.add(path)
        output = subprocess.check_output(
            ["objdump", "-p", path], text=True, errors="replace", env=dict(os.environ, LC_ALL="C")
        )
        for name in re.findall(r"dll name:\s*(\S+)", output.lower()):
            if name in available:
                roots.append(available[name])
            elif Path(name).stem not in WINDOWS and not name.startswith("api-ms-win-"):
                raise SystemExit(f"Missing {name} imported by {path.name}")
    return {f for f in seen if f.parent == prefix / "bin"}


def bundle(deps, dist):
    prefix = deps / "mingw64"
    dist.mkdir(parents=True, exist_ok=True)
    roots = [prefix / "bin/libgtk-4-1.dll", *dist.glob("*.exe")]
    loaders = dist / PIXBUF / "loaders"
    loaders.mkdir(parents=True, exist_ok=True)
    for name in re.findall(r'([\w-]+\.dll)"', LOADERS):
        loader = prefix / PIXBUF / "loaders" / name
        shutil.copy2(loader, loaders)
        roots.append(loader)
    (dist / PIXBUF / "loaders.cache").write_text(LOADERS)
    libraries = dlls(prefix, roots)
    for path in libraries:
        shutil.copy2(path, dist)
    for folder in ["etc/fonts", "share/icons", "share/libthai", "share/licenses"]:
        shutil.copytree(prefix / folder, dist / folder, dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns("cursors"))
    shutil.copy2(LOCK, dist / "share/licenses/MSYS2-SOURCES.txt")

    schemas = Path("share/glib-2.0/schemas")
    (dist / schemas).mkdir(parents=True, exist_ok=True)
    subprocess.run(["glib-compile-schemas", "--strict", "--targetdir", dist / schemas,
                    prefix / schemas], check=True)
    print(f"Staged {len(libraries)} GTK runtime DLLs in {dist}")


def pack(dist, output):
    """Store files consecutively in one zlib stream, indexed by the embedded manifest."""
    manifest = []
    encoder = zlib.compressobj(level=9)
    with (output / "runtime.zlib").open("wb") as stream:
        for path in sorted(dist.rglob("*")):
            if path.is_file():
                data = path.read_bytes()
                manifest.append({
                    "path": path.relative_to(dist).as_posix(),
                    "size": len(data),
                    "sha256": list(hashlib.sha256(data).digest()),
                })
                stream.write(encoder.compress(data))
        stream.write(encoder.flush())
    (output / "manifest.json").write_text(json.dumps(manifest, separators=(",", ":")))
    print(f"Packed {len(manifest)} files for the Windows launcher")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("prepare").add_argument("deps", type=Path)
    stage = modes.add_parser("bundle")
    stage.add_argument("deps", type=Path)
    stage.add_argument("dist", type=Path)
    packer = modes.add_parser("pack")
    packer.add_argument("dist", type=Path)
    packer.add_argument("output", type=Path)
    check = modes.add_parser("check-launcher")
    check.add_argument("deps", type=Path)
    check.add_argument("executable", type=Path)
    args = parser.parse_args()
    if args.mode == "prepare":
        prepare(args.deps.resolve())
    elif args.mode == "bundle":
        bundle(args.deps.resolve(), args.dist.resolve())
    elif args.mode == "pack":
        pack(args.dist.resolve(), args.output.resolve())
    elif dlls(args.deps.resolve() / "mingw64", [args.executable.resolve()]):
        raise SystemExit("The launcher must depend only on Windows system DLLs")
