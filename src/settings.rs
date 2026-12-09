//! The tray app's own settings, in `%APPDATA%\findex\tray.json` (per user).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Hold off Windows shutdown while a sync or a Transfer runs (opt out here).
    pub hold_shutdown: bool,
    /// Longest hold, in seconds; after that shutdown goes ahead.
    pub hold_max_secs: u64,
    /// The Agent's control channel.
    pub pipe: String,
    /// Global shortcut that opens the search window (or brings it to the front), e.g.
    /// `ctrl+alt+KeyF`; empty turns it off.
    pub hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hold_shutdown: true,
            hold_max_secs: 120,
            pipe: findex_agent::ipc::PIPE.to_owned(),
            hotkey: "alt+shift+KeyF".to_owned(),
        }
    }
}

impl Settings {
    /// `%APPDATA%\findex\tray.json`, or next to the program when APPDATA is unset.
    #[must_use]
    pub fn path() -> PathBuf {
        std::env::var_os("APPDATA")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("findex")
            .join("tray.json")
    }

    /// Reads `path`; defaults when it's missing or unreadable.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Writes `path`, creating its folder.
    ///
    /// # Errors
    /// The file can't be written.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("findex-tray-{}", std::process::id()));
        let path = dir.join("tray.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings {
            hold_shutdown: false,
            ..Settings::default()
        };
        s.save(&path)?;
        assert_eq!(Settings::load(&path), s);
        // Unknown or missing fields fall back to defaults.
        std::fs::write(&path, br#"{"hold_shutdown": false, "future": 1}"#)?;
        assert!(!Settings::load(&path).hold_shutdown);
        assert_eq!(Settings::load(&path).hold_max_secs, 120);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
