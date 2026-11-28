//! Live play session state and input handling.

use crate::beatmap::{Beatmap, Note};
use crate::game::judge::{HitWindows, Judgment};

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
    head_judgment: Option<Judgment>,
}

#[derive(Debug, Clone)]
pub struct ScoreStats {
    pub max: u32,
    pub n300: u32,
    pub n200: u32,
    pub n100: u32,
    pub n50: u32,
    pub miss: u32,
    pub combo: u32,
    pub max_combo: u32,
    /// Display score (0..=1_000_000), rounded.
    pub score: u64,
    total_units: u32,
    points_accum: u64,
    score_accum: f64,
    bonus: f64,
}

impl Default for ScoreStats {
    fn default() -> Self {
        Self {
            max: 0,
            n300: 0,
            n200: 0,
            n100: 0,
            n50: 0,
            miss: 0,
            combo: 0,
            max_combo: 0,
            score: 0,
            total_units: 0,
            points_accum: 0,
            score_accum: 0.0,
            bonus: 100.0,
        }
    }
}

impl ScoreStats {
    /// ScoreV1 accuracy: MAX counts as 300.
    pub fn accuracy(&self) -> f32 {
        if self.total_units == 0 {
            return 0.0;
        }
        self.points_accum as f32 / (self.total_units as f32 * 300.0) * 100.0
    }

    fn apply(&mut self, judgment: Judgment) {
        match judgment {
            Judgment::Max => self.max += 1,
            Judgment::Hit300 => self.n300 += 1,
            Judgment::Hit200 => self.n200 += 1,
            Judgment::Hit100 => self.n100 += 1,
            Judgment::Hit50 => self.n50 += 1,
            Judgment::Miss => self.miss += 1,
        }
        self.points_accum += u64::from(judgment.accuracy_value());

        if self.total_units > 0 {
            let per = 1_000_000.0 * 0.5 / self.total_units as f64;
            let hit = judgment.hit_value() as f64 / 320.0;
            let base = per * hit;

            match judgment.hit_punishment() {
                None => self.bonus = 0.0,
                Some(punish) => {
                    self.bonus = (self.bonus + judgment.hit_bonus() - punish).clamp(0.0, 100.0);
                }
            }
            let bonus_score =
                per * (judgment.hit_bonus_value() as f64 * self.bonus.sqrt() / 320.0);
            self.score_accum += base + bonus_score;
            self.score = self.score_accum.round().clamp(0.0, 1_000_000.0) as u64;
        }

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
    #[allow(dead_code)]
    pub column: u8,
    #[allow(dead_code)]
    pub time_ms: i32,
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
    /// Chart end time (last object), for progress UI.
    pub end_ms: i32,
}

impl GameState {
    pub fn new(beatmap: &Beatmap) -> Self {
        let notes: Vec<LiveNote> = beatmap
            .notes
            .iter()
            .cloned()
            .map(|note| LiveNote {
                note,
                phase: NotePhase::Pending,
                head_judgment: None,
            })
            .collect();
        let total_units = notes
            .iter()
            .map(|n| if n.note.is_hold() { 2 } else { 1 })
            .sum();
        let end_ms = notes
            .iter()
            .map(|n| n.note.end_ms.unwrap_or(n.note.time_ms))
            .max()
            .unwrap_or(0);
        Self {
            key_count: beatmap.key_count,
            windows: HitWindows::from_od(beatmap.overall_difficulty),
            notes,
            keys_down: vec![false; beatmap.key_count as usize],
            holding: vec![None; beatmap.key_count as usize],
            stats: ScoreStats {
                total_units,
                ..ScoreStats::default()
            },
            last_judgment: None,
            finished: false,
            end_ms,
        }
    }

    pub fn remaining_notes(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.phase != NotePhase::Judged)
            .count()
    }

