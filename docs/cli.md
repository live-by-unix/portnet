# CLI reference

```
portnet [OPTIONS] [COMMAND]
```

Running `portnet` with no subcommand opens the TUI.

## Global options

| Flag | Effect |
|---|---|
| `--json` | Machine-readable JSON output |
| `--csv` | CSV output |
| `--quiet`, `-q` | Minimal output: one line per entry, no decoration |
| `--no-color` | Disable ANSI styling |
| `-V`, `--version` | Print version |
| `-h`, `--help` | Print help |

`--json` and `--csv` conflict. Human-readable stats go to **stderr** so
`--json`/`--csv` stdout stays clean for piping.

## Commands

### `portnet list`

List discovered sockets and owning processes.

```
portnet list [--protocol tcp|udp] [--state STATE] [--pid PID]
             [--sort COLUMN] [--desc]
```

`--state` accepts: `listen`, `established`, `closed`, `time_wait`,
`close_wait`, `syn_sent`, `syn_received`, `fin_wait1`, `fin_wait2`,
`closing`, `last_ack`.

### `portnet connections`

Same as `list`, but pre-filtered to sockets with remote endpoints.

### `portnet port <PORT>`

Show every socket bound to a local or remote port, with owners.

### `portnet inspect <PID>`

Full process report: name, PID, PPID, user, status, executable, command
line, start time, memory, and all associated sockets.

### `portnet watch [--interval-ms N]`

Live-refreshing table (default 2000 ms, minimum 200 ms). Clears and
redraws the screen each cycle. `Ctrl-C` exits.

### `portnet kill <TARGET> [--pid] [--force] [--yes]`

- Without `--pid`: TARGET is a port; all owning PIDs are candidates.
- With `--pid`: TARGET is a PID.
- Without `--yes`: prompts for confirmation on a TTY; refuses in
  non-interactive mode.
- `--force`: SIGKILL immediately instead of graceful SIGTERM.

Exit code `2` if any target failed.

### `portnet info`

Version, OS/arch, aggregate socket stats, config path. Supports `--json`.

### `portnet version`

Print `portnet X.Y.Z`.

### `portnet completion <SHELL>`

Print a completion script for `bash`, `zsh`, `fish`, or `powershell`.

## Scripting examples

```sh
# JSON of all listening TCP sockets
portnet list --protocol tcp --state listen --json \
  | jq -r '.[] | [.pid, .process_name, .local_port] | @tsv'

# CSV of established connections
portnet connections --state established --csv > conns.csv

# Kill whatever listens on 3000 in CI (explicit, non-interactive)
portnet kill 3000 --yes
```
