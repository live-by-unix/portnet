//! Process table: a snapshot of system processes enriched via `sysinfo`.

use crate::errors::{PortNetError, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind, Users};

/// Static details about a process, independent of sockets.
#[derive(Clone, Debug)]
pub struct ProcessDetails {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub cmdline: Vec<String>,
    pub user: Option<String>,
    pub status: String,
    pub start_time: u64,
    pub memory_bytes: u64,
}

/// A refreshable snapshot of all processes on the system.
pub struct ProcessTable {
    system: System,
    users: Users,
}

impl ProcessTable {
    /// Build a fresh snapshot of every process.
    pub fn snapshot() -> Result<Self> {
        let mut table = Self {
            system: System::new_with_specifics(
                RefreshKind::new().with_processes(process_refresh_kind()),
            ),
            users: Users::new_with_refreshed_list(),
        };
        table.refresh()?;
        Ok(table)
    }

    /// Refresh process data in place.
    pub fn refresh(&mut self) -> Result<()> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            process_refresh_kind(),
        );
        self.users.refresh_list();
        Ok(())
    }

    /// Look up details for a PID. Returns `None` if the process is gone.
    pub fn details(&self, pid: u32) -> Option<ProcessDetails> {
        let pid_t = Pid::from_u32(pid);
        let proc = self.system.process(pid_t)?;
        let user = proc
            .user_id()
            .and_then(|uid| self.users.get_user_by_id(uid))
            .map(|u| u.name().to_string());
        Some(ProcessDetails {
            pid,
            ppid: proc.parent().map(|p| p.as_u32()).unwrap_or(0),
            name: proc.name().to_string_lossy().into_owned(),
            exe: proc.exe().map(|p| p.to_path_buf()),
            cmdline: proc
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            user,
            status: format!("{:?}", proc.status()),
            start_time: proc.start_time(),
            memory_bytes: proc.memory(),
        })
    }

    /// All known PIDs.
    pub fn pids(&self) -> impl Iterator<Item = u32> + '_ {
        self.system.processes().keys().map(|p| p.as_u32())
    }

    /// Refresh a single PID in place; dead processes are removed from the map.
    pub fn refresh_pid(&mut self, pid: u32) {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
            true,
            ProcessRefreshKind::new().with_memory(),
        );
    }

    /// Check whether a PID still refers to a live process.
    /// Note: reflects the last refresh; call [`Self::refresh_pid`] or
    /// [`Self::refresh`] first for a current answer.
    pub fn exists(&self, pid: u32) -> bool {
        self.system.process(Pid::from_u32(pid)).is_some()
    }

    /// Fetch a raw `sysinfo::Process` handle for signal operations.
    pub fn raw_process(&self, pid: u32) -> Option<&sysinfo::Process> {
        self.system.process(Pid::from_u32(pid))
    }
}

fn process_refresh_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::new()
        .with_memory()
        .with_cpu()
        .with_user(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cwd(UpdateKind::Never)
        .with_environ(UpdateKind::Never)
        .with_root(UpdateKind::Never)
}

/// Convenience: build details map for a set of PIDs.
pub fn details_for_pids(pids: &[u32]) -> HashMap<u32, ProcessDetails> {
    let table = match ProcessTable::snapshot() {
        Ok(t) => t,
        Err(_) => return HashMap::new(),
    };
    pids.iter()
        .filter_map(|&p| table.details(p).map(|d| (p, d)))
        .collect()
}

/// Verify a process still exists and (when expected values are given)
/// still matches the identity observed earlier. Guards against PID reuse
/// between discovery and a destructive action.
pub fn verify_identity(
    table: &ProcessTable,
    pid: u32,
    expected_exe: Option<&std::path::Path>,
    expected_start: Option<u64>,
) -> Result<ProcessDetails> {
    let details = table
        .details(pid)
        .ok_or(PortNetError::ProcessNotFound(pid))?;
    if let Some(expected) = expected_start {
        if details.start_time != expected {
            return Err(PortNetError::Other(format!(
                "process {pid} identity changed since inspection (possible PID reuse); aborting"
            )));
        }
    }
    if let (Some(exp), Some(act)) = (expected_exe, details.exe.as_deref()) {
        if exp != act {
            return Err(PortNetError::Other(format!(
                "process {pid} executable changed since inspection (possible PID reuse); aborting"
            )));
        }
    }
    Ok(details)
}
