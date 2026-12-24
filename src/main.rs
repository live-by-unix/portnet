//! PortNet binary entry point.

use clap::Parser;
use portnet::cli::Cli;

fn main() {
    init_logging();
    let cli = Cli::parse();
    if let Err(e) = portnet::cli::run(cli) {
        eprintln!("portnet: error: {e}");
        std::process::exit(1);
    }
}

fn init_logging() {
    // Structured logging is opt-in via RUST_LOG / PORTNET_LOG to keep the
    // terminal UI and CLI output clean.
    let filter = std::env::var("PORTNET_LOG")
        .or_else(|_| std::env::var("RUST_LOG"))
        .unwrap_or_else(|_| "off".to_string());
    if filter == "off" {
        return;
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&filter)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
}
