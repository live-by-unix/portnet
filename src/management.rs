//! Safe process management: termination with confirmation handled by callers,
//! identity verification, and protection of critical processes.

use crate::errors::{PortNetError, Result};
use crate::process::{verify_identity, ProcessDetails, ProcessTable};
use std::time::{Duration, Instant};
use sysinfo::Signal;

/// Processes we refuse to terminate under any circumstances.
const PROTECTED_NAMES: &[&str] = &[
    "launchd",
    "init",
    "systemd",
    "kernel_task",
    "system",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "smss",
    "csrss",
];

const PROTECTED_EXES: &[&str] = &[
    "/sbin/launchd",
    "/sbin/init",
    "/usr/lib/systemd/systemd",
    "/lib/systemd/systemd",
    "/usr/lib/systemd/systemd-logind",
    "/sbin/systemd",
    "/sbin/winit",
];

/// Identity captured at inspection time, used to guard against PID reuse.
#[derive(Clone, Debug)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub exe: Option<std::path::PathBuf>,
    pub start_time: u64,
}

impl From<&ProcessDetails> for ProcessIdentity {
    fn from(d: &ProcessDetails) -> Self {
        Self {
            pid: d.pid,
            exe: d.exe.clone(),
            start_time: d.start_time,
        }
    }
}

/// Decide whether a PID is protected from termination.
pub fn protection_reason(details: &ProcessDetails) -> Option<String> {
    if details.pid == std::process::id() {
        return Some("it is the PortNet process itself".to_string());
    }
    if details.pid <= 1 {
        return Some("it is the system init process".to_string());
    }
    let name = details.name.to_lowercase();
    if PROTECTED_NAMES.contains(&name.as_str()) {
        return Some(format!("'{name}' is a critical system process"));
    }
    if let Some(exe) = &details.exe {
        let exe_str = exe.to_string_lossy().to_lowercase();
        if PROTECTED_EXES
            .iter()
            .any(|p| exe_str == *p || exe_str.ends_with(p))
        {
            return Some(format!("executable '{}' is protected", exe.display()));
        }
    }
    None
}

/// Gracefully terminate a process: SIGTERM (unix) / CTRL_BREAK or terminate
/// fallback on Windows. Waits for exit; escalates to SIGKILL only when
/// `escalate` is true and the process ignores the graceful request.
pub fn terminate(
    table: &mut ProcessTable,
    identity: &ProcessIdentity,
    escalate: bool,
    timeout: Duration,
) -> Result<()> {
    let details = verify_identity(
        table,
        identity.pid,
        identity.exe.as_deref(),
        Some(identity.start_time),
    )?;

    if let Some(reason) = protection_reason(&details) {
        return Err(PortNetError::ProtectedProcess {
            pid: identity.pid,
            reason,
        });
    }

    let proc = table
        .raw_process(identity.pid)
        .ok_or(PortNetError::ProcessNotFound(identity.pid))?;

    // Graceful first.
    let graceful = proc.kill_with(Signal::Term);
    match graceful {
        Some(true) => {}
        Some(false) => {
            return Err(PortNetError::TerminateFailed {
                pid: identity.pid,
                reason: "signal delivery failed (insufficient permissions?)".into(),
            })
        }
        None => {
            // Platform does not support SIGTERM; fall back to hard kill.
            if !proc.kill() {
                return Err(PortNetError::TerminateFailed {
                    pid: identity.pid,
                    reason: "termination signal could not be delivered".into(),
                });
            }
        }
    }

    // Wait for exit, refreshing the single PID each tick so liveness is
    // current rather than snapshot-stale.
    let deadline = Instant::now() + timeout;
    loop {
        table.refresh_pid(identity.pid);
        if !table.exists(identity.pid) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    table.refresh_pid(identity.pid);
    if table.exists(identity.pid) {
        if !escalate {
            return Err(PortNetError::TerminateTimeout {
                pid: identity.pid,
                secs: timeout.as_secs(),
            });
        }
        // Re-verify identity before the destructive escalation.
        verify_identity(
            table,
            identity.pid,
            identity.exe.as_deref(),
            Some(identity.start_time),
        )?;
        let proc = table
            .raw_process(identity.pid)
            .ok_or(PortNetError::ProcessNotFound(identity.pid))?;
        if !proc.kill_with(Signal::Kill).unwrap_or_else(|| proc.kill()) {
            return Err(PortNetError::TerminateFailed {
                pid: identity.pid,
                reason: "force kill failed".into(),
            });
        }
        // Brief wait for the kill to land.
        let deadline = Instant::now() + Duration::from_secs(5);
        while {
            table.refresh_pid(identity.pid);
            table.exists(identity.pid)
        } && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        table.refresh_pid(identity.pid);
        if table.exists(identity.pid) {
            return Err(PortNetError::TerminateFailed {
                pid: identity.pid,
                reason: "process still alive after SIGKILL".into(),
            });
        }
    }
    Ok(())
}

/// Force-kill immediately without graceful phase (used when user explicitly
/// requests `--force`).
pub fn force_terminate(table: &ProcessTable, identity: &ProcessIdentity) -> Result<()> {
    let details = verify_identity(
        table,
        identity.pid,
        identity.exe.as_deref(),
        Some(identity.start_time),
    )?;
    if let Some(reason) = protection_reason(&details) {
        return Err(PortNetError::ProtectedProcess {
            pid: identity.pid,
            reason,
        });
    }
    let proc = table
        .raw_process(identity.pid)
        .ok_or(PortNetError::ProcessNotFound(identity.pid))?;
    let ok = proc.kill_with(Signal::Kill).unwrap_or_else(|| proc.kill());
    if !ok {
        return Err(PortNetError::TerminateFailed {
            pid: identity.pid,
            reason: "kill signal could not be delivered (insufficient permissions?)".into(),
        });
    }
    Ok(())
}

/// Resolve the set of unique PIDs associated with a port, for `kill <port>`.
pub fn pids_for_port(entries: &[crate::model::SocketEntry]) -> Vec<u32> {
    let mut pids: Vec<u32> = entries.iter().filter_map(|e| e.pid).collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// Human-readable confirmation prompt line for display.
pub fn describe_target(details: &ProcessDetails) -> String {
    let exe = details
        .exe
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unknown".into());
    let user = details.user.as_deref().unwrap_or("unknown");
    format!(
        "pid {} '{}' (user {}, exe {})",
        details.pid, details.name, user, exe
    )
}
