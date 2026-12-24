# PortNet Documentation

Welcome to the PortNet documentation. PortNet discovers which processes own
network sockets, lets you inspect them, monitor connections live, and — with
explicit confirmation — terminate processes safely.

## Contents

- [Installation](installation.md)
- [Getting started](getting-started.md)
- [TUI guide](tui.md)
- [CLI reference](cli.md)
- [Command reference](commands.md)
- [Configuration](configuration.md)
- [How networking discovery works](networking.md)
- [Architecture](architecture.md)
- [Platform support](platforms.md)
- [Troubleshooting](troubleshooting.md)
- [Security](security.md)
- [Development](development.md)
- [FAQ](faq.md)

## What PortNet does

1. **Discovers** every TCP and UDP socket (IPv4 and IPv6) using native OS
   APIs.
2. **Attributes** each socket to its owning process(es) where the OS permits.
3. **Enriches** rows with process metadata: name, PID, executable, user,
   command line, start time, memory.
4. **Presents** the data in an interactive TUI or scriptable CLI.
5. **Manages** processes only through explicit, confirmed, identity-checked
   termination.

## Design principles

- **Honest data.** When ownership can't be determined, PortNet says so
  (`owner_unavailable`) instead of guessing or silently dropping rows.
- **Safety first.** No automatic kills, no silent elevation, confirmation
  for every destructive action, PID-reuse protection.
- **No shell-outs.** Platform discovery uses native APIs, not parsing of
  `netstat`/`lsof` output.
- **Lightweight.** Discovery runs in a worker thread; the UI never blocks.
