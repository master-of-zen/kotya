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
wait_for_mode(){
    local status
    for _ in {1..50}; do
        kill -0 "$pid"
        status=$("$KOTYA_BIN" --status)
        if [[ $status == *"$1"* ]]; then
            echo "$status"
            return 0
        fi
        sleep .12
    done
    echo "Expected $1 in the original process. Last status was $status" >&2
    return 1
}
kwin_script(){
    qdbus6 org.kde.KWin /Scripting "org.kde.kwin.Scripting.$1" org.kotya.pointer
}
for round in 1 2; do
    movement=Pull
    face=Classic
    if [[ $round == 2 ]]; then
        movement=Chase
        face=Starry
        mkdir -p "$XDG_CONFIG_HOME/kotya"
        printf '%s\n' '{"movement":"Chase","gap":25,"face":"Starry"}' > "$XDG_CONFIG_HOME/kotya/settings.json"
    fi
    "$KOTYA_BIN" &
    pid=$!
    sleep .7
    wait_for_mode 'Cat cursor'
    check_mode "$movement · Midnight · $face"
    if [[ $XDG_SESSION_TYPE == wayland && $round == 1 ]]; then
        # Let the pointer lease expire and the last reply go stale. The
        # original bridge should still work after a fresh heartbeat.
        kill -STOP "$pid"
        sleep 4
        kill -CONT "$pid"
        sleep .3
        wait_for_mode 'Cat cursor'
        [[ $(kwin_script isScriptLoaded) == true ]]
        # A real disconnect needs a new bridge, even with no user input.
        [[ $(kwin_script unloadScript) == true ]]
        wait_for_mode 'Desktop offline'
        wait_for_mode 'Cat cursor'
        [[ $(kwin_script isScriptLoaded) == true ]]
        check_mode "$movement · Midnight · $face"
    fi
    if [[ $XDG_SESSION_TYPE == x11 ]]; then
        if [[ $movement == Chase ]]; then
            xdotool mousemove 80 820
            sleep .15
            check_mode 'Run'
            for _ in {1..16}; do
                status=$("$KOTYA_BIN" --status)
                [[ $status == *Pounce ]] && break
                sleep .05
            done
            echo "$status"
            [[ $status == *Pounce ]]
            sleep .5
            check_mode 'Idle'
            xdotool mousemove 1050 720
            sleep 1.45
        fi
        xdotool mousemove 1050 720; sleep .12
        # Queue motion and a press in the same frame, then drag from that spot.
        kill -STOP "$pid"
        sleep .05
        xdotool mousemove 1160 810 mousedown 1 || { kill -CONT "$pid"; exit 1; }
        kill -CONT "$pid"
        sleep .45
        check_mode 'Left paw'
        xdotool mousemove 1180 810
        sleep .12
        check_mode 'Drag yarn'
        xdotool mouseup 1 mousemove 1050 720
        sleep .45
        xdotool click --delay 0 1
        sleep .07
        check_mode 'Left paw'
        sleep .35
        xdotool mousedown 1
        sleep .45
        check_mode 'Left paw'
        xdotool mouseup 1
        xdotool mousedown 3
        sleep .45
        check_mode 'Right paw'
        xdotool mouseup 3
        xdotool mousedown 2
        sleep .45
        check_mode 'Both paws'
        xdotool mouseup 2
        sleep .25
        check_mode 'Idle'
        xdotool mousedown 1 mousemove 1110 640
        sleep .15
        check_mode 'Drag yarn'
        xdotool mouseup 1
        xdotool click 4
        check_mode 'Roll'
        if [[ $movement == Chase ]]; then
            # Tune both modes. The Chase slider is inactive while in Pull.
            win=$(xdotool search --onlyvisible --name '^Kotya$' | head -n1)
            xdotool mousemove --window "$win" 570 377 click 1 key Home
            xdotool mousemove --window "$win" 735 377 click 1 key End
            xdotool mousemove --window "$win" 670 316 click 1
            check_mode 'Pull'
            xdotool mousemove --window "$win" 585 377 click 1 key End
            xdotool mousemove --window "$win" 670 377 click 1
            xdotool mousemove --window "$win" 737 316 click 1
            check_mode 'Chase'
            xdotool mousemove --window "$win" 726 126 click 1
            xdotool mousemove --window "$win" 627 255 click 1
            check_mode 'Starry · Paw'
            xdotool mousemove --window "$win" 751 436 click 1 key End
            xdotool mousemove --window "$win" 633 534 click 1
            sleep .25
            check_mode 'Starry · System'
            xdotool mousemove --window "$win" 658 435 click 1
            xdotool mousemove --window "$win" 633 534 click 1
            sleep .25
            check_mode 'Starry · Paw'
            xdotool mousemove 1050 720
            sleep .4
            config="$XDG_CONFIG_HOME/kotya/settings.json"
            grep -q '"pull_turn_speed": 100.0' "$config"
            grep -q '"chase_turn_speed": 10.0' "$config"
            grep -q '"chase_speed": 200.0' "$config"
            grep -q '"cursor_size": 200.0' "$config"
        fi
    fi
    # While in the playground, pressing a second button must not lose
    # the first release. Dragging outside must restore desktop tracking.
    if [[ $XDG_SESSION_TYPE == x11 && $movement == Pull ]]; then
        win=$(xdotool search --onlyvisible --name '^Kotya$' | head -n1)
        xdotool mousemove --window "$win" 205 208
        sleep .2
        check_mode 'Playground'
        xdotool mousedown 1 mousedown 3
        sleep .15
        check_mode 'Both paws'
        xdotool mouseup 3
        sleep .15
        check_mode 'Left paw'
        xdotool mouseup 1
        sleep .45
        check_mode 'Idle'
        xdotool mousedown 1 mousemove --window "$win" 285 208
        sleep .2
        check_mode 'Drag yarn'
        xdotool mousemove 1000 720
        sleep .2
        check_mode 'Cat cursor'
        xdotool search --onlyvisible --name '^Kotya Marker$' >/dev/null
        xdotool mouseup 1
    fi
    if [[ $XDG_SESSION_TYPE == x11 && $round == 1 ]]; then
        # Stop the compositor, then pause during retry. Restoring the
        # compositor must not turn the cat on behind the user's back.
        kill "$server"
        wait "$server" || true
        wait_for_mode 'Desktop offline'
        "$KOTYA_BIN" --pause
        xcompmgr -n &
        server=$!
        sleep .8
    else
        "$KOTYA_BIN" --pause
        sleep .35
    fi
    check_mode 'Paused'
    "$KOTYA_BIN" --resume
    wait_for_mode 'Cat cursor'
    "$KOTYA_BIN" --quit
    wait "$pid"
    if [[ $XDG_SESSION_TYPE == wayland ]]; then
        [[ $(qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.isScriptLoaded org.kotya.pointer) == false ]]
    fi
