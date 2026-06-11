#!/usr/bin/env bash
# Install odd-profile for the current user (no root needed).
set -euo pipefail

APP_ID="io.github.odd.OddProfile"
SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/scalable/apps"

echo "==> Building release binary"
cargo build --release --manifest-path "$SRC_DIR/Cargo.toml"

echo "==> Installing binary to $BIN_DIR"
install -Dm755 "$SRC_DIR/target/release/odd-profile" "$BIN_DIR/odd-profile"

echo "==> Installing desktop entry to $APP_DIR"
install -Dm644 "$SRC_DIR/res/$APP_ID.desktop" "$APP_DIR/$APP_ID.desktop"

echo "==> Installing icon to $ICON_DIR"
install -Dm644 \
  "$SRC_DIR/res/icons/hicolor/scalable/apps/$APP_ID.svg" \
  "$ICON_DIR/$APP_ID.svg"

# Refresh caches so it appears in the launcher promptly.
command -v update-desktop-database >/dev/null 2>&1 && \
  update-desktop-database "$APP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && \
  gtk-update-icon-cache -f "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true

echo
echo "Done. Make sure $BIN_DIR is on your PATH, then find 'odd-profile'"
echo "in the COSMIC App Library, or run: odd-profile"
