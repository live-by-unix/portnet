//! Command-line interface: argument parsing and command dispatch.

use crate::config::{Config, SortColumn};
use crate::discovery;
use crate::errors::{PortNetError, Result};
use crate::management::{self, ProcessIdentity};
use crate::model::{ConnectionState, Protocol, SocketEntry, SocketFilter};
use crate::output::{self, OutputFormat};
use crate::process::ProcessTable;
use clap::{Parser, Subcommand, ValueEnum};
use std::io::{self, IsTerminal, Write};

#[derive(Parser, Debug)]
#[command(
    name = "portnet",
    version,
    about = "Discover, inspect, monitor, and manage processes by network port",
    long_about = "PortNet is a cross-platform network process discovery and management tool.\n\
                  Run without arguments to open the interactive terminal UI.",
    after_help = "Examples:\n  \
                  portnet                    Open the interactive TUI\n  \
                  portnet list               List all sockets and owning processes\n  \
                  portnet list --protocol tcp --state listen\n  \
                  portnet port 3000          Inspect everything on port 3000\n  \
                  portnet inspect 1234       Inspect process 1234\n  \
                  portnet kill 3000          Terminate process(es) on port 3000\n  \
                  portnet watch              Live-monitor network activity\n  \
                  portnet info               System and PortNet information"
)]
pub struct Cli {
    /// Emit machine-readable JSON.
    #[arg(long, global = true)]
    pub json: bool,

    /// Emit CSV output.
    #[arg(long, global = true, conflicts_with = "json")]
    pub csv: bool,

    /// Minimal output: one line per entry, no decoration.
    #[arg(long, global = true, short = 'q')]
    pub quiet: bool,