    pub fn visible_notes(&self, time_ms: i32, approach_ms: i32) -> Vec<&Note> {
        self.notes
            .iter()
            .filter(|n| n.phase != NotePhase::Judged)
            .filter(|n| {
                let start = n.note.time_ms;
                let end = n.note.end_ms.unwrap_or(start);
                end >= time_ms - 50 && start <= time_ms + approach_ms
            })
            .map(|n| &n.note)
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

        let Some((idx, _)) = best else {
            return None;
        };

        let delta = (time_ms - self.notes[idx].note.time_ms) as f32;
        let judgment = self.windows.judge_delta(delta);
        // Early press inside miss window but outside 50 → Miss and consume.
        if judgment == Judgment::Miss {
            self.notes[idx].phase = NotePhase::Judged;
            self.stats.apply(Judgment::Miss);
            self.last_judgment = Some(Judgment::Miss);
            if self.notes[idx].note.is_hold() {
                self.stats.apply(Judgment::Miss);
            }
            return Some(JudgmentEvent {
                judgment: Judgment::Miss,
                column,
                time_ms,
            });
        }
        if self.notes[idx].note.is_hold() {
            self.notes[idx].phase = NotePhase::Holding;
            self.notes[idx].head_judgment = Some(judgment);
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
        let judgment = if (time_ms as f32) < end as f32 - self.windows.n50 {
            Judgment::Miss
        } else {
            let delta = (time_ms - end) as f32;
            self.windows.judge_delta(delta)
        };

        self.notes[idx].phase = NotePhase::Judged;
        self.stats.apply(judgment);
        self.last_judgment = Some(judgment);
        Some(JudgmentEvent {
            judgment,
            column,
            time_ms,
        })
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
                        });
                        if self.notes[i].note.is_hold() {
                            events.push(JudgmentEvent {
                                judgment: Judgment::Miss,
                                column,
                                time_ms,
                            });
                        }
                    }
                }
                NotePhase::Holding => {
                    let end = self.notes[i]
                        .note
                        .end_ms
                        .unwrap_or(self.notes[i].note.time_ms);
                    // Held through the tail — treat as MAX (many TTYs omit key-up).
                    if time_ms >= end {
                        let column = self.notes[i].note.column;
                        let col = column as usize;
                        self.notes[i].phase = NotePhase::Judged;
                        if col < self.holding.len() {
                            self.holding[col] = None;
                        }
                        events.push(JudgmentEvent {
                            judgment: Judgment::Max,
                            column,
                            time_ms,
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

        if self.remaining_notes() == 0 {
            self.finished = true;
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::{Beatmap, Note};

    fn map_with(notes: Vec<Note>, od: f32) -> Beatmap {
        Beatmap {
            title: "t".into(),
            artist: "a".into(),
            version: "v".into(),
            creator: "c".into(),
            audio_filename: "a.mp3".into(),
            background_filename: None,
            mode: 3,
            key_count: 4,
            overall_difficulty: od,
            audio_lead_in: 0,
            countdown: 1,
            preview_time: -1,
            beatmap_set_id: None,
            notes,
            path: None,
        }
    }

    #[test]
    fn tap_max() {
        let map = map_with(
            vec![Note {
                column: 0,
                time_ms: 1000,
                end_ms: None,
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        let ev = state.key_down(0, 1000).unwrap();
        assert_eq!(ev.judgment, Judgment::Max);
        assert_eq!(state.stats.max, 1);
        assert_eq!(state.stats.combo, 1);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
    }

    #[test]
    fn tap_300_at_od5() {
        let map = map_with(
            vec![Note {
                column: 0,
                time_ms: 1000,
                end_ms: None,
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        // OD5 300 window = 49ms; 30ms is past MAX(16) → 300
        assert_eq!(state.key_down(0, 1030).unwrap().judgment, Judgment::Hit300);
    }

    #[test]
    fn late_miss() {
        let map = map_with(
            vec![Note {
                column: 1,
                time_ms: 1000,
                end_ms: None,
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        let events = state.update(2000);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].judgment, Judgment::Miss);
        assert_eq!(state.stats.miss, 1);
        assert_eq!(state.stats.combo, 0);
    }

    #[test]
    fn hold_head_and_auto_tail() {
        let map = map_with(
            vec![Note {
                column: 2,
                time_ms: 1000,
                end_ms: Some(1500),
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        let head = state.key_down(2, 1000).unwrap();
        assert_eq!(head.judgment, Judgment::Max);
        let events = state.update(1500);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].judgment, Judgment::Max);
        assert_eq!(state.stats.max, 2);
        assert_eq!(state.stats.combo, 2);
    }

    #[test]
    fn hold_early_release_miss() {
        let map = map_with(
            vec![Note {
                column: 2,
                time_ms: 1000,
                end_ms: Some(1500),
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        state.key_down(2, 1000).unwrap();
        let tail = state.key_up(2, 1200).unwrap();
        assert_eq!(tail.judgment, Judgment::Miss);
    }

    #[test]
    fn hold_head_miss_counts_two() {
        let map = map_with(
            vec![Note {
                column: 0,
                time_ms: 1000,
                end_ms: Some(1500),
            }],
            5.0,
        );
        let mut state = GameState::new(&map);
        let events = state.update(1200);
        assert_eq!(events.len(), 2);
        assert_eq!(state.stats.miss, 2);
    }

    #[test]
    fn perfect_play_scores_near_million() {
        let map = map_with(
            vec![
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
            ],
            5.0,
        );
        let mut state = GameState::new(&map);
        state.key_down(0, 1000).unwrap();
        state.key_down(1, 1100).unwrap();
        assert_eq!(state.stats.score, 1_000_000);
        assert!((state.stats.accuracy() - 100.0).abs() < 0.01);
    }
}
