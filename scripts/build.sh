#!/usr/bin/env bash
# PortNet build script.
# Usage:
#   ./scripts/build.sh [--release] [--target TRIPLE] [--all] [--jobs N]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="debug"
TARGET=""
ALL_TARGETS=0
JOBS=""
OUT_DIR="$ROOT/target"

# Targets built by `--all` / release. Keep in sync with release.yml.
ALL="aarch64-apple-darwin x86_64-apple-darwin \
x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu \
x86_64-pc-windows-msvc aarch64-pc-windows-msvc"

usage() {
    sed -n '2,8p' "$0"
    exit "${1:-0}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --release|-r) PROFILE="release"; shift ;;
        --debug) PROFILE="debug"; shift ;;
        --target|-t) TARGET="$2"; shift 2 ;;
        --all|-a) ALL_TARGETS=1; shift ;;
        --jobs|-j) JOBS="$2"; shift 2 ;;
        -h|--help) usage 0 ;;
        *) echo "unknown option: $1" >&2; usage 1 ;;
    esac
done

if [[ -n "$JOBS" ]]; then
    export CARGO_BUILD_JOBS="$JOBS"
fi

build_one() {
    local triple="$1"
    echo "==> building $triple ($PROFILE)"
    if [[ -n "$triple" ]]; then
        if ! rustup target list --installed | grep -qx "$triple"; then
            echo "error: target '$triple' is not installed (rustup target add $triple)" >&2
            return 1
        fi
        cargo build --profile "$PROFILE" --target "$triple"
    else
        cargo build --profile "$PROFILE"
    fi
}

if [[ "$ALL_TARGETS" -eq 1 ]]; then
    failures=0
    for t in $ALL; do
        build_one "$t" || failures=$((failures + 1))
    done
    if [[ "$failures" -gt 0 ]]; then
        echo "error: $failures target build(s) failed" >&2
        exit 1
    fi
else
    build_one "$TARGET"
fi

echo "==> artifacts in $OUT_DIR"
find "$OUT_DIR" -name "portnet" -o -name "portnet.exe" | sort
