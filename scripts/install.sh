#!/usr/bin/env bash
# Builds a release binary and installs it with its desktop entry and icon.
# Usage: scripts/install.sh [PREFIX]   (default: ~/.local)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="$(realpath -m "${1:-$HOME/.local}")"

cd "$ROOT"
cargo build --release
install -Dm755 target/release/kurzwahl "$PREFIX/bin/kurzwahl"
# The desktop session's PATH often lacks ~/.local/bin, so point Exec at the binary itself.
install -dm755 "$PREFIX/share/applications"
sed "s|^Exec=kurzwahl\b|Exec=$PREFIX/bin/kurzwahl|" data/kurzwahl.desktop \
    > "$PREFIX/share/applications/kurzwahl.desktop"
chmod 644 "$PREFIX/share/applications/kurzwahl.desktop"
install -Dm644 data/kurzwahl.svg "$PREFIX/share/icons/hicolor/scalable/apps/kurzwahl.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" || true
# A per-user hicolor dir has no index.theme, so without --ignore-theme-index the cache
# is never rewritten, and a stale one hides the new icon.
command -v gtk-update-icon-cache >/dev/null \
    && gtk-update-icon-cache -q -f -t "$PREFIX/share/icons/hicolor" || true
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
# Running KDE apps (the launcher, the task manager) keep icon lookups until told to reload.
command -v dbus-send >/dev/null \
    && dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 \
    2>/dev/null || true
echo "Installed to $PREFIX. To make Kurzwahl the handler for sip:/tel: links:"
echo "  xdg-mime default kurzwahl.desktop x-scheme-handler/sip x-scheme-handler/tel"
