# Security

## Threat model

PortNet reads system network and process tables and can signal processes.
It is a local administration tool — it does not open network listeners,
make network requests, or phone home.

## Safeguards implemented

- **No automatic termination.** Every kill path requires explicit user
  confirmation (TUI dialog or CLI prompt/`--yes`).
- **Identity verification.** Before signaling, PortNet re-reads the
  process and compares executable path and start time against the values
  captured at inspection, defeating PID-reuse races.
- **Protected process list.** init/launchd/systemd, `System`, `wininit`,
  `winlogon`, `services`, `lsass`, `smss`, `csrss`, `kernel_task`, and
  PortNet itself cannot be terminated through PortNet.
- **Graceful-first.** SIGTERM with a bounded wait; SIGKILL only via
  `--force` or explicit escalation path.
- **No privilege escalation.** PortNet never calls `sudo`, never setsuid,
  never executes shell commands. It does what your privileges allow.
- **No shell execution.** There is no `system()`/`Command::new` path in
  the codebase.
- **Terminal restoration.** Raw mode + alternate screen are restored on
  every exit path, including panics via normal returns and `Drop`-free
  design (errors propagate before mode changes matter).
- **Sensitive data.** Command lines are shown only in the inspector and
  `inspect --json`; they are never written to logs. `tracing` logs are off
  by default.

## Data handling

- Config contains only preferences (no secrets).
- JSON/CSV output contains exactly what the invoking user could already
  observe via `lsof`/`netstat`/`ps`.

## Reporting

See [SECURITY.md](../SECURITY.md) for vulnerability reporting.
