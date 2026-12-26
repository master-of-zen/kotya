#!/usr/bin/env bash
# Run in a disposable home and desktop. Never send test input to the user's display.
set -euo pipefail
cd "$(dirname "$0")/.."
export KOTYA_BIN="${KOTYA_BIN:-$PWD/target/release/kotya}"
test -x "$KOTYA_BIN" || { echo 'Build with cargo build --release first.' >&2; exit 1; }
case "${1:-}" in
    plasma|x11) backend="$1" ;;
    *) echo 'Usage: tests/desktop.sh plasma|x11' >&2; exit 2 ;;
esac
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
unset WAYLAND_DISPLAY DISPLAY SESSION_MANAGER KDE_FULL_SESSION DBUS_SESSION_BUS_ADDRESS
export HOME="$work/home" XDG_RUNTIME_DIR="$work/runtime"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_CACHE_HOME="$HOME/.cache"
export PULSE_SERVER="unix:$XDG_RUNTIME_DIR/no-audio" GTK_A11Y=none GSK_RENDERER=cairo
if [[ $backend == plasma ]]; then
    export XDG_SESSION_TYPE=wayland GDK_BACKEND=wayland
else
    export XDG_SESSION_TYPE=x11 GDK_BACKEND=x11
fi
xvfb-run -a -s '-screen 0 1280x960x24' dbus-run-session -- bash -eu <<'SESSION'
if [[ $XDG_SESSION_TYPE == wayland ]]; then
    kwin_wayland --virtual --no-kactivities --no-global-shortcuts --no-lockscreen \
        --width 1200 --height 900 --socket kotya-test &
    server=$!
    export WAYLAND_DISPLAY=kotya-test
    for _ in {1..60}; do
        [[ -S $XDG_RUNTIME_DIR/kotya-test ]] && qdbus6 org.kde.KWin /Scripting >/dev/null 2>&1 && break
        sleep .1
    done
else
    xcompmgr -n &
    server=$!
    xdotool mousemove 1050 720
fi
trap 'kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT
sleep .3
check_mode(){
    local status
    status=$("$KOTYA_BIN" --status)
    echo "$status"
    [[ $status == *"$1"* ]]
}
for round in 1 2; do
    movement=Pull
    if [[ $round == 2 ]]; then
        movement=Chase
        mkdir -p "$XDG_CONFIG_HOME/kotya"
        printf '%s\n' '{"movement":"Chase","gap":25}' > "$XDG_CONFIG_HOME/kotya/settings.json"
    fi
    "$KOTYA_BIN" &
    pid=$!
    sleep 1.4
    check_mode 'Cat cursor'
    check_mode "$movement"
    if [[ $XDG_SESSION_TYPE == x11 ]]; then
        if [[ $movement == Chase ]]; then
            xdotool mousemove 80 820
            sleep .15
            check_mode 'Run'
            sleep 1.35
            check_mode 'Idle'
            xdotool mousemove 1050 720
            sleep 1.45
        fi
        xdotool mousemove 1050 720; sleep .12
        xdotool mousedown 1
        sleep .45
        check_mode 'Left paw'
        xdotool mouseup 1
        xdotool mousedown 3
        sleep .45
        check_mode 'Right paw'
        xdotool mouseup 3
        xdotool mousedown 1 mousemove 1110 640
        sleep .15
        check_mode 'Drag yarn'
        xdotool mouseup 1
        xdotool click 4
        check_mode 'Roll'
    fi
    "$KOTYA_BIN" --pause
    sleep .35
    check_mode 'Paused'
    "$KOTYA_BIN" --resume
    sleep .45
    check_mode 'Cat cursor'
    "$KOTYA_BIN" --quit
    wait "$pid"
    if [[ $XDG_SESSION_TYPE == wayland ]]; then
        [[ $(qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.isScriptLoaded org.kotya.pointer) == false ]]
    fi
done
SESSION
