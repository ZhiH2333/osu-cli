//! Scan classic song folders (and the app import library) for mania maps.

use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::beatmap::{parse_osu_file, Beatmap};
use crate::game::rating::{osu_estimate_star_rating, quaver_difficulty};

use super::BeatmapEntry;

fn stars_for(map: &Beatmap) -> f32 {
    if map.is_standard() {
        return 0.0;
    }
    let notes: Vec<(i32, Option<i32>, u8)> = map
        .notes
        .iter()
        .map(|n| (n.time_ms, n.end_ms, n.column))
        .collect();
    osu_estimate_star_rating(quaver_difficulty(&notes, map.key_count, 1.0)) as f32
}

/// Recursively find mania `.osu` files under `root`.
pub fn scan_directory(root: &Path) -> Vec<BeatmapEntry> {
    let mut entries = Vec::new();
    if !root.exists() {
        return entries;
    }

    for entry in WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("osu"))
            != Some(true)
        {
            continue;
        }
        match parse_osu_file(path) {
            Ok(map) => {
                if let Some(entry) = entry_from_map(map, path) {
                    entries.push(entry);
                }
            }
            Err(_) => continue,
        }
    }

    entries.sort_by(|a, b| {
        a.artist
            .cmp(&b.artist)
            .then(a.title.cmp(&b.title))
            .then(a.version.cmp(&b.version))
    });
    entries
}

pub fn entry_from_map(map: Beatmap, osu_path: &Path) -> Option<BeatmapEntry> {
    let dir = osu_path.parent()?.to_path_buf();
    let audio_path = dir.join(&map.audio_filename);
    let (note_count, hold_count) = if map.is_standard() {
        (map.circles.len(), 0)
    } else {
        (
            map.notes.len(),
            map.notes.iter().filter(|n| n.is_hold()).count(),
        )
    };
    let cover_path = map
        .background_filename
        .as_ref()
        .map(|name| dir.join(name))
        .filter(|p| p.is_file());
    let stars = stars_for(&map);
    Some(BeatmapEntry {
        artist: map.artist,
        title: map.title,
        version: map.version,
        creator: map.creator,
        mode: map.mode,
        key_count: map.key_count,
        circle_size: map.circle_size,
        approach_rate: map.approach_rate,
        overall_difficulty: map.overall_difficulty,
        note_count,
        hold_count,
        osu_path: osu_path.to_path_buf(),
        audio_path,
        cover_path,
        source: super::BeatmapSource::Library,
        beatmap_set_id: map.beatmap_set_id,
        preview_time: map.preview_time,
        stars,
    })
}

/// Resolve audio next to an `.osu` file.
pub fn resolve_sibling_audio(osu_path: &Path, audio_filename: &str) -> Option<PathBuf> {
    let dir = osu_path.parent()?;
    let candidate = dir.join(audio_filename);
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}
