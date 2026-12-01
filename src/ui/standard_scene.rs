//! PixelCanvas playfield for osu!standard circle MVP.

use crate::beatmap::HitCircle;
use crate::game::standard::{Point, StandardGameState};
use crate::game::Judgment;
use crate::render::{PixelCanvas, Rgb};

const PF_W: f32 = 512.0;
const PF_H: f32 = 384.0;

pub const WHITE: Rgb = Rgb::new(235, 235, 235);
pub const GRAY: Rgb = Rgb::new(130, 130, 130);
pub const GOLD: Rgb = Rgb::new(255, 203, 0);
pub const SKY: Rgb = Rgb::new(102, 191, 255);
pub const PINK: Rgb = Rgb::new(240, 100, 160);
pub const RING: Rgb = Rgb::new(220, 220, 235);
pub const CURSOR: Rgb = Rgb::new(255, 255, 255);
pub const PANEL: Rgb = Rgb::new(14, 14, 20);
pub const FIELD_BG: Rgb = Rgb::new(20, 22, 30);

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
        let margin_x = 2;
        let margin_y = 1;
        let avail_cols = (term_cols - margin_x * 2).max(8);
        let avail_rows = (term_rows - margin_y * 2 - 2).max(6);
        // Treat one cell as 1×2 visual units so circles stay round-ish.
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

    /// Center of a playfield point in cell coords (col, row).
    pub fn playfield_to_cell(&self, p: Point) -> (i32, i32) {
        let col = self.origin_col + (p.x / PF_W * self.cols as f32).round() as i32;
        let row = self.origin_row + (p.y / PF_H * self.rows as f32).round() as i32;
        (col, row)
    }

    /// Radius in cell-x units from osu!pixel radius.
    pub fn radius_cells(&self, osu_r: f32) -> f32 {
        osu_r * self.scale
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

/// Draw standard playfield. Returns empty kitty string (PixelCanvas-only MVP).
pub fn draw_standard_play(canvas: &mut PixelCanvas, args: &DrawStandardArgs<'_>) -> String {
    let cols = canvas.cols();
    let rows = canvas.rows();
    canvas.clear();
    canvas.fill_cells(0, 0, cols - 1, rows - 1, PANEL);

    let view = PlayfieldView::fit(cols, rows);
    // Playfield backdrop.
    canvas.fill_cells(
        view.origin_col,
        view.origin_row,
        view.origin_col + view.cols - 1,
        view.origin_row + view.rows - 1,
        FIELD_BG,
    );

    let radius = args.state.radius;
    let preempt = args.state.preempt_ms.max(1.0);
    let visible = args.state.visible_circles(args.time_ms);

    // Draw earliest last so the next hit is on top.
    for circle in visible.iter().rev() {
        draw_circle_object(canvas, &view, circle, args.time_ms, radius, preempt);
    }

    // Hit flash ring.
    if let Some((pos, judgment, t0)) = args.state.flash {
        let age = args.time_ms - t0;
        if (0..250).contains(&age) {
            let color = judgment_color(judgment);
            let (cx, cy) = view.playfield_to_cell(pos);
            let r = view.radius_cells(radius) * (1.0 + age as f32 / 250.0);
            stroke_ellipse_cells(canvas, cx, cy, r, r * 0.5, color);
        }
    }

    // Cursor.
    let (cc, cr) = view.playfield_to_cell(args.cursor);
    draw_cursor(canvas, cc, cr);

    draw_hud(canvas, args);

    if args.paused {
        draw_pause_overlay(canvas, args.pause_sel);
    }

    String::new()
}

fn draw_circle_object(
    canvas: &mut PixelCanvas,
    view: &PlayfieldView,
    circle: &HitCircle,
    time_ms: i32,
    radius: f32,
    preempt: f32,
) {
    let pos = Point::new(circle.x, circle.y);
    let (cx, cy) = view.playfield_to_cell(pos);
    let r_cell = view.radius_cells(radius).max(1.0);

    // Approach ring: shrinks from ~2× radius → radius over preempt.
    let remain = circle.time_ms - time_ms;
    if remain > 0 {
        let t = (remain as f32 / preempt).clamp(0.0, 1.0);
        let ar = r_cell * (1.0 + t);
        stroke_ellipse_cells(canvas, cx, cy, ar, ar * 0.5, RING);
    }

    fill_ellipse_cells(canvas, cx, cy, r_cell, r_cell * 0.5, PINK);
    // Inner highlight.
    let inner = (r_cell * 0.35).max(0.6);
    fill_ellipse_cells(canvas, cx, cy, inner, inner * 0.5, WHITE);
}

fn fill_ellipse_cells(
    canvas: &mut PixelCanvas,
    cx: i32,
    cy: i32,
    rx: f32,
    ry: f32,
    color: Rgb,
) {
    let rx = rx.max(0.5);
    let ry = ry.max(0.5);
    let x0 = (cx as f32 - rx).floor() as i32;
    let x1 = (cx as f32 + rx).ceil() as i32;
    let y0 = (cy as f32 - ry).floor() as i32;
    let y1 = (cy as f32 + ry).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x - cx) as f32 / rx;
            let dy = (y - cy) as f32 / ry;
            if dx * dx + dy * dy <= 1.0 {
                // Paint as cell bg via fill_cells single cell.
                canvas.fill_cells(x, y, x, y, color);
            }
        }
    }
}

