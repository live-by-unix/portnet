//! Core data model for PortNet.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;
use std::path::PathBuf;

/// Network protocol of a socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
        }
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Protocol {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "tcp" => Ok(Protocol::Tcp),
            "udp" => Ok(Protocol::Udp),
            other => Err(format!("unknown protocol '{other}' (expected tcp or udp)")),
        }
    }
}

/// TCP connection state. UDP sockets have no connection state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectionState {
    Closed,
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
    DeleteTcb,
    Unknown,
    /// UDP sockets and sockets whose state could not be determined.
    NotApplicable,
}

impl ConnectionState {
    pub fn as_str(self) -> &'static str {
        match self {
            ConnectionState::Closed => "CLOSED",
            ConnectionState::Listen => "LISTEN",
            ConnectionState::SynSent => "SYN_SENT",
            ConnectionState::SynReceived => "SYN_RCVD",
            ConnectionState::Established => "ESTABLISHED",
            ConnectionState::FinWait1 => "FIN_WAIT_1",
            ConnectionState::FinWait2 => "FIN_WAIT_2",
            ConnectionState::CloseWait => "CLOSE_WAIT",
            ConnectionState::Closing => "CLOSING",
            ConnectionState::LastAck => "LAST_ACK",
            ConnectionState::TimeWait => "TIME_WAIT",
            ConnectionState::DeleteTcb => "DELETE_TCB",
            ConnectionState::Unknown => "UNKNOWN",
            ConnectionState::NotApplicable => "-",
        }
    }

    /// Broad classification used for filtering.
    pub fn category(self) -> &'static str {
        match self {
            ConnectionState::Listen => "listen",
            ConnectionState::Established => "established",
            ConnectionState::TimeWait | ConnectionState::CloseWait => "closing",
            ConnectionState::Closed => "closed",
            ConnectionState::NotApplicable => "other",
            _ => "transient",
        }
    }

    /// Parse a user-supplied state filter.
    pub fn parse_filter(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "listen" | "listening" => Some(ConnectionState::Listen),
            "established" | "estab" => Some(ConnectionState::Established),
            "closed" => Some(ConnectionState::Closed),
            "time_wait" | "timewait" => Some(ConnectionState::TimeWait),
            "close_wait" | "closewait" => Some(ConnectionState::CloseWait),
            "syn_sent" | "synsent" => Some(ConnectionState::SynSent),
            "syn_received" | "synreceived" | "syn_rcvd" => Some(ConnectionState::SynReceived),
            "fin_wait1" | "finwait1" => Some(ConnectionState::FinWait1),
            "fin_wait2" | "finwait2" => Some(ConnectionState::FinWait2),
            "closing" => Some(ConnectionState::Closing),
            "last_ack" | "lastack" => Some(ConnectionState::LastAck),
            "delete_tcb" | "deletetcb" => Some(ConnectionState::DeleteTcb),
            _ => None,
        }
    }
}

impl fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single network socket row: one socket bound to one owning PID.
///
/// A socket may appear multiple times when multiple processes share it
/// (e.g. forked children, port reuse).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocketEntry {
    pub protocol: Protocol,
    pub local_addr: IpAddr,
    pub local_port: u16,
    pub remote_addr: Option<IpAddr>,
    pub remote_port: Option<u16>,
    pub state: ConnectionState,
    /// Owning PID, if the OS allowed ownership resolution.
    /// `None` means ownership is *unavailable*, not "no process".
    pub pid: Option<u32>,
    pub process_name: Option<String>,
    pub exe: Option<PathBuf>,
    pub user: Option<String>,
    /// True when the platform could not determine socket ownership at all
    /// (permission denied, unsupported backend). Distinct from a socket that
    /// genuinely has no associated PID.
    #[serde(default)]
    pub owner_unavailable: bool,
}

impl SocketEntry {
    pub fn local_endpoint(&self) -> String {
        format!("{}:{}", self.local_addr, self.local_port)
    }

