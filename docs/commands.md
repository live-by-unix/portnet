# Command reference

Detailed semantics for each subcommand.

## `list`

Discovers all TCP/UDP sockets (IPv4+IPv6) and prints one row per
(socket, owning PID) pair. Sockets with unresolvable ownership appear once
with PID `?` (table) or empty (JSON/CSV/quiet).

Flags: `--protocol`, `--state`, `--pid`, `--sort {port,pid,process,
protocol,state,local-addr,remote}`, `--desc`.

## `connections`

Identical to `list` plus a built-in filter keeping only sockets that have
a remote endpoint (or are `ESTABLISHED`). Useful for "who is talking to
whom" questions.

## `port <n>`

Filters discovery results to entries whose **local or remote** port equals
`<n>`. Accepts 1–65535; `0` and out-of-range values are rejected by clap.

## `inspect <pid>`

Builds a `ProcessInfo` report. If the PID is dead, exits 1 with
`process <pid> not found`. Command lines are included when readable;
arguments may contain sensitive data — treat `--json` output accordingly.

## `watch`

Loop: discover → clear screen → render table → sleep
`--interval-ms` (default 2000, floor 200). Stats header is reprinted each
frame. No terminal raw mode is used, so piping works (escape sequences
still emitted).

## `kill`

Pipeline:

1. Resolve targets (port → unique PIDs of sockets **bound locally** to
   that port — outbound connections *to* the port are ignored — or a
   direct PID with `--pid`).
2. Print each target's description; warn when `protection_reason` matches.
3. Confirm interactively (`[y/N]`) unless `--yes`; non-TTY stdin without
   `--yes` is an error.
4. For each target: re-verify identity (exe path + start time), check
   protection list, send SIGTERM, wait up to 5 s, escalate to SIGKILL only
   with `--force` or after timeout.

Protected names: `launchd`, `init`, `systemd`, `kernel_task`, `system`,
`wininit`, `winlogon`, `services`, `lsass`, `smss`, `csrss`. PortNet's own
PID and PID ≤ 1 are always protected.

## `info`

Aggregates discovery once and prints version/platform/socket stats/config
path. `--json` emits a single JSON object.

## `version`

`portnet <semver>` from `CARGO_PKG_VERSION`.

## `completion <shell>`

Writes a clap_complete-generated script to stdout.
