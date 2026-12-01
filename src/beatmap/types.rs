//! Shared beatmap data types for osu!mania.

use std::path::PathBuf;

use super::timing::ScrollMap;

/// A single playable mania note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Column index in `0..key_count`.
    pub column: u8,
    /// Hit time in milliseconds from audio start.
    pub time_ms: i32,
    /// Hold end time; `None` for taps.
    pub end_ms: Option<i32>,
    /// HitSound bitfield: normal/whistle/finish/clap.
    pub hit_sound: u8,
    /// hitSample `normalSet` (0 = use timing point).
    pub normal_set: u8,
    /// hitSample `additionSet` (0 = follow normal set).
    pub addition_set: u8,
    /// hitSample custom index (0 = timing point index).
    pub sample_index: u8,
    /// hitSample volume 1–100 (0 = timing point volume).
    pub sample_volume: u8,
    /// Optional custom sample filename from hitSample.
    pub custom_sample: Option<String>,
}

impl Note {
    pub fn is_hold(&self) -> bool {
        self.end_ms.is_some()
    }

    /// Tap note with default (timing-inherited) hitsounds.
    pub fn tap(column: u8, time_ms: i32) -> Self {
        Self {
            column,
            time_ms,
            end_ms: None,
            hit_sound: 0,
            normal_set: 0,
            addition_set: 0,
            sample_index: 0,
            sample_volume: 0,
            custom_sample: None,
        }
    }

    /// Hold note with default hitsounds.
    pub fn hold(column: u8, time_ms: i32, end_ms: i32) -> Self {
        Self {
            column,
            time_ms,
            end_ms: Some(end_ms),
            hit_sound: 0,
            normal_set: 0,
            addition_set: 0,
            sample_index: 0,
            sample_volume: 0,
            custom_sample: None,
        }
    }
}

/// Resolved audio sample set at a chart time.
#[derive(Debug, Clone, Copy)]
pub struct SampleControl {
    /// 1 = normal, 2 = soft, 3 = drum
    pub sample_set: u8,
    pub sample_index: u8,
    pub volume: u8,
}

/// One `[TimingPoints]` line.
#[derive(Debug, Clone, PartialEq)]
pub struct TimingPoint {
    pub time_ms: i32,
    /// Uninherited: ms per beat. Inherited: negative SV percent (`-100` = 1x).
    pub beat_length: f64,
    pub meter: u8,
    pub sample_set: u8,
    pub sample_index: u8,
    pub volume: u8,
    pub uninherited: bool,
    /// Bit 0 = kiai.
    pub effects: u8,
}

impl TimingPoint {
    pub fn is_kiai(&self) -> bool {
        self.effects & 1 != 0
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
    /// Background image filename from `[Events]` (`0,0,"bg.jpg"`).
    pub background_filename: Option<String>,
    #[allow(dead_code)]
    pub mode: u8,
    pub key_count: u8,
    pub overall_difficulty: f32,
    pub slider_multiplier: f32,
    pub audio_lead_in: i32,
    /// `0` = off, `1` = normal, `2` = half, `3` = double (osu! Countdown).
    pub countdown: u8,
    #[allow(dead_code)]
    pub preview_time: i32,
    /// Online beatmap set id when present (used for lazer audio grouping).
    pub beatmap_set_id: Option<i64>,
    pub timing_points: Vec<TimingPoint>,
    pub notes: Vec<Note>,
    /// Path to the `.osu` file when loaded from disk.
    pub path: Option<PathBuf>,
}

impl Beatmap {
    /// osu! automatically ensures at least this much time before the first object.
    pub const MIN_LEAD_IN_MS: i32 = 1800;

    pub fn display_name(&self) -> String {
        format!(
            "{} - {} [{}]",
            self.artist, self.title, self.version
        )
    }

    pub fn first_note_ms(&self) -> Option<i32> {
        self.notes.first().map(|n| n.time_ms)
    }

    /// SV / scroll-position map for this chart.
    pub fn scroll_map(&self) -> ScrollMap {
        ScrollMap::from_timing(&self.timing_points, self.slider_multiplier)
    }

    /// Timing-point sample set / index / volume active at `time_ms`.
    pub fn sample_control_at(&self, time_ms: i32) -> SampleControl {
        let mut ctrl = SampleControl {
            sample_set: 2, // soft — mania default feel
            sample_index: 0,
            volume: 100,
        };
        for tp in &self.timing_points {
            if tp.time_ms > time_ms {
                break;
            }
            if tp.sample_set >= 1 && tp.sample_set <= 3 {
                ctrl.sample_set = tp.sample_set;
            }
            ctrl.sample_index = tp.sample_index;
            if tp.volume > 0 {
                ctrl.volume = tp.volume;
            }
        }
        ctrl
    }

    /// Silence before audio starts: `max(AudioLeadIn, 1800 − firstNote)`.
    pub fn effective_lead_in_ms(&self) -> i32 {
        let auto = match self.first_note_ms() {
            Some(t) => Self::MIN_LEAD_IN_MS - t,
            None => Self::MIN_LEAD_IN_MS,
        };
        self.audio_lead_in.max(0).max(auto)
    }

    /// Visual countdown label for current chart time, if countdown is enabled.
    pub fn countdown_label(&self, time_ms: i32) -> Option<&'static str> {
        if self.countdown == 0 {
            return None;
        }
        let first = self.first_note_ms()?;
        // Scale step length by countdown speed (1=normal ~1s, 2=half~2s, 3=double~0.5s).
        let step = match self.countdown {
            2 => 2000,
            3 => 500,
            _ => 1000,
        };
        let remain = first - time_ms;
        if remain <= 0 || remain >= step * 3 {
            return None;
        }
        if remain > step * 2 {
            Some("3")
        } else if remain > step {
            Some("2")
        } else if remain > step / 2 {
            Some("1")
        } else {
            Some("GO")
        }
    }
}
