# TUI guide

The TUI is the primary interface. It is keyboard-driven, renders in any
terminal ≥ 80×24 (responsive down to smaller sizes), and never blocks on
slow discovery — refreshes happen on a worker thread.

## Views

| View | Key | Contents |
|---|---|---|
| Sockets | `1` | All discovered sockets (dashboard) |
| Connections | `2` | Sockets with remote endpoints |
| Processes | `3` | One row per unique owning PID with socket counts |

`Tab` / `Shift-Tab` cycles views.

## Header

Shows PortNet status (`live`/`refreshing…`), seconds since last refresh,
and aggregate counts: total sockets, TCP, UDP, listening sockets, and
distinct processes.

## Table

Columns: PID, process name, local port/address, remote port/address,
protocol, connection state, user. Sort with `s`/`S` (column) and `d`
(direction); the active sort is shown in the tab bar and persisted to
config.

## Dialogs

- **Search (`/`)** — substring match across process name, addresses, ports,
  PID, and user.
- **Port inspector (`p`)** — enter a port to see every socket and process
  bound to it.
- **Process inspector (`Enter`)** — full process details plus its sockets.
- **Termination (`k` or `K`)** — shows the exact target (PID, name, user,
  executable) and requires `y` to confirm. `Ctrl+C` cancels.
- **Settings (`,`)** — refresh interval, sort column/direction, compact
  header, help bar. `Esc` saves and closes.
- **Help (`?`)** — all bindings.

## Refresh behavior

Auto-refresh runs every `refresh_interval_ms` (default 2000 ms; Settings
offers 500 ms–10 s presets) on a worker thread — the UI never blocks.
`r` forces an immediate refresh. While a refresh is in flight the header
shows `refreshing…`.

## Terminal safety

PortNet enables raw mode and the alternate screen on start and **always**
restores them on exit — including errors, `q`, and `Ctrl-C`. If the
terminal ever looks wrong, run `reset`.
