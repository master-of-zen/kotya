#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
dir="out/kotya-$version-linux-$(uname -m)"
mkdir -p "$dir"
install -m755 target/release/kotya packaging/install.sh "$dir"
install -m644 packaging/org.kotya.Cursor.* LICENSE README.md "$dir"
mkdir -p "$dir/docs"
install -m644 docs/*.png "$dir/docs"
tar -C out -czf "$dir.tar.gz" "$(basename "$dir")"
printf 'Built %s.tar.gz\n' "$dir"
