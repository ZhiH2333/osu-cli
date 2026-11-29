//! PixelCanvas play / result scene drawing (eighth-block skin).

use std::time::Instant;

use crate::config::NoteShape;
use crate::game::rating::RatingEstimate;
use crate::game::state::HIST_BINS;
use crate::game::{GameState, Judgment, ScoreStats};
use crate::render::kitty_image;
use crate::render::{PixelCanvas, Rgb};
use crate::scores::grade_for;

pub const BASE_APPROACH_MS: f64 = 550.0;
/// Hit flash duration: fade-out only (no fade-in “bounce”).
pub const FLASH_DUR_S: f64 = 0.20;
/// Peak opacity scale for refined lighting.
pub const FLASH_INTENSITY: f32 = 0.48;
/// Spatial curve after smoothstep (>1 = still bottom-weighted).
pub const FLASH_SPATIAL_POWER: f32 = 1.6;
/// Flash height as a fraction of playfield height above the judge line.
pub const FLASH_HEIGHT_FRAC: f32 = 0.12;
pub const BG_DIM: f64 = 0.45;
const COMBO_NY: i32 = 8;
const FLASH_BG: Rgb = Rgb::new(18, 24, 30);
const FLASH_HIGHLIGHT: Rgb = Rgb::new(248, 252, 255);
const FLASH_EMPTY: Rgb = Rgb::new(220, 228, 240);

pub const WHITE: Rgb = Rgb::new(235, 235, 235);
pub const GRAY: Rgb = Rgb::new(130, 130, 130);
pub const GOLD: Rgb = Rgb::new(255, 203, 0);
pub const SKY: Rgb = Rgb::new(102, 191, 255);
pub const PURPLE: Rgb = Rgb::new(200, 122, 255);
pub const COMBO_DIM: Rgb = Rgb::new(70, 70, 80);

pub fn lane_color(col: usize, key_count: usize) -> Rgb {
    if key_count % 2 == 1 && col == key_count / 2 {
        GOLD
    } else if col % 2 == 0 {
        SKY
    } else {
        WHITE
    }
}

pub fn judge_rgb(j: Judgment) -> Rgb {
    match j {
        // MAX rainbow 300 — magenta stand-in when a single color is needed
        Judgment::Perfect => Rgb::new(255, 90, 220),
        // 300
        Judgment::Great => WHITE,
        // 200
        Judgment::Good => GOLD,
        // 50
        Judgment::Bad => SKY,
        Judgment::Miss => Rgb::new(230, 41, 55),
    }
}

const MAX_RAINBOW: [Rgb; 3] = [
    Rgb::new(255, 80, 200),
    Rgb::new(80, 220, 255),
    Rgb::new(255, 220, 80),
];

/// Softer, cleaner colors used only for lane lighting.
fn flash_rgb(j: Judgment) -> Rgb {
    match j {
        Judgment::Perfect => Rgb::new(120, 210, 255),
        Judgment::Great => Rgb::new(80, 235, 140),
        Judgment::Good => Rgb::new(255, 220, 90),
        Judgment::Bad => Rgb::new(255, 170, 80),
        Judgment::Miss => Rgb::new(230, 41, 55),
    }
}

pub fn fade_to_bg(c: Rgb, a: f32) -> Rgb {
    mix_rgb(FLASH_BG, c, a)
}

/// Side-rail tint from current SV. None near 1.0 (normal speed).
fn sv_edge_color(sv: f64) -> Option<Rgb> {
    const DEAD: f64 = 0.08;
    if (sv - 1.0).abs() < DEAD {
        return None;
    }
    if sv > 1.0 {
        // Faster → red. Full at 2x.
        let t = ((sv - 1.0) / 1.0).clamp(0.0, 1.0);
        Some(Rgb::new(
            (40.0 + 180.0 * t) as u8,
            (12.0 * (1.0 - t)) as u8,
            (16.0 * (1.0 - t)) as u8,
        ))
    } else {
        // Slower → blue. Full at 0.5x.
        let t = ((1.0 - sv) / 0.5).clamp(0.0, 1.0);
        Some(Rgb::new(
            (12.0 * (1.0 - t)) as u8,
            (24.0 + 40.0 * t) as u8,
            (40.0 + 180.0 * t) as u8,
        ))
    }
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    Rgb::new(
        (f32::from(a.r) + (f32::from(b.r) - f32::from(a.r)) * t).round() as u8,
        (f32::from(a.g) + (f32::from(b.g) - f32::from(a.g)) * t).round() as u8,
        (f32::from(a.b) + (f32::from(b.b) - f32::from(a.b)) * t).round() as u8,
    )
}

