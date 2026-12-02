//! osu!standard play state (circles + sliders).

use crate::beatmap::{Beatmap, HitCircle, Slider};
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

    pub fn from_p2(p: crate::beatmap::Point2) -> Self {
        Self::new(p.x, p.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObjPhase {
    Pending,
    /// Slider head accepted; tracking hold/follow until end.
    Tracking,
    Judged,
}

#[derive(Debug, Clone)]
enum LiveKind {
    Circle(HitCircle),
    Slider(Slider),
}

#[derive(Debug, Clone)]
struct LiveObject {
    kind: LiveKind,
    phase: ObjPhase,
    /// Head hit judgment retained until slider completes.
    head_judgment: Option<Judgment>,
    follow_ok: bool,
}

impl LiveObject {
    fn time_ms(&self) -> i32 {
        match &self.kind {
            LiveKind::Circle(c) => c.time_ms,
            LiveKind::Slider(s) => s.time_ms,
        }
    }

    fn end_ms(&self) -> i32 {
        match &self.kind {
            LiveKind::Circle(c) => c.time_ms,
            LiveKind::Slider(s) => s.end_ms,
        }
    }

    fn head_pos(&self) -> Point {
        match &self.kind {
            LiveKind::Circle(c) => Point::new(c.x, c.y),
            LiveKind::Slider(s) => Point::new(s.x, s.y),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StdHitEvent {
    pub judgment: Judgment,
    pub time_ms: i32,
    pub err_ms: f64,
    pub is_hit: bool,
    pub circle: Option<HitCircle>,
    pub slider: Option<Slider>,
    pub pos: Point,
}

pub enum HitOutcome {
    /// Timing outside the hit window — no penalty.
    Ignore,
    /// Cursor outside the circle while inside the time window — no penalty (MVP).
    MissAim,
    Hit(StdHitEvent),
}

const END_PAD_MS: i32 = 2000;
/// Follow circle ≈ 2.4× hit radius (osu!-like, simplified).
const FOLLOW_RADIUS_MULT: f32 = 2.4;

pub struct StandardGameState {
    pub windows: OdHitWindows,
    pub radius: f32,
    pub preempt_ms: f32,
    objects: Vec<LiveObject>,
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
        let mut objects: Vec<LiveObject> = Vec::new();
        objects.extend(beatmap.circles.iter().cloned().map(|circle| LiveObject {
            kind: LiveKind::Circle(circle),
            phase: ObjPhase::Pending,
            head_judgment: None,
            follow_ok: true,
        }));
        objects.extend(beatmap.sliders.iter().cloned().map(|slider| LiveObject {
            kind: LiveKind::Slider(slider),
            phase: ObjPhase::Pending,
            head_judgment: None,
            follow_ok: true,
        }));
        objects.sort_by_key(|o| o.time_ms());

        let first_note_ms = objects.first().map(|o| o.time_ms()).unwrap_or(0);
        let last_ms = objects
            .iter()
            .map(|o| o.end_ms())
            .max()
            .unwrap_or(0);
        Self {
            windows: OdHitWindows::from_od(beatmap.overall_difficulty),
            radius: beatmap.circle_radius().max(1.0),
            preempt_ms: beatmap.approach_preempt_ms(),
            objects,
            next_idx: 0,
            stats: ScoreStats::default(),
            last_judgment: None,
            finished: false,
            end_ms: last_ms + END_PAD_MS,
            first_note_ms,
            flash: None,
        }
    }

    pub fn total_objects(&self) -> usize {
        self.objects.len()
    }

    pub fn remaining_objects(&self) -> usize {
        self.objects
            .iter()
            .filter(|o| o.phase != ObjPhase::Judged)
            .count()
    }

    /// Back-compat alias used by play loop.
    pub fn remaining_circles(&self) -> usize {
        self.remaining_objects()
    }

    pub fn follow_radius(&self) -> f32 {
        self.radius * FOLLOW_RADIUS_MULT
    }

    /// Circles still visible for drawing at `time_ms`.
    pub fn visible_circles(&self, time_ms: i32) -> Vec<&HitCircle> {
        let early = self.preempt_ms.ceil() as i32;
        let late = self.windows.late_miss_after().ceil() as i32;
        self.objects
            .iter()
            .filter(|o| o.phase == ObjPhase::Pending)
            .filter_map(|o| match &o.kind {
                LiveKind::Circle(c) => Some(c),
                LiveKind::Slider(_) => None,
            })
            .filter(|c| time_ms >= c.time_ms - early && time_ms <= c.time_ms + late)
            .collect()
    }

    /// Sliders visible (approaching, tracking, or still within head late window).
    pub fn visible_sliders(&self, time_ms: i32) -> Vec<&Slider> {
        let early = self.preempt_ms.ceil() as i32;
        self.objects
            .iter()
            .filter(|o| matches!(o.phase, ObjPhase::Pending | ObjPhase::Tracking))
            .filter_map(|o| match &o.kind {
                LiveKind::Slider(s) => Some(s),
                LiveKind::Circle(_) => None,
            })
            .filter(|s| time_ms >= s.time_ms - early && time_ms <= s.end_ms)
            .collect()
    }

    /// Active tracking slider ball position, if any.
    pub fn tracking_ball(&self, time_ms: i32) -> Option<Point> {
        self.objects.iter().find_map(|o| {
            if o.phase != ObjPhase::Tracking {
                return None;
            }
            match &o.kind {
                LiveKind::Slider(s) => Some(Point::from_p2(s.ball_at(time_ms))),
                LiveKind::Circle(_) => None,
            }
        })
    }

    /// Attempt a click at `cursor` / `time_ms` (circle or slider head).
    pub fn hit(&mut self, cursor: Point, time_ms: i32) -> HitOutcome {
        let Some(idx) = self.next_actionable_index() else {
            return HitOutcome::Ignore;
        };
        if self.objects[idx].phase != ObjPhase::Pending {
            return HitOutcome::Ignore;
        }

        let obj_time = self.objects[idx].time_ms();
        let delta = (time_ms - obj_time) as f32;
        if !self.windows.in_hit_range(delta) {
            return HitOutcome::Ignore;
        }

        let pos = self.objects[idx].head_pos();
        if cursor.dist(pos) > self.radius {
            return HitOutcome::MissAim;
        }

        let judgment = self.windows.judge_delta(delta);
        if matches!(judgment, Judgment::Miss) {
            return HitOutcome::Ignore;
        }

        match self.objects[idx].kind.clone() {
            LiveKind::Circle(circle) => {
                self.resolve_circle(idx, judgment, time_ms, delta as f64, true, Some(circle), pos)
            }
            LiveKind::Slider(slider) => {
                self.objects[idx].phase = ObjPhase::Tracking;
                self.objects[idx].head_judgment = Some(judgment);
                self.objects[idx].follow_ok = true;
                self.flash = Some((pos, judgment, time_ms));
                self.last_judgment = Some(judgment);
                HitOutcome::Hit(StdHitEvent {
                    judgment,
                    time_ms,
                    err_ms: delta as f64,
                    is_hit: true,
                    circle: None,
                    slider: Some(slider),
                    pos,
                })
            }
        }
    }

    /// While a key/mouse is held: keep follow status for the active slider.
    pub fn hold_tick(&mut self, cursor: Point, time_ms: i32, held: bool) {
        let Some(idx) = self.objects.iter().position(|o| o.phase == ObjPhase::Tracking) else {
            return;
        };
        if !held {
            self.objects[idx].follow_ok = false;
            return;
        }
        let LiveKind::Slider(ref s) = self.objects[idx].kind else {
            return;
        };
        let ball = Point::from_p2(s.ball_at(time_ms));
        if cursor.dist(ball) > self.follow_radius() {
            self.objects[idx].follow_ok = false;
        }
    }

    /// Auto-hit pending objects whose ideal time has arrived; keeps cursor on slider path.
    pub fn autoplay_at(&mut self, time_ms: i32) -> (Vec<StdHitEvent>, Option<Point>) {
        let mut out = Vec::new();
        let mut cursor_hint = None;

        // Complete tracking sliders.
        out.extend(self.finish_ready_sliders(time_ms, true));

        while let Some(idx) = self.next_actionable_index() {
            if self.objects[idx].phase != ObjPhase::Pending {
                break;
            }
            let t = self.objects[idx].time_ms();
            if time_ms < t {
                break;
            }
            match self.objects[idx].kind.clone() {
                LiveKind::Circle(circle) => {
                    let pos = Point::new(circle.x, circle.y);
                    cursor_hint = Some(pos);
                    if let HitOutcome::Hit(ev) = self.resolve_circle(
                        idx,
                        Judgment::Perfect,
                        t,
                        0.0,
                        true,
                        Some(circle),
                        pos,
                    ) {
                        out.push(ev);
                    }
                }
                LiveKind::Slider(slider) => {
                    let pos = Point::new(slider.x, slider.y);
                    self.objects[idx].phase = ObjPhase::Tracking;
                    self.objects[idx].head_judgment = Some(Judgment::Perfect);
                    self.objects[idx].follow_ok = true;
                    self.flash = Some((pos, Judgment::Perfect, t));
                    self.last_judgment = Some(Judgment::Perfect);
                    out.push(StdHitEvent {
                        judgment: Judgment::Perfect,
                        time_ms: t,
                        err_ms: 0.0,
                        is_hit: true,
                        circle: None,
                        slider: Some(slider.clone()),
                        pos,
                    });
                    cursor_hint = Some(Point::from_p2(slider.ball_at(time_ms)));
                    break;
                }
            }
        }

        if let Some(ball) = self.tracking_ball(time_ms) {
            cursor_hint = Some(ball);
        }

        (out, cursor_hint)
    }

    /// Late-miss / complete tracking sliders.
    pub fn update(&mut self, time_ms: i32) -> Vec<StdHitEvent> {
        let mut out = Vec::new();
        out.extend(self.finish_ready_sliders(time_ms, false));

        let late = self.windows.late_miss_after();
        while let Some(idx) = self.next_actionable_index() {
            if self.objects[idx].phase != ObjPhase::Pending {
                break;
            }
            let obj = &self.objects[idx];
            let delta = (time_ms - obj.time_ms()) as f32;
            if delta <= late {
                break;
            }
            let pos = obj.head_pos();
            match obj.kind.clone() {
                LiveKind::Circle(_) => {
                    if let HitOutcome::Hit(ev) =
                        self.resolve_circle(idx, Judgment::Miss, time_ms, delta as f64, false, None, pos)
                    {
                        out.push(ev);
                    }
                }
                LiveKind::Slider(_) => {
                    if let HitOutcome::Hit(ev) =
                        self.resolve_slider_end(idx, Judgment::Miss, time_ms, false, pos)
                    {
                        out.push(ev);
                    }
                }
            }
        }
        if time_ms >= self.end_ms && self.remaining_objects() == 0 {
            self.finished = true;
        }
        out
    }

    fn finish_ready_sliders(&mut self, time_ms: i32, auto: bool) -> Vec<StdHitEvent> {
        let mut out = Vec::new();
        let indices: Vec<usize> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.phase == ObjPhase::Tracking)
            .filter(|(_, o)| time_ms >= o.end_ms())
            .map(|(i, _)| i)
            .collect();
        for idx in indices {
            let follow_ok = self.objects[idx].follow_ok || auto;
            let head = self.objects[idx]
                .head_judgment
                .unwrap_or(Judgment::Perfect);
            let judgment = if follow_ok { head } else { Judgment::Miss };
            let pos = match &self.objects[idx].kind {
                LiveKind::Slider(s) => Point::from_p2(s.ball_at(s.end_ms)),
                LiveKind::Circle(c) => Point::new(c.x, c.y),
            };
            if let HitOutcome::Hit(ev) =
                self.resolve_slider_end(idx, judgment, time_ms, follow_ok, pos)
            {
                out.push(ev);
            }
        }
        out
    }

    fn next_actionable_index(&self) -> Option<usize> {
        (self.next_idx..self.objects.len()).find(|&i| {
            matches!(
                self.objects[i].phase,
                ObjPhase::Pending | ObjPhase::Tracking
            )
        })
    }

    fn resolve_circle(
        &mut self,
        idx: usize,
        judgment: Judgment,
        time_ms: i32,
        err_ms: f64,
        is_hit: bool,
        circle: Option<HitCircle>,
        pos: Point,
    ) -> HitOutcome {
        self.objects[idx].phase = ObjPhase::Judged;
        self.next_idx = idx + 1;
        self.stats.apply(judgment);
        if is_hit {
            self.stats
                .record_error_scaled(err_ms, self.windows.window_50);
            self.flash = Some((pos, judgment, time_ms));
        }
        self.last_judgment = Some(judgment);
        if self.remaining_objects() == 0 && time_ms >= self.end_ms {
            self.finished = true;
        }
        HitOutcome::Hit(StdHitEvent {
            judgment,
            time_ms,
            err_ms,
            is_hit,
            circle,
            slider: None,
            pos,
        })
    }

    fn resolve_slider_end(
        &mut self,
        idx: usize,
        judgment: Judgment,
        time_ms: i32,
        is_hit: bool,
        pos: Point,
    ) -> HitOutcome {
        let slider = match &self.objects[idx].kind {
            LiveKind::Slider(s) => Some(s.clone()),
            LiveKind::Circle(_) => None,
        };
        self.objects[idx].phase = ObjPhase::Judged;
        self.next_idx = self.next_idx.max(idx + 1);
        self.stats.apply(judgment);
        if is_hit && !matches!(judgment, Judgment::Miss) {
            self.flash = Some((pos, judgment, time_ms));
        }
        self.last_judgment = Some(judgment);
        if self.remaining_objects() == 0 && time_ms >= self.end_ms {
            self.finished = true;
        }
        HitOutcome::Hit(StdHitEvent {
            judgment,
            time_ms,
            err_ms: 0.0,
            is_hit,
            circle: None,
            slider,
            pos,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::{Beatmap, HitCircle, Point2, Slider};

    fn map_with(circles: Vec<HitCircle>, sliders: Vec<Slider>) -> Beatmap {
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
            sliders,
            path: None,
        }
    }

    fn linear_slider(time_ms: i32, end_ms: i32) -> Slider {
        Slider {
            x: 100.0,
            y: 100.0,
            time_ms,
            end_ms,
            spans: 1,
            path: vec![Point2::new(100.0, 100.0), Point2::new(200.0, 100.0)],
            hit_sound: 0,
            normal_set: 0,
            addition_set: 0,
            sample_index: 0,
            sample_volume: 0,
            custom_sample: None,
        }
    }

    #[test]
    fn hit_perfect_at_center() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)], Vec::new());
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
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)], Vec::new());
        let mut state = StandardGameState::new(&map);
        let outcome = state.hit(Point::new(0.0, 0.0), 1000);
        assert!(matches!(outcome, HitOutcome::MissAim));
        assert_eq!(state.stats.miss, 0);
        assert_eq!(state.next_idx, 0);
    }

    #[test]
    fn early_click_ignored() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)], Vec::new());
        let mut state = StandardGameState::new(&map);
        let outcome = state.hit(Point::new(256.0, 192.0), 700);
        assert!(matches!(outcome, HitOutcome::Ignore));
    }

    #[test]
    fn late_miss_on_update() {
        let map = map_with(vec![HitCircle::at(256.0, 192.0, 1000)], Vec::new());
        let mut state = StandardGameState::new(&map);
        let evs = state.update(1200);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].judgment, Judgment::Miss);
        assert_eq!(state.stats.miss, 1);
        assert_eq!(state.stats.combo, 0);
    }

    #[test]
    fn autoplay_hits_perfect() {
        let map = map_with(
            vec![
                HitCircle::at(100.0, 100.0, 1000),
                HitCircle::at(200.0, 200.0, 1500),
            ],
            Vec::new(),
        );
        let mut state = StandardGameState::new(&map);
        let (a, _) = state.autoplay_at(1000);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].judgment, Judgment::Perfect);
        let (b, _) = state.autoplay_at(1500);
        assert_eq!(b.len(), 1);
        assert_eq!(state.stats.perfect, 2);
        assert_eq!(state.stats.combo, 2);
    }

    #[test]
    fn slider_hold_completes() {
        let map = map_with(Vec::new(), vec![linear_slider(1000, 1500)]);
        let mut state = StandardGameState::new(&map);
        let head = state.hit(Point::new(100.0, 100.0), 1000);
        assert!(matches!(head, HitOutcome::Hit(_)));
        assert_eq!(state.stats.perfect, 0); // scored at end
        state.hold_tick(Point::new(150.0, 100.0), 1250, true);
        let done = state.update(1500);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].judgment, Judgment::Perfect);
        assert_eq!(state.stats.perfect, 1);
    }

    #[test]
    fn slider_release_misses() {
        let map = map_with(Vec::new(), vec![linear_slider(1000, 1500)]);
        let mut state = StandardGameState::new(&map);
        let _ = state.hit(Point::new(100.0, 100.0), 1000);
        state.hold_tick(Point::new(150.0, 100.0), 1200, false);
        let done = state.update(1500);
        assert_eq!(done[0].judgment, Judgment::Miss);
        assert_eq!(state.stats.miss, 1);
    }

    #[test]
    fn end_ms_includes_slider_tail() {
        let map = map_with(
            vec![HitCircle::at(0.0, 0.0, 500)],
            vec![linear_slider(1000, 4000)],
        );
        let state = StandardGameState::new(&map);
        assert!(state.end_ms >= 4000);
    }
}
