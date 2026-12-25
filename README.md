# PortNet

**Discover. Inspect. Manage.**

PortNet is a cross-platform Rust TUI and CLI for discovering, inspecting,
monitoring, and managing the processes that use network ports and
connections.

- **Website:** <https://live-by-unix.github.io/portnet/>
- **Repository:** <https://github.com/live-by-unix/portnet>
- **Releases:** <https://github.com/live-by-unix/portnet/releases>
- **License:** BSD-3-Clause

```
╭──────────────────────────────────────────────────────────╮
│ ▸ PortNet   live • refreshed 3s ago                      │
│   56 sockets   42 tcp   14 udp   14 listen   11 procs    │
│  1 Sockets   2 Connections   3 Processes                 │
│ ╭────────┬──────────────┬─────────┬──────────┬─────────╮ │
│ │ PID    │ PROCESS      │ L.PORT  │ R.ADDR   │ PROTO   │ │
│ │  795   │ redis-server │  6379   │ -        │ TCP     │ │
│ │  799   │ postgres     │  5432   │ -        │ TCP     │ │
│ ╰────────┴──────────────┴─────────┴──────────┴─────────╯ │
│ Enter:inspect  k:terminate  /:search  s:sort  Tab:view   │
╰──────────────────────────────────────────────────────────╯
```

## Features

- **Interactive TUI** — a dark, keyboard-driven dashboard showing every
  discovered socket, its owning process, ports, addresses, protocol, state,
  and user.
- **Process inspector** — PID, PPID, executable path, owner, command line,
  start time, memory, and all associated sockets.
- **Connections view** — dedicated screen for sockets with remote endpoints.
- **Process management** — graceful termination (SIGTERM) with optional
  force-kill escalation, explicit confirmation, and critical-process
  protection.
- **Port inspector** — see everything bound to a given port.
- **Live refresh** — configurable interval, manual refresh, background
  discovery that never freezes the UI.
- **Full CLI** — every TUI capability is available non-interactively, with
  `--json`, `--csv`, `--quiet`, and `--no-color` for scripting.
- **Cross-platform** — macOS (Apple Silicon & Intel), Linux (x86_64 & ARM64),
  Windows (x86_64 & ARM64).

## Installation

### Prebuilt binaries