fn soft_tint(base: Rgb) -> Rgb {
    // Lift toward a pale version of the flash color for the top of the gradient.
    mix_rgb(FLASH_BG, base, 0.35)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Compose one flash pixel: soft top → solid mid → slight white core at bottom.
fn flash_pixel(base: Rgb, t: f32, env: f32) -> Rgb {
    let ease = smoothstep(t);
    let spatial = ease.powf(FLASH_SPATIAL_POWER);
    let mut color = mix_rgb(soft_tint(base), base, spatial);
    if t > 0.65 {
        let hi = ((t - 0.65) / 0.35).clamp(0.0, 1.0);
        color = mix_rgb(color, FLASH_HIGHLIGHT, smoothstep(hi) * 0.45 * spatial);
    }
    let alpha = (spatial * env * FLASH_INTENSITY).clamp(0.0, 1.0);
    fade_to_bg(color, alpha)
}

fn grade_rgb(g: &str) -> Rgb {
    match g.chars().next() {
        Some('S') => GOLD,
        Some('A') => Rgb::new(0, 228, 48),
        Some('D') => Rgb::new(230, 41, 55),
        _ => SKY,
    }
}

/// Per-lane colors sharing one fade clock so every lit lane dims together.
pub struct FlashBoard {
    /// Shared fade-out start; reset whenever any lane flashes.
    started: Option<Instant>,
    colors: Vec<Option<Rgb>>,
}

impl FlashBoard {
    pub fn new(key_count: usize) -> Self {
        Self {
            started: None,
            colors: vec![None; key_count],
        }
    }

    pub fn trigger_judgment(&mut self, column: usize, j: Judgment, now: Instant) {
        self.trigger(column, flash_rgb(j), now);
    }

    pub fn trigger_empty(&mut self, column: usize, now: Instant) {
        self.trigger(column, FLASH_EMPTY, now);
    }

    fn trigger(&mut self, column: usize, color: Rgb, now: Instant) {
        if column >= self.colors.len() {
            return;
        }
        self.colors[column] = Some(color);
        // Restart shared fade so all currently lit lanes fade out together.
        self.started = Some(now);
    }

    /// Clear lanes whose shared fade has finished.
    pub fn tick(&mut self, now: Instant) {
        let Some(started) = self.started else {
            return;
        };
        if now.duration_since(started).as_secs_f64() >= FLASH_DUR_S {
            self.started = None;
            for c in &mut self.colors {
                *c = None;
            }
        }
    }

    pub fn started(&self) -> Option<Instant> {
        self.started
    }

    pub fn color(&self, column: usize) -> Option<Rgb> {
        self.colors.get(column).copied().flatten()
    }
}

pub struct PlayLayout {
    pub lane_cells: i32,
    pub play_cells: i32,
    pub origin_col: i32,
    pub judge_row: i32,
    pub judge_px_y: i32,
}

impl PlayLayout {
    pub fn compute(cols: i32, rows: i32, key_count: usize) -> Self {
        let k = key_count.max(1) as i32;
        let lane_cells = ((cols - 4) / k).clamp(2, 12);
        let play_cells = lane_cells * k;
        let origin_col = (cols - play_cells) / 2;
        let judge_row = rows - 3;
        Self {
            lane_cells,
            play_cells,
            origin_col,
            judge_row,
            judge_px_y: judge_row * 8,
        }
    }
}

const DIGIT_FONT: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

const LETTER_FONT: [[u8; 5]; 5] = [
    [0b111, 0b100, 0b111, 0b001, 0b111], // S
    [0b010, 0b101, 0b111, 0b101, 0b101], // A
    [0b110, 0b101, 0b110, 0b101, 0b110], // B
    [0b011, 0b100, 0b100, 0b100, 0b011], // C
    [0b110, 0b101, 0b101, 0b101, 0b110], // D
];

fn big_glyph(c: char) -> Option<&'static [u8; 5]> {
    match c {
        '0'..='9' => Some(&DIGIT_FONT[(c as u8 - b'0') as usize]),
        'S' => Some(&LETTER_FONT[0]),
        'A' => Some(&LETTER_FONT[1]),
        'B' => Some(&LETTER_FONT[2]),
        'C' => Some(&LETTER_FONT[3]),
        'D' => Some(&LETTER_FONT[4]),
        _ => None,
    }
}

