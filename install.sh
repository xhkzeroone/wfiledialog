#!/bin/sh
# Install wfiledialog for the current user only (nothing outside $HOME):
#   ~/.local/bin/wfiledialog                                   the portal backend and dialog
#   ~/.local/share/dbus-1/services/org.freedesktop.impl.portal.desktop.wfiledialog.service
#   ~/.local/share/xdg-desktop-portal/portals/wfiledialog.portal
#   ~/.config/xdg-desktop-portal/kde-portals.conf              FileChooser=wfiledialog, the rest stays KDE
#   ~/.local/share/applications/wfiledialog.desktop + icon      (hidden) so docks show its icon
# then restarts xdg-desktop-portal so apps get the new dialog at once.
#
# Usage: ./install.sh [--uninstall] [--no-build] [--no-restart]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
config="${XDG_CONFIG_HOME:-$HOME/.config}"
name=org.freedesktop.impl.portal.desktop.wfiledialog
service="$data/dbus-1/services/$name.service"
portal="$data/xdg-desktop-portal/portals/wfiledialog.portal"
conf="$config/xdg-desktop-portal/kde-portals.conf"
backup="$conf.wfiledialog-backup"
desktop="$data/applications/wfiledialog.desktop"
icon="$data/icons/hicolor/scalable/apps/wfiledialog.svg"
icon16="$data/icons/hicolor/16x16/apps/wfiledialog.svg"
created="# created by wfiledialog install.sh"
added="# added by wfiledialog install.sh"
line="org.freedesktop.impl.portal.FileChooser=wfiledialog"

uninstall=0 build=1 restart=1
for a in "$@"; do
    case "$a" in
        --uninstall) uninstall=1 ;;
        --no-build) build=0 ;;
        --no-restart) restart=0 ;;
        *) echo "usage: $0 [--uninstall] [--no-build] [--no-restart]" >&2; exit 2 ;;
    esac
done

refresh_caches() {
    command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$data/icons/hicolor" 2>/dev/null || true
    command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" 2>/dev/null || true
}

restart_portal() {
    [ "$restart" = 1 ] || return 0
    # the running backend (if any) quits, D-Bus starts the new one on the next request
    pkill -x wfiledialog 2>/dev/null || true
    if command -v systemctl >/dev/null && systemctl --user is-active -q xdg-desktop-portal.service 2>/dev/null; then
        systemctl --user restart xdg-desktop-portal.service && echo "Restarted xdg-desktop-portal"
    fi
}

if [ "$uninstall" = 1 ]; then
    if [ -f "$conf" ] && grep -qxF "$created" "$conf"; then
        rm -f "$conf"
    elif [ -f "$backup" ]; then
        mv -f "$backup" "$conf"
    elif [ -f "$conf" ]; then
        tmp="$conf.tmp.$$"
        grep -vxF -e "$added" -e "$line" "$conf" > "$tmp" || true
        mv -f "$tmp" "$conf"
    fi
    rm -f "$service" "$portal" "$bin/wfiledialog" "$desktop" "$icon" "$icon16"
    refresh_caches
    restart_portal
    echo "Uninstalled wfiledialog: file dialogs go back to KDE"
    exit 0
fi

cd "$here"
if [ "$build" = 1 ]; then
    cargo build --release
fi
mkdir -p "$bin" "$(dirname "$service")" "$(dirname "$portal")" "$(dirname "$conf")"
install -m 755 target/release/wfiledialog "$bin/wfiledialog"
install -m 644 data/wfiledialog.portal "$portal"
printf '[D-BUS Service]\nName=%s\nExec=%s --service\n' "$name" "$bin/wfiledialog" > "$service"
chmod 644 "$service"
# the dialog's window has app_id wfiledialog: docks look up this desktop file / icon by it
mkdir -p "$(dirname "$desktop")" "$(dirname "$icon")" "$(dirname "$icon16")"
sed "s|^Exec=wfiledialog|Exec=$bin/wfiledialog|" assets/wfiledialog.desktop > "$desktop"
chmod 644 "$desktop"
install -m 644 assets/wfiledialog.svg "$icon"
install -m 644 assets/wfiledialog-16.svg "$icon16"
refresh_caches

# kde-portals.conf in ~/.config replaces the system one, so it keeps the system entries
# (default=kde, Settings, Secret…) and only adds FileChooser=wfiledialog.
if [ ! -f "$conf" ]; then
    {
        echo "$created"
        if [ -f /usr/share/xdg-desktop-portal/kde-portals.conf ]; then
            grep -v -e '^org\.freedesktop\.impl\.portal\.FileChooser=' /usr/share/xdg-desktop-portal/kde-portals.conf
        else
            printf '[preferred]\ndefault=kde\n'
        fi
    } > "$conf.tmp.$$"
    awk -v a="$added" -v l="$line" '{print} /^\[preferred\]$/ && !done {print a; print l; done=1}' "$conf.tmp.$$" > "$conf"
    rm -f "$conf.tmp.$$"
elif ! grep -qxF "$line" "$conf"; then
    [ -f "$backup" ] || cp -p "$conf" "$backup"
    tmp="$conf.tmp.$$"
    if grep -qx '\[preferred\]' "$conf"; then
        grep -v '^org\.freedesktop\.impl\.portal\.FileChooser=' "$conf" |
            awk -v a="$added" -v l="$line" '{print} /^\[preferred\]$/ && !done {print a; print l; done=1}' > "$tmp"
    else
        { cat "$conf"; printf '\n[preferred]\n%s\n%s\n' "$added" "$line"; } > "$tmp"
    fi
    mv -f "$tmp" "$conf"
fi
restart_portal
echo "Installed: $bin/wfiledialog (portal FileChooser backend)"
echo "Undo with: $0 --uninstall"
