//! osu!standard circle hit state (MVP: circles only).

use crate::beatmap::{Beatmap, HitCircle};
use crate::game::judge::{Judgment, OdHitWindows};
use crate::game::state::ScoreStats;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Point) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CirclePhase {
    Pending,
    Judged,
}

#[derive(Debug, Clone)]
struct LiveCircle {
    circle: HitCircle,
    phase: CirclePhase,
}

#[derive(Debug, Clone)]
pub struct StdHitEvent {
    pub judgment: Judgment,
    pub time_ms: i32,
    pub err_ms: f64,
    pub is_hit: bool,
    pub circle: Option<HitCircle>,
    pub pos: Point,
}

pub enum HitOutcome {
    /// Timing outside the hit window — no penalty.
    Ignore,
    /// Cursor outside the circle while inside the time window — no penalty (MVP).
    MissAim,
    Hit(StdHitEvent),
}

const END_PAD_MS: i32 = 1500;

pub struct StandardGameState {
    pub windows: OdHitWindows,
    pub radius: f32,
    pub preempt_ms: f32,
    circles: Vec<LiveCircle>,
    next_idx: usize,
    pub stats: ScoreStats,
    pub last_judgment: Option<Judgment>,
    pub finished: bool,
    pub end_ms: i32,
    pub first_note_ms: i32,
    /// Last successful hit flash (pos, judgment, time_ms).
    pub flash: Option<(Point, Judgment, i32)>,
}

impl StandardGameState {
    pub fn new(beatmap: &Beatmap) -> Self {
        let circles: Vec<LiveCircle> = beatmap
            .circles
            .iter()
            .cloned()
            .map(|circle| LiveCircle {
                circle,
                phase: CirclePhase::Pending,
            })
            .collect();
        let first_note_ms = circles.first().map(|c| c.circle.time_ms).unwrap_or(0);
        let last_ms = circles
            .last()
            .map(|c| c.circle.time_ms)
            .unwrap_or(0);
        Self {
            windows: OdHitWindows::from_od(beatmap.overall_difficulty),
            radius: beatmap.circle_radius().max(1.0),
            preempt_ms: beatmap.approach_preempt_ms(),
            circles,
            next_idx: 0,
            stats: ScoreStats::default(),
            last_judgment: None,
            finished: false,
            end_ms: last_ms + END_PAD_MS,
            first_note_ms,
            flash: None,
        }
    }

    pub fn total_circles(&self) -> usize {
        self.circles.len()
    }

    pub fn remaining_circles(&self) -> usize {
        self.circles
            .iter()
            .filter(|c| c.phase == CirclePhase::Pending)
            .count()
    }

    pub fn next_pending(&self) -> Option<&HitCircle> {
        self.circles
            .get(self.next_idx)
            .filter(|c| c.phase == CirclePhase::Pending)
            .map(|c| &c.circle)
    }

    /// Circles still visible for drawing at `time_ms`.
    pub fn visible_circles(&self, time_ms: i32) -> Vec<&HitCircle> {
        let early = self.preempt_ms.ceil() as i32;
        let late = self.windows.late_miss_after().ceil() as i32;
        self.circles
            .iter()
            .filter(|c| c.phase == CirclePhase::Pending)
            .map(|c| &c.circle)
            .filter(|c| time_ms >= c.time_ms - early && time_ms <= c.time_ms + late)
            .collect()
    }

    /// Attempt a click at `cursor` / `time_ms`.
    pub fn hit(&mut self, cursor: Point, time_ms: i32) -> HitOutcome {
        let Some(idx) = self.next_pending_index() else {
            return HitOutcome::Ignore;
        };
        let obj = &self.circles[idx].circle;
        let delta = (time_ms - obj.time_ms) as f32;
        if !self.windows.in_hit_range(delta) {
            // Too early (or absurdly late before update miss): ignore.
            return HitOutcome::Ignore;
        }

        let pos = Point::new(obj.x, obj.y);
        if cursor.dist(pos) > self.radius {
            return HitOutcome::MissAim;
        }

        let judgment = self.windows.judge_delta(delta);
        if matches!(judgment, Judgment::Miss) {
            return HitOutcome::Ignore;
        }

        let circle = obj.clone();
        self.resolve(idx, judgment, time_ms, delta as f64, true, Some(circle.clone()), pos)
    }

    /// Auto-hit pending circles whose ideal time has arrived.
    pub fn autoplay_at(&mut self, time_ms: i32) -> Vec<StdHitEvent> {
        let mut out = Vec::new();
        while let Some(idx) = self.next_pending_index() {
            let t = self.circles[idx].circle.time_ms;
            if time_ms < t {
                break;
            }
            let circle = self.circles[idx].circle.clone();
            let pos = Point::new(circle.x, circle.y);
            if let HitOutcome::Hit(ev) =
                self.resolve(idx, Judgment::Perfect, t, 0.0, true, Some(circle), pos)
            {
                out.push(ev);
            }
        }
        out
    }