/// Hollow ring matching [`draw_circle_cap`] aspect (cell x, ×4 px y).
fn draw_circle_ring(
    canvas: &mut PixelCanvas,
    cx0: i32,
    lane_cells: i32,
    center_px: i32,
    color: Rgb,
) {
    let r = lane_cells as f64 / 2.0 - 0.15;
    let inner_r = (r * 0.78).max(0.6);
    const Y: f64 = 4.0;
    for dx in 0..lane_cells {
        let ex = (dx as f64 + 0.5) - lane_cells as f64 / 2.0;
        if ex.abs() >= r {
            continue;
        }
        let outer_h = ((r * r - ex * ex).sqrt() * Y).round() as i32;
        let inner_h = if ex.abs() + 1e-6 < inner_r {
            ((inner_r * inner_r - ex * ex).sqrt() * Y).round() as i32
        } else {
            0
        };
        if outer_h <= inner_h {
            continue;
        }
        canvas.fill_rect(
            cx0 + dx,
            center_px - outer_h,
            cx0 + dx,
            center_px - inner_h,
            color,
        );
        canvas.fill_rect(
            cx0 + dx,
            center_px + inner_h,
            cx0 + dx,
            center_px + outer_h,
            color,
        );
    }
}

fn draw_circle_cap(
    canvas: &mut PixelCanvas,
    cx0: i32,
    lane_cells: i32,
    center_px: i32,
    half: i32,
    color: Rgb,
) {
    let r = lane_cells as f64 / 2.0;
    for dx in 0..lane_cells {
        let ex = (dx as f64 + 0.5) - r;
        if ex.abs() > r {
            continue;
        }
        let half_px = ((r * r - ex * ex).sqrt() * 4.0).round() as i32;
        let mut top = center_px - half_px;
        let mut bot = center_px + half_px;
        if half == 1 {
            top = center_px;
        }
        if half == 2 {
            bot = center_px;
        }
        canvas.fill_rect(cx0 + dx, top, cx0 + dx, bot, color);
    }
}

fn place_round_kitty(
    out: &mut String,
    origin_col: i32,
    lane_cells: i32,
    rows: i32,
    column: i32,
    center_px: i32,
    placement_id: i32,
) {
    let r = (lane_cells / 2).max(1);
    let row_top = center_px / 8 - r / 2;
    if row_top + r <= 0 || row_top >= rows {
        return;
    }
    out.push_str(&kitty_image::place_circle(
        row_top,
        origin_col + column * lane_cells,
        column + 1,
        placement_id,
        lane_cells,
        r,
    ));
}

pub fn draw_big_text(canvas: &mut PixelCanvas, s: &str, cx: i32, cy_px: i32, color: Rgb) {
    draw_big_text_scaled(canvas, s, cx, cy_px, color, 2, 8);
}

pub fn draw_big_text_scaled(
    canvas: &mut PixelCanvas,
    s: &str,
    cx: i32,
    cy_px: i32,
    color: Rgb,
    nx: i32,
    ny: i32,
) {
    let s: String = s.chars().take(6).collect();
    let glyph_w = 3 * nx;
    let gap = nx;
    let total_w = s.len() as i32 * (glyph_w + gap) - gap;
    let x0 = cx - total_w / 2;
    let y0 = cy_px - (5 * ny) / 2;
    for (d, ch) in s.chars().enumerate() {
        let Some(glyph) = big_glyph(ch) else {
            return;
        };
        let dx = x0 + d as i32 * (glyph_w + gap);
        for row in 0..5 {
            for col in 0..3 {
                if glyph[row] & (1 << (2 - col)) != 0 {
                    canvas.fill_rect(
                        dx + col * nx,
                        y0 + row as i32 * ny,
                        dx + col * nx + nx - 1,
                        y0 + row as i32 * ny + ny - 1,
                        color,
                    );
                }
            }
        }
    }
}

