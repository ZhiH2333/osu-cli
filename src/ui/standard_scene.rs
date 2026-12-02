//! PixelCanvas playfield for osu!standard — subpixel skin (circles + sliders).

use crate::beatmap::{HitCircle, Slider};
use crate::game::standard::{Point, StandardGameState};
use crate::game::Judgment;
use crate::render::{PixelCanvas, Rgb};

const PF_W: f32 = 512.0;
const PF_H: f32 = 384.0;

// —— skin ——
const STAGE: Rgb = Rgb::new(10, 11, 16);
const STAGE_INSET: Rgb = Rgb::new(16, 18, 26);
const FRAME: Rgb = Rgb::new(42, 46, 62);
const FRAME_HI: Rgb = Rgb::new(70, 78, 104);

const HIT_BORDER: Rgb = Rgb::new(48, 20, 42);
const HIT_BODY: Rgb = Rgb::new(232, 92, 158);
const HIT_MID: Rgb = Rgb::new(255, 140, 190);
const HIT_GLOSS: Rgb = Rgb::new(255, 220, 236);
const HIT_CORE: Rgb = Rgb::new(255, 250, 252);

const APPROACH: Rgb = Rgb::new(236, 240, 255);
const APPROACH_DIM: Rgb = Rgb::new(120, 130, 160);

const SLIDER_BORDER: Rgb = Rgb::new(28, 36, 68);
const SLIDER_BODY: Rgb = Rgb::new(86, 118, 210);
const SLIDER_INNER: Rgb = Rgb::new(140, 170, 245);
const SLIDER_BALL: Rgb = Rgb::new(255, 220, 90);
const SLIDER_BALL_CORE: Rgb = Rgb::new(255, 250, 220);
const FOLLOW: Rgb = Rgb::new(255, 180, 220);

const CURSOR_RING: Rgb = Rgb::new(255, 255, 255);
const CURSOR_FILL: Rgb = Rgb::new(255, 120, 170);
const CURSOR_CORE: Rgb = Rgb::new(255, 245, 250);

const UI_TEXT: Rgb = Rgb::new(240, 240, 245);
const UI_DIM: Rgb = Rgb::new(150, 150, 165);
const UI_ACCENT: Rgb = Rgb::new(102, 191, 255);
const UI_GOLD: Rgb = Rgb::new(255, 203, 0);
const UI_ORANGE: Rgb = Rgb::new(255, 140, 60);
const UI_PINK: Rgb = Rgb::new(240, 80, 140);

/// Letterboxed mapping between terminal cells and the 512×384 playfield.
#[derive(Debug, Clone, Copy)]
pub struct PlayfieldView {
    pub origin_col: i32,
    pub origin_row: i32,
    pub cols: i32,
    pub rows: i32,
    /// Visual units per osu!pixel (cell width = 1, cell height ≈ 2).
    pub scale: f32,
}

impl PlayfieldView {
    /// Fit 512×384 into the terminal with correct cell aspect (~1:2 w:h).
    pub fn fit(term_cols: i32, term_rows: i32) -> Self {
        let margin_x = 3;
        let margin_y = 2;
        let avail_cols = (term_cols - margin_x * 2).max(8);
        let avail_rows = (term_rows - margin_y * 2 - 2).max(6);
        let scale = ((avail_cols as f32) / PF_W).min((avail_rows as f32 * 2.0) / PF_H);
        let cols = (PF_W * scale).round().max(1.0) as i32;
        let rows = (PF_H * scale / 2.0).round().max(1.0) as i32;
        let origin_col = (term_cols - cols) / 2;
        let origin_row = margin_y + (avail_rows - rows).max(0) / 2;
        Self {
            origin_col,
            origin_row,
            cols,
            rows,
            scale,
        }
    }

    pub fn contains_cell(&self, col: u16, row: u16) -> bool {
        let c = col as i32;
        let r = row as i32;
        c >= self.origin_col
            && c < self.origin_col + self.cols
            && r >= self.origin_row
            && r < self.origin_row + self.rows
    }

    pub fn screen_to_playfield(&self, col: u16, row: u16) -> Point {
        if self.cols <= 0 || self.rows <= 0 {
            return Point::new(PF_W * 0.5, PF_H * 0.5);
        }
        let rel_c = col as f32 - self.origin_col as f32;
        let rel_r = row as f32 - self.origin_row as f32;
        let x = rel_c / self.cols as f32 * PF_W;
        let y = rel_r / self.rows as f32 * PF_H;
        Point::new(x.clamp(0.0, PF_W), y.clamp(0.0, PF_H))
    }

