#!/bin/sh
# Try wfiledialog in a nested KWin with a fake HOME, without touching the real session:
#   tools/nested-test.sh 'tools/portal-call.py open --multiple'
# Installs into the fake HOME (install.sh --no-build --no-restart), starts a private session bus,
# kwin_wayland --virtual and xdg-desktop-portal, then runs each argument as a shell command.
# Fake HOME: $WFD_TEST_HOME (default target/test-home). Logs: $WFD_TEST_HOME/log/.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
th="${WFD_TEST_HOME:-$here/target/test-home}"
mkdir -p "$th/log" "$th/Desktop" "$th/Documents" "$th/Downloads" "$th/Pictures" "$th/Music" "$th/Videos"
[ -f "$th/Documents/notes.txt" ] || {
    echo hello > "$th/Documents/notes.txt"
    echo report > "$th/Documents/report.md"
    mkdir -p "$th/Documents/Projects/wfiledialog"
    cp "$here/w11ui/docs/screenshots/"*.png "$th/Pictures/" 2>/dev/null || true
}
export HOME="$th" XDG_CONFIG_HOME="$th/.config" XDG_DATA_HOME="$th/.local/share" XDG_CACHE_HOME="$th/.cache" XDG_STATE_HOME="$th/.local/state"
(cd "$here" && ./install.sh --no-build --no-restart >/dev/null)
export WAYLAND_DISPLAY=wl-wfd-test XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland KDE_FULL_SESSION=true
unset DISPLAY
export WFD_HERE="$here" WFD_LOG="$th/log"
exec dbus-run-session -- sh -c '
    QT_LOGGING_RULES="kwin_scripting.debug=true;js.debug=true;qml.debug=true" kwin_wayland --virtual --socket "$WAYLAND_DISPLAY" --width 1400 --height 900 >"$WFD_LOG/kwin.log" 2>&1 &
    kwin=$!
    for i in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ] && break; sleep 0.1; done
    dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE HOME XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME ${WFILEDIALOG_TEST:+WFILEDIALOG_TEST} ${WFILEDIALOG_DEBUG:+WFILEDIALOG_DEBUG} 2>/dev/null || true
    /usr/lib/xdg-desktop-portal -v >"$WFD_LOG/portal.log" 2>&1 &
    portal=$!
    sleep 1.5
    cd "$WFD_HERE"
    rc=0
    for c in "$@"; do echo "== $c"; sh -c "$c" || rc=$?; done
    kill $portal $kwin 2>/dev/null
    pkill -f "^$HOME/.local/bin/wfiledialog" 2>/dev/null
    exit $rc
' nested "$@"
