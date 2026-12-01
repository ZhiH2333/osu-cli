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
    /// `0` = osu!standard, `3` = osu!mania.
    pub mode: u8,
    pub key_count: u8,
    /// Raw CircleSize (keys for mania, CS for standard).
    pub circle_size: f32,
    pub approach_rate: f32,
    pub overall_difficulty: f32,
    pub note_count: usize,
    pub hold_count: usize,
    pub osu_path: PathBuf,
    pub audio_path: PathBuf,
    /// Resolved background/cover image next to the map when available.
    pub cover_path: Option<PathBuf>,
    pub source: BeatmapSource,
    pub beatmap_set_id: Option<i64>,
    /// From `.osu` PreviewTime; `< 0` means unknown / start.
    pub preview_time: i32,
    /// Estimated star rating (mania: quaver/4.4; standard MVP: 0).
    pub stars: f32,
}

impl BeatmapEntry {
    pub fn is_standard(&self) -> bool {
        self.mode == 0
    }

    pub fn mode_label(&self) -> String {
        if self.is_standard() {
            "std".to_string()
        } else {
            format!("{}K", self.key_count)
        }
    }

    pub fn display_name(&self) -> String {
        format!("{} - {} [{}]", self.artist, self.title, self.version)
    }

    /// Stable key for grouping difficulties into one set card.
    pub fn set_key(&self) -> String {
        if let Some(id) = self.beatmap_set_id {
            return format!("set:{id}");
        }
        let parent = self
            .osu_path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!(
            "meta:{}|{}|{}|{}",
            self.artist.to_lowercase(),
            self.title.to_lowercase(),
            self.creator.to_lowercase(),
            parent
        )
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

/// One beatmap set (multiple difficulties) for carousel UI.
#[derive(Debug, Clone)]
pub struct BeatmapSet {
    pub key: String,
    pub artist: String,
    pub title: String,
    pub creator: String,
    pub cover_path: Option<PathBuf>,
    /// Indices into the flat entry list.
    pub diffs: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetSort {
    Artist,
    Title,
    Stars,
}

impl SetSort {
    pub fn next(self) -> Self {
        match self {
            Self::Artist => Self::Title,
            Self::Title => Self::Stars,
            Self::Stars => Self::Artist,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Artist => "Sort: Artist",
            Self::Title => "Sort: Title",
            Self::Stars => "Sort: Stars",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetGroup {
    All,
    Artist,
}

/// Build set cards from filtered entry indices.
pub fn build_sets(
    entries: &[BeatmapEntry],
    filtered: &[usize],
    sort: SetSort,
) -> Vec<BeatmapSet> {
    use std::collections::HashMap;
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, BeatmapSet> = HashMap::new();

    for &idx in filtered {
        let e = &entries[idx];
        let key = e.set_key();
        if let Some(set) = map.get_mut(&key) {
            set.diffs.push(idx);
            if set.cover_path.is_none() {
                set.cover_path = e.cover_path.clone();
            }
        } else {
            order.push(key.clone());
            map.insert(
                key.clone(),
                BeatmapSet {
                    key,
                    artist: e.artist.clone(),
                    title: e.title.clone(),
                    creator: e.creator.clone(),
                    cover_path: e.cover_path.clone(),
                    diffs: vec![idx],
                },
            );
        }
    }

    for set in map.values_mut() {
        set.diffs.sort_by(|&a, &b| {
            entries[a]
                .stars
                .partial_cmp(&entries[b].stars)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(entries[a].version.cmp(&entries[b].version))
        });
    }

    let mut sets: Vec<BeatmapSet> = order.into_iter().filter_map(|k| map.remove(&k)).collect();
    match sort {
        SetSort::Artist => sets.sort_by(|a, b| {
            a.artist
                .to_lowercase()
                .cmp(&b.artist.to_lowercase())
                .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
        SetSort::Title => sets.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then(a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
        }),
        SetSort::Stars => sets.sort_by(|a, b| {
            let sa = a
                .diffs
                .iter()
                .map(|&i| entries[i].stars)
                .fold(0.0_f32, f32::max);
            let sb = b
                .diffs
                .iter()
                .map(|&i| entries[i].stars)
                .fold(0.0_f32, f32::max);
            sb.partial_cmp(&sa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
    }
    sets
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
