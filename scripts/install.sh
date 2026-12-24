#!/usr/bin/env bash
# Install a locally built portnet binary.
# Usage: ./scripts/install.sh [path-to-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/portnet}"

if [[ ! -f "$BIN" ]]; then
    echo "error: binary not found at $BIN" >&2
    echo "build it first: ./scripts/build.sh --release" >&2
    exit 1
fi

OS="$(uname -s)"
case "$OS" in
    Darwin) PREFIX_BIN="$HOME/.local/bin" ;;
    Linux)  PREFIX_BIN="$HOME/.local/bin" ;;
    MINGW*|MSYS*|CYGWIN*) echo "error: on Windows, copy portnet.exe manually or use the release archive" >&2; exit 1 ;;
    *) echo "error: unsupported OS $OS" >&2; exit 1 ;;
esac

DEST="$PREFIX_BIN/portnet"
if [[ -e "$DEST" ]]; then
    echo "existing installation found: $DEST"
    read -r -p "overwrite? [y/N] " ans
    [[ "$ans" =~ ^[Yy]$ ]] || { echo "aborted"; exit 1; }
fi

mkdir -p "$PREFIX_BIN"
install -m 755 "$BIN" "$DEST"
echo "installed $DEST"
case ":$PATH:" in
    *":$PREFIX_BIN:"*) ;;
    *) echo "note: $PREFIX_BIN is not on your PATH" ;;
esac
