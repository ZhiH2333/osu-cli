//! Fixed mania hit windows (not OD-scaled).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgment {
    Perfect,
    Great,
    Good,
    Bad,
    Miss,
}

impl Judgment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "PERFECT",
            Self::Great => "GREAT",
            Self::Good => "GOOD",
            Self::Bad => "BAD",
            Self::Miss => "MISS",
        }
    }

    pub fn breaks_combo(self) -> bool {
        matches!(self, Self::Miss)
    }

    pub fn score_value(self) -> u32 {
        match self {
            Self::Perfect => 300,
            Self::Great => 200,
            Self::Good => 100,
            Self::Bad => 50,
            Self::Miss => 0,
        }
    }
}

/// Fixed windows: Perfect/Great/Good/Bad = 35/65/95/125 ms.
#[derive(Debug, Clone, Copy)]
pub struct HitWindows {
    pub perfect: f32,
    pub great: f32,
    pub good: f32,
    pub bad: f32,
}

impl HitWindows {
    pub const fn standard() -> Self {
        Self {
            perfect: 35.0,
            great: 65.0,
            good: 95.0,
            bad: 125.0,
        }
    }

    pub fn from_od(_od: f32) -> Self {
        Self::standard()
    }

    pub fn judge_delta(&self, delta_ms: f32) -> Judgment {
        let abs = delta_ms.abs();
        if abs <= self.perfect {
            Judgment::Perfect
        } else if abs <= self.great {
            Judgment::Great
        } else if abs <= self.good {
            Judgment::Good
        } else if abs <= self.bad {
            Judgment::Bad
        } else {
            Judgment::Miss
        }
    }

    pub fn in_hit_range(&self, delta_ms: f32) -> bool {
        delta_ms.abs() <= self.bad
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_tiers() {
        let w = HitWindows::standard();
        assert_eq!(w.judge_delta(0.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(30.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(60.0), Judgment::Great);
        assert_eq!(w.judge_delta(90.0), Judgment::Good);
        assert_eq!(w.judge_delta(120.0), Judgment::Bad);
        assert_eq!(w.judge_delta(130.0), Judgment::Miss);
        assert_eq!(w.judge_delta(-30.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(-60.0), Judgment::Great);
    }

    #[test]
    fn hit_range_is_bad_window() {
        let w = HitWindows::standard();
        assert!(w.in_hit_range(125.0));
        assert!(!w.in_hit_range(126.0));
    }
}
