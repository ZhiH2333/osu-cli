//! Mania hit windows and judgment helpers.

/// Judgment tiers for mania.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgment {
    Perfect,
    Great,
    Good,
    Miss,
}

impl Judgment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "PERFECT",
            Self::Great => "GREAT",
            Self::Good => "GOOD",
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
            Self::Miss => 0,
        }
    }
}

/// Hit windows in milliseconds derived from Overall Difficulty.
#[derive(Debug, Clone, Copy)]
pub struct HitWindows {
    pub perfect: f32,
    pub great: f32,
    pub good: f32,
    pub miss: f32,
}

impl HitWindows {
    /// Approximate osu!mania windows from OD.
    pub fn from_od(od: f32) -> Self {
        let od = od.clamp(0.0, 10.0);
        Self {
            perfect: 16.5 - od * 0.5,
            great: 64.0 - od * 3.0,
            good: 97.0 - od * 3.0,
            miss: 151.0 - od * 3.0,
        }
    }

    pub fn judge_delta(&self, delta_ms: f32) -> Judgment {
        let abs = delta_ms.abs();
        if abs <= self.perfect {
            Judgment::Perfect
        } else if abs <= self.great {
            Judgment::Great
        } else if abs <= self.good {
            Judgment::Good
        } else {
            Judgment::Miss
        }
    }

    pub fn in_hit_range(&self, delta_ms: f32) -> bool {
        delta_ms.abs() <= self.miss
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tighter_od_smaller_windows() {
        let easy = HitWindows::from_od(2.0);
        let hard = HitWindows::from_od(8.0);
        assert!(hard.perfect < easy.perfect);
        assert!(hard.great < easy.great);
    }

    #[test]
    fn judge_thresholds() {
        let w = HitWindows {
            perfect: 16.0,
            great: 40.0,
            good: 80.0,
            miss: 120.0,
        };
        assert_eq!(w.judge_delta(10.0), Judgment::Perfect);
        assert_eq!(w.judge_delta(-30.0), Judgment::Great);
        assert_eq!(w.judge_delta(70.0), Judgment::Good);
        assert_eq!(w.judge_delta(200.0), Judgment::Miss);
    }
}
