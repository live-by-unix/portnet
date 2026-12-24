#!/usr/bin/env bash
# Local release preparation: validate version, run tests, build release
# binaries for the host target, package archives + checksums.
# NOTE: does NOT publish anything. Publishing happens via GitHub Actions
# on version tags.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep -m1 '^version' Cargo.toml | sed 's/.*"\(.*\)"/\1/')"
echo "==> version: $VERSION"

# Version consistency: binary --version must match Cargo.toml.
./scripts/test.sh

./scripts/build.sh --release

HOST="$(rustc -vV | sed -n 's/host: //p')"
BIN="target/release/portnet"
[[ -x "$BIN" ]] || { echo "error: release binary missing"; exit 1; }
[[ "$($BIN --version)" == "portnet $VERSION" ]] || {
    echo "error: version mismatch: binary='$($BIN --version)' cargo='$VERSION'"; exit 1; }

OUT="release-out/$VERSION"
mkdir -p "$OUT"

if [[ "$HOST" == *windows* ]]; then
    cp "$BIN" "$OUT/portnet.exe"
    (cd "$OUT" && zip -q "portnet-$VERSION-$HOST.zip" portnet.exe README.md LICENSE 2>/dev/null || true)
else
    cp "$BIN" "$OUT/portnet"
    cp README.md LICENSE "$OUT/"
    tar -czf "$OUT/portnet-$VERSION-$HOST.tar.gz" -C "$OUT" portnet README.md LICENSE
fi

(cd "$OUT" && shasum -a 256 * > SHA256SUMS 2>/dev/null || sha256sum * > SHA256SUMS)
cat > "$OUT/manifest.json" <<EOF
{
  "name": "portnet",
  "version": "$VERSION",
  "target": "$HOST",
  "files": $(ls "$OUT" | grep -v manifest.json | grep -v SHA256SUMS | python3 -c 'import sys,json;print(json.dumps([l.strip() for l in sys.stdin]))')
}
EOF

echo "==> release artifacts in $OUT"
ls -la "$OUT"
echo "Done. To publish: git tag v$VERSION && git push --tags (CI builds all targets)."
