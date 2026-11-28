//! User configuration persisted as JSON.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::library::paths::{config_path, default_lazer_dir};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub offset_ms: i32,
    pub songs_dir: Option<PathBuf>,
    pub lazer_dir: PathBuf,
    pub include_lazer: bool,
    /// 4K column keys left→right. Default w d k p.
    #[serde(default = "default_keys_4k")]
    pub keys_4k: [char; 4],
}

fn default_keys_4k() -> [char; 4] {
    ['w', 'd', 'k', 'p']
}

impl Default for Config {
    fn default() -> Self {
        Self {
            offset_ms: 0,
            songs_dir: None,
            lazer_dir: default_lazer_dir(),
            include_lazer: true,
            keys_4k: default_keys_4k(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let Ok(path) = config_path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text)?;
        Ok(())
    }
}
