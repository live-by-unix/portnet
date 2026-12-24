#!/usr/bin/env bash
# Remove build artifacts. Does not touch user data or config.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo clean
rm -rf dist release-out

echo "cleaned build artifacts"
