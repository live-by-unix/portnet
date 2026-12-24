# FAQ

**Does PortNet need root?**
No for normal use. Without elevation you see all sockets but some
processes (other users', protected system ones) may lack names/PIDs.

**Why does a socket show `?` or no PID?**
The OS denied ownership resolution (permissions) or the socket genuinely
has no owner. PortNet reports this explicitly instead of guessing.

**Is `portnet kill` safe?**
It requires confirmation (TUI dialog or CLI prompt/`--yes`), verifies the
process identity (exe + start time) before signaling, protects critical
system processes and itself, and tries SIGTERM before SIGKILL.

**Why SIGTERM then SIGKILL?**
Graceful termination lets apps clean up (flush buffers, close children).
SIGKILL is a last resort for processes that ignore SIGTERM.

**Does it work over SSH / in tmux?**
Yes — the TUI only needs a TTY with ANSI support; tmux, screen, and SSH
sessions are fine.

**Windows: why does kill feel abrupt?**
Windows lacks Unix signals; `TerminateProcess` is the available primitive.
Console apps honoring `CTRL_BREAK` aren't specially handled — see
platforms.md.

**Can I use it in scripts?**
Yes: `list`, `port`, `inspect`, `connections`, `info` support `--json`,
`--csv`, `--quiet`, `--no-color` and stable exit codes.

**Where is my config?**
`configuration.md` — it's plain JSON you can edit or delete to reset.

**macOS says the binary is damaged / can't be opened?**
Unsigned binary + Gatekeeper quarantine. Run
`xattr -d com.apple.quarantine portnet` after download.

**Does PortNet phone home or send telemetry?**
No. It performs only local OS queries and writes its config file.
