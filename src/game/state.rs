//! Live play session state and input handling.

use crate::beatmap::{Beatmap, Note};
use crate::game::judge::{HitWindows, Judgment, HIT_WINDOW_MS};

pub const HIST_BINS: usize = 41;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotePhase {
    Pending,
    Holding,
    Judged,
}

#[derive(Debug, Clone)]
struct LiveNote {
    note: Note,
    phase: NotePhase,
}

#[derive(Debug, Clone)]
pub struct ScoreStats {
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub bad: u32,
    pub miss: u32,
    pub combo: u32,
    pub max_combo: u32,
    /// Sum of judgment points (300/200/100/50/0).
    pub score: u64,
    total_units: u32,
    points_accum: u64,
    signed_err_sum: f64,
    err_samples: u32,
    hist: [u32; HIST_BINS],
}

impl Default for ScoreStats {
    fn default() -> Self {
        Self {
            perfect: 0,
            great: 0,
            good: 0,
            bad: 0,
            miss: 0,
            combo: 0,
            max_combo: 0,
            score: 0,
            total_units: 0,
            points_accum: 0,
            signed_err_sum: 0.0,
            err_samples: 0,
            hist: [0; HIST_BINS],
        }
    }
}

impl ScoreStats {
    /// osu!lazer mania accuracy (Score V2): empty = 100%, then
    /// `(305·P + 300·G + 200·Go + 50·B) / (305 · total) × 100`.
    pub fn accuracy(&self) -> f32 {
        let total = self.perfect + self.great + self.good + self.bad + self.miss;
        if total == 0 {
            return 100.0;
        }
        let num = 305.0 * self.perfect as f32
            + 300.0 * self.great as f32
            + 200.0 * self.good as f32
            + 50.0 * self.bad as f32;
        num / (305.0 * total as f32) * 100.0
    }

    pub fn mean_error_ms(&self) -> f64 {
        if self.err_samples == 0 {
            0.0
        } else {
            self.signed_err_sum / f64::from(self.err_samples)
        }
    }

    pub fn err_samples(&self) -> u32 {
        self.err_samples
    }

    pub fn histogram(&self) -> &[u32; HIST_BINS] {
        &self.hist
    }

    pub fn counts(&self) -> [u32; 5] {
        [self.perfect, self.great, self.good, self.bad, self.miss]
    }

    fn record_error(&mut self, signed_err_ms: f64) {
        self.signed_err_sum += signed_err_ms;
        self.err_samples += 1;
        let half = HIST_BINS as f64 / 2.0;
        let bin = ((signed_err_ms / f64::from(HIT_WINDOW_MS) * half).round() as i32) + half as i32;
        let bin = bin.clamp(0, HIST_BINS as i32 - 1) as usize;
        self.hist[bin] += 1;
    }

    fn apply(&mut self, judgment: Judgment) {
        match judgment {
            Judgment::Perfect => self.perfect += 1,
            Judgment::Great => self.great += 1,
            Judgment::Good => self.good += 1,
            Judgment::Bad => self.bad += 1,
            Judgment::Miss => self.miss += 1,
        }
        let pts = u64::from(judgment.points());
        self.points_accum += pts;
        self.score += pts;

        if judgment.breaks_combo() {
            self.combo = 0;
        } else {
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
        }
    }
}

#[derive(Debug, Clone)]
pub struct JudgmentEvent {
    pub judgment: Judgment,
    pub column: u8,
    pub time_ms: i32,
    /// Signed error in ms (>0 = late). Only meaningful for non-Miss hits.
    pub err_ms: f64,
    /// True when this event should trigger hit flash / hitsound (non-Miss).
    pub is_hit: bool,
}

pub struct GameState {
    pub key_count: u8,
    pub windows: HitWindows,
    notes: Vec<LiveNote>,
    pub keys_down: Vec<bool>,
    /// Per-column index of the hold currently held, if any.
    holding: Vec<Option<usize>>,
    pub stats: ScoreStats,
    pub last_judgment: Option<Judgment>,
    pub finished: bool,
    /// Chart end time (last object + pad), for finish detection.
    pub end_ms: i32,
    pub first_note_ms: i32,
}

const END_PAD_MS: i32 = 1500;

