//! Network socket discovery.
//!
//! Uses the `netstat2` crate, which wraps native OS APIs on each platform:
//!   * Linux/Android: netlink + `/proc` inode → PID resolution
//!   * macOS: `sysctl`/`libproc` socket inspection
//!   * Windows: IP Helper `GetExtended*Table` APIs
//!
//! The result is enriched with process metadata from [`ProcessTable`].

use crate::errors::Result;
use crate::model::{ConnectionState, Protocol, SocketEntry, SocketFilter, SocketStats};
use crate::process::ProcessTable;
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};

/// Result of a discovery pass: socket rows plus the process snapshot used
/// to enrich them (reused by callers that need process details, e.g. the TUI).
pub struct Discovery {
    pub entries: Vec<SocketEntry>,
    pub table: ProcessTable,
}

/// Discover all TCP/UDP sockets (IPv4 + IPv6) with owning processes.
pub fn discover() -> Result<Vec<SocketEntry>> {
    Ok(discover_full()?.entries)
}

/// Discover sockets and retain the process table snapshot.
pub fn discover_full() -> Result<Discovery> {
    let sockets = get_sockets_info(
        AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
        ProtocolFlags::TCP | ProtocolFlags::UDP,
    )
    .map_err(|e| crate::errors::PortNetError::Discovery(e.to_string()))?;

    // Collect every PID referenced so we only pay for process lookups we need.
    let mut wanted: Vec<u32> = sockets
        .iter()
        .flat_map(|s| s.associated_pids.iter().copied())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();

    let table = ProcessTable::snapshot()?;
    let mut entries = Vec::with_capacity(sockets.len());
    for sock in &sockets {
        match &sock.protocol_socket_info {
            ProtocolSocketInfo::Tcp(t) => {
                let state = map_tcp_state(t.state);
                // Platforms report listeners with a wildcard remote endpoint
                // (0.0.0.0:0 / [::]:0). Normalize that to "no remote".
                let has_remote = t.remote_port != 0;
                push_entries(
                    &mut entries,
                    &table,
                    Protocol::Tcp,
                    t.local_addr,
                    t.local_port,
                    has_remote.then_some(t.remote_addr),
                    has_remote.then_some(t.remote_port),
                    state,
                    &sock.associated_pids,
                );
            }
            ProtocolSocketInfo::Udp(u) => {
                push_entries(
                    &mut entries,
                    &table,
                    Protocol::Udp,
                    u.local_addr,
                    u.local_port,
                    None,
                    None,
                    ConnectionState::NotApplicable,
                    &sock.associated_pids,
                );
            }
        }
    }
    Ok(Discovery { entries, table })
}

#[allow(clippy::too_many_arguments)]
fn push_entries(
    out: &mut Vec<SocketEntry>,
    table: &ProcessTable,
    protocol: Protocol,
    local_addr: std::net::IpAddr,
    local_port: u16,
    remote_addr: Option<std::net::IpAddr>,
    remote_port: Option<u16>,
    state: ConnectionState,
    pids: &[u32],
) {
    if pids.is_empty() {
        // Ownership could not be resolved. Represent explicitly rather than
        // fabricating an owner.
        out.push(SocketEntry {
            protocol,
            local_addr,
            local_port,
            remote_addr,
            remote_port,
            state,
            pid: None,
            process_name: None,
            exe: None,
            user: None,
            owner_unavailable: true,
        });
        return;
    }
    for &pid in pids {
        let details = table.details(pid);
        out.push(SocketEntry {
            protocol,
            local_addr,
            local_port,
            remote_addr,
            remote_port,
            state,
            pid: Some(pid),
            process_name: details.as_ref().map(|d| d.name.clone()),
            exe: details.as_ref().and_then(|d| d.exe.clone()),
            user: details.as_ref().and_then(|d| d.user.clone()),
            owner_unavailable: false,
        });
    }
}

fn map_tcp_state(state: TcpState) -> ConnectionState {
    match state {
        TcpState::Closed => ConnectionState::Closed,
        TcpState::Listen => ConnectionState::Listen,
        TcpState::SynSent => ConnectionState::SynSent,
        TcpState::SynReceived => ConnectionState::SynReceived,
        TcpState::Established => ConnectionState::Established,
        TcpState::FinWait1 => ConnectionState::FinWait1,
        TcpState::FinWait2 => ConnectionState::FinWait2,
        TcpState::CloseWait => ConnectionState::CloseWait,
        TcpState::Closing => ConnectionState::Closing,
        TcpState::LastAck => ConnectionState::LastAck,
        TcpState::TimeWait => ConnectionState::TimeWait,
        TcpState::DeleteTcb => ConnectionState::DeleteTcb,
        TcpState::Unknown => ConnectionState::Unknown,
    }
}

/// Discover, filter, and compute stats in one call.
pub fn discover_filtered(filter: &SocketFilter) -> Result<(Vec<SocketEntry>, SocketStats)> {
    let all = discover()?;
    let filtered = filter.apply(&all);
    let stats = SocketStats::compute(&filtered);
    Ok((filtered, stats))
}

/// Find sockets bound to a specific local port.
///
/// Only `local_port` matches: a socket that merely has an outbound
/// connection *to* `port` is not "on" that port. This matters for
/// `kill <port>`, which must never target processes that only happen
/// to be connected to the port.
pub fn sockets_on_port(port: u16) -> Result<Vec<SocketEntry>> {
    let all = discover()?;
    Ok(all.into_iter().filter(|e| e.local_port == port).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_returns_entries() {
        let entries = discover().expect("discovery should work on this host");
        // Sanity: on any real system there is at least loopback or some socket.
        // We only assert the call succeeds and entries are well-formed.
        for e in &entries {
            assert!(e.remote_port.is_none() || e.remote_addr.is_some());
        }
    }

    #[test]
    fn filter_by_protocol() {
        let f = SocketFilter {
            protocol: Some(Protocol::Tcp),
            ..Default::default()
        };
        let entries = discover().unwrap();
        for e in f.apply(&entries) {
            assert_eq!(e.protocol, Protocol::Tcp);
        }
    }

    #[test]
    fn stats_computed() {
        let entries = vec![
            SocketEntry {
                protocol: Protocol::Tcp,
                local_addr: "127.0.0.1".parse().unwrap(),
                local_port: 80,
                remote_addr: None,
                remote_port: None,
                state: ConnectionState::Listen,
                pid: Some(1),
                process_name: Some("x".into()),
                exe: None,
                user: None,
                owner_unavailable: false,
            },
            SocketEntry {
                protocol: Protocol::Udp,
                local_addr: "0.0.0.0".parse().unwrap(),
                local_port: 53,
                remote_addr: None,
                remote_port: None,
                state: ConnectionState::NotApplicable,
                pid: None,
                process_name: None,
                exe: None,
                user: None,
                owner_unavailable: true,
            },
        ];
        let s = SocketStats::compute(&entries);
        assert_eq!(s.total, 2);
        assert_eq!(s.tcp, 1);
        assert_eq!(s.udp, 1);
        assert_eq!(s.listening, 1);
        assert_eq!(s.processes, 1);
        assert_eq!(s.owner_unavailable, 1);
    }
}
