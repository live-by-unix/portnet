# Platform support

| Target | Status | Discovery backend | Process info | Termination |
|---|---|---|---|---|
| macOS arm64/x86_64 | Supported | sysctl + libproc | sysinfo | SIGTERM → SIGKILL |
| Linux x86_64/arm64 | Supported | netlink + `/proc` | sysinfo | SIGTERM → SIGKILL |
| Windows x86_64/arm64 | Supported | IP Helper tables | sysinfo | TerminateProcess |

## macOS

- No root required for same-user socket attribution.
- Sockets owned by other users or system daemons may report without a PID;
  PortNet marks ownership unavailable explicitly.
- `proc_pidinfo`/`libproc` FFI is handled inside `netstat2`; PortNet itself
  uses safe `sysinfo` calls.

## Linux

- Inode→PID resolution via `/proc/<pid>/fd`. Processes owned by other
  users need appropriate privileges (`CAP_NET_ADMIN` or root) for full
  attribution.
- Works on systemd and non-systemd distros; no dbus/logind dependency.

## Windows

- IP Helper `GetExtendedTcpTable(U)`/`GetExtendedUdpTable` provide owning
  PIDs natively.
- Process names/exe paths come from `sysinfo` (`QueryFullProcessImageName`,
  Toolhelp). Some protected system processes (PID 4 `System`, `Registry`,
  `Memory Compression`) are intentionally protected from termination.
- "Graceful" termination uses `TerminateProcess`; console apps that would
  honor `CTRL_BREAK` are not specially handled — documented limitation.
- The TUI needs an ANSI-capable terminal (Windows Terminal, modern
  PowerShell, conhost ≥ Windows 10 1903).

## Building for all targets

See `scripts/build.sh` and `.github/workflows/release.yml`. Cross-compiling
Windows targets requires the `x86_64-pc-windows-gnu`/`llvm-mingw` or MSVC
toolchain on the build host; CI builds each target on its native runner.
