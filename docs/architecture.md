# Architecture

```
portnet/
├── src/
│   ├── main.rs         # binary entry: logging init, CLI dispatch
│   ├── lib.rs          # public library surface
│   ├── cli.rs          # clap parser + all command implementations
│   ├── tui.rs          # ratatui app: state, views, dialogs, worker refresh
│   ├── discovery.rs    # netstat2 → SocketEntry[] (+ ProcessTable snapshot)
│   ├── process.rs      # sysinfo ProcessTable, ProcessDetails, identity checks
│   ├── management.rs   # protection list, graceful/force termination
│   ├── model.rs        # SocketEntry, ConnectionState, filters, sorting, stats
│   ├── output.rs       # comfy-table / serde_json / CSV formatting
│   ├── config.rs       # JSON config via directories::ProjectDirs
│   ├── completion.rs   # clap_complete wrapper
│   └── errors.rs       # thiserror error taxonomy
├── tests/
│   ├── cli.rs                      # assert_cmd end-to-end CLI tests
│   └── discovery_integration.rs    # real-socket discovery + safety tests
└── .github/workflows/              # ci, release, pages
```

## Key types

- `SocketEntry` — one socket↔PID row; `pid: Option<u32>` plus
  `owner_unavailable` distinguishes "no owner found" from "no process".
- `ProcessTable` — refreshed `sysinfo::System` + `Users`; provides
  `details(pid)`, `exists(pid)`, `raw_process(pid)`.
- `ProcessIdentity` — pid + exe + start_time captured at inspection time;
  re-verified before every signal.
- `SocketFilter` / `sort_entries` — shared filtering/sorting used by CLI,
  TUI, and tests.

## Concurrency

- TUI discovery runs on a spawned thread posting `WorkerMsg` over an mpsc
  channel; the event loop polls crossterm events at 100 ms and drains the
  channel each tick. Slow scans never freeze rendering.
- `watch` is synchronous (documented); it does not enter raw mode.

## Error handling

`PortNetError` (thiserror) covers discovery, missing processes, invalid
ports/PIDs, protected processes, permission failures, termination failures,
I/O, and config errors. CLI maps errors to exit code 1 (2 for partial kill
failure); the TUI surfaces them as status-bar messages.
