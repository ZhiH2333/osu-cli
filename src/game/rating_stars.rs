//! Star rating helpers (rosu-pp for standard, quaver estimate for mania).

use crate::beatmap::Beatmap;
use crate::game::rating::{osu_estimate_star_rating, quaver_difficulty};

/// Star rating for song select / HUD.
pub fn stars_for_beatmap(map: &Beatmap) -> f32 {
    if map.is_standard() {
        return standard_stars(map).unwrap_or(0.0);
    }
    let notes: Vec<(i32, Option<i32>, u8)> = map
        .notes
        .iter()
        .map(|n| (n.time_ms, n.end_ms, n.column))
        .collect();
    osu_estimate_star_rating(quaver_difficulty(&notes, map.key_count, 1.0)) as f32
}

fn standard_stars(map: &Beatmap) -> Option<f32> {
    let path = map.path.as_ref()?;
    let rosu = rosu_pp::Beatmap::from_path(path).ok()?;
    // Fall back to unchecked calculate if the map is marked suspicious.
    let attrs = rosu_pp::Difficulty::new()
        .checked_calculate(&rosu)
        .unwrap_or_else(|_| rosu_pp::Difficulty::new().calculate(&rosu));
    Some(attrs.stars() as f32)
}
