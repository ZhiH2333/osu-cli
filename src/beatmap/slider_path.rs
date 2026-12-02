//! Approximate osu!slider path sampling for terminal play.

use super::types::Point2;

/// Sample a slider path to roughly `pixel_length` osu!pixels.
///
/// Control points include the head. Curve kinds `L`/`B`/`P`/`C` are all
/// approximated as a polyline through the controls (good enough for TUI follow).
pub fn sample_slider_path(controls: &[Point2], pixel_length: f32) -> Vec<Point2> {
    if controls.is_empty() {
        return Vec::new();
    }
    if controls.len() == 1 || pixel_length <= 1.0 {
        return vec![controls[0]];
    }

    // Build dense polyline along control segments.
    let mut dense = Vec::new();
    dense.push(controls[0]);
    for w in controls.windows(2) {
        let a = w[0];
        let b = w[1];
        let dist = a.dist(b);
        let steps = ((dist / 4.0).ceil() as i32).max(1);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            dense.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }

    // Cumulative length.
    let mut cum = vec![0.0_f32];
    for w in dense.windows(2) {
        cum.push(cum.last().copied().unwrap_or(0.0) + w[0].dist(w[1]));
    }
    let total = *cum.last().unwrap_or(&0.0);
    if total <= 1e-3 {
        return vec![controls[0]];
    }

    let target = pixel_length.min(total).max(1.0);
    let samples = ((target / 6.0).ceil() as usize).clamp(8, 256);
    let mut out = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let d = target * (i as f32 / samples as f32);
        out.push(point_at_length(&dense, &cum, d));
    }
    out
}

fn point_at_length(pts: &[Point2], cum: &[f32], dist: f32) -> Point2 {
    if pts.is_empty() {
        return Point2::new(0.0, 0.0);
    }
    if dist <= 0.0 {
        return pts[0];
    }
    for i in 1..cum.len() {
        if cum[i] >= dist {
            let seg = (cum[i] - cum[i - 1]).max(1e-6);
            let t = ((dist - cum[i - 1]) / seg).clamp(0.0, 1.0);
            let a = pts[i - 1];
            let b = pts[i];
            return Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        }
    }
    *pts.last().unwrap()
}

/// Position along a one-span path in `0..=1`, then reverse on odd spans.
pub fn slider_pos(path: &[Point2], spans: u32, t01: f32) -> Point2 {
    if path.is_empty() {
        return Point2::new(0.0, 0.0);
    }
    let spans = spans.max(1) as f32;
    let x = (t01.clamp(0.0, 1.0) * spans).min(spans - 1e-4);
    let span_i = x.floor() as u32;
    let local = x - span_i as f32;
    let u = if span_i % 2 == 1 { 1.0 - local } else { local };
    let idx_f = u * (path.len() - 1) as f32;
    let i0 = idx_f.floor() as usize;
    let i1 = (i0 + 1).min(path.len() - 1);
    let t = idx_f - i0 as f32;
    let a = path[i0];
    let b = path[i1];
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_path_reaches_length() {
        let controls = [Point2::new(0.0, 0.0), Point2::new(100.0, 0.0)];
        let path = sample_slider_path(&controls, 80.0);
        assert!(path.len() >= 2);
        let end = *path.last().unwrap();
        assert!((end.x - 80.0).abs() < 2.0);
    }
}
