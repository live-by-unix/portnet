# Contributing to PortNet

Thanks for your interest in contributing!

## Development setup

```sh
git clone https://github.com/live-by-unix/portnet.git
cd portnet
cargo build
```

## Before submitting

Run the full check suite:

```sh
./scripts/test.sh        # fmt --check, clippy -D warnings, all tests
```

Or individually:

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --doc
```

## Guidelines

- Keep the TUI and CLI behavior consistent; shared logic belongs in the
  library (`src/`), not duplicated in `main.rs`.
- Every destructive operation must keep its confirmation and identity
  verification. Never weaken the safety checks in `src/management.rs`.
- Platform-specific code goes under clear `cfg` gates; prefer the shared
  `netstat2`-backed discovery path and document any platform limitation.
- Add tests for new behavior — unit tests for parsing/filtering, integration
  tests that bind real sockets on ephemeral ports.
- No new dependencies without justification; pin responsibly and prefer
  versions published at least a week ago.

## Commit style

Short imperative subjects ("Add UDP state filter"). Reference issues where
relevant.

## License

By contributing you agree your contributions are licensed under the
BSD-3-Clause license.
