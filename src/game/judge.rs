//! osu!mania hit windows (OD-scaled, ScoreV1 / stable).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgment {
    /// Rainbow 300 / MAX / PERFECT.
    Max,
    /// Gold 300 / GREAT.
    Hit300,
    /// 200 / GOOD.
    Hit200,
    /// 100 / OK.
    Hit100,
    /// 50 / MEH.
    Hit50,
    Miss,
}

impl Judgment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Max => "MAX",
            Self::Hit300 => "300",
            Self::Hit200 => "200",
            Self::Hit100 => "100",
            Self::Hit50 => "50",
            Self::Miss => "MISS",
        }
    }

    pub fn breaks_combo(self) -> bool {
        matches!(self, Self::Miss)
    }

    /// ScoreV1 `HitValue` (base portion of the 1M formula).
    pub fn hit_value(self) -> u32 {
        match self {
            Self::Max => 320,
            Self::Hit300 => 300,
            Self::Hit200 => 200,
            Self::Hit100 => 100,
            Self::Hit50 => 50,
            Self::Miss => 0,
        }
    }

    /// Weight used for ScoreV1 accuracy (MAX counts as 300).
    pub fn accuracy_value(self) -> u32 {
        match self {
            Self::Max | Self::Hit300 => 300,
            Self::Hit200 => 200,
            Self::Hit100 => 100,
            Self::Hit50 => 50,
            Self::Miss => 0,
        }
    }

    pub fn hit_bonus_value(self) -> u32 {
        match self {
            Self::Max | Self::Hit300 => 32,
            Self::Hit200 => 16,
            Self::Hit100 => 8,
            Self::Hit50 => 4,
            Self::Miss => 0,
        }
    }

    pub fn hit_bonus(self) -> f64 {
        match self {
            Self::Max => 2.0,
            Self::Hit300 => 1.0,
            _ => 0.0,
        }
    }

    /// `None` means wipe bonus to 0 (MISS).
    pub fn hit_punishment(self) -> Option<f64> {
        match self {
            Self::Max | Self::Hit300 => Some(0.0),
            Self::Hit200 => Some(8.0),
            Self::Hit100 => Some(24.0),
            Self::Hit50 => Some(44.0),
            Self::Miss => None,
        }
    }
}

/// OD-scaled windows (ms from ideal time).
///
/// MAX = 16; 300/200/100/50 = 64/97/127/151 − 3×OD; miss edge = 188 − 3×OD.
#[derive(Debug, Clone, Copy)]
pub struct HitWindows {
    pub max: f32,
    pub n300: f32,
    pub n200: f32,
    pub n100: f32,
    pub n50: f32,
    pub miss: f32,
}

impl HitWindows {
    pub fn from_od(od: f32) -> Self {
        let od = od.clamp(0.0, 10.0);
        Self {
            max: 16.0,
            n300: 64.0 - 3.0 * od,
            n200: 97.0 - 3.0 * od,
            n100: 127.0 - 3.0 * od,
            n50: 151.0 - 3.0 * od,
            miss: 188.0 - 3.0 * od,
        }
    }

    pub fn judge_delta(&self, delta_ms: f32) -> Judgment {
        let abs = delta_ms.abs();
        if abs <= self.max {
            Judgment::Max
        } else if abs <= self.n300 {
            Judgment::Hit300
        } else if abs <= self.n200 {
            Judgment::Hit200
        } else if abs <= self.n100 {
            Judgment::Hit100
        } else if delta_ms < 0.0 && abs <= self.n50 {
            // Late MEH is impossible in stable mania — only early 50s.
            Judgment::Hit50
        } else {
            Judgment::Miss
        }
    }

    /// Accept a press: early up to miss window, late up to OK (100) window.
    pub fn in_hit_range(&self, delta_ms: f32) -> bool {
        if delta_ms < 0.0 {
            delta_ms >= -self.miss
        } else {
            delta_ms <= self.n100
        }
    }

    /// Late auto-miss once past the OK window.
    pub fn late_miss_after(&self) -> f32 {
        self.n100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn od5_windows() {
        let w = HitWindows::from_od(5.0);
        assert!((w.max - 16.0).abs() < f32::EPSILON);
        assert!((w.n300 - 49.0).abs() < f32::EPSILON);
        assert!((w.n200 - 82.0).abs() < f32::EPSILON);
        assert!((w.n100 - 112.0).abs() < f32::EPSILON);
        assert!((w.n50 - 136.0).abs() < f32::EPSILON);
        assert!((w.miss - 173.0).abs() < f32::EPSILON);
    }

    #[test]
    fn od5_tiers() {
        let w = HitWindows::from_od(5.0);
        assert_eq!(w.judge_delta(0.0), Judgment::Max);
        assert_eq!(w.judge_delta(16.0), Judgment::Max);
        assert_eq!(w.judge_delta(17.0), Judgment::Hit300);
        assert_eq!(w.judge_delta(49.0), Judgment::Hit300);
        assert_eq!(w.judge_delta(50.0), Judgment::Hit200);
        assert_eq!(w.judge_delta(82.0), Judgment::Hit200);
        assert_eq!(w.judge_delta(83.0), Judgment::Hit100);
        assert_eq!(w.judge_delta(112.0), Judgment::Hit100);
        assert_eq!(w.judge_delta(-130.0), Judgment::Hit50);
        assert_eq!(w.judge_delta(130.0), Judgment::Miss); // late 50 impossible
        assert_eq!(w.judge_delta(180.0), Judgment::Miss);
    }

    #[test]
    fn hit_range_asymmetric() {
        let w = HitWindows::from_od(5.0);
        assert!(w.in_hit_range(-173.0));
        assert!(!w.in_hit_range(-174.0));
        assert!(w.in_hit_range(112.0));
        assert!(!w.in_hit_range(113.0));
    }
}
