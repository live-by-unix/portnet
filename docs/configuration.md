# Configuration

PortNet stores user preferences as JSON. No config file is required —
missing or invalid files fall back to defaults (invalid files produce a
clear error rather than silent reset when loaded through the library; the
TUI uses defaults if the file can't be parsed).

## Location

| OS | Path |
|---|---|
| macOS | `~/Library/Application Support/dev.live-by-unix.portnet/config.json` |
| Linux | `$XDG_CONFIG_HOME/dev.live-by-unix.portnet/config.json` or `~/.config/dev.live-by-unix.portnet/config.json` |
| Windows | `%APPDATA%\dev.live-by-unix.portnet\config.json` (roaming) |

## Schema (v1)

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

| Field | Type | Default | Notes |
|---|---|---|---|
| `refresh_interval_ms` | u64 | 2000 | TUI auto-refresh period |
| `sort_column` | string | `local_port` | `local_port`, `pid`, `process_name`, `protocol`, `state`, `local_addr`, `remote` |
| `sort_descending` | bool | false | Initial sort direction |
| `default_protocol` | `"tcp"`/`"udp"`/null | null | Initial protocol filter |
| `default_state` | state string/null | null | Initial state filter |
| `compact_header` | bool | false | Single-line header |
| `show_help_bar` | bool | true | Footer key hints |

## Editing

The TUI Settings screen (`,`) edits interval, sort, and display options and
saves on close. You can also edit the JSON directly; the file is written
atomically enough for casual editing (plain `fs::write`).

## Environment

- `PORTNET_LOG` / `RUST_LOG` — enable `tracing` logs on stderr
  (default `off`; e.g. `PORTNET_LOG=portnet=debug`).
- `NO_COLOR` is honored by clap/crossterm conventions where applicable.
