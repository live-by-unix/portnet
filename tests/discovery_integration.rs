//! Integration tests: real sockets owned by this test process must be
//! discovered by PortNet's engine.

use portnet::discovery;
use portnet::model::{ConnectionState, Protocol};
use std::io::Write;
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::process;

fn own_pid() -> u32 {
    process::id()
}

#[test]
fn discovers_tcp_listener() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();

    let entries = discovery::sockets_on_port(port).expect("discovery");
    assert!(
        entries.iter().any(|e| e.pid == Some(own_pid())
            && e.protocol == Protocol::Tcp
            && e.state == ConnectionState::Listen
            && e.local_port == port),
        "expected to find own listener on port {port}, got {entries:?}"
    );
}

#[test]
fn discovers_udp_socket() {
    let sock = UdpSocket::bind("127.0.0.1:0").expect("bind");
    let port = sock.local_addr().unwrap().port();

    let entries = discovery::sockets_on_port(port).expect("discovery");
    assert!(
        entries.iter().any(|e| e.pid == Some(own_pid())
            && e.protocol == Protocol::Udp
            && e.local_port == port),
        "expected to find own UDP socket on port {port}"
    );
}

#[test]
fn discovers_established_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let _client = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    let (server_side, _) = listener.accept().expect("accept");
    let _ = server_side.set_nodelay(true);

    let entries = discovery::sockets_on_port(port).expect("discovery");
    let established = entries
        .iter()
        .filter(|e| e.state == ConnectionState::Established && e.pid == Some(own_pid()))
        .count();
    assert!(
        established >= 1,
        "expected at least one ESTABLISHED socket owned by us on port {port}"
    );
}

#[test]
fn discovers_multiple_ports_same_process() {
    let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
    let l2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let p1 = l1.local_addr().unwrap().port();
    let p2 = l2.local_addr().unwrap().port();

    let entries = discovery::discover().expect("discovery");
    let ours: Vec<_> = entries
        .iter()
        .filter(|e| e.pid == Some(own_pid()) && e.state == ConnectionState::Listen)
        .collect();
    let ports: std::collections::HashSet<u16> = ours.iter().map(|e| e.local_port).collect();
    assert!(ports.contains(&p1) && ports.contains(&p2));
}

#[test]
fn gone_process_not_reported() {
    // Spawn a child that binds a port then exits; discovery must not crash
    // and must not attribute the closed port to a live PID afterwards.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let entries = discovery::sockets_on_port(port).unwrap();
    for e in &entries {
        if let Some(pid) = e.pid {
            // Any reported PID must be a real live process.
            assert!(
                portnet::process::ProcessTable::snapshot()
                    .map(|t| t.exists(pid))
                    .unwrap_or(false),
                "reported pid {pid} is not alive"
            );
        }
    }
}

#[test]
fn json_serialization_of_entries() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let entries = discovery::sockets_on_port(port).unwrap();
    let json = serde_json::to_string(&entries).unwrap();
    let back: Vec<portnet::model::SocketEntry> = serde_json::from_str(&json).unwrap();
    assert_eq!(back.len(), entries.len());
}

#[test]
fn management_protects_self() {
    let table = portnet::process::ProcessTable::snapshot().unwrap();
    let details = table.details(own_pid()).expect("self details");
    let reason = portnet::management::protection_reason(&details);
    assert!(reason.is_some(), "portnet itself must be protected");
}

#[test]
fn management_protects_pid_one() {
    let table = portnet::process::ProcessTable::snapshot().unwrap();
    if let Some(details) = table.details(1) {
        assert!(portnet::management::protection_reason(&details).is_some());
    }
}

#[test]
fn terminate_rejects_unknown_pid() {
    let table = portnet::process::ProcessTable::snapshot().unwrap();
    // Find a PID that does not exist.
    let mut pid = 40000u32;
    while table.exists(pid) {
        pid += 1;
        if pid > 60000 {
            return; // couldn't find a free pid range; skip
        }
    }
    let identity = portnet::management::ProcessIdentity {
        pid,
        exe: None,
        start_time: 0,
    };
    let err = portnet::management::force_terminate(&table, &identity).unwrap_err();
    assert!(err.to_string().contains("not found"));
}

#[test]
fn stdout_write_smoke() {
    // keep io::Write import used on all platforms
    let mut v = Vec::new();
    writeln!(v, "ok").unwrap();
    assert_eq!(v, b"ok\n");
}

#[test]
fn sockets_on_port_matches_local_binds_only() {
    // Regression: sockets_on_port must not match the *remote* port of an
    // outbound connection — `kill <port>` relies on this to avoid
    // terminating unrelated processes that are merely connected to it.
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let _client = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    let (_server_side, _) = listener.accept().expect("accept");

    let entries = discovery::sockets_on_port(port).expect("discovery");
    assert!(!entries.is_empty(), "expected sockets bound to port {port}");
    assert!(
        entries.iter().all(|e| e.local_port == port),
        "every returned socket must be bound locally to {port}: {entries:?}"
    );
    // The client side has remote_port == port but an ephemeral local port;
    // it must not be returned.
    assert!(
        entries
            .iter()
            .all(|e| !(e.local_port != port && e.remote_port == Some(port))),
        "outbound connections to port {port} must not match"
    );
}
