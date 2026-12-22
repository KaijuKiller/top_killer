//! User configuration, read from `$XDG_CONFIG_HOME/top_killer/config.toml`.
//!
//! ```toml
//! theme = "system"      # system | entropy | cobalt | emerald | amber | amethyst | mono
//!                       # (each also "<name> bright") | classic
//! refresh_ms = 1000
//! ```

use std::path::PathBuf;

use color_eyre::eyre::{Context, Result};
use serde::Deserialize;

use crate::theme::ThemeKind;

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub refresh_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config { theme: ThemeKind::System.name(), refresh_ms: 1000 }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "top_killer").map(|d| d.config_dir().join("config.toml"))
    }

    /// Loads the config file. A missing file gives the defaults; a broken one is an error.
    pub fn load() -> Result<Self> {
        let Some(path) = Self::path() else {
            return Ok(Self::default());
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).wrap_err_with(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).wrap_err_with(|| format!("reading {}", path.display())),
        }
    }

    pub fn theme_kind(&self) -> ThemeKind {
        ThemeKind::from_name(&self.theme).unwrap_or(ThemeKind::System)
    }

    pub fn refresh_ms(&self) -> u64 {
        self.refresh_ms.clamp(250, 10_000)
    }
}
