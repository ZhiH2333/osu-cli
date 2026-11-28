//! Live play session state and input handling.

use crate::beatmap::{Beatmap, Note};
use crate::game::judge::{HitWindows, Judgment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotePhase {
    Pending,
    /// Hold note head was hit; waiting for release near end.
    Holding,
    Judged,
}

#[derive(Debug, Clone)]
struct LiveNote {
    note: Note,
    phase: NotePhase,
    head_judgment: Option<Judgment>,
}

#[derive(Debug, Clone, Default)]
pub struct ScoreStats {
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub miss: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub score: u64,
}

impl ScoreStats {
    pub fn total_judgments(&self) -> u32 {
        self.perfect + self.great + self.good + self.miss
    }

    pub fn accuracy(&self) -> f32 {
        let total = self.total_judgments();
        if total == 0 {
            return 100.0;
        }
        let weighted = self.perfect * 300 + self.great * 200 + self.good * 100;
        (weighted as f32) / (total as f32 * 300.0) * 100.0
    }

    fn apply(&mut self, judgment: Judgment) {
        match judgment {
            Judgment::Perfect => self.perfect += 1,
            Judgment::Great => self.great += 1,
            Judgment::Good => self.good += 1,
            Judgment::Miss => self.miss += 1,
        }
        self.score += u64::from(judgment.score_value());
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

/// Mutable play state driven by chart time and key events.
pub struct GameState {
    pub key_count: u8,
    pub windows: HitWindows,
    notes: Vec<LiveNote>,
    pub keys_down: Vec<bool>,
    pub stats: ScoreStats,
    pub last_judgment: Option<Judgment>,
    pub finished: bool,
}

impl GameState {
    pub fn new(beatmap: &Beatmap) -> Self {
        let notes = beatmap
            .notes
            .iter()
            .cloned()
            .map(|note| LiveNote {
                note,
                phase: NotePhase::Pending,
                head_judgment: None,
            })
            .collect();
        Self {
            key_count: beatmap.key_count,
            windows: HitWindows::from_od(beatmap.overall_difficulty),
            notes,
            keys_down: vec![false; beatmap.key_count as usize],
            stats: ScoreStats::default(),
            last_judgment: None,
            finished: false,
        }
    }

    pub fn remaining_notes(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.phase != NotePhase::Judged)
            .count()
    }

    /// Visible upcoming notes for rendering.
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
        if self.notes[idx].note.is_hold() && !judgment.breaks_combo() {
            self.notes[idx].phase = NotePhase::Holding;
            self.notes[idx].head_judgment = Some(judgment);
            self.last_judgment = Some(judgment);
            // Head scores immediately; tail judged on release/miss.
            self.stats.apply(judgment);
            Some(JudgmentEvent {
                judgment,
                column,
                time_ms,
            })
        } else {
            self.notes[idx].phase = NotePhase::Judged;
            self.stats.apply(judgment);
            self.last_judgment = Some(judgment);
            Some(JudgmentEvent {
                judgment,
                column,
                time_ms,
            })
        }
    }

    pub fn key_up(&mut self, column: u8, time_ms: i32) -> Option<JudgmentEvent> {
        let col = column as usize;
        if col >= self.keys_down.len() || !self.keys_down[col] {
            return None;
        }
        self.keys_down[col] = false;

        let mut target: Option<usize> = None;
        for (i, live) in self.notes.iter().enumerate() {
            if live.phase == NotePhase::Holding && live.note.column == column {
                target = Some(i);
                break;
            }
        }
        let Some(idx) = target else {
            return None;
        };

        let end = self.notes[idx].note.end_ms.unwrap_or(self.notes[idx].note.time_ms);
        let delta = (time_ms - end) as f32;
        let judgment = if self.windows.in_hit_range(delta) {
            self.windows.judge_delta(delta)
        } else if time_ms < end {
            // Early release
            Judgment::Miss
        } else {
            Judgment::Miss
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

    /// Auto-miss notes that passed the miss window; auto-complete late holds.
    pub fn update(&mut self, time_ms: i32) -> Vec<JudgmentEvent> {
        let mut events = Vec::new();
        let miss_window = self.windows.miss;

        for live in &mut self.notes {
            match live.phase {
                NotePhase::Pending => {
                    let delta = (time_ms - live.note.time_ms) as f32;
                    if delta > miss_window {
                        live.phase = NotePhase::Judged;
                        let judgment = Judgment::Miss;
                        // For holds, missing the head misses the note entirely.
                        events.push(JudgmentEvent {
                            judgment,
                            column: live.note.column,
                            time_ms,
                        });
                    }
                }
                NotePhase::Holding => {
                    let end = live.note.end_ms.unwrap_or(live.note.time_ms);
                    let delta = (time_ms - end) as f32;
                    if delta > miss_window {
                        live.phase = NotePhase::Judged;
                        events.push(JudgmentEvent {
                            judgment: Judgment::Miss,
                            column: live.note.column,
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

    fn map_with(notes: Vec<Note>) -> Beatmap {
        Beatmap {
            title: "t".into(),
            artist: "a".into(),
            version: "v".into(),
            creator: "c".into(),
            audio_filename: "a.mp3".into(),
            mode: 3,
            key_count: 4,
            overall_difficulty: 5.0,
            audio_lead_in: 0,
            countdown: 1,
            preview_time: -1,
            beatmap_set_id: None,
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
        assert_eq!(state.stats.perfect, 1);
        assert_eq!(state.stats.combo, 1);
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
    fn hold_head_and_tail() {
        let map = map_with(vec![Note {
            column: 2,
            time_ms: 1000,
            end_ms: Some(1500),
        }]);
        let mut state = GameState::new(&map);
        let head = state.key_down(2, 1000).unwrap();
        assert_eq!(head.judgment, Judgment::Perfect);
        let tail = state.key_up(2, 1500).unwrap();
        assert_eq!(tail.judgment, Judgment::Perfect);
        assert_eq!(state.stats.perfect, 2);
        assert_eq!(state.stats.combo, 2);
    }
}