    pub fn playfield_to_cell(&self, p: Point) -> (i32, i32) {
        let col = self.origin_col + (p.x / PF_W * self.cols as f32).round() as i32;
        let row = self.origin_row + (p.y / PF_H * self.rows as f32).round() as i32;
        (col, row)
    }

    pub fn radius_cells(&self, osu_r: f32) -> f32 {
        osu_r * self.scale
    }

    /// Playfield → subpixel canvas coords (x in cells, y in 1/8-row pixels).
    fn to_px(&self, p: Point) -> (f32, f32) {
        let cx = self.origin_col as f32 + p.x / PF_W * self.cols as f32;
        let cy = self.origin_row as f32 + p.y / PF_H * self.rows as f32;
        (cx, cy * 8.0)
    }

    /// Circular radius in pixel space: rx (cells), ry (subpixels).
    fn circle_radii(&self, osu_r: f32) -> (f32, f32) {
        let rx = (osu_r * self.scale).max(0.8);
        // Cell aspect ≈ 1:2 → 1 cell-x ≈ 4 subpixels for a visual circle.
        let ry = rx * 4.0;
        (rx, ry)
    }
}

pub struct DrawStandardArgs<'a> {
    pub state: &'a StandardGameState,
    pub time_ms: i32,
    pub cursor: Point,
    pub autoplay: bool,
    pub paused: bool,
    pub pause_sel: usize,
    pub show_skip: bool,
    pub title: &'a str,
}

/// Draw standard playfield.
pub fn draw_standard_play(canvas: &mut PixelCanvas, args: &DrawStandardArgs<'_>) -> String {
    let cols = canvas.cols();
    let rows = canvas.rows();
    canvas.clear();
    canvas.fill_cells(0, 0, cols - 1, rows - 1, STAGE);

    let view = PlayfieldView::fit(cols, rows);
    draw_stage(canvas, &view);

    let radius = args.state.radius;
    let preempt = args.state.preempt_ms.max(1.0);
    let sliders = args.state.visible_sliders(args.time_ms);
    let circles = args.state.visible_circles(args.time_ms);

    for slider in sliders.iter().rev() {
        draw_slider_object(canvas, &view, slider, args.time_ms, radius, preempt, args.state.follow_radius());
    }
    for circle in circles.iter().rev() {
        draw_circle_object(canvas, &view, circle, args.time_ms, radius, preempt);
    }

    if let Some((pos, judgment, t0)) = args.state.flash {
        let age = args.time_ms - t0;
        if (0..280).contains(&age) {
            let t = age as f32 / 280.0;
            let (cx, cy) = view.to_px(pos);
            let (rx0, ry0) = view.circle_radii(radius);
            let grow = 1.0 + t * 0.85;
            let col = lerp_rgb(judgment_color(judgment), STAGE, t * 0.55);
            stroke_ellipse_px(canvas, cx, cy, rx0 * grow, ry0 * grow, 0.55 + t * 0.4, col);
        }
    }

    let (ccx, ccy) = view.to_px(args.cursor);
    draw_cursor_px(canvas, ccx, ccy);

    draw_hud(canvas, args, &view);

    if args.paused {
        draw_pause_overlay(canvas, args.pause_sel);
    }

    String::new()
}

fn draw_stage(canvas: &mut PixelCanvas, view: &PlayfieldView) {
    let x0 = view.origin_col;
    let y0 = view.origin_row;
    let x1 = view.origin_col + view.cols - 1;
    let y1 = view.origin_row + view.rows - 1;

    // Outer frame (1 cell).
    canvas.fill_cells(x0 - 1, y0 - 1, x1 + 1, y1 + 1, FRAME);
    canvas.fill_cells(x0 - 1, y0 - 1, x1 + 1, y0 - 1, FRAME_HI);
    // Stage plate.
    canvas.fill_cells(x0, y0, x1, y1, STAGE_INSET);

    // Soft vignette: darken outer ring of the stage a touch.
    let edge = Rgb::new(12, 13, 20);
    if view.cols > 4 && view.rows > 4 {
        canvas.fill_cells(x0, y0, x1, y0, edge);
        canvas.fill_cells(x0, y1, x1, y1, edge);
        canvas.fill_cells(x0, y0, x0, y1, edge);
        canvas.fill_cells(x1, y0, x1, y1, edge);
    }
}