Download the archive for your platform from
[Releases](https://github.com/live-by-unix/portnet/releases):

| OS | Architecture | Asset suffix |
|---|---|---|
| macOS | Apple Silicon | `aarch64-apple-darwin` |
| macOS | Intel | `x86_64-apple-darwin` |
| Linux | x86_64 | `x86_64-unknown-linux-gnu` |
| Linux | ARM64 | `aarch64-unknown-linux-gnu` |
| Windows | x86_64 | `x86_64-pc-windows-msvc.zip` |
| Windows | ARM64 | `aarch64-pc-windows-msvc.zip` |

Unix archives are `.tar.gz`; Windows archives are `.zip`. Verify checksums
with `sha256sum -c SHA256SUMS` (or `shasum -a 256 -c` on macOS).

macOS binaries are unsigned; on first run you may need:

```sh
xattr -d com.apple.quarantine portnet
```

### From source

```sh
git clone https://github.com/live-by-unix/portnet.git
cd portnet
cargo build --release
./target/release/portnet
```

Or install locally:

```sh
./scripts/install.sh
```

## Quick start

```sh
portnet            # open the interactive TUI
portnet list       # list all sockets and owning processes
portnet port 3000  # inspect port 3000
portnet inspect 1234
portnet kill 3000  # terminate process(es) on port 3000 (asks first)
portnet info       # system + PortNet info
```

## CLI reference

```
portnet [OPTIONS] [COMMAND]

Commands:
  list          List discovered network sockets and their owning processes
  port <PORT>   Inspect all sockets associated with a port
  inspect <PID> Inspect a process by PID, including its sockets
  connections   Show network connections (sockets with remote endpoints)
  watch         Continuously monitor network activity
  kill <TARGET> Request termination of process(es) on a port, or a PID with --pid
  info          Show system and PortNet information
  version       Show version information
  completion    Generate shell completion scripts (bash|zsh|fish|powershell)
```

Global options: `--json`, `--csv`, `--quiet`/`-q`, `--no-color`.

Examples:

```sh
portnet list --protocol tcp --state listen
portnet list --protocol udp --sort pid --desc
portnet connections --json | jq '.[] | select(.state=="ESTABLISHED")'
portnet watch --interval-ms 1000
portnet kill 8080 --force --yes        # scripting: skip prompt, SIGKILL
portnet kill 1234 --pid --yes          # target a specific PID
portnet completion zsh > ~/.zfunc/_portnet
```

Exit codes: `0` success, `1` general error, `2` partial failure during
`kill` (some targets failed). `kill` refuses to act without `--yes` when
stdin is not a terminal.

## TUI keyboard shortcuts

| Key | Action |
|---|---|
| `q` / `Ctrl+C` | Quit (Ctrl+C works in any dialog or prompt) |
| `r` | Refresh now |
| `/` | Search filter |
| `Enter` | Inspect selected socket/process |
| `k` / `K` | Terminate selected process (confirmation required) |
| `p` | Inspect a port |
| `s` / `S` | Next / previous sort column |
| `d` | Toggle sort direction |
| `1` `2` `3` / `Tab` | Switch Dashboard / Connections / Processes views |
| `,` | Settings |
| `?` | Help |
| `Esc` | Clear filters / close dialog |
| `↑` `↓` `j` `PgUp` `PgDn` `Home` `End` | Navigate |

## Configuration

Config is stored as JSON at the platform config directory
(`~/Library/Application Support/dev.live-by-unix.portnet/config.json` on
macOS, `$XDG_CONFIG_HOME/dev.live-by-unix.portnet/config.json` or
`~/.config/dev.live-by-unix.portnet/config.json` on Linux, and the
equivalent roaming/local app-data path on Windows).

```json
{
  "refresh_interval_ms": 2000,
  "sort_column": "local_port",
  "sort_descending": false,
  "default_protocol": null,
  "default_state": null,
  "compact_header": false,
  "show_help_bar": true
}
```

The Settings screen (` , ` in the TUI) edits these values and saves
automatically.

## Architecture

```
src/
├── main.rs          # entry point, logging init
├── lib.rs           # library surface
├── cli.rs           # clap definitions + command dispatch
├── tui.rs           # ratatui/crossterm interactive UI
├── discovery.rs     # socket discovery (netstat2 native backends)
├── process.rs       # sysinfo process snapshot + identity verification
├── management.rs    # safe termination, protected-process checks
├── model.rs         # SocketEntry, filters, sorting, stats
├── output.rs        # table / JSON / CSV formatting
├── config.rs        # persisted configuration
├── completion.rs    # shell completion generation
└── errors.rs        # structured errors
```

Discovery uses `netstat2`, which wraps native OS APIs:

- **Linux:** netlink socket diagnostics + `/proc` inode→PID resolution
- **macOS:** `sysctl`/`libproc` socket and file-descriptor inspection
- **Windows:** IP Helper `GetExtendedTcpTable`/`GetExtendedUdpTable`

Process metadata (name, executable, owner, command line, memory) comes from
`sysinfo`. Socket rows are emitted per owning PID, so shared sockets appear
once per process.

## Safety

- No automatic termination — ever. The TUI always shows a confirmation
  dialog; the CLI prompts interactively or requires `--yes`.
- Graceful termination (SIGTERM) is attempted first; SIGKILL only on
  explicit `--force` or after a graceful timeout with re-verified identity.
- PID-reuse protection: the process executable path and start time captured
  at inspection time are re-verified before any signal is sent.
- Protected processes (init/launchd/systemd, `System`, `wininit`, `lsass`,
  etc., and PortNet itself) cannot be terminated.
- Permission failures are reported as explicit errors, never silently.
- The TUI restores the terminal (raw mode, alternate screen) on exit,
  error, and interrupt.

## Testing

```sh
./scripts/test.sh
```

Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, and `cargo test --doc`. Integration tests bind real TCP/UDP
sockets on ephemeral ports and verify discovery, filtering, and safety
checks — they never touch system processes.

## Supported platforms

| Platform | Targets | Status |
|---|---|---|
| macOS | aarch64-apple-darwin, x86_64-apple-darwin | Supported |
| Linux | x86_64-unknown-linux-gnu, aarch64-unknown-linux-gnu | Supported |
| Windows | x86_64-pc-windows-msvc, aarch64-pc-windows-msvc | Supported |

### Known limitations

- Socket→process attribution depends on OS permissions. On Linux, sockets
  owned by other users may show no PID unless run with sufficient
  privileges; these are displayed with owner marked unavailable rather than
  silently dropped.
- On Windows, "graceful" termination maps to `TerminateProcess` semantics
  where console control events are not applicable.
- Very large socket tables (>10k entries) may make the TUI table scroll
  heavy on small terminals; use filters to narrow.

## Building from source

```sh
./scripts/build.sh                 # debug build
./scripts/build.sh --release       # optimized build
./scripts/build.sh --target x86_64-unknown-linux-gnu
./scripts/build.sh --all           # all configured targets
```

## Releasing

`./scripts/release.sh` validates the version, runs the test suite, builds
release binaries, and generates checksums locally. Actual GitHub Releases
are produced by the `release.yml` workflow when a `v*` tag is pushed.

## License

BSD-3-Clause — see [LICENSE](LICENSE).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports:
[SECURITY.md](SECURITY.md).
