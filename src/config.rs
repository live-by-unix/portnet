//! User configuration persisted as JSON under the platform config dir.

use crate::errors::{PortNetError, Result};
use crate::model::{ConnectionState, Protocol};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    /// Dashboard auto-refresh interval in milliseconds.
    #[serde(default = "default_refresh_ms")]
    pub refresh_interval_ms: u64,
    /// Default sort column for the socket table.
    #[serde(default)]
    pub sort_column: SortColumn,
    #[serde(default)]
    pub sort_descending: bool,
    #[serde(default)]
    pub default_protocol: Option<Protocol>,
    #[serde(default)]
    pub default_state: Option<ConnectionState>,
    /// Hide the header stats block.
    #[serde(default)]
    pub compact_header: bool,
    /// Show the footer key hints.
    #[serde(default = "default_true")]
    pub show_help_bar: bool,
}

fn default_refresh_ms() -> u64 {
    2000
}
fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            refresh_interval_ms: default_refresh_ms(),
            sort_column: SortColumn::LocalPort,
            sort_descending: false,
            default_protocol: None,
            default_state: None,
            compact_header: false,
            show_help_bar: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortColumn {
    #[default]
    LocalPort,
    Pid,
    ProcessName,
    Protocol,
    State,
    LocalAddr,
    Remote,
}

impl SortColumn {
    pub const ALL: &[SortColumn] = &[
        SortColumn::LocalPort,
        SortColumn::Pid,
        SortColumn::ProcessName,
        SortColumn::Protocol,
        SortColumn::State,
        SortColumn::LocalAddr,
        SortColumn::Remote,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortColumn::LocalPort => "Port",
            SortColumn::Pid => "PID",
            SortColumn::ProcessName => "Process",
            SortColumn::Protocol => "Proto",
            SortColumn::State => "State",
            SortColumn::LocalAddr => "Local Addr",
            SortColumn::Remote => "Remote",
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        ProjectDirs::from("dev", "live-by-unix", "portnet")
            .map(|d| d.config_dir().join("config.json"))
    }

    pub fn load() -> Result<Self> {
        let Some(path) = Self::path() else {
            return Ok(Self::default());
        };
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| PortNetError::Config(format!("cannot read {}: {e}", path.display())))?;
        serde_json::from_str(&text)
            .map_err(|e| PortNetError::Config(format!("invalid config {}: {e}", path.display())))
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = Self::path() else {
            return Err(PortNetError::Config(
                "cannot determine config directory".into(),
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                PortNetError::Config(format!("cannot create {}: {e}", parent.display()))
            })?;
        }
        let text =
            serde_json::to_string_pretty(self).map_err(|e| PortNetError::Config(e.to_string()))?;
        std::fs::write(&path, text)
            .map_err(|e| PortNetError::Config(format!("cannot write {}: {e}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrip() {
        let cfg = Config::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.refresh_interval_ms, 2000);
        assert_eq!(back.sort_column, SortColumn::LocalPort);
        assert!(back.show_help_bar);
    }

    #[test]
    fn empty_json_uses_defaults() {
        let cfg: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.refresh_interval_ms, 2000);
    }
}
