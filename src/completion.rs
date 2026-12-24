//! Shell completion generation via `clap_complete`.

use clap::Command;
use clap_complete::{generate, Shell};
use std::io;

/// Generate a completion script for the given shell to `out`.
pub fn generate_completion(
    shell: Shell,
    cmd: &mut Command,
    bin_name: &str,
    out: &mut dyn io::Write,
) -> io::Result<()> {
    generate(shell, cmd, bin_name, out);
    Ok(())
}
