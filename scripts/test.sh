#!/usr/bin/env bash
# PortNet test suite: fmt, clippy, unit + integration + doc tests.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> cargo fmt --check"
cargo fmt --check

echo "==> cargo clippy --all-targets --all-features -- -D warnings"
cargo clippy --all-targets --all-features -- -D warnings

echo "==> cargo test"
cargo test

echo "==> cargo test --doc"
cargo test --doc

echo "==> all checks passed"
