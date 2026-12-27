#!/usr/bin/env bash
# Build the portable Windows x64 package from a Linux checkout.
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
cargo build --target "$target" --locked --release --no-default-features

mkdir -p out
stage=$(mktemp -d "$PWD/out/windows.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
dir="$stage/$name"
mkdir -p "$dir/docs"
install -m755 "$CARGO_TARGET_DIR/$target/release/kotya.exe" "$dir/"
install -m644 LICENSE README.md "$dir/"
install -m644 docs/*.png "$dir/docs/"
python3 tools/windows-gtk.py bundle "$deps" "$dir"
(cd "$stage" && zip -qXr "$name.zip" "$name")
mv "$stage/$name.zip" out/
printf 'Built out/%s.zip\n' "$name"
