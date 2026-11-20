#!/usr/bin/env bash
# NALA-CreatorOS-Studio-rs Native Installer (macOS / Ubuntu Linux)
set -euo pipefail
BIN_DIR="${HOME}/.local/bin"
SHARE_DIR="${HOME}/.local/share/nala-creatoros-studio"
mkdir -p "$BIN_DIR" "$SHARE_DIR/workflows"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cp "$SCRIPT_DIR/nala-creatoros-studio-rs" "$BIN_DIR/nala-creatoros-studio-rs"
chmod +x "$BIN_DIR/nala-creatoros-studio-rs"
if [ -d "$SCRIPT_DIR/workflows" ]; then
  cp "$SCRIPT_DIR/workflows/"*.json "$SHARE_DIR/workflows/"
fi
"$BIN_DIR/nala-creatoros-studio-rs" --self-test
echo "Installed to $BIN_DIR/nala-creatoros-studio-rs (run with --open or --stdio-mcp)."