fn draw_circle_object(
    canvas: &mut PixelCanvas,
    view: &PlayfieldView,
    circle: &HitCircle,
    time_ms: i32,
    radius: f32,
    preempt: f32,
) {
    let (cx, cy) = view.to_px(Point::new(circle.x, circle.y));
    let (rx, ry) = view.circle_radii(radius);

    let remain = circle.time_ms - time_ms;
    if remain > 0 {
        let t = (remain as f32 / preempt).clamp(0.0, 1.0);
        let ar = 1.0 + t; // 2× → 1×
        let col = lerp_rgb(APPROACH, APPROACH_DIM, 1.0 - t);
        stroke_ellipse_px(canvas, cx, cy, rx * ar, ry * ar, 0.45 + 0.25 * t, col);
    }

    draw_hitcircle(canvas, cx, cy, rx, ry);
}

fn draw_hitcircle(canvas: &mut PixelCanvas, cx: f32, cy: f32, rx: f32, ry: f32) {
    // Border → body → mid sheen → gloss → core.
    fill_ellipse_px(canvas, cx, cy, rx * 1.08, ry * 1.08, HIT_BORDER);
    fill_ellipse_px(canvas, cx, cy, rx, ry, HIT_BODY);
    fill_ellipse_px(canvas, cx, cy, rx * 0.78, ry * 0.78, HIT_MID);
    fill_ellipse_px(
        canvas,
        cx - rx * 0.18,
        cy - ry * 0.22,
        rx * 0.42,
        ry * 0.32,
        HIT_GLOSS,
    );
    fill_ellipse_px(canvas, cx, cy, rx * 0.22, ry * 0.22, HIT_CORE);
    // Thin outer rim highlight.
    stroke_ellipse_px(canvas, cx, cy, rx * 0.98, ry * 0.98, 0.28, HIT_GLOSS);
}

fn draw_slider_object(
    canvas: &mut PixelCanvas,
    view: &PlayfieldView,
    slider: &Slider,
    time_ms: i32,
    radius: f32,
    preempt: f32,
    follow_r: f32,
) {
    let (rx, ry) = view.circle_radii(radius);
    let (frx, fry) = view.circle_radii(follow_r);

    // Body: border then fill capsules along path.
    draw_path_capsule(canvas, view, &slider.path, rx * 1.12, ry * 1.12, SLIDER_BORDER);
    draw_path_capsule(canvas, view, &slider.path, rx * 0.95, ry * 0.95, SLIDER_BODY);
    draw_path_capsule(canvas, view, &slider.path, rx * 0.55, ry * 0.55, SLIDER_INNER);

    let head = Point::new(slider.x, slider.y);
    let (hx, hy) = view.to_px(head);
    let remain = slider.time_ms - time_ms;
    if remain > 0 {
        let t = (remain as f32 / preempt).clamp(0.0, 1.0);
        let ar = 1.0 + t;
        let col = lerp_rgb(APPROACH, APPROACH_DIM, 1.0 - t);
        stroke_ellipse_px(canvas, hx, hy, rx * ar, ry * ar, 0.45 + 0.25 * t, col);
    }
    if time_ms <= slider.time_ms + 30 {
        draw_hitcircle(canvas, hx, hy, rx, ry);
    }

    // Tail nub.
    if let Some(tail) = slider.path.last() {
        let (tx, ty) = view.to_px(Point::new(tail.x, tail.y));
        fill_ellipse_px(canvas, tx, ty, rx * 0.55, ry * 0.55, SLIDER_BORDER);
        fill_ellipse_px(canvas, tx, ty, rx * 0.38, ry * 0.38, SLIDER_INNER);
    }

    if time_ms >= slider.time_ms && time_ms <= slider.end_ms {
        let ball = Point::from_p2(slider.ball_at(time_ms));
        let (bx, by) = view.to_px(ball);
        // Follow circle (soft).
        stroke_ellipse_px(canvas, bx, by, frx, fry, 0.35, FOLLOW);
        fill_ellipse_px(canvas, bx, by, rx * 0.95, ry * 0.95, HIT_BORDER);
        fill_ellipse_px(canvas, bx, by, rx * 0.82, ry * 0.82, SLIDER_BALL);
        fill_ellipse_px(
            canvas,
            bx - rx * 0.12,
            by - ry * 0.16,
            rx * 0.35,
            ry * 0.28,
            SLIDER_BALL_CORE,
        );
    }
}

