#!/usr/bin/env bash
# Builds a release binary and installs it with its desktop entry and icon.
# Usage: scripts/install.sh [PREFIX]   (default: ~/.local)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="${1:-$HOME/.local}"

cd "$ROOT"
cargo build --release
install -Dm755 target/release/kurzwahl "$PREFIX/bin/kurzwahl"
install -Dm644 data/kurzwahl.desktop "$PREFIX/share/applications/kurzwahl.desktop"
install -Dm644 data/kurzwahl.svg "$PREFIX/share/icons/hicolor/scalable/apps/kurzwahl.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" || true
echo "Installed to $PREFIX. To make Kurzwahl the handler for sip:/tel: links:"
echo "  xdg-mime default kurzwahl.desktop x-scheme-handler/sip x-scheme-handler/tel"