fn stroke_ellipse_cells(
    canvas: &mut PixelCanvas,
    cx: i32,
    cy: i32,
    rx: f32,
    ry: f32,
    color: Rgb,
) {
    let rx = rx.max(0.8);
    let ry = ry.max(0.5);
    let x0 = (cx as f32 - rx).floor() as i32;
    let x1 = (cx as f32 + rx).ceil() as i32;
    let y0 = (cy as f32 - ry).floor() as i32;
    let y1 = (cy as f32 + ry).ceil() as i32;
    let outer = 1.0;
    let inner = 0.72;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x - cx) as f32 / rx;
            let dy = (y - cy) as f32 / ry;
            let d = dx * dx + dy * dy;
            if d <= outer && d >= inner {
                canvas.fill_cells(x, y, x, y, color);
            }
        }
    }
}

fn draw_cursor(canvas: &mut PixelCanvas, cx: i32, cy: i32) {
    // Small crosshair.
    for d in -2..=2 {
        canvas.fill_cells(cx + d, cy, cx + d, cy, CURSOR);
        canvas.fill_cells(cx, cy + d, cx, cy + d, CURSOR);
    }
    canvas.fill_cells(cx, cy, cx, cy, GOLD);
}

fn judgment_color(j: Judgment) -> Rgb {
    match j {
        Judgment::Perfect => GOLD,
        Judgment::Great | Judgment::Good => SKY,
        Judgment::Bad => Rgb::new(255, 140, 60),
        Judgment::Miss => Rgb::new(240, 80, 100),
    }
}

fn draw_hud(canvas: &mut PixelCanvas, args: &DrawStandardArgs<'_>) {
    let stats = &args.state.stats;
    canvas.put_text(1, 0, &format!("SCORE {:08}", stats.score), WHITE);
    canvas.put_text(
        1,
        1,
        &format!("COMBO {}", stats.combo),
        if stats.combo > 0 { GOLD } else { GRAY },
    );
    canvas.put_text(1, 2, &format!("{:.2}%", stats.accuracy()), SKY);

    if let Some(j) = args.state.last_judgment {
        canvas.put_text(1, 4, j.std_label(), judgment_color(j));
    }

    if args.autoplay {
        canvas.put_text(1, 6, "AUTOPLAY", GOLD);
    }

    let hint = "Z/X or LMB  ·  Esc pause";
    let cols = canvas.cols();
    let hx = (cols - hint.len() as i32).max(1);
    canvas.put_text(hx, canvas.rows() - 1, hint, GRAY);

    // Truncated title top-right.
    let title = truncate(args.title, 28);
    let tx = (cols - title.len() as i32 - 1).max(1);
    canvas.put_text(tx, 0, &title, GRAY);

    if args.show_skip {
        canvas.put_text(cols / 2 - 6, 2, "[Space] skip", SKY);
    }
}

fn draw_pause_overlay(canvas: &mut PixelCanvas, pause_sel: usize) {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let items = ["Resume", "Retry", "Quit"];
    let box_w = 16;
    let box_h = 6;
    let x0 = (cols - box_w) / 2;
    let y0 = (rows - box_h) / 2;
    canvas.fill_cells(x0, y0, x0 + box_w - 1, y0 + box_h - 1, PANEL);
    canvas.put_text(x0 + 5, y0 + 1, "PAUSED", WHITE);
    for (i, label) in items.iter().enumerate() {
        let color = if i == pause_sel { GOLD } else { GRAY };
        let prefix = if i == pause_sel { "> " } else { "  " };
        canvas.put_text(x0 + 3, y0 + 2 + i as i32, &format!("{prefix}{label}"), color);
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
}
