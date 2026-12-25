# Getting started

## Launch the TUI

```sh
portnet
```

You will see:

- A **header** with live status, last refresh time, and aggregate stats
  (total sockets, TCP, UDP, listening, processes).
- **Tabs** to switch between *Sockets* (dashboard), *Connections*, and
  *Processes* views.
- A **table** of sockets: PID, process name, local/remote endpoints,
  protocol, state, and user.
- A **footer** with the active key bindings.

Navigation: arrows or `j` to move (`k` terminates — see below), `Tab` to
change views, `/` to search, `Enter` to inspect, `k`/`K` to terminate (with
confirmation), `r` to refresh, `?` for help, `q` or `Ctrl+C` to quit.

## Common workflows

### "What is listening on port 3000?"

```sh
portnet port 3000
```

or in the TUI press `p`, type `3000`, and review the port view.

### "Which process owns this connection?"

Switch to the **Connections** view (`2` or `Tab`), find the row, press
`Enter` for the process inspector.

### "Kill the process squatting on port 8080"

```sh
portnet kill 8080
```

PortNet lists the candidate PIDs, shows their details, asks for
confirmation, sends SIGTERM, and escalates to SIGKILL only if needed and
confirmed. If several processes share the port, re-run with
`portnet kill <pid> --pid`.

### "Watch my dev server ports"

```sh
portnet watch --interval-ms 1000
```

## First-run notes

- On first launch PortNet creates its config directory but does not modify
  anything else.
- No root privileges are needed for ordinary use; some system processes may
  show limited details without elevation.
