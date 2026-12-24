//! Output formatting: human tables, JSON, and CSV.

use crate::config::SortColumn;
use crate::model::{sort_entries, ProcessInfo, SocketEntry};
use comfy_table::presets::UTF8_FULL;
use comfy_table::{ContentArrangement, Table};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Table,
    Json,
    Csv,
}

pub fn format_sockets(entries: &[SocketEntry], format: OutputFormat) -> String {
    match format {
        OutputFormat::Table => sockets_table(entries),
        OutputFormat::Json => serde_json::to_string_pretty(entries).unwrap_or_default(),
        OutputFormat::Csv => sockets_csv(entries),
    }
}

fn sockets_table(entries: &[SocketEntry]) -> String {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            "PID",
            "PROCESS",
            "LOCAL PORT",
            "LOCAL ADDR",
            "REMOTE PORT",
            "REMOTE ADDR",
            "PROTO",
            "STATE",
            "USER",
        ]);
    for e in entries {
        table.add_row(vec![
            e.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
            e.process_name.clone().unwrap_or_else(|| "-".into()),
            e.local_port.to_string(),
            e.local_addr.to_string(),
            e.remote_port
                .map(|p| p.to_string())
                .unwrap_or_else(|| "-".into()),
            e.remote_addr
                .map(|a| a.to_string())
                .unwrap_or_else(|| "-".into()),
            e.protocol.as_str().to_uppercase(),
            e.state.as_str().to_string(),
            e.user.clone().unwrap_or_else(|| "-".into()),
        ]);
    }
    table.to_string()
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn sockets_csv(entries: &[SocketEntry]) -> String {
    let mut out = String::from(
        "pid,process,local_port,local_addr,remote_port,remote_addr,protocol,state,user\n",
    );
    for e in entries {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            e.pid.map(|p| p.to_string()).unwrap_or_default(),
            csv_escape(e.process_name.as_deref().unwrap_or("")),
            e.local_port,
            e.local_addr,
            e.remote_port.map(|p| p.to_string()).unwrap_or_default(),
            e.remote_addr.map(|a| a.to_string()).unwrap_or_default(),
            e.protocol.as_str(),
            e.state.as_str(),
            csv_escape(e.user.as_deref().unwrap_or("")),
        ));
    }
    out
}

/// Format a process inspection as human-readable text.
pub fn format_process(info: &ProcessInfo) -> String {
    let mut out = String::new();
    let exe = info
        .exe
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unknown".into());
    out.push_str(&format!("Process: {}\n", info.name));
    out.push_str(&format!("PID:      {}\n", info.pid));
    out.push_str(&format!("PPID:     {}\n", info.ppid));
    out.push_str(&format!(
        "User:     {}\n",
        info.user.as_deref().unwrap_or("unknown")
    ));
    out.push_str(&format!("Status:   {}\n", info.status));
    out.push_str(&format!("Exe:      {exe}\n"));
    if !info.cmdline.is_empty() {
        out.push_str(&format!("Cmdline:  {}\n", info.cmdline.join(" ")));
    }
    out.push_str(&format!("Start (uptime s): {}\n", info.start_time));
    out.push_str(&format!("Memory:   {} bytes\n", info.memory_bytes));
    out.push_str(&format!("\nSockets ({}):\n", info.sockets.len()));
    if info.sockets.is_empty() {
        out.push_str("  (none discovered)\n");
    } else {
        out.push_str(&sockets_table(&info.sockets));
    }
    out
}

pub fn format_process_json(info: &ProcessInfo) -> String {
    #[derive(Serialize)]
    struct Wrapper<'a> {
        #[serde(flatten)]
        info: &'a ProcessInfo,
    }
    serde_json::to_string_pretty(&Wrapper { info }).unwrap_or_default()
}

/// Sort helper used by CLI and TUI.
pub fn sort_for_display(entries: &mut [SocketEntry], col: SortColumn, desc: bool) {
    sort_entries(entries, col, desc);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ConnectionState, Protocol, SocketEntry};

    fn entry(pid: Option<u32>) -> SocketEntry {
        SocketEntry {
            protocol: Protocol::Tcp,
            local_addr: "127.0.0.1".parse().unwrap(),
            local_port: 8080,
            remote_addr: Some("10.0.0.1".parse().unwrap()),
            remote_port: Some(443),
            state: ConnectionState::Established,
            pid,
            process_name: Some("test".into()),
            exe: None,
            user: Some("me".into()),
            owner_unavailable: pid.is_none(),
        }
    }

    #[test]
    fn csv_escapes_commas() {
        let mut e = entry(Some(1));
        e.process_name = Some("weird,name".into());
        let csv = sockets_csv(&[e]);
        assert!(csv.contains("\"weird,name\""));
    }

    #[test]
    fn json_is_valid() {
        let json = format_sockets(&[entry(Some(42))], OutputFormat::Json);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed[0]["pid"], 42);
        assert_eq!(parsed[0]["protocol"], "tcp");
    }

    #[test]
    fn table_contains_headers() {
        let t = sockets_table(&[entry(Some(7))]);
        assert!(t.contains("LOCAL PORT"));
        assert!(t.contains("8080"));
    }
}
