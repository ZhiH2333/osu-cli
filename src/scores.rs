//! Personal play records — saved only when a chart is completed.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::game::ScoreStats;
use crate::library::paths::data_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreRecord {
    pub score: u64,
    pub accuracy: f32,
    pub max_combo: u32,
    #[serde(default, alias = "perfect")]
    pub max: u32,
    #[serde(default, alias = "great")]
    pub n300: u32,
    #[serde(default, alias = "good")]
    pub n200: u32,
    #[serde(default)]
    pub n100: u32,
    #[serde(default, alias = "bad")]
    pub n50: u32,
    pub miss: u32,
    pub grade: String,
    pub played_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ScoreFile {
    /// Map key → records (newest append; UI sorts by score).
    maps: HashMap<String, Vec<ScoreRecord>>,
}

#[derive(Debug, Clone)]
pub struct ScoreBook {
    path: PathBuf,
    data: ScoreFile,
}

impl ScoreBook {
    pub fn load() -> Self {
        let path = scores_path().unwrap_or_else(|_| PathBuf::from("scores.json"));
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self { path, data }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.data)?;
        fs::write(&self.path, text)?;
        Ok(())
    }

    pub fn records_for(&self, map_key: &str) -> Vec<&ScoreRecord> {
        let mut list: Vec<&ScoreRecord> = self
            .data
            .maps
            .get(map_key)
            .map(|v| v.iter().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(
                    b.accuracy
                        .partial_cmp(&a.accuracy)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
                .then(b.played_at.cmp(&a.played_at))
        });
        list
    }

    pub fn best_for(&self, map_key: &str) -> Option<&ScoreRecord> {
        self.records_for(map_key).into_iter().next()
    }

    pub fn record_completion(&mut self, map_key: &str, stats: &ScoreStats) {
        let rec = ScoreRecord {
            score: stats.score,
            accuracy: stats.accuracy(),
            max_combo: stats.max_combo,
            max: stats.max,
            n300: stats.n300,
            n200: stats.n200,
            n100: stats.n100,
            n50: stats.n50,
            miss: stats.miss,
            grade: grade_for(stats).to_string(),
            played_at: now_secs(),
        };
        self.data
            .maps
            .entry(map_key.to_string())
            .or_default()
            .push(rec);
        let _ = self.save();
    }
}

pub fn map_key_for(osu_path: &Path) -> String {
    fs::canonicalize(osu_path)
        .unwrap_or_else(|_| osu_path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// osu!mania grade thresholds (accuracy-based).
pub fn grade_for(stats: &ScoreStats) -> &'static str {
    let acc = stats.accuracy();
    if acc >= 100.0 {
        "SS"
    } else if acc > 95.0 {
        "S"
    } else if acc > 90.0 {
        "A"
    } else if acc > 80.0 {
        "B"
    } else if acc > 70.0 {
        "C"
    } else {
        "D"
    }
}

fn scores_path() -> std::io::Result<PathBuf> {
    Ok(data_dir()?.join("scores.json"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
