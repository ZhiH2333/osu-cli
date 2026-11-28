//! Shared beatmap data types for osu!mania.

use std::path::PathBuf;

/// A single playable mania note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Column index in `0..key_count`.
    pub column: u8,
    /// Hit time in milliseconds from audio start.
    pub time_ms: i32,
    /// Hold end time; `None` for taps.
    pub end_ms: Option<i32>,
}

impl Note {
    pub fn is_hold(&self) -> bool {
        self.end_ms.is_some()
    }
}

/// Parsed mania beatmap.
#[derive(Debug, Clone)]
pub struct Beatmap {
    pub title: String,
    pub artist: String,
    pub version: String,
    pub creator: String,
    pub audio_filename: String,
    #[allow(dead_code)]
    pub mode: u8,
    pub key_count: u8,
    pub overall_difficulty: f32,
    pub audio_lead_in: i32,
    #[allow(dead_code)]
    pub preview_time: i32,
    /// Online beatmap set id when present (used for lazer audio grouping).
    pub beatmap_set_id: Option<i64>,
    pub notes: Vec<Note>,
    /// Path to the `.osu` file when loaded from disk.
    pub path: Option<PathBuf>,
}

impl Beatmap {
    pub fn display_name(&self) -> String {
        format!(
            "{} - {} [{}]",
            self.artist, self.title, self.version
        )
    }
}
