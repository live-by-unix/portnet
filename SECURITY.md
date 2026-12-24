# Security Policy

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities.

Report privately via GitHub: <https://github.com/live-by-unix/portnet/security/advisories/new>

Include:

- A description of the issue and its impact.
- Steps to reproduce.
- Affected version(s).

You can expect an initial response within a few days.

## Scope notes

PortNet is a process inspection and management tool. Relevant classes of
issues include:

- Crashes or terminal corruption triggered by malformed system data.
- Bypasses of the process-termination safety checks.
- Information disclosure beyond what the invoking user could already see
  (e.g., via `lsof`, `netstat`, or `/proc`).

PortNet never elevates privileges, never executes shell commands on behalf
of the user, and always requires explicit confirmation before terminating a
process.

## Supported versions

Only the latest release receives security fixes.