pub struct DrawPlayArgs<'a> {
    pub state: &'a GameState,
    pub time_ms: f64,
    pub approach_ms: f64,
    pub scroll_speed: f32,
    pub note_shape: NoteShape,
    pub note_scale: f32,
    pub keys: &'a [char],
    pub flashes: &'a FlashBoard,
    pub frame_now: Instant,
    pub live: RatingEstimate,
    pub paused: bool,
    pub pause_sel: usize,
    pub show_skip: bool,
    /// Chart SV / scroll-position map (1.0 SV ≈ 1 ms of scroll unit).
    pub scroll: &'a crate::beatmap::ScrollMap,
}

/// Draw playfield into canvas. Returns kitty placement string for round_kitty notes.
pub fn draw_play(canvas: &mut PixelCanvas, args: &DrawPlayArgs<'_>) -> String {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let key_count = args.state.key_count as usize;
    let layout = PlayLayout::compute(cols, rows, key_count);
    // Pixel scale: at SV 1.0, `approach_ms` of scroll units spans the playfield.
    let px_per_unit = layout.judge_px_y as f64 / args.approach_ms.max(1.0);
    let now_pos = args.scroll.pos(args.time_ms);
    let sv = args.scroll.sv_at(args.time_ms);
    let mut kitty_out = String::new();

    // Hit flashes: short column above judge line; all lanes share one fade clock.
    let flash_h = ((layout.judge_px_y as f32) * FLASH_HEIGHT_FRAC).round() as i32;
    let flash_y0 = (layout.judge_px_y - flash_h).max(0);
    let flash_y1 = layout.judge_px_y;
    let flash_span = (flash_y1 - flash_y0).max(1) as f32;
    if let Some(started) = args.flashes.started() {
        let dt = args.frame_now.duration_since(started).as_secs_f64();
        if (0.0..FLASH_DUR_S).contains(&dt) {
            // Ease-out fade shared by every lit lane.
            let env = 1.0 - smoothstep((dt / FLASH_DUR_S) as f32);
            if env > 0.001 {
                for c in 0..key_count {
                    let Some(color) = args.flashes.color(c) else {
                        continue;
                    };
                    let cx0 = layout.origin_col + c as i32 * layout.lane_cells;
                    let cx1 = cx0 + layout.lane_cells - 1;
                    for y in flash_y0..=flash_y1 {
                        let t = (y - flash_y0) as f32 / flash_span;
                        canvas.fill_rect(cx0, y, cx1, y, flash_pixel(color, t, env));
                    }
                }
            }
        }
    }

    // Side rails: red when speeding up (SV>1), blue when slowing (SV<1).
    if let Some(edge) = sv_edge_color(sv) {
        canvas.fill_rect(
            layout.origin_col - 1,
            0,
            layout.origin_col - 1,
            layout.judge_px_y,
            edge,
        );
        canvas.fill_rect(
            layout.origin_col + layout.play_cells,
            0,
            layout.origin_col + layout.play_cells,
            layout.judge_px_y,
            edge,
        );
    }

    // Judge: bar stays a line; round skins use a ring per lane.
    match args.note_shape {
        NoteShape::Bar => {
            canvas.fill_rect(
                layout.origin_col,
                layout.judge_px_y - 1,
                layout.origin_col + layout.play_cells - 1,
                layout.judge_px_y + 1,
                WHITE,
            );
        }
        NoteShape::Round | NoteShape::RoundKitty => {
            for c in 0..key_count {
                let cx0 = layout.origin_col + c as i32 * layout.lane_cells;
                draw_circle_ring(
                    canvas,
                    cx0,
                    layout.lane_cells,
                    layout.judge_px_y,
                    Rgb::new(150, 155, 165),
                );
            }
        }
    }

    // Big combo under notes
    let combo_cx = layout.origin_col + layout.play_cells / 2;
    let combo_cy_px = layout.judge_px_y / 2;
    if args.state.stats.combo > 0 {
        draw_big_text(
            canvas,
            &args.state.stats.combo.to_string(),
            combo_cx,
            combo_cy_px,
            COMBO_DIM,
        );
    }

    // Notes — generous time window then filter by scroll distance (SV-aware).
    let look_ms = (args.approach_ms * 6.0).max(2000.0).round() as i32;
    let notes = args.state.visible_notes(args.time_ms.round() as i32, look_ms);
    let max_scroll = args.approach_ms * 1.25;
    for (i, (note, holding)) in notes.iter().enumerate() {
        let head_dist = args.scroll.pos(f64::from(note.time_ms)) - now_pos;
        let tail_dist = note
            .end_ms
            .map(|e| args.scroll.pos(f64::from(e)) - now_pos);
        let on_screen = *holding
            || (0.0..=max_scroll).contains(&head_dist)
            || tail_dist.is_some_and(|d| d >= -args.approach_ms * 0.25 && d <= max_scroll);
        if !on_screen {
            continue;
        }

        let cx0 = layout.origin_col + note.column as i32 * layout.lane_cells;
        let cx1 = cx0 + layout.lane_cells - 1;
        let head_y = if *holding {
            layout.judge_px_y
        } else {
            layout.judge_px_y - (head_dist * px_per_unit).round() as i32
        };
        let nc = lane_color(note.column as usize, key_count);

        if let Some(end) = note.end_ms {
            let td = args.scroll.pos(f64::from(end)) - now_pos;
            let tail_y = layout.judge_px_y - (td * px_per_unit).round() as i32;
            canvas.fill_rect(cx0, head_y.min(tail_y), cx1, head_y.max(tail_y), nc);
            match args.note_shape {
                NoteShape::Round if tail_y > -64 && tail_y < rows * 8 + 64 => {
                    draw_circle_cap(canvas, cx0, layout.lane_cells, tail_y, 2, nc);
                }
                NoteShape::RoundKitty => {
                    place_round_kitty(
                        &mut kitty_out,
                        layout.origin_col,
                        layout.lane_cells,
                        rows,
                        note.column as i32,
                        tail_y,
                        (i as i32) + 1_000_001,
                    );
                }
                _ => {}
            }
        }

        if (0..=layout.judge_px_y + 4).contains(&head_y) {
            match args.note_shape {
                NoteShape::Round => {
                    draw_circle_cap(
                        canvas,
                        cx0,
                        layout.lane_cells,
                        head_y,
                        if note.end_ms.is_some() { 1 } else { 0 },
                        nc,
                    );
                }
                NoteShape::RoundKitty => {
                    place_round_kitty(
                        &mut kitty_out,
                        layout.origin_col,
                        layout.lane_cells,
                        rows,
                        note.column as i32,
                        head_y,
                        i as i32 + 1,
                    );
                }
                NoteShape::Bar => {
                    let th = ((10.0 * args.note_scale).round() as i32).clamp(3, 64);
                    canvas.fill_rect(cx0, head_y - (th - 2), cx1, head_y + 1, nc);
                }
            }
        }
    }

    // Countdown
    if args.time_ms < 0.0 {
        let sec = (-args.time_ms / 1000.0).ceil() as i32;
        canvas.put_text(
            layout.origin_col + layout.play_cells / 2 - 1,
            rows / 2,
            &sec.to_string(),
            WHITE,
        );
    }

    if args.show_skip {
        canvas.put_text(
            layout.origin_col + layout.play_cells / 2 - 8,
            layout.judge_row - 3,
            "SPACE: skip intro",
            GRAY,
        );
    }

    // HUD
    canvas.put_text(1, 0, &format!("SCORE {:08}", args.state.stats.score), WHITE);
    canvas.put_text(
        1,
        1,
        &format!("COMBO {}", args.state.stats.combo),
        if args.state.stats.combo > 0 { GOLD } else { GRAY },
    );
    canvas.put_text(
        1,
        2,
        &format!("ACC {:.2}%", args.state.stats.accuracy()),
        WHITE,
    );
    canvas.put_text(1, 3, &format!("QR {:.2}", args.live.quaver_rating), PURPLE);
    canvas.put_text(1, 4, &format!("PP {:.2}", args.live.osu_pp), GOLD);
    canvas.put_text(
        1,
        5,
        &format!("SPEED {:.1}x", args.scroll_speed),
        GRAY,
    );

    // Judgment popup: colored 300 / 200 / 50 (MAX 300 is rainbow).
    if let Some(j) = args.state.last_judgment {
        let jt = j.label();
        let combo_bottom_row = (combo_cy_px + (5 * COMBO_NY) / 2) / 8;
        let judgment_row = if args.state.stats.combo > 0 {
            combo_bottom_row + 1
        } else {
            combo_cy_px / 8 + 1
        };
        let x0 = combo_cx - jt.len() as i32 / 2;
        if j == Judgment::Perfect {
            for (i, ch) in jt.chars().enumerate() {
                let mut buf = [0u8; 4];
                canvas.put_text(
                    x0 + i as i32,
                    judgment_row,
                    ch.encode_utf8(&mut buf),
                    MAX_RAINBOW[i % MAX_RAINBOW.len()],
                );
            }
        } else {
            canvas.put_text(x0, judgment_row, jt, judge_rgb(j));
        }
    }

    for (c, key) in args.keys.iter().enumerate().take(key_count) {
        let label = if *key == ' ' {
            "SP".to_string()
        } else {
            key.to_ascii_lowercase().to_string()
        };
        canvas.put_text(
            layout.origin_col + c as i32 * layout.lane_cells + layout.lane_cells / 2,
            layout.judge_row + 1,
            &label,
            GRAY,
        );
    }

    if args.paused {
        let panel_w = 30.min(cols - 4).max(18);
        let panel_h = 14.min(rows - 2).max(10);
        let px0 = (cols - panel_w) / 2;
        let py0 = (rows - panel_h) / 2;
        let px1 = px0 + panel_w - 1;
        let py1 = py0 + panel_h - 1;
        // Dim scrim (cell fill) then card.
        canvas.fill_cells(0, 0, cols - 1, rows - 1, Rgb::new(10, 10, 14));
        canvas.fill_round_rect_cells(px0, py0, px1, py1, 1, Rgb::new(28, 28, 38));
        let title = "PAUSED";
        canvas.put_text(px0 + (panel_w - title.len() as i32) / 2, py0 + 1, title, WHITE);
        canvas.put_text(
            px0 + 2,
            py0 + 3,
            "↑/↓  Enter  Esc resume",
            GRAY,
        );
        let items = [
            ("Resume", Rgb::new(80, 200, 120)),
            ("Retry", Rgb::new(70, 150, 255)),
            ("Quit", Rgb::new(240, 80, 140)),
        ];
        let bw = panel_w - 4;
        let bx0 = px0 + 2;
        for (i, (label, color)) in items.iter().enumerate() {
            let by = py0 + 5 + i as i32 * 3;
            let sel = i == args.pause_sel;
            let fill = if sel {
                Rgb::new(
                    color.r.saturating_add(24),
                    color.g.saturating_add(24),
                    color.b.saturating_add(24),
                )
            } else {
                *color
            };
            canvas.fill_round_rect_cells(bx0, by, bx0 + bw - 1, by + 2, 1, fill);
            let lx = bx0 + (bw - label.len() as i32) / 2;
            canvas.put_text(lx, by + 1, label, WHITE);
        }
    }

    kitty_out
}

