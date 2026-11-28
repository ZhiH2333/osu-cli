pub mod classic;
pub mod import;
pub mod lazer;
pub mod lazer_import;
pub mod paths;

use std::path::PathBuf;

use classic::scan_directory;
use paths::library_dir;

/// Where a beatmap entry was discovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatmapSource {
    Library,
    Songs,
    Lazer,
}

/// Lightweight index entry for song select / listing.
#[derive(Debug, Clone)]
pub struct BeatmapEntry {
    pub artist: String,
    pub title: String,
    pub version: String,
    pub creator: String,
    pub key_count: u8,
    pub overall_difficulty: f32,
    pub note_count: usize,
    pub hold_count: usize,
    pub osu_path: PathBuf,
    pub audio_path: PathBuf,
    /// Resolved background/cover image next to the map when available.
    pub cover_path: Option<PathBuf>,
    pub source: BeatmapSource,
}

impl BeatmapEntry {
    pub fn display_name(&self) -> String {
        format!("{} - {} [{}]", self.artist, self.title, self.version)
    }

    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.to_lowercase();
        self.artist.to_lowercase().contains(&q)
            || self.title.to_lowercase().contains(&q)
            || self.version.to_lowercase().contains(&q)
            || self.creator.to_lowercase().contains(&q)
            || self.osu_path.to_string_lossy().to_lowercase().contains(&q)
    }

    pub fn audio_available(&self) -> bool {
        self.audio_path.is_file()
    }
}

/// Scan the app import library and an optional classic Songs directory.
pub fn scan_playable_library(songs_dir: Option<&PathBuf>) -> Vec<BeatmapEntry> {
    let mut entries = Vec::new();
    if let Ok(lib) = library_dir() {
        entries.extend(scan_directory(&lib));
    }
    if let Some(songs) = songs_dir {
        let mut extra = scan_directory(songs);
        for e in &mut extra {
            e.source = BeatmapSource::Songs;
        }
        entries.extend(extra);
    }
    entries
}

pub use import::import_osz;
pub use lazer::{resolve_lazer_audio, scan_lazer_mania, LazerStore};
pub use lazer_import::import_lazer_maps;
