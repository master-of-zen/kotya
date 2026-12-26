#!/bin/sh
# Installs just the current user's launcher, icon and executable.
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$share/applications/org.kotya.Cursor.desktop"
icon="$share/icons/hicolor/scalable/apps/org.kotya.Cursor.svg"
if [ "${1:-}" = "--remove" ]; then
    rm -f -- "$bin/kotya" "$desktop" "$icon"
    printf '%s\n' "Removed Kotya. Your preferences are still in ${XDG_CONFIG_HOME:-$HOME/.config}/kotya."
    exit
fi
if [ -f ./kotya ]; then
    src=./kotya
else
    src=../target/release/kotya
fi
if [ ! -x "$src" ]; then
    echo "Run cargo build --locked --release first." >&2
    exit 1
fi
install -Dm755 "$src" "$bin/kotya"
install -Dm644 org.kotya.Cursor.svg "$icon"
install -Dm644 org.kotya.Cursor.desktop "$desktop"
# A desktop session need not have ~/.local/bin in its PATH.
escaped=$(printf %s "$bin/kotya" | sed 's/[\\\&|]/\\&/g')
sed -i "s|^Exec=kotya|Exec=\"$escaped\"|" "$desktop"
printf '%s\n' "Installed $bin/kotya. Open Kotya from your application menu."
