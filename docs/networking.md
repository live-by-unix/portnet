# How network discovery works

## Pipeline

1. **Socket enumeration** — `netstat2` queries the OS for every TCP and UDP
   socket (IPv4 and IPv6) and returns, per socket: protocol, local
   address/port, remote address/port, TCP state, and associated PIDs.
2. **Normalization** — wildcard remote endpoints (`0.0.0.0:0`, `[::]:0`)
   reported for listeners are normalized to "no remote".
3. **Process enrichment** — a `sysinfo` snapshot resolves each unique PID
   to name, executable path, user, command line, status, start time, and
   memory.
4. **Row expansion** — one `SocketEntry` per (socket, PID) pair, so a
   socket shared by several processes appears once per owner.

## Per-platform backends (via `netstat2`)

### Linux / Android

- Sockets come from **netlink** (`sock_diag`) or `/proc/net/{tcp,tcp6,udp,udp6}`.
- PID attribution maps socket **inodes** to `/proc/<pid>/fd/*` symlinks.
- Sockets owned by other users require `CAP_NET_ADMIN`/root to resolve;
  otherwise `associated_pids` is empty and PortNet marks ownership
  unavailable.

### macOS

- Socket table via `sysctl` (`NETSTAT`/`PROC` MIBs) plus `libproc`
  (`proc_listpids`, `proc_pidinfo`, `proc_pidfdinfo`) to walk each process's
  file descriptors and match socket FDs to addresses.
- No root needed for same-user processes; other users' sockets may lack
  attribution.

### Windows

- `GetExtendedTcpTable`/`GetExtendedUdpTable` (IP Helper) return the owning
  PID per socket row directly.
- Process details via `OpenProcess`/`QueryFullProcessImageName` through
  `sysinfo`.

## Edge cases handled

- **Multiple sockets per process / multiple ports per process** — rows are
  independent; the Processes view deduplicates by PID.
- **Shared sockets** — expanded per PID.
- **IPv4/IPv6 dual-stack** — both families queried; `::` and `0.0.0.0`
  wildcards preserved.
- **Permission-restricted sockets** — `owner_unavailable = true`, PID `None`.
- **Processes disappearing mid-scan** — `sysinfo` refresh drops dead PIDs;
  enrichment tolerates missing details.
- **PID reuse** — termination re-verifies executable path and start time.
- **Malformed system data** — parse failures surface as discovery errors,
  not panics.