impl GameState {
    pub fn new(beatmap: &Beatmap) -> Self {
        let notes: Vec<LiveNote> = beatmap
            .notes
            .iter()
            .cloned()
            .map(|note| LiveNote {
                note,
                phase: NotePhase::Pending,
            })
            .collect();
        let total_units = notes
            .iter()
            .map(|n| if n.note.is_hold() { 2 } else { 1 })
            .sum();
        let last_ms = notes
            .iter()
            .map(|n| n.note.end_ms.unwrap_or(n.note.time_ms))
            .max()
            .unwrap_or(0);
        let first_note_ms = notes
            .iter()
            .map(|n| n.note.time_ms)
            .min()
            .unwrap_or(-1);
        Self {
            key_count: beatmap.key_count,
            windows: HitWindows::fixed(),
            notes,
            keys_down: vec![false; beatmap.key_count as usize],
            holding: vec![None; beatmap.key_count as usize],
            stats: ScoreStats {
                total_units,
                ..ScoreStats::default()
            },
            last_judgment: None,
            finished: false,
            end_ms: last_ms + END_PAD_MS,
            first_note_ms,
        }
    }

    pub fn remaining_notes(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.phase != NotePhase::Judged)
            .count()
    }

    pub fn visible_notes(&self, time_ms: i32, approach_ms: i32) -> Vec<(&Note, bool)> {
        self.notes
            .iter()
            .filter(|n| n.phase != NotePhase::Judged)
            .filter(|n| {
                let start = n.note.time_ms;
                let end = n.note.end_ms.unwrap_or(start);
                end >= time_ms - 50 && start <= time_ms + approach_ms
            })
            .map(|n| (&n.note, n.phase == NotePhase::Holding))
            .collect()
    }

    pub fn key_down(&mut self, column: u8, time_ms: i32) -> Option<JudgmentEvent> {
        let col = column as usize;
        if col >= self.keys_down.len() || self.keys_down[col] {
            return None;
        }
        self.keys_down[col] = true;

        let mut best: Option<(usize, f32)> = None;
        for (i, live) in self.notes.iter().enumerate() {
            if live.phase != NotePhase::Pending || live.note.column != column {
                continue;
            }
            let delta = (time_ms - live.note.time_ms) as f32;
            if !self.windows.in_hit_range(delta) {
                continue;
            }
            let abs = delta.abs();
            if best.map(|(_, b)| abs < b).unwrap_or(true) {
                best = Some((i, abs));
            }
        }

        let Some((idx, abs)) = best else {
            return None;
        };

        let err = f64::from(time_ms - self.notes[idx].note.time_ms);
        self.stats.record_error(err);
        let judgment = self.windows.judge_delta(abs);

        if self.notes[idx].note.is_hold() {
            self.notes[idx].phase = NotePhase::Holding;
            self.holding[col] = Some(idx);
        } else {
            self.notes[idx].phase = NotePhase::Judged;
        }
        self.stats.apply(judgment);
        self.last_judgment = Some(judgment);
        Some(JudgmentEvent {
            judgment,
            column,
            time_ms,
            err_ms: err,
            is_hit: judgment != Judgment::Miss,
        })
    }

    pub fn key_up(&mut self, column: u8, time_ms: i32) -> Option<JudgmentEvent> {
        let col = column as usize;
        if col >= self.keys_down.len() || !self.keys_down[col] {
            return None;
        }
        self.keys_down[col] = false;

        let Some(idx) = self.holding[col].take() else {
            return None;
        };
        if self.notes[idx].phase != NotePhase::Holding {
            return None;
        }

        let end = self.notes[idx]
            .note
            .end_ms
            .unwrap_or(self.notes[idx].note.time_ms);
        self.notes[idx].phase = NotePhase::Judged;

        if (time_ms as f32) < end as f32 - HIT_WINDOW_MS {
            self.stats.apply(Judgment::Miss);
            self.last_judgment = Some(Judgment::Miss);
            return Some(JudgmentEvent {
                judgment: Judgment::Miss,
                column,
                time_ms,
                err_ms: 0.0,
                is_hit: false,
            });
        }

        let err = f64::from(time_ms - end);
        self.stats.record_error(err);
        let judgment = self.windows.judge_delta(err as f32);
        self.stats.apply(judgment);
        self.last_judgment = Some(judgment);
        Some(JudgmentEvent {
            judgment,
            column,
            time_ms,
            err_ms: err,
            is_hit: judgment != Judgment::Miss,
        })
    }

    /// Perfect autoplay step: press due notes and release finished holds at `time_ms`.
    pub fn autoplay_at(&mut self, time_ms: i32) -> Vec<JudgmentEvent> {
        let mut events = Vec::new();

        // Release holds whose tails are due (exact end time → Perfect).
        for col in 0..self.keys_down.len() {
            let Some(idx) = self.holding[col] else {
                continue;
            };
            let end = self.notes[idx]
                .note
                .end_ms
                .unwrap_or(self.notes[idx].note.time_ms);
            if time_ms >= end {
                if let Some(ev) = self.key_up(col as u8, end) {
                    events.push(ev);
                }
            }
        }

        // Press every pending head that has reached its hit time.
        let mut due: Vec<(i32, u8, bool)> = self
            .notes
            .iter()
            .filter(|n| n.phase == NotePhase::Pending && n.note.time_ms <= time_ms)
            .map(|n| (n.note.time_ms, n.note.column, n.note.is_hold()))
            .collect();
        due.sort_by_key(|(t, col, _)| (*t, *col));

        for (note_t, col, is_hold) in due {
            let c = col as usize;
            if c >= self.keys_down.len() || self.holding[c].is_some() {
                continue;
            }
            if self.keys_down[c] {
                self.keys_down[c] = false;
            }
            if let Some(ev) = self.key_down(col, note_t) {
                events.push(ev);
                if !is_hold {
                    let _ = self.key_up(col, note_t);
                }
            }
        }

        events
    }

    pub fn update(&mut self, time_ms: i32) -> Vec<JudgmentEvent> {
        let mut events = Vec::new();
        let late_miss = self.windows.late_miss_after();

        for i in 0..self.notes.len() {
            match self.notes[i].phase {
                NotePhase::Pending => {
                    let delta = (time_ms - self.notes[i].note.time_ms) as f32;
                    if delta > late_miss {
                        self.notes[i].phase = NotePhase::Judged;
                        let column = self.notes[i].note.column;
                        events.push(JudgmentEvent {
                            judgment: Judgment::Miss,
                            column,
                            time_ms,
                            err_ms: 0.0,
                            is_hit: false,
                        });
                        if self.notes[i].note.is_hold() {
                            events.push(JudgmentEvent {
                                judgment: Judgment::Miss,
                                column,
                                time_ms,
                                err_ms: 0.0,
                                is_hit: false,
                            });
                        }
                    }
                }
                NotePhase::Holding => {
                    let end = self.notes[i]
                        .note
                        .end_ms
                        .unwrap_or(self.notes[i].note.time_ms);
                    if time_ms >= end {
                        let column = self.notes[i].note.column;
                        let col = column as usize;
                        self.notes[i].phase = NotePhase::Judged;
                        if col < self.holding.len() {
                            self.holding[col] = None;
                        }
                        events.push(JudgmentEvent {
                            judgment: Judgment::Perfect,
                            column,
                            time_ms,
                            err_ms: 0.0,
                            is_hit: true,
                        });
                    }
                }
                NotePhase::Judged => {}
            }
        }

        for ev in &events {
            self.stats.apply(ev.judgment);
            self.last_judgment = Some(ev.judgment);
        }

        if self.remaining_notes() == 0 && time_ms >= self.end_ms {
            self.finished = true;
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::{Beatmap, Note};

    fn map_with(notes: Vec<Note>) -> Beatmap {
        Beatmap {
            title: "t".into(),
            artist: "a".into(),
            version: "v".into(),
            creator: "c".into(),
            audio_filename: "a.mp3".into(),
            background_filename: None,
            mode: 3,
            key_count: 4,
            overall_difficulty: 5.0,
            slider_multiplier: 1.4,
            audio_lead_in: 0,
            countdown: 1,
            preview_time: -1,
            beatmap_set_id: None,
            timing_points: Vec::new(),
            notes,
            path: None,
        }
    }

    #[test]
    fn tap_perfect() {
        let map = map_with(vec![Note {
            column: 0,
            time_ms: 1000,
            end_ms: None,
        }]);
        let mut state = GameState::new(&map);
        let ev = state.key_down(0, 1000).unwrap();
        assert_eq!(ev.judgment, Judgment::Perfect);
        assert!(ev.is_hit);
        assert_eq!(state.stats.perfect, 1);
        assert_eq!(state.stats.combo, 1);
        assert_eq!(state.stats.score, 300);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
    }

    #[test]
    fn tap_great_at_40ms() {
        let map = map_with(vec![Note {
            column: 0,
            time_ms: 1000,
            end_ms: None,
        }]);
        let mut state = GameState::new(&map);
        assert_eq!(state.key_down(0, 1040).unwrap().judgment, Judgment::Great);
        assert_eq!(state.stats.score, 200);
        // Lazer: Great = 300 / 305 ≈ 98.36%
        assert!((state.stats.accuracy() - 300.0 / 305.0 * 100.0).abs() < 0.02);
    }

    #[test]
    fn accuracy_starts_at_100() {
        let map = map_with(vec![Note {
            column: 0,
            time_ms: 1000,
            end_ms: None,
        }]);
        let state = GameState::new(&map);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
    }

    #[test]
    fn autoplay_hits_taps_and_holds_perfect() {
        let map = map_with(vec![
            Note {
                column: 0,
                time_ms: 1000,
                end_ms: None,
            },
            Note {
                column: 1,
                time_ms: 1100,
                end_ms: Some(1300),
            },
        ]);
        let mut state = GameState::new(&map);
        assert!(state.autoplay_at(999).is_empty());
        let at_tap = state.autoplay_at(1000);
        assert_eq!(at_tap.len(), 1);
        assert_eq!(at_tap[0].judgment, Judgment::Perfect);
        let _ = state.update(1000);

        let at_hold_start = state.autoplay_at(1100);
        assert_eq!(at_hold_start.len(), 1);
        assert_eq!(at_hold_start[0].judgment, Judgment::Perfect);
        let _ = state.update(1100);

        let at_hold_end = state.autoplay_at(1300);
        assert_eq!(at_hold_end.len(), 1);
        assert_eq!(at_hold_end[0].judgment, Judgment::Perfect);
        let _ = state.update(1300);

        assert_eq!(state.stats.perfect, 3);
        assert_eq!(state.stats.miss, 0);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
    }

    #[test]
    fn late_miss() {
        let map = map_with(vec![Note {
            column: 1,
            time_ms: 1000,
            end_ms: None,
        }]);
        let mut state = GameState::new(&map);
        let events = state.update(2000);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].judgment, Judgment::Miss);
        assert_eq!(state.stats.miss, 1);
        assert_eq!(state.stats.combo, 0);
    }

    #[test]
    fn hold_head_and_auto_tail() {
        let map = map_with(vec![Note {
            column: 2,
            time_ms: 1000,
            end_ms: Some(1500),
        }]);
        let mut state = GameState::new(&map);
        let head = state.key_down(2, 1000).unwrap();
        assert_eq!(head.judgment, Judgment::Perfect);
        let events = state.update(1500);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].judgment, Judgment::Perfect);
        assert_eq!(state.stats.perfect, 2);
        assert_eq!(state.stats.combo, 2);
        assert_eq!(state.stats.score, 600);
    }

    #[test]
    fn hold_early_release_miss() {
        let map = map_with(vec![Note {
            column: 2,
            time_ms: 1000,
            end_ms: Some(1500),
        }]);
        let mut state = GameState::new(&map);
        state.key_down(2, 1000).unwrap();
        let tail = state.key_up(2, 1200).unwrap();
        assert_eq!(tail.judgment, Judgment::Miss);
    }

    #[test]
    fn hold_head_miss_counts_two() {
        let map = map_with(vec![Note {
            column: 0,
            time_ms: 1000,
            end_ms: Some(1500),
        }]);
        let mut state = GameState::new(&map);
        let events = state.update(1200);
        assert_eq!(events.len(), 2);
        assert_eq!(state.stats.miss, 2);
    }

    #[test]
    fn all_perfect_grade_ss() {
        let map = map_with(vec![
            Note {
                column: 0,
                time_ms: 1000,
                end_ms: None,
            },
            Note {
                column: 1,
                time_ms: 1100,
                end_ms: None,
            },
        ]);
        let mut state = GameState::new(&map);
        state.key_down(0, 1000).unwrap();
        state.key_down(1, 1100).unwrap();
        assert_eq!(state.stats.score, 600);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
        assert_eq!(crate::scores::grade_for(&state.stats), "SS");
    }
}
