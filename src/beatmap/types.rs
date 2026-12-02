//! Shared beatmap data types for osu!mania and osu!standard.

use std::path::PathBuf;

use super::timing::ScrollMap;

/// 2D point in osu! playfield pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 {
    pub x: f32,
    pub y: f32,
}

impl Point2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// A single playable osu!standard hit circle.
#[derive(Debug, Clone, PartialEq)]
pub struct HitCircle {
    /// Playfield X in osu! pixels (0–512).
    pub x: f32,
    /// Playfield Y in osu! pixels (0–384).
    pub y: f32,
    /// Hit time in milliseconds from audio start.
    pub time_ms: i32,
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

impl HitCircle {
    /// Circle at `(x, y)` with default (timing-inherited) hitsounds.
    pub fn at(x: f32, y: f32, time_ms: i32) -> Self {
        Self {
            x,
            y,
            time_ms,
            hit_sound: 0,
            normal_set: 0,
            addition_set: 0,
            sample_index: 0,
            sample_volume: 0,
            custom_sample: None,
        }
    }

    pub fn pos(&self) -> Point2 {
        Point2::new(self.x, self.y)
    }
}

/// A single playable osu!standard slider (path approximated for TUI follow).
#[derive(Debug, Clone, PartialEq)]
pub struct Slider {
    pub x: f32,
    pub y: f32,
    pub time_ms: i32,
    pub end_ms: i32,
    /// Number of spans (`repeat` in .osu; 1 = no reverse).
    pub spans: u32,
    /// Sampled path for one span (head → end).
    pub path: Vec<Point2>,
    pub hit_sound: u8,
    pub normal_set: u8,
    pub addition_set: u8,
    pub sample_index: u8,
    pub sample_volume: u8,
    pub custom_sample: Option<String>,
}

impl Slider {
    pub fn pos(&self) -> Point2 {
        Point2::new(self.x, self.y)
    }

    pub fn ball_at(&self, time_ms: i32) -> Point2 {
        let dur = (self.end_ms - self.time_ms).max(1) as f32;
        let t01 = ((time_ms - self.time_ms) as f32 / dur).clamp(0.0, 1.0);
        super::slider_path::slider_pos(&self.path, self.spans.max(1), t01)
    }
}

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

/// Parsed beatmap (mania Mode 3 or standard Mode 0).
#[derive(Debug, Clone)]
pub struct Beatmap {
    pub title: String,
    pub artist: String,
    pub version: String,
    pub creator: String,
    pub audio_filename: String,
    /// Background image filename from `[Events]` (`0,0,"bg.jpg"`).
    pub background_filename: Option<String>,
    /// `0` = osu!standard, `3` = osu!mania.
    pub mode: u8,
    /// Mania key count; `0` for standard maps.
    pub key_count: u8,
    /// Raw CircleSize from the file (keys for mania, CS for standard).
    pub circle_size: f32,
    /// Approach rate (standard); defaults to OD when omitted in older maps.
    pub approach_rate: f32,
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
    /// Mania notes (empty for Mode 0).
    pub notes: Vec<Note>,
    /// Standard hit circles (empty for Mode 3).
    pub circles: Vec<HitCircle>,
    /// Standard sliders (empty for Mode 3; spinners still skipped).
    pub sliders: Vec<Slider>,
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

    pub fn is_standard(&self) -> bool {
        self.mode == 0
    }

    pub fn is_mania(&self) -> bool {
        self.mode == 3
    }

    pub fn first_note_ms(&self) -> Option<i32> {
        if self.is_standard() {
            let c = self.circles.first().map(|c| c.time_ms);
            let s = self.sliders.first().map(|s| s.time_ms);
            match (c, s) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
        } else {
            self.notes.first().map(|n| n.time_ms)
        }
    }

    /// Last playable standard object end time (circle hit or slider end).
    pub fn last_object_ms(&self) -> Option<i32> {
        if self.is_standard() {
            let c = self.circles.last().map(|c| c.time_ms);
            let s = self.sliders.iter().map(|s| s.end_ms).max();
            match (c, s) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
        } else {
            self.notes
                .iter()
                .map(|n| n.end_ms.unwrap_or(n.time_ms))
                .max()
        }
    }

    /// Beat length (ms) of the active uninherited timing point at `time_ms`.
    pub fn beat_length_at(&self, time_ms: i32) -> f64 {
        let mut beat = 500.0_f64;
        for tp in &self.timing_points {
            if tp.time_ms > time_ms {
                break;
            }
            if tp.uninherited {
                beat = tp.beat_length;
            }
        }
        if beat.is_finite() && beat > 0.0 {
            beat
        } else {
            500.0
        }
    }

    /// Inherited SV multiplier at `time_ms` (1.0 = default).
    pub fn timing_sv_at(&self, time_ms: i32) -> f64 {
        let mut sv = 1.0_f64;
        for tp in &self.timing_points {
            if tp.time_ms > time_ms {
                break;
            }
            if tp.uninherited {
                sv = 1.0;
            } else if tp.beat_length < 0.0 {
                sv = (-100.0 / tp.beat_length).clamp(0.1, 10.0);
            }
        }
        sv
    }

    /// Duration of one slider span in ms.
    pub fn slider_span_duration_ms(&self, time_ms: i32, pixel_length: f64) -> f64 {
        let beat = self.beat_length_at(time_ms);
        let sv = self.timing_sv_at(time_ms);
        let px_per_beat = f64::from(self.slider_multiplier) * 100.0 * sv;
        if px_per_beat <= 1e-6 {
            return beat;
        }
        (pixel_length / px_per_beat * beat).max(1.0)
    }

    /// Hit-circle radius in osu! pixels from CircleSize.
    pub fn circle_radius(&self) -> f32 {
        54.4 - 4.48 * self.circle_size
    }

    /// Approach circle preempt time in ms from ApproachRate.
    pub fn approach_preempt_ms(&self) -> f32 {
        let ar = self.approach_rate;
        if ar < 5.0 {
            1200.0 + 600.0 * (5.0 - ar) / 5.0
        } else if ar == 5.0 {
            1200.0
        } else {
            1200.0 - 750.0 * (ar - 5.0) / 5.0
        }
    }

    /// SV / scroll-position map for this chart.
    pub fn scroll_map(&self) -> ScrollMap {
        ScrollMap::from_timing(&self.timing_points, self.slider_multiplier)
    }

    /// Timing-point sample set / index / volume active at `time_ms`.
    pub fn sample_control_at(&self, time_ms: i32) -> SampleControl {
        let mut ctrl = SampleControl {
            // soft for mania; normal for standard
            sample_set: if self.is_standard() { 1 } else { 2 },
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
