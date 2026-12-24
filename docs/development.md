# Development

## Setup

```sh
cargo build            # debug build
cargo run              # run the TUI
cargo test             # all tests
./scripts/test.sh      # fmt + clippy -D warnings + tests + doctests
```

## Project layout

See [architecture.md](architecture.md). The binary (`src/main.rs`) is a
thin shell; all logic lives in the library so integration tests can
exercise it directly.

## Testing strategy

- **Unit tests** (in-module): parsing, filtering, sorting, stats,
  serialization, config defaults, TUI render smoke tests via
  `TestBackend`.
- **Integration tests** (`tests/`):
  - `cli.rs` — `assert_cmd` runs of the real binary: every subcommand,
    JSON/CSV/quiet modes, error paths, exit codes.
  - `discovery_integration.rs` — binds real TCP listeners, UDP sockets,
    and established connections on ephemeral ports, then asserts
    discovery finds them attributed to the test PID.
- **Safety tests** — protected-PID checks, missing-PID handling,
  non-interactive kill refusal. Tests never signal real system processes.

## Cross-compilation

`scripts/build.sh` wraps `cargo build --target`. Installed targets can be
checked with `rustup target list --installed`. Windows MSVC targets need
an MSVC or `x86_64-pc-windows-gnu` toolchain; CI builds each target on its
native runner instead of cross-compiling.

## Release process

1. Bump `version` in `Cargo.toml`, update `CHANGELOG.md`.
2. Ensure `./scripts/test.sh` passes.
3. Commit, tag `vX.Y.Z`, push — `release.yml` builds all six targets,
   packages archives + checksums + manifest, and publishes the GitHub
   Release.

`./scripts/release.sh` performs the local validation/packaging steps for
verification before tagging.

## Style

- `cargo fmt` (default rustfmt) and `cargo clippy -- -D warnings` are
  enforced in CI — keep them clean.
- Compact, idiomatic Rust; errors via `PortNetError`; no `unwrap()` in
  library paths that handle external data.