fn draw_path_capsule(
    canvas: &mut PixelCanvas,
    view: &PlayfieldView,
    path: &[crate::beatmap::Point2],
    rx: f32,
    ry: f32,
    color: Rgb,
) {
    if path.is_empty() {
        return;
    }
    // Stride samples so dense paths stay cheap.
    let step = ((path.len() / 48).max(1)).min(4);
    for p in path.iter().step_by(step) {
        let (cx, cy) = view.to_px(Point::new(p.x, p.y));
        fill_ellipse_px(canvas, cx, cy, rx, ry, color);
    }
    // Always paint endpoints for clean caps.
    let a = path[0];
    let b = *path.last().unwrap();
    let (ax, ay) = view.to_px(Point::new(a.x, a.y));
    let (bx, by) = view.to_px(Point::new(b.x, b.y));
    fill_ellipse_px(canvas, ax, ay, rx, ry, color);
    fill_ellipse_px(canvas, bx, by, rx, ry, color);
}

fn fill_ellipse_px(canvas: &mut PixelCanvas, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgb) {
    let rx = rx.max(0.35);
    let ry = ry.max(0.8);
    let x0 = (cx - rx).floor() as i32;
    let x1 = (cx + rx).ceil() as i32;
    let y0 = (cy - ry).floor() as i32;
    let y1 = (cy + ry).ceil() as i32;
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            if (dx * dx) / rx2 + (dy * dy) / ry2 <= 1.0 {
                canvas.set_pixel(px, py, color);
            }
        }
    }
}

fn stroke_ellipse_px(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    thickness: f32,
    color: Rgb,
) {
    let rx = rx.max(0.5);
    let ry = ry.max(1.0);
    let t = thickness.clamp(0.2, 2.5);
    let x0 = (cx - rx - 1.0).floor() as i32;
    let x1 = (cx + rx + 1.0).ceil() as i32;
    let y0 = (cy - ry - 1.0).floor() as i32;
    let y1 = (cy + ry + 1.0).ceil() as i32;
    let inv_rx = 1.0 / rx;
    let inv_ry = 1.0 / ry;
    let outer = 1.0 + t * 0.15;
    let inner = (1.0 - t * inv_rx.max(0.15)).clamp(0.0, 0.98);
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = (px as f32 + 0.5 - cx) * inv_rx;
            let dy = (py as f32 + 0.5 - cy) * inv_ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= outer && d >= inner {
                canvas.set_pixel(px, py, color);
            }
        }
    }
}

fn draw_cursor_px(canvas: &mut PixelCanvas, cx: f32, cy: f32) {
    // Soft outer ring + filled body + bright core (readable on dark stage).
    stroke_ellipse_px(canvas, cx, cy, 2.4, 9.6, 0.55, CURSOR_RING);
    fill_ellipse_px(canvas, cx, cy, 1.55, 6.2, CURSOR_FILL);
    fill_ellipse_px(canvas, cx - 0.25, cy - 1.2, 0.7, 2.4, CURSOR_CORE);
    // Tiny cross ticks.
    for d in [-2, -1, 1, 2] {
        canvas.set_pixel(cx as i32 + d, cy as i32, CURSOR_RING);
        canvas.set_pixel(cx as i32, cy as i32 + d * 4, CURSOR_RING);
    }
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb::new(
        (f32::from(a.r) + (f32::from(b.r) - f32::from(a.r)) * t).round() as u8,
        (f32::from(a.g) + (f32::from(b.g) - f32::from(a.g)) * t).round() as u8,
        (f32::from(a.b) + (f32::from(b.b) - f32::from(a.b)) * t).round() as u8,
    )
}

fn judgment_color(j: Judgment) -> Rgb {
    match j {
        Judgment::Perfect => UI_GOLD,
        Judgment::Great => UI_ACCENT,
        Judgment::Good => Rgb::new(120, 210, 140),
        Judgment::Bad => UI_ORANGE,
        Judgment::Miss => UI_PINK,
    }
}