    pub fn remote_endpoint(&self) -> String {
        match (self.remote_addr, self.remote_port) {
            (Some(a), Some(p)) => format!("{a}:{p}"),
            _ => "-".to_string(),
        }
    }

    pub fn is_listening(&self) -> bool {
        self.state == ConnectionState::Listen
    }

    pub fn matches_search(&self, needle: &str) -> bool {
        let n = needle.to_lowercase();
        self.local_addr.to_string().contains(&n)
            || self.remote_endpoint().to_lowercase().contains(&n)
            || self
                .process_name
                .as_deref()
                .is_some_and(|p| p.to_lowercase().contains(&n))
            || self.local_port.to_string() == n
            || self.pid.is_some_and(|p| p.to_string() == n)
    }
}

/// Detailed view of a single process.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub cmdline: Vec<String>,
    pub user: Option<String>,
    pub status: String,
    /// Seconds since epoch (platform start time).
    pub start_time: u64,
    pub memory_bytes: u64,
    pub sockets: Vec<SocketEntry>,
}

/// Summary statistics for the dashboard header.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SocketStats {
    pub total: usize,
    pub tcp: usize,
    pub udp: usize,
    pub listening: usize,
    pub established: usize,
    pub processes: usize,
    pub owner_unavailable: usize,
}

impl SocketStats {
    pub fn compute(entries: &[SocketEntry]) -> Self {
        let mut s = SocketStats {
            total: entries.len(),
            ..Default::default()
        };
        let mut pids = std::collections::HashSet::new();
        for e in entries {
            match e.protocol {
                Protocol::Tcp => s.tcp += 1,
                Protocol::Udp => s.udp += 1,
            }
            if e.is_listening() {
                s.listening += 1;
            }
            if e.state == ConnectionState::Established {
                s.established += 1;
            }
            if let Some(pid) = e.pid {
                pids.insert(pid);
            }
            if e.owner_unavailable {
                s.owner_unavailable += 1;
            }
        }
        s.processes = pids.len();
        s
    }
}

/// Sort socket entries in place by the given column.
pub fn sort_entries(entries: &mut [SocketEntry], col: crate::config::SortColumn, desc: bool) {
    use crate::config::SortColumn::*;
    let key = |e: &SocketEntry| -> String {
        match col {
            LocalPort => format!("{:06}", e.local_port),
            Pid => e.pid.map(|p| format!("{p:010}")).unwrap_or_default(),
            ProcessName => e.process_name.clone().unwrap_or_default(),
            Protocol => e.protocol.as_str().to_string(),
            State => e.state.as_str().to_string(),
            LocalAddr => e.local_addr.to_string(),
            Remote => e.remote_endpoint(),
        }
    };
    entries.sort_by(|a, b| {
        let ord = key(a).cmp(&key(b));
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

/// Filter applied to socket listings.
#[derive(Clone, Debug, Default)]
pub struct SocketFilter {
    pub protocol: Option<Protocol>,
    pub state: Option<ConnectionState>,
    /// `listen`/`established` convenience handled through `state`.
    pub search: Option<String>,
    pub pid: Option<u32>,
    pub port: Option<u16>,
}

impl SocketFilter {
    pub fn matches(&self, e: &SocketEntry) -> bool {
        if let Some(p) = self.protocol {
            if e.protocol != p {
                return false;
            }
        }
        if let Some(st) = self.state {
            if e.state != st {
                return false;
            }
        }
        if let Some(pid) = self.pid {
            if e.pid != Some(pid) {
                return false;
            }
        }
        if let Some(port) = self.port {
            if e.local_port != port && e.remote_port != Some(port) {
                return false;
            }
        }
        if let Some(q) = &self.search {
            if !q.is_empty() && !e.matches_search(q) {
                return false;
            }
        }
        true
    }

    pub fn apply(&self, entries: &[SocketEntry]) -> Vec<SocketEntry> {
        entries
            .iter()
            .filter(|e| self.matches(e))
            .cloned()
            .collect()
    }
}
