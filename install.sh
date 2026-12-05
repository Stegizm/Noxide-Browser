#!/usr/bin/env bash
# Noxide Browser masaustu girdisini ve ikonunu kullanici dizinine kurar.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/256x256/apps"

mkdir -p "$apps" "$icons"
install -m644 "$here/data/org.noxide.Browser.desktop" "$apps/org.noxide.Browser.desktop"
install -m644 "$here/data/icons/org.noxide.Browser.png" "$icons/org.noxide.Browser.png"

bindir="$HOME/.local/bin"
if [ -x "$here/target/release/noxide" ]; then
    mkdir -p "$bindir"
    install -m755 "$here/target/release/noxide" "$bindir/noxide"
    echo "Binary kuruldu: $bindir/noxide"
else
    echo "Not: once 'cargo build --release' calistir; binary kurulmadi."
fi

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" || true

echo "Noxide Browser masaustu girdisi kuruldu."
echo "Calistirmak icin: noxide  (cargo run --release da kullanilabilir)"
