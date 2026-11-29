//! Playback clock with configurable global offset.

use std::time::{Duration, Instant};

/// Tracks song time in milliseconds, including a user offset.
#[derive(Debug, Clone)]
pub struct Clock {
    started_at: Option<Instant>,
    paused_at: Option<Instant>,
    accumulated_pause: Duration,
    /// Added to raw elapsed time (positive = hit later / chart earlier feel).
    pub offset_ms: i32,
    /// Lead-in before audio actually starts (beatmap AudioLeadIn + latency).
    pub lead_in_ms: i32,
}

impl Clock {
    pub fn new(offset_ms: i32, lead_in_ms: i32) -> Self {
        Self {
            started_at: None,
            paused_at: None,
            accumulated_pause: Duration::ZERO,
            offset_ms,
            lead_in_ms,
        }
    }

    pub fn start(&mut self) {
        self.started_at = Some(Instant::now());
        self.paused_at = None;
        self.accumulated_pause = Duration::ZERO;
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn pause(&mut self) {
        if self.started_at.is_some() && self.paused_at.is_none() {
            self.paused_at = Some(Instant::now());
        }
    }

    pub fn resume(&mut self) {
        if let Some(paused_at) = self.paused_at.take() {
            self.accumulated_pause += paused_at.elapsed();
        }
    }

    /// Jump so [`time_ms`] returns `chart_ms + offset_ms`.
    pub fn seek(&mut self, chart_ms: i32) {
        let desired_elapsed_ms = (chart_ms + self.lead_in_ms).max(0) as u64;
        let desired = Duration::from_millis(desired_elapsed_ms);
        let now = Instant::now();
        self.started_at = Some(now - desired - self.accumulated_pause);
        if self.paused_at.is_some() {
            self.paused_at = Some(now);
        }
    }

    /// Current chart time in ms (can be negative during lead-in). Includes offset.
    pub fn time_ms(&self) -> i32 {
        let Some(started) = self.started_at else {
            return -self.lead_in_ms + self.offset_ms;
        };
        let elapsed = if let Some(paused_at) = self.paused_at {
            paused_at.duration_since(started) - self.accumulated_pause
        } else {
            started.elapsed() - self.accumulated_pause
        };
        let raw = elapsed.as_secs_f64() * 1000.0;
        (raw as i32) - self.lead_in_ms + self.offset_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn offset_applies() {
        let mut clock = Clock::new(50, 0);
        clock.start();
        thread::sleep(Duration::from_millis(20));
        let t = clock.time_ms();
        assert!(t >= 50, "expected offset applied, got {t}");
    }

    #[test]
    fn pause_freezes_time() {
        let mut clock = Clock::new(0, 0);
        clock.start();
        thread::sleep(Duration::from_millis(30));
        clock.pause();
        let t0 = clock.time_ms();
        thread::sleep(Duration::from_millis(40));
        let t1 = clock.time_ms();
        assert!((t1 - t0).abs() <= 2, "paused clock drifted: {t0} -> {t1}");
        clock.resume();
        thread::sleep(Duration::from_millis(20));
        assert!(clock.time_ms() >= t1 + 10);
    }

    #[test]
    fn seek_jumps() {
        let mut clock = Clock::new(10, 100);
        clock.start();
        clock.seek(5000);
        let t = clock.time_ms();
        assert!((t - 5010).abs() <= 5, "seek landed at {t}");
    }
}
