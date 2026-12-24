# Troubleshooting

## "No sockets found" / empty table

- Are you looking at the right view? `connections` only shows sockets with
  remote endpoints; use `1`/Sockets for everything.
- Run `portnet info` to confirm discovery itself works.
- On Linux without privileges, many sockets will still appear but with
  unknown owners — that's expected, not an error.

## Missing PIDs or "?" in the PID column

Ownership resolution failed for those sockets:

- **Linux:** run with `sudo` (or grant `CAP_NET_ADMIN`) to see other
  users' sockets.
- **macOS:** other users' processes may be restricted by SIP/permissions.
- **Windows:** protected processes (System, Registry) never expose owners.

PortNet marks these rows `owner_unavailable`; it does not fabricate data.

## `kill` says "non-interactive mode"

stdin isn't a TTY (pipe, CI, `nohup`). Either run interactively or pass
`--yes` deliberately:

```sh
portnet kill 3000 --yes
```

## `kill` fails with permission errors

You can only signal processes you own (or all, as root). PortNet never
elevates itself — run it with the privileges you intend.

## TUI looks broken / keys not working

- Ensure `TERM` is set correctly (`xterm-256color` recommended).
- Run `reset` if the terminal was left in raw mode after a crash.
- Try a different terminal; very old `TERM` values lack required features.

## `portnet: error: I/O error: Device not configured`

You piped stdin or ran without a TTY. The TUI requires a real terminal —
use CLI subcommands instead (`portnet list`, etc.).

## Discovery is slow

Large socket tables (>10k) plus full process scans take time. Increase the
TUI refresh interval in Settings (`,`), or use `--quiet`/filters in CLI
watch mode. Discovery runs off the UI thread, so the TUI stays responsive
regardless.

## Logs

```sh
PORTNET_LOG=portnet=debug portnet list
PORTNET_LOG=debug portnet        # TUI logs go to stderr, UI unaffected
```
