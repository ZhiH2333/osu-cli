//! User configuration persisted as JSON.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::library::paths::{config_path, default_lazer_dir};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NoteShape {
    #[default]
    Bar,
    Round,
    RoundKitty,
}

impl NoteShape {
    pub fn next(self) -> Self {
        match self {
            Self::Bar => Self::Round,
            Self::Round => Self::RoundKitty,
            Self::RoundKitty => Self::Bar,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Round => "round",
            Self::RoundKitty => "round_kitty",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub offset_ms: i32,
    pub songs_dir: Option<PathBuf>,
    pub lazer_dir: PathBuf,
    pub include_lazer: bool,
    /// 4K column keys left→right. Default w d k p.
    #[serde(default = "default_keys_4k")]
    pub keys_4k: [char; 4],
    #[serde(default = "default_scroll_speed")]
    pub scroll_speed: f32,
    #[serde(default)]
    pub note_shape: NoteShape,
    #[serde(default = "default_note_scale")]
    pub note_scale: f32,
    #[serde(default = "default_effect_volume")]
    pub effect_volume: f32,
    #[serde(default = "default_music_volume")]
    pub music_volume: f32,
}

fn default_keys_4k() -> [char; 4] {
    ['w', 'd', 'k', 'p']
}

fn default_scroll_speed() -> f32 {
    1.0
}

fn default_note_scale() -> f32 {
    1.0
}

fn default_effect_volume() -> f32 {
    0.7
}

fn default_music_volume() -> f32 {
    0.7
}

impl Default for Config {
    fn default() -> Self {
        Self {
            offset_ms: 0,
            songs_dir: None,
            lazer_dir: default_lazer_dir(),
            include_lazer: true,
            keys_4k: default_keys_4k(),
            scroll_speed: default_scroll_speed(),
            note_shape: NoteShape::Bar,
            note_scale: default_note_scale(),
            effect_volume: default_effect_volume(),
            music_volume: default_music_volume(),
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

    pub fn clamp_play_visuals(&mut self) {
        self.scroll_speed = self.scroll_speed.clamp(0.5, 4.0);
        self.note_scale = self.note_scale.clamp(0.5, 3.0);
        self.effect_volume = self.effect_volume.clamp(0.0, 1.0);
        self.music_volume = self.music_volume.clamp(0.0, 1.0);
    }
}
