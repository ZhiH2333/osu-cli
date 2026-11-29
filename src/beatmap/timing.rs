//! Timing points, SV (scroll velocity), and scroll-position mapping for mania.

use super::types::TimingPoint;

/// Default osu! SliderMultiplier when unset.
pub const DEFAULT_SLIDER_MULTIPLIER: f32 = 1.4;

#[derive(Debug, Clone, Copy)]
struct SvSpan {
    /// Inclusive start time (ms).
    start_ms: f64,
    /// Scroll multiplier on this span (1.0 = baseline).
    sv: f64,
    /// Scroll position at `start_ms`.
    pos0: f64,
    kiai: bool,
}

/// Precomputed scroll timeline for a beatmap.
#[derive(Debug, Clone, Default)]
pub struct ScrollMap {
    spans: Vec<SvSpan>,
}

impl ScrollMap {
    /// Build from timing points + SliderMultiplier.
    ///
    /// Inherited (green) lines: `sv = -100 / beatLength`.
    /// Effective multiplier also scales by `slider_multiplier / 1.4`.
    pub fn from_timing(points: &[TimingPoint], slider_multiplier: f32) -> Self {
        let sm = {
            let v = (slider_multiplier / DEFAULT_SLIDER_MULTIPLIER) as f64;
            if v.is_finite() && v > 0.0 {
                v
            } else {
                1.0
            }
        };

        let mut raw: Vec<(i32, f64, bool)> = Vec::new();
        let mut cur_sv = 1.0_f64;
        let mut cur_kiai = false;
        for p in points {
            let kiai = p.effects & 1 != 0;
            if p.uninherited {
                cur_sv = 1.0;
                cur_kiai = kiai;
            } else if p.beat_length < 0.0 {
                cur_sv = (-100.0 / p.beat_length).clamp(0.01, 10.0);
                cur_kiai = kiai;
            } else {
                cur_kiai = kiai;
            }
            raw.push((p.time_ms, cur_sv, cur_kiai));
        }
        raw.sort_by_key(|(t, _, _)| *t);
        let mut events: Vec<(i32, f64, bool)> = Vec::new();
        for e in raw {
            if let Some(last) = events.last_mut() {
                if last.0 == e.0 {
                    *last = e;
                    continue;
                }
            }
            events.push(e);
        }

        if events.is_empty() {
            return Self {
                spans: vec![SvSpan {
                    start_ms: 0.0,
                    sv: sm.max(0.01),
                    pos0: 0.0,
                    kiai: false,
                }],
            };
        }

        // Normalize to change-list starting at t=0 with first SV.
        let (_t_first, sv_first, kiai_first) = events[0];
        let sv_first = (sv_first * sm).max(0.01);

        let mut spans = Vec::new();
        // Always cover t=0 onward.
        spans.push(SvSpan {
            start_ms: 0.0,
            sv: sv_first,
            pos0: 0.0,
            kiai: kiai_first,
        });

        for &(t, sv_raw, kiai) in &events {
            let sv = (sv_raw * sm).max(0.01);
            let start = t as f64;
            if start <= 0.0 {
                // Replace the t=0 span if first TP is at/before 0.
                spans[0] = SvSpan {
                    start_ms: start.min(0.0),
                    sv,
                    pos0: 0.0,
                    kiai,
                };
                continue;
            }
            let prev = *spans.last().unwrap();
            let pos0 = prev.pos0 + (start - prev.start_ms) * prev.sv;
            if (start - prev.start_ms).abs() < 1e-9 {
                let last = spans.last_mut().unwrap();
                last.sv = sv;
                last.kiai = kiai;
            } else {
                spans.push(SvSpan {
                    start_ms: start,
                    sv,
                    pos0,
                    kiai,
                });
            }
        }

        Self { spans }
    }

    fn span_at(&self, time_ms: f64) -> &SvSpan {
        let mut best = &self.spans[0];
        for s in &self.spans {
            if time_ms + 1e-9 >= s.start_ms {
                best = s;
            } else {
                break;
            }
        }
        best
    }

    /// Scroll position at chart time (ms). Unit ≈ ms at SV 1.0.
    pub fn pos(&self, time_ms: f64) -> f64 {
        let s = self.span_at(time_ms);
        s.pos0 + (time_ms - s.start_ms) * s.sv
    }

    pub fn sv_at(&self, time_ms: f64) -> f64 {
        self.span_at(time_ms).sv
    }

    pub fn kiai_at(&self, time_ms: f64) -> bool {
        self.span_at(time_ms).kiai
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatmap::types::TimingPoint;

    fn tp(time: i32, beat: f64, uninh: bool, effects: u8) -> TimingPoint {
        TimingPoint {
            time_ms: time,
            beat_length: beat,
            meter: 4,
            sample_set: 0,
            sample_index: 0,
            volume: 100,
            uninherited: uninh,
            effects,
        }
    }

    #[test]
    fn constant_sv_matches_time() {
        let map = ScrollMap::from_timing(&[tp(0, 500.0, true, 0)], 1.4);
        assert!((map.pos(1000.0) - 1000.0).abs() < 1e-6);
        assert!((map.sv_at(100.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn inherited_doubles_scroll() {
        let map =
            ScrollMap::from_timing(&[tp(0, 500.0, true, 0), tp(1000, -50.0, false, 0)], 1.4);
        assert!((map.pos(1500.0) - 2000.0).abs() < 1e-6);
        assert!((map.sv_at(1200.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn kiai_flag() {
        let map =
            ScrollMap::from_timing(&[tp(0, 500.0, true, 1), tp(2000, 500.0, true, 0)], 1.4);
        assert!(map.kiai_at(100.0));
        assert!(!map.kiai_at(2500.0));
    }
}
