#!/bin/sh
# Installs, updates or removes the BoomBoom relay server on Linux with systemd, such as Debian and Ubuntu.
#
#   sudo ./install.sh        asks what to do
#   sudo ./install.sh -i     installs, or updates to the version next to this script
#   sudo ./install.sh -u     removes it, but keeps the settings
set -eu

name=boomboom-relay
folder=/opt/$name
settings=/etc/$name.conf
service=/etc/systemd/system/$name.service
here=$(cd "$(dirname "$0")" && pwd)

fail() {
    echo "$1" >&2
    exit 1
}

install_it() {
    [ -f "$here/$name" ] || fail "$name is missing next to this script."
    # Before anything is changed: does it run on this computer at all?
    chmod +x "$here/$name"
    "$here/$name" help >/dev/null || fail "This version of $name does not run on this computer ($(uname -m))."
    if [ -f "$settings" ]; then
        "$here/$name" settings --settings "$settings" >/dev/null || fail "Please correct $settings first."
    fi

    mkdir -p "$folder"
    # To one side first, as a program that runs cannot be written to.
    install -m 755 "$here/$name" "$folder/$name.new"
    mv "$folder/$name.new" "$folder/$name"
    install -m 644 "$here/$name.service" "$service"
    if [ ! -f "$settings" ]; then
        "$folder/$name" settings >"$settings"
        chmod 644 "$settings"
    fi
    systemctl daemon-reload
    systemctl enable --quiet "$name"
    systemctl restart "$name"
    sleep 1
    systemctl is-active --quiet "$name" || fail "It does not keep running. See: journalctl -u $name"

    port=$("$folder/$name" settings --settings "$settings" | sed -n 's/^port = //p')
    echo "The relay server runs, and starts with this computer."
    echo
    echo "Settings:   $settings, then: sudo systemctl restart $name"
    echo "Status:     $folder/$name status"
    echo "Log:        journalctl -u $name"
    echo
    echo "Players need UDP port $port. This script does not change the firewall. With ufw:"
    echo "            sudo ufw allow $port/udp"
}

remove_it() {
    systemctl disable --now --quiet "$name" 2>/dev/null || true
    rm -f "$service" "$folder/$name"
    rmdir "$folder" 2>/dev/null || true
    systemctl daemon-reload
    echo "The relay server is removed."
    [ ! -f "$settings" ] || echo "Its settings are still in $settings."
}

[ "$(id -u)" = 0 ] || fail "Please run this with sudo."
command -v systemctl >/dev/null || fail "This needs systemd."

case "${1:-}" in
    -i) install_it ;;
    -u) remove_it ;;
    "")
        if [ -f "$folder/$name" ]; then
            echo "1) Update the relay server"
        else
            echo "1) Install the relay server"
        fi
        echo "2) Remove it"
        echo "3) Do nothing"
        printf "Your choice: "
        read -r choice || choice=3
        case "$choice" in
            1) install_it ;;
            2) remove_it ;;
            *) ;;
        esac
        ;;
    *) fail "Use -i to install or update, or -u to remove." ;;
esac
