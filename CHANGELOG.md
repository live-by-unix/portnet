# Changelog

All notable changes to PortNet are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2] - 2026-12-24

### Fixed

- `kill <port>` (CLI and TUI port lookup) matched sockets whose *remote*
  endpoint used the port, so it could target processes merely connected
  to that port. Port lookups now match local binds only.
- TUI: lowercase `k` now opens the termination dialog as documented —
  it was previously bound to vim-style "move up", so the advertised
  kill shortcut appeared to do nothing.
- TUI: `Ctrl+C` now quits from anywhere, including inside dialogs and
  text prompts (previously it was swallowed as text input).
- TUI: status messages ("search applied", "terminated pid …", errors)
  were never rendered; they now appear in the footer for a few seconds.
- TUI: the configured auto-refresh interval was never used — the
  dashboard only refreshed on demand. It now refreshes automatically
  on `refresh_interval_ms` (default 2000 ms) without blocking the UI.
- TUI: text prompts ignored Ctrl/Alt-modified keys instead of inserting
  stray characters; prompts now show Enter/Esc hints.

## [0.1.1] - 2026-12-24

### Fixed

- `kill` reported failure after a successful graceful termination: process
  liveness was checked against a stale snapshot, so every termination
  waited out the timeout and then attempted a redundant force-kill. The
  process table is now refreshed per-PID while waiting for exit.

## [0.1.0] - 2026-12-24

### Added

- Interactive terminal UI (TUI) with socket dashboard, connections view, and
  process management view.
- Process inspector dialog with PID, PPID, executable, owner, command line,
  start time, memory, and associated sockets.
- Port inspector: view every socket bound to a given port.
- Safe process termination: graceful SIGTERM first, optional SIGKILL
  escalation, PID-reuse identity verification, and protection of critical
  system processes. Every destructive action requires explicit confirmation.
- Settings screen: refresh interval, sort column/direction, compact header,
  help bar — persisted to the platform config directory.
- CLI commands: `list`, `port`, `inspect`, `connections`, `watch`, `kill`,
  `info`, `version`, `completion`.
- Machine-readable output: `--json`, `--csv`, `--quiet`, `--no-color`.
- Cross-platform socket discovery via native OS APIs on macOS, Linux, and
  Windows (IPv4 + IPv6, TCP + UDP), with explicit representation of
  unavailable socket ownership.
- Shell completions for bash, zsh, fish, and PowerShell.
- GitHub Actions CI (fmt, clippy, tests), release builds for six targets, and
  GitHub Pages deployment.

### Platform notes

- Socket-to-process attribution requires sufficient privileges on some
  systems; sockets whose owner cannot be determined are marked explicitly.
- On Windows, graceful termination falls back to `TerminateProcess` where
  console control events are not applicable.
