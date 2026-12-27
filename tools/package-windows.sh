#!/usr/bin/env bash
# Build a single Windows x64 executable from a Linux checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
name="kotya-$version-windows-x86_64"
deps="$PWD/target/windows-build/deps"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/windows-build/cargo}"
python3 tools/windows-gtk.py prepare "$deps"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_PATH=''
export PKG_CONFIG_LIBDIR="$deps/mingw64/lib/pkgconfig:$deps/mingw64/share/pkgconfig"
unset PKG_CONFIG_SYSROOT_DIR
build=(cargo build --target "$target" --locked --release --no-default-features)
"${build[@]}" --bin kotya

mkdir -p out
stage=$(mktemp -d "$PWD/out/windows.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
dir="$stage/$name"
mkdir -p "$dir/docs"
install -m755 "$CARGO_TARGET_DIR/$target/release/kotya.exe" "$dir/"
install -m644 LICENSE README.md "$dir/"
install -m644 docs/*.png "$dir/docs/"
python3 tools/windows-gtk.py bundle "$deps" "$dir"
python3 tools/windows-gtk.py pack "$dir" "$stage"
KOTYA_BUNDLE="$stage" "${build[@]}" --features windows-bundle --bin kotya-launcher
launcher="$CARGO_TARGET_DIR/$target/release/kotya-launcher.exe"
python3 tools/windows-gtk.py check-launcher "$deps" "$launcher"
install -m755 "$launcher" "$stage/$name.exe"
mv "$stage/$name.exe" out/
printf 'Built out/%s.exe\n' "$name"
