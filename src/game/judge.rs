//! Fixed hit windows: Perfect / Great / Good / Bad / Miss.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgment {
    Perfect,
    Great,
    Good,
    Bad,
    Miss,
}

impl Judgment {
    /// osu!mania numeric popup: MAX 300 / 300 / 200 / 50 / MISS.
    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "300",
            Self::Great => "300",
            Self::Good => "200",
            Self::Bad => "50",
            Self::Miss => "MISS",
        }
    }

    pub fn breaks_combo(self) -> bool {
        matches!(self, Self::Miss)
    }

    /// Points awarded toward score / accuracy.
    pub fn points(self) -> u32 {
        match self {
            Self::Perfect => 300,
            Self::Great => 200,
            Self::Good => 100,
            Self::Bad => 50,
            Self::Miss => 0,
        }
    }
}

/// Symmetric windows (ms from ideal time).
pub const WINDOW_PERFECT: f32 = 35.0;
pub const WINDOW_GREAT: f32 = 65.0;
pub const WINDOW_GOOD: f32 = 95.0;
pub const WINDOW_BAD: f32 = 125.0;
pub const HIT_WINDOW_MS: f32 = WINDOW_BAD;

#[derive(Debug, Clone, Copy)]
pub struct HitWindows;

impl HitWindows {
    pub fn fixed() -> Self {
        Self
    }

    pub fn judge_delta(&self, delta_ms: f32) -> Judgment {
        let abs = delta_ms.abs();
        if abs <= WINDOW_PERFECT {
            Judgment::Perfect
        } else if abs <= WINDOW_GREAT {
            Judgment::Great
        } else if abs <= WINDOW_GOOD {
            Judgment::Good
        } else if abs <= WINDOW_BAD {
            Judgment::Bad
        } else {
            Judgment::Miss
        }
    }

    pub fn in_hit_range(&self, delta_ms: f32) -> bool {
        delta_ms.abs() <= HIT_WINDOW_MS
    }

    pub fn late_miss_after(&self) -> f32 {
        HIT_WINDOW_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_tiers() {
        let w = HitWindows::fixed();
        assert_eq!(w.judge_delta(0.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(35.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(36.0), Judgment::Great);
        assert_eq!(w.judge_delta(65.0), Judgment::Great);
        assert_eq!(w.judge_delta(66.0), Judgment::Good);
        assert_eq!(w.judge_delta(95.0), Judgment::Good);
        assert_eq!(w.judge_delta(96.0), Judgment::Bad);
        assert_eq!(w.judge_delta(125.0), Judgment::Bad);
        assert_eq!(w.judge_delta(126.0), Judgment::Miss);
        assert_eq!(w.judge_delta(-130.0), Judgment::Miss);
    }

    #[test]
    fn hit_range_symmetric() {
        let w = HitWindows::fixed();
        assert!(w.in_hit_range(-125.0));
        assert!(w.in_hit_range(125.0));
        assert!(!w.in_hit_range(-126.0));
        assert!(!w.in_hit_range(126.0));
    }
}
