#!/usr/bin/env bash
# Remove odd-profile for the current user.
set -euo pipefail

APP_ID="io.github.odd.OddProfile"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"

rm -fv "$BIN_DIR/odd-profile"
rm -fv "$DATA_DIR/applications/$APP_ID.desktop"
rm -fv "$DATA_DIR/icons/hicolor/scalable/apps/$APP_ID.svg"

command -v update-desktop-database >/dev/null 2>&1 && \
  update-desktop-database "$DATA_DIR/applications" || true

echo "Removed odd-profile."