pub struct ResultData<'a> {
    pub title: &'a str,
    pub stats: &'a ScoreStats,
    pub rating: RatingEstimate,
    pub offset_ms: i32,
    pub footer: Option<&'a str>,
    pub footer_highlight: bool,
}

pub fn draw_result(canvas: &mut PixelCanvas, d: &ResultData<'_>) {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let cx = cols / 2;
    canvas.put_text(cx - 3, 1, "RESULT", WHITE);
    let title: String = d.title.chars().take((cols - 12).max(0) as usize).collect();
    canvas.put_text(cx - title.len() as i32 / 2, 2, &title, GRAY);

    let grade = grade_for(d.stats);
    let big = rows >= 20;
    if big {
        draw_big_text(canvas, grade, cx, 4 * 8 + 20, grade_rgb(grade));
    } else {
        canvas.put_text(cx - grade.len() as i32 / 2, 4, grade, grade_rgb(grade));
    }

    let stats_top = if big { 10 } else { 6 };
    let lx = (cx - 22).max(1);
    let mut ly = stats_top;
    let mut stat = |label: &str, value: &str, c: Rgb| {
        canvas.put_text(lx, ly, &format!("{label:<15}"), GRAY);
        canvas.put_text(lx + 15, ly, value, c);
        ly += 1;
    };
    stat("ACCURACY", &format!("{:.2}%", d.stats.accuracy()), WHITE);
    stat("SCORE", &format!("{}", d.stats.score), WHITE);
    stat("MAX COMBO", &format!("{}", d.stats.max_combo), GOLD);
    stat(
        "QUAVER DIFF",
        &format!("{:.2}", d.rating.quaver_diff),
        WHITE,
    );
    stat(
        "QUAVER RATING",
        &format!("{:.2}", d.rating.quaver_rating),
        PURPLE,
    );
    stat("OSU STAR", &format!("{:.2}★", d.rating.osu_star), WHITE);
    stat("OSU PP", &format!("{:.2}", d.rating.osu_pp), GOLD);

    let rx = (cols - 14).min(cx + 4);
    let mut ry = stats_top;
    let tiers = [
        (Judgment::Perfect, d.stats.perfect),
        (Judgment::Great, d.stats.great),
        (Judgment::Good, d.stats.good),
        (Judgment::Bad, d.stats.bad),
        (Judgment::Miss, d.stats.miss),
    ];
    for (j, n) in tiers {
        canvas.put_text(rx, ry, &format!("{:<4} {n}", j.label()), judge_rgb(j));
        ry += 1;
    }

    let hist_top = stats_top + 8;
    let fit_hist = rows - hist_top >= 8 && cols >= 50 && d.stats.err_samples() > 0;
    let mut after_hist = hist_top;
    if fit_hist {
        let hist = d.stats.histogram();
        let peak = hist.iter().copied().max().unwrap_or(1).max(1);
        let hist_rows = (rows - hist_top - 5).min(5);
        let gw = (cols - 16).min(61);
        let gx = (cols - gw) / 2;
        let g_bottom = (hist_top + hist_rows) * 8 - 1;
        let gh = hist_rows * 8;
        canvas.fill_rect(
            gx + gw / 2,
            g_bottom - gh + 1,
            gx + gw / 2,
            g_bottom,
            COMBO_DIM,
        );
        for i in 0..HIST_BINS {
            if hist[i] == 0 {
                continue;
            }
            let x0 = gx + i as i32 * gw / HIST_BINS as i32;
            let x1 = gx + (i as i32 + 1) * gw / HIST_BINS as i32 - 1;
            let h = ((f64::from(hist[i]) / f64::from(peak) * f64::from(gh)).round() as i32).max(1);
            let off = (i as f64 - HIST_BINS as f64 / 2.0).abs() / (HIST_BINS as f64 / 2.0);
            let c = if off < 0.35 {
                SKY
            } else if off < 0.7 {
                GOLD
            } else {
                Rgb::new(230, 41, 55)
            };
            canvas.fill_rect(x0, g_bottom - h + 1, x1, g_bottom, c);
        }
        let label_row = hist_top + hist_rows;
        canvas.put_text(gx, label_row, "early", GRAY);
        canvas.put_text(gx + gw - 4, label_row, "late", GRAY);
        canvas.put_text(cx - 6, label_row, "timing error", GRAY);
        after_hist = label_row + 1;
    }
    if d.stats.err_samples() > 0 {
        let mean = d.stats.mean_error_ms();
        let suggested = d.offset_ms - mean.round() as i32;
        let line = format!("mean {mean:+.1}ms  suggested offset {suggested:+}ms");
        canvas.put_text(cx - line.len() as i32 / 2, after_hist, &line, GOLD);
        after_hist += 1;
    }
    after_hist += 1;
    if let Some(footer) = d.footer {
        if d.footer_highlight {
            canvas.fill_rect_bg(cx - 8, after_hist, cx + 7, after_hist, Rgb::new(60, 48, 16));
        }
        canvas.put_text(cx - footer.len() as i32 / 2, after_hist, footer, GOLD);
    }
    canvas.put_text(cx - 10, rows - 1, "enter / esc to return", GRAY);
}