done
if [[ $XDG_SESSION_TYPE == x11 ]]; then
    # Preview has its own track and must not save changes to desktop settings.
    cp "$XDG_CONFIG_HOME/kotya/settings.json" "$HOME/settings.before"
    "$KOTYA_BIN" --preview &
    pid=$!
    sleep .9
    win=$(xdotool search --onlyvisible --name '^Kotya$' | head -n1)
    [[ $("$KOTYA_BIN" --preview --status) == *"Starry · Paw"* ]]
    xdotool mousemove --window "$win" 658 435 click 1 key Home
    xdotool mousemove --window "$win" 551 377 click 1
    xdotool mousemove --window "$win" 680 377 click 1
    xdotool mousemove --window "$win" 720 126 click 1
    for entry in '524 179 Dot' '624 179 Arrow' '727 179 Ring' '524 258 Crosshair' '624 258 Paw' '728 258 Heart'; do
        read -r x y style <<< "$entry"
        xdotool mousemove --window "$win" "$x" "$y" click 1
        [[ $("$KOTYA_BIN" --preview --status) == *"Starry · $style"* ]]
    done
    # The face and coat choices are independent and preview-only.
    xdotool mousemove --window "$win" 620 125 click 1
    xdotool mousemove --window "$win" 543 256 click 1
    [[ $("$KOTYA_BIN" --preview --status) == *"Midnight · Cheeky"* ]]
    xdotool mousemove --window "$win" 728 256 click 1
    [[ $("$KOTYA_BIN" --preview --status) == *"Midnight · Simple"* ]]
    xdotool mousemove --window "$win" 558 125 click 1
    xdotool mousemove --window "$win" 635 178 click 1
    [[ $("$KOTYA_BIN" --preview --status) == *"Ginger · Simple · Heart"* ]]
    xdotool mousemove --window "$win" 240 227
    sleep .45
    xdotool mousedown 3
    sleep .4
    [[ $("$KOTYA_BIN" --preview --status) == *"Right paw" ]]
    xdotool mouseup 3
    xdotool click --delay 0 2
    sleep .09
    [[ $("$KOTYA_BIN" --preview --status) == *"Both paws" ]]
    "$KOTYA_BIN" --preview --pause
    "$KOTYA_BIN" --preview --quit
    wait "$pid"
    cmp "$HOME/settings.before" "$XDG_CONFIG_HOME/kotya/settings.json"
fi
SESSION