    /// Disable ANSI colors and styled output.
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ShellKind {
    #[value(name = "bash")]
    Bash,
    #[value(name = "zsh")]
    Zsh,
    #[value(name = "fish")]
    Fish,
    #[value(name = "powershell")]
    PowerShell,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// List discovered network sockets and their owning processes.
    List(ListArgs),

    /// Inspect all sockets associated with a port.
    Port {
        /// Port number (1-65535).
        port: u16,
    },

    /// Inspect a process by PID, including its sockets.
    Inspect {
        /// Process ID.
        pid: u32,
    },

    /// Show network connections (sockets with remote endpoints).
    Connections(ListArgs),

    /// Continuously monitor network activity.
    Watch {
        /// Refresh interval in milliseconds.
        #[arg(long, default_value_t = 2000)]
        interval_ms: u64,
    },

    /// Request termination of process(es) using a port, or a PID with --pid.
    Kill {
        /// Port number, or PID when --pid is given.
        target: String,
        /// Interpret target as a PID instead of a port.
        #[arg(long)]
        pid: bool,
        /// Force-kill (SIGKILL) instead of graceful termination.
        #[arg(long)]
        force: bool,
        /// Skip the interactive confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Show system and PortNet information.
    Info,

    /// Show version information.
    Version,

    /// Generate shell completion scripts.
    Completion {
        /// Shell to generate completions for.
        #[arg(value_enum)]
        shell: ShellKind,
    },
}

#[derive(clap::Args, Debug, Clone)]
pub struct ListArgs {
    /// Filter by protocol.
    #[arg(long, value_enum)]
    pub protocol: Option<ProtoArg>,

    /// Filter by connection state (listen, established, closed, time_wait, ...).
    #[arg(long)]
    pub state: Option<String>,

    /// Filter by owning PID.
    #[arg(long)]
    pub pid: Option<u32>,

    /// Sort column.
    #[arg(long, value_enum, default_value = "port")]
    pub sort: SortArg,

    /// Sort descending.
    #[arg(long)]
    pub desc: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ProtoArg {
    Tcp,
    Udp,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SortArg {
    Port,
    Pid,
    Process,
    Protocol,
    State,
    LocalAddr,
    Remote,
}

impl SortArg {
    fn to_sort_column(self) -> SortColumn {
        match self {
            SortArg::Port => SortColumn::LocalPort,
            SortArg::Pid => SortColumn::Pid,
            SortArg::Process => SortColumn::ProcessName,
            SortArg::Protocol => SortColumn::Protocol,
            SortArg::State => SortColumn::State,
            SortArg::LocalAddr => SortColumn::LocalAddr,
            SortArg::Remote => SortColumn::Remote,
        }
    }
}

fn proto_arg(p: ProtoArg) -> Protocol {
    match p {
        ProtoArg::Tcp => Protocol::Tcp,
        ProtoArg::Udp => Protocol::Udp,
    }
}

fn parse_state(s: &str) -> Result<ConnectionState> {
    ConnectionState::parse_filter(s).ok_or_else(|| {
        PortNetError::Other(format!(
            "unknown state '{s}' (try: listen, established, closed, time_wait, close_wait, syn_sent, syn_received, fin_wait1, fin_wait2, closing, last_ack)"
        ))
    })
}

fn output_format(cli: &Cli) -> OutputFormat {
    if cli.json {
        OutputFormat::Json
    } else if cli.csv {
        OutputFormat::Csv
    } else {
        OutputFormat::Table
    }
}

fn build_filter(args: &ListArgs) -> Result<SocketFilter> {
    Ok(SocketFilter {
        protocol: args.protocol.map(proto_arg),
        state: args.state.as_deref().map(parse_state).transpose()?,
        search: None,
        pid: args.pid,
        port: None,
    })
}

pub fn run(cli: Cli) -> Result<()> {
    match cli.command.clone() {
        None => crate::tui::run(),
        Some(Commands::List(args)) => cmd_list(&cli, &args, false),
        Some(Commands::Connections(args)) => cmd_list(&cli, &args, true),
        Some(Commands::Port { port }) => cmd_port(&cli, port),
        Some(Commands::Inspect { pid }) => cmd_inspect(&cli, pid),
        Some(Commands::Watch { interval_ms }) => cmd_watch(&cli, interval_ms),
        Some(Commands::Kill {
            target,
            pid,
            force,
            yes,
        }) => cmd_kill(&cli, &target, pid, force, yes),
        Some(Commands::Info) => cmd_info(&cli),
        Some(Commands::Version) => {
            println!("portnet {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(Commands::Completion { shell }) => cmd_completion(shell),
    }
}

fn emit_entries(cli: &Cli, entries: &[SocketEntry], sorted_desc: bool, sort: SortArg) {
    let mut owned = entries.to_vec();
    output::sort_for_display(&mut owned, sort.to_sort_column(), sorted_desc);
    let format = output_format(cli);
    if cli.quiet && format == OutputFormat::Table {
        for e in &owned {
            println!(
                "{}\t{}\t{}:{}\t{}\t{}\t{}",
                e.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                e.process_name.as_deref().unwrap_or("-"),
                e.local_addr,
                e.local_port,
                e.remote_endpoint(),
                e.protocol.as_str().to_uppercase(),
                e.state.as_str()
            );
        }
    } else {
        println!("{}", output::format_sockets(&owned, format));
    }
}

fn cmd_list(cli: &Cli, args: &ListArgs, connections_only: bool) -> Result<()> {
    let filter = build_filter(args)?;
    let all = discovery::discover()?;
    let mut entries: Vec<SocketEntry> = all.into_iter().filter(|e| filter.matches(e)).collect();
    if connections_only {
        entries.retain(|e| e.remote_addr.is_some() || e.state == ConnectionState::Established);
    }
    if cli.json || cli.csv || !cli.quiet {
        // stats line suppressed in machine formats and quiet mode
    }
    if format_is_human(cli) && !cli.quiet {
        let stats = crate::model::SocketStats::compute(&entries);
        eprintln!(
            "{} sockets | {} tcp | {} udp | {} listening | {} processes",
            stats.total, stats.tcp, stats.udp, stats.listening, stats.processes
        );
    }
    if entries.is_empty() && format_is_human(cli) {
        eprintln!("(no matching sockets)");
    }
    emit_entries(cli, &entries, args.desc, args.sort);
    Ok(())
}

fn format_is_human(cli: &Cli) -> bool {
    output_format(cli) == OutputFormat::Table
}

fn cmd_port(cli: &Cli, port: u16) -> Result<()> {
    let entries = discovery::sockets_on_port(port)?;
    if entries.is_empty() {
        if format_is_human(cli) {
            eprintln!("No sockets found on port {port}.");
        }
        return Ok(());
    }
    if format_is_human(cli) && !cli.quiet {
        println!("Sockets on port {port}:");
        println!();
    }
    emit_entries(cli, &entries, false, SortArg::Port);
    Ok(())
}

fn cmd_inspect(cli: &Cli, pid: u32) -> Result<()> {
    let table = ProcessTable::snapshot()?;
    let details = table
        .details(pid)
        .ok_or(PortNetError::ProcessNotFound(pid))?;
    let all = discovery::discover()?;
    let sockets: Vec<SocketEntry> = all.into_iter().filter(|e| e.pid == Some(pid)).collect();
    let info = crate::model::ProcessInfo {
        pid: details.pid,
        ppid: details.ppid,
        name: details.name,
        exe: details.exe,
        cmdline: details.cmdline,
        user: details.user,
        status: details.status,
        start_time: details.start_time,
        memory_bytes: details.memory_bytes,
        sockets,
    };
    if output_format(cli) == OutputFormat::Json {
        println!("{}", output::format_process_json(&info));
    } else if cli.quiet {
        println!("{}\t{}", info.pid, info.name);
    } else {
        println!("{}", output::format_process(&info));
    }
    Ok(())
}

fn cmd_watch(cli: &Cli, interval_ms: u64) -> Result<()> {
    let interval = std::time::Duration::from_millis(interval_ms.max(200));
    loop {
        let all = discovery::discover()?;
        // clear screen (ANSI) for a live-refresh effect
        print!("\x1b[2J\x1b[H");
        let _ = io::stdout().flush();
        println!("PortNet watch — {} — Ctrl-C to quit", chrono_free_now());
        println!();
        let stats = crate::model::SocketStats::compute(&all);
        println!(
            "{} sockets | {} tcp | {} udp | {} listening | {} processes",
            stats.total, stats.tcp, stats.udp, stats.listening, stats.processes
        );
        println!();
        let mut entries = all;
        output::sort_for_display(&mut entries, SortColumn::LocalPort, false);
        let format = output_format(cli);
        if format == OutputFormat::Table && cli.quiet {
            for e in &entries {
                println!(
                    "{}\t{}\t{}:{}\t{}\t{}\t{}",
                    e.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                    e.process_name.as_deref().unwrap_or("-"),
                    e.local_addr,
                    e.local_port,
                    e.remote_endpoint(),
                    e.protocol.as_str().to_uppercase(),
                    e.state.as_str()
                );
            }
        } else {
            println!("{}", output::format_sockets(&entries, format));
        }
        std::thread::sleep(interval);
    }
}

fn chrono_free_now() -> String {
    // No chrono dependency: use std::time for a monotonic-ish stamp is not
    // wall-clock; use SystemTime formatted via Debug for simplicity.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}", now.as_secs(), now.subsec_millis())
}

fn cmd_kill(cli: &Cli, target: &str, is_pid: bool, force: bool, yes: bool) -> Result<()> {
    let mut table = ProcessTable::snapshot()?;

    let identities: Vec<ProcessIdentity> = if is_pid {
        let pid: u32 = target
            .parse()
            .map_err(|_| PortNetError::InvalidPid(target.to_string()))?;
        let d = table
            .details(pid)
            .ok_or(PortNetError::ProcessNotFound(pid))?;
        vec![ProcessIdentity::from(&d)]
    } else {
        let port: u16 = target
            .parse()
            .map_err(|_| PortNetError::InvalidPort(target.parse().unwrap_or(u32::MAX)))?;
        let entries = discovery::sockets_on_port(port)?;
        let pids = management::pids_for_port(&entries);
        if pids.is_empty() {
            eprintln!("No processes found associated with port {port}.");
            return Ok(());
        }
        let mut ids = Vec::new();
        for pid in pids {
            if let Some(d) = table.details(pid) {
                ids.push(ProcessIdentity::from(&d));
            }
        }
        ids
    };

    if identities.is_empty() {
        eprintln!("No live processes matched.");
        return Ok(());
    }

    // Show what will be targeted.
    for id in &identities {
        if let Some(d) = table.details(id.pid) {
            eprintln!("Target: {}", management::describe_target(&d));
            if let Some(reason) = management::protection_reason(&d) {
                eprintln!("  WARNING: {reason}");
            }
        }
    }

    if !yes {
        if !io::stdin().is_terminal() {
            return Err(PortNetError::Other(
                "refusing to terminate without --yes in non-interactive mode".into(),
            ));
        }
        eprint!("Terminate {} process(es)? [y/N] ", identities.len());
        io::stdout().flush().ok();
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
            eprintln!("Aborted.");
            return Ok(());
        }
    }

    let mut failed = false;
    for id in &identities {
        let result = if force {
            management::force_terminate(&table, id)
        } else {
            management::terminate(&mut table, id, true, std::time::Duration::from_secs(5))
        };
        match result {
            Ok(()) => {
                if !cli.quiet {
                    println!("Terminated pid {}.", id.pid);
                }
            }
            Err(e) => {
                failed = true;
                eprintln!("Error: {e}");
            }
        }
    }
    if failed {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_info(cli: &Cli) -> Result<()> {
    let cfg = Config::load().unwrap_or_default();
    let entries = discovery::discover()?;
    let stats = crate::model::SocketStats::compute(&entries);
    let info = serde_json::json!({
        "portnet_version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "family": std::env::consts::FAMILY,
        "config_path": Config::path().map(|p| p.display().to_string()),
        "sockets": {
            "total": stats.total,
            "tcp": stats.tcp,
            "udp": stats.udp,
            "listening": stats.listening,
            "established": stats.established,
            "processes": stats.processes,
            "owner_unavailable": stats.owner_unavailable,
        },
        "refresh_interval_ms": cfg.refresh_interval_ms,
    });
    if cli.json || !format_is_human(cli) && !cli.quiet {
        println!("{}", serde_json::to_string_pretty(&info).unwrap());
    } else if cli.quiet {
        println!(
            "portnet {} on {} {} ({} sockets)",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            stats.total
        );
    } else {
        println!("PortNet {}", env!("CARGO_PKG_VERSION"));
        println!(
            "OS:      {} ({})",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        println!(
            "Sockets: {} total ({} tcp, {} udp)",
            stats.total, stats.tcp, stats.udp
        );
        println!("  listening:   {}", stats.listening);
        println!("  established: {}", stats.established);
        println!("  processes:   {}", stats.processes);
        if let Some(p) = Config::path() {
            println!("Config:   {}", p.display());
        }
    }
    Ok(())
}

fn cmd_completion(shell: ShellKind) -> Result<()> {
    use clap::CommandFactory;
    use clap_complete::Shell as CsShell;
    let cs = match shell {
        ShellKind::Bash => CsShell::Bash,
        ShellKind::Zsh => CsShell::Zsh,
        ShellKind::Fish => CsShell::Fish,
        ShellKind::PowerShell => CsShell::PowerShell,
    };
    let mut cmd = crate::cli::Cli::command();
    let name = cmd.get_name().to_string();
    clap_complete::generate(cs, &mut cmd, name, &mut io::stdout());
    Ok(())
}

/// Parse helpers exposed for tests.
pub fn parse_port(s: &str) -> Result<u16> {
    let v: u32 = s.parse().map_err(|_| PortNetError::InvalidPort(u32::MAX))?;
    if v == 0 || v > 65535 {
        return Err(PortNetError::InvalidPort(v));
    }
    Ok(v as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_states() {
        assert_eq!(parse_state("listen").unwrap(), ConnectionState::Listen);
        assert_eq!(
            parse_state("established").unwrap(),
            ConnectionState::Established
        );
        assert!(parse_state("bogus").is_err());
    }

    #[test]
    fn parses_ports() {
        assert_eq!(parse_port("3000").unwrap(), 3000);
        assert!(parse_port("0").is_err());
        assert!(parse_port("70000").is_err());
        assert!(parse_port("abc").is_err());
    }
}