    /// Late-miss pending circles that fell past the 50 window.
    pub fn update(&mut self, time_ms: i32) -> Vec<StdHitEvent> {
        let mut out = Vec::new();
        let late = self.windows.late_miss_after();
        while let Some(idx) = self.next_pending_index() {
            let obj = &self.circles[idx].circle;
            let delta = (time_ms - obj.time_ms) as f32;
            if delta <= late {
                break;
            }
            let pos = Point::new(obj.x, obj.y);
            if let HitOutcome::Hit(ev) =
                self.resolve(idx, Judgment::Miss, time_ms, delta as f64, false, None, pos)
            {
                out.push(ev);
            }
        }
        if time_ms >= self.end_ms && self.next_pending_index().is_none() {
            self.finished = true;
        }
        out
    }

    fn next_pending_index(&self) -> Option<usize> {
        (self.next_idx..self.circles.len()).find(|&i| self.circles[i].phase == CirclePhase::Pending)
    }

    fn resolve(
        &mut self,
        idx: usize,
        judgment: Judgment,
        time_ms: i32,
        err_ms: f64,
        is_hit: bool,
        circle: Option<HitCircle>,
        pos: Point,
    ) -> HitOutcome {
        self.circles[idx].phase = CirclePhase::Judged;
        self.next_idx = idx + 1;
        self.stats.apply(judgment);
        if is_hit {
            self.stats
                .record_error_scaled(err_ms, self.windows.window_50);
            self.flash = Some((pos, judgment, time_ms));
        }
        self.last_judgment = Some(judgment);
        if self.next_pending_index().is_none() && time_ms >= self.end_ms {
            self.finished = true;
        }
        HitOutcome::Hit(StdHitEvent {
            judgment,
            time_ms,
            err_ms,
            is_hit,
            circle,
            pos,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::{Beatmap, HitCircle};

    fn map_with(circles: Vec<HitCircle>) -> Beatmap {
        Beatmap {
            title: "t".into(),
            artist: "a".into(),
            version: "v".into(),
            creator: "c".into(),
            audio_filename: "a.mp3".into(),
            background_filename: None,
            mode: 0,
            key_count: 0,
            circle_size: 4.0,
            approach_rate: 5.0,
            overall_difficulty: 5.0,
            slider_multiplier: 1.4,
            audio_lead_in: 0,
            countdown: 1,
            preview_time: -1,
            beatmap_set_id: None,
            timing_points: Vec::new(),
            notes: Vec::new(),
            circles,
            path: None,
        }
    }

    #[test]
    fn hit_perfect_at_center() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)]);
        let mut state = StandardGameState::new(&map);
        let outcome = state.hit(Point::new(256.0, 192.0), 1000);
        match outcome {
            HitOutcome::Hit(ev) => {
                assert_eq!(ev.judgment, Judgment::Perfect);
                assert!(ev.is_hit);
            }
            _ => panic!("expected hit"),
        }
        assert_eq!(state.stats.perfect, 1);
        assert_eq!(state.stats.combo, 1);
    }

    #[test]
    fn miss_aim_ignored() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)]);
        let mut state = StandardGameState::new(&map);
        let outcome = state.hit(Point::new(0.0, 0.0), 1000);
        assert!(matches!(outcome, HitOutcome::MissAim));
        assert_eq!(state.stats.miss, 0);
        assert_eq!(state.next_idx, 0);
    }

    #[test]
    fn early_click_ignored() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)]);
        let mut state = StandardGameState::new(&map);
        let outcome = state.hit(Point::new(256.0, 192.0), 700);
        assert!(matches!(outcome, HitOutcome::Ignore));
    }

    #[test]
    fn late_miss_on_update() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)]);
        let mut state = StandardGameState::new(&map);
        let evs = state.update(1200);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].judgment, Judgment::Miss);
        assert_eq!(state.stats.miss, 1);
        assert_eq!(state.stats.combo, 0);
    }

    #[test]
    fn autoplay_hits_perfect() {
        let map = map_with(vec![
            HitCircle::at(100.0, 100.0, 1000),
            HitCircle::at(200.0, 200.0, 1500),
        ]);
        let mut state = StandardGameState::new(&map);
        let a = state.autoplay_at(1000);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].judgment, Judgment::Perfect);
        let b = state.autoplay_at(1500);
        assert_eq!(b.len(), 1);
        assert_eq!(state.stats.perfect, 2);
        assert_eq!(state.stats.combo, 2);
    }
}