fn draw_hud(canvas: &mut PixelCanvas, args: &DrawStandardArgs<'_>, view: &PlayfieldView) {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let stats = &args.state.stats;

    // Top chrome strip.
    canvas.fill_cells(0, 0, cols - 1, 0, Rgb::new(18, 18, 26));
    canvas.fill_cells(0, rows - 1, cols - 1, rows - 1, Rgb::new(18, 18, 26));

    canvas.put_text(2, 0, &format!("{:08}", stats.score), UI_TEXT);
    let title = truncate(args.title, (cols as usize / 3).clamp(12, 36));
    let tx = (cols - title.len() as i32 - 2).max(2);
    canvas.put_text(tx, 0, &title, UI_DIM);

    // Left stack under frame.
    let lx = 2;
    let ly = (view.origin_row - 1).max(1);
    canvas.put_text(
        lx,
        ly.min(rows - 3),
        &format!("{:.2}%", stats.accuracy()),
        UI_ACCENT,
    );

    let combo_y = (view.origin_row + view.rows + 1).min(rows - 2);
    let combo_col = if stats.combo > 0 { UI_GOLD } else { UI_DIM };
    canvas.put_text(lx, combo_y, &format!("{}x", stats.combo), combo_col);

    if let Some(j) = args.state.last_judgment {
        let label = j.std_label();
        let jx = (cols - label.len() as i32) / 2;
        canvas.put_text(jx.max(1), combo_y, label, judgment_color(j));
    }

    if args.autoplay {
        canvas.put_text(lx, (combo_y - 1).max(1), "AUTO", UI_GOLD);
    }

    let hint = "Z/X · LMB hold  ·  Esc";
    let hx = (cols - hint.len() as i32 - 2).max(1);
    canvas.put_text(hx, rows - 1, hint, UI_DIM);

    if args.show_skip {
        let label = "  [Space] skip intro  ";
        let sx = (cols - label.len() as i32) / 2;
        let sy = view.origin_row + 1;
        canvas.fill_round_rect_cells(sx, sy, sx + label.len() as i32 - 1, sy, 1, Rgb::new(32, 48, 72));
        canvas.put_text(sx, sy, label, UI_ACCENT);
    }
}

fn draw_pause_overlay(canvas: &mut PixelCanvas, pause_sel: usize) {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let items = ["Resume", "Retry", "Quit"];
    let box_w = 18;
    let box_h = 7;
    let x0 = (cols - box_w) / 2;
    let y0 = (rows - box_h) / 2;
    // Dim plate.
    canvas.fill_round_rect_cells(x0 - 1, y0 - 1, x0 + box_w, y0 + box_h, 1, Rgb::new(8, 8, 12));
    canvas.fill_round_rect_cells(x0, y0, x0 + box_w - 1, y0 + box_h - 1, 1, Rgb::new(24, 26, 36));
    canvas.put_text(x0 + 6, y0 + 1, "PAUSED", UI_TEXT);
    for (i, label) in items.iter().enumerate() {
        let selected = i == pause_sel;
        let color = if selected { UI_GOLD } else { UI_DIM };
        let prefix = if selected { "▸ " } else { "  " };
        if selected {
            canvas.fill_cells(
                x0 + 2,
                y0 + 3 + i as i32,
                x0 + box_w - 3,
                y0 + 3 + i as i32,
                Rgb::new(40, 44, 64),
            );
        }
        canvas.put_text(
            x0 + 4,
            y0 + 3 + i as i32,
            &format!("{prefix}{label}"),
            color,
        );
    }
}

fn truncate(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playfield_roundtrip_center() {
        let view = PlayfieldView::fit(120, 40);
        let p = Point::new(256.0, 192.0);
        let (c, r) = view.playfield_to_cell(p);
        let back = view.screen_to_playfield(c as u16, r as u16);
        assert!((back.x - 256.0).abs() < 20.0);
        assert!((back.y - 192.0).abs() < 20.0);
    }

    #[test]
    fn mouse_outside_clamps() {
        let view = PlayfieldView::fit(80, 24);
        let p = view.screen_to_playfield(0, 0);
        assert!(p.x >= 0.0 && p.y >= 0.0);
    }

    #[test]
    fn circle_radii_keep_aspect() {
        let view = PlayfieldView::fit(160, 50);
        let (rx, ry) = view.circle_radii(32.0);
        assert!(rx > 1.0);
        assert!((ry / rx - 4.0).abs() < 0.01);
    }
}
