//! PixelCanvas play / result scene drawing (eighth-block skin).

use std::collections::VecDeque;
use std::time::Instant;

use crate::config::NoteShape;
use crate::game::judge::HIT_WINDOW_MS;
use crate::game::rating::RatingEstimate;
use crate::game::state::HIST_BINS;
use crate::game::{GameState, Judgment, ScoreStats};
use crate::render::kitty_image;
use crate::render::{PixelCanvas, Rgb};
use crate::scores::grade_for;

pub const BASE_APPROACH_MS: f64 = 550.0;
pub const FLASH_DUR_S: f64 = 0.18;
pub const ERR_FADE_S: f64 = 2.0;
pub const MAX_ERR_MARKS: usize = 24;
pub const BG_DIM: f64 = 0.45;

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
        Judgment::Perfect => SKY,
        Judgment::Great => Rgb::new(0, 228, 48),
        Judgment::Good => GOLD,
        Judgment::Bad => Rgb::new(255, 161, 0),
        Judgment::Miss => Rgb::new(230, 41, 55),
    }
}

pub fn fade_to_bg(c: Rgb, a: f32) -> Rgb {
    Rgb::new(
        (18.0 + (f32::from(c.r) - 18.0) * a) as u8,
        (24.0 + (f32::from(c.g) - 24.0) * a) as u8,
        (30.0 + (f32::from(c.b) - 30.0) * a) as u8,
    )
}

fn grade_rgb(g: &str) -> Rgb {
    match g.chars().next() {
        Some('S') => GOLD,
        Some('A') => Rgb::new(0, 228, 48),
        Some('D') => Rgb::new(230, 41, 55),
        _ => SKY,
    }
}

#[derive(Clone, Copy)]
pub struct ErrMark {
    pub err_ms: f64,
    pub judgment: Judgment,
    pub at: Instant,
}

#[derive(Clone, Copy)]
pub struct Flash {
    pub at: Instant,
    pub judgment: Judgment,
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

pub fn draw_error_meter(
    canvas: &mut PixelCanvas,
    marks: &VecDeque<ErrMark>,
    now: Instant,
    origin_col: i32,
    play_cells: i32,
) {
    let cols = canvas.cols();
    let px_h = canvas.px_h();
    let margin = cols - (origin_col + play_cells);
    if margin < 1 {
        return;
    }
    let bar_cx = origin_col + play_cells + margin / 2;
    let wide = margin >= 4;
    let cy = px_h / 2;
    let half_h = px_h / 2 - 8;
    if half_h <= 8 {
        return;
    }
    let px_per_ms = half_h as f64 / f64::from(HIT_WINDOW_MS);

    let bands = [
        (35.0, Judgment::Perfect),
        (65.0, Judgment::Great),
        (95.0, Judgment::Good),
        (125.0, Judgment::Bad),
    ];
    let mut prev_edge = 0.0;
    for &(edge_ms, j) in &bands {
        let y_edge = (edge_ms * px_per_ms).round() as i32;
        let y_prev = (prev_edge * px_per_ms).round() as i32;
        let c = fade_to_bg(judge_rgb(j), 0.45);
        canvas.fill_rect(bar_cx, cy - y_edge, bar_cx, cy - y_prev - 1, c);
        canvas.fill_rect(bar_cx, cy + y_prev + 1, bar_cx, cy + y_edge, c);
        let w = if wide { 1 } else { 0 };
        canvas.fill_rect(bar_cx - w, cy - y_edge, bar_cx + w, cy - y_edge, GRAY);
        canvas.fill_rect(bar_cx - w, cy + y_edge, bar_cx + w, cy + y_edge, GRAY);
        prev_edge = edge_ms;
    }
    let w = if wide { 1 } else { 0 };
    canvas.fill_rect(bar_cx - w, cy, bar_cx + w, cy, WHITE);

    let mut vis_sum = 0.0;
    let mut vis_n = 0;
    for m in marks {
        let dt = now.duration_since(m.at).as_secs_f64();
        if !(0.0..ERR_FADE_S).contains(&dt) {
            continue;
        }
        let a = (1.0 - dt / ERR_FADE_S) as f32;
        let e = m.err_ms.clamp(-f64::from(HIT_WINDOW_MS), f64::from(HIT_WINDOW_MS));
        let y = cy + (e * px_per_ms).round() as i32;
        canvas.fill_rect(
            bar_cx - w,
            y - 1,
            bar_cx + w,
            y,
            fade_to_bg(judge_rgb(m.judgment), a),
        );
        vis_sum += m.err_ms;
        vis_n += 1;
    }
    if wide && vis_n > 0 {
        let mean = (vis_sum / f64::from(vis_n)).clamp(-f64::from(HIT_WINDOW_MS), f64::from(HIT_WINDOW_MS));
        let y = cy + (mean * px_per_ms).round() as i32;
        let dash_col = (bar_cx - 3).max(origin_col + play_cells);
        canvas.fill_rect(dash_col, y, dash_col, y, WHITE);
    }
    if wide {
        canvas.put_text(bar_cx - 2, (cy - half_h) / 8 - 1, "early", GRAY);
        canvas.put_text(bar_cx - 2, (cy + half_h) / 8 + 1, "late", GRAY);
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
    pub flashes: &'a [Option<Flash>],
    pub err_marks: &'a VecDeque<ErrMark>,
    pub frame_now: Instant,
    pub live: RatingEstimate,
    pub paused: bool,
    pub pause_sel: usize,
    pub show_skip: bool,
}

/// Draw playfield into canvas. Returns kitty placement string for round_kitty notes.
pub fn draw_play(canvas: &mut PixelCanvas, args: &DrawPlayArgs<'_>) -> String {
    let cols = canvas.cols();
    let rows = canvas.rows();
    let key_count = args.state.key_count as usize;
    let layout = PlayLayout::compute(cols, rows, key_count);
    let px_per_ms = layout.judge_px_y as f64 / args.approach_ms.max(1.0);
    let mut kitty_out = String::new();

    // Hit flashes
    for c in 0..key_count {
        let Some(flash) = args.flashes.get(c).and_then(|f| *f) else {
            continue;
        };
        let dt = args.frame_now.duration_since(flash.at).as_secs_f64();
        if !(0.0..FLASH_DUR_S).contains(&dt) {
            continue;
        }
        let a = (1.0 - dt / FLASH_DUR_S) as f32;
        let col = fade_to_bg(judge_rgb(flash.judgment), a);
        let cx0 = layout.origin_col + c as i32 * layout.lane_cells;
        canvas.fill_rect(
            cx0,
            layout.judge_px_y - 10,
            cx0 + layout.lane_cells - 1,
            layout.judge_px_y - 2,
            col,
        );
    }

    // Judge line
    canvas.fill_rect(
        layout.origin_col,
        layout.judge_px_y - 1,
        layout.origin_col + layout.play_cells - 1,
        layout.judge_px_y + 1,
        WHITE,
    );

    // Big combo under notes
    if args.state.stats.combo > 0 {
        draw_big_text(
            canvas,
            &args.state.stats.combo.to_string(),
            layout.origin_col + layout.play_cells / 2,
            layout.judge_px_y / 2,
            COMBO_DIM,
        );
    }

    // Notes
    let approach_i = args.approach_ms.round() as i32;
    let notes = args.state.visible_notes(args.time_ms.round() as i32, approach_i);
    for (i, (note, holding)) in notes.iter().enumerate() {
        let cx0 = layout.origin_col + note.column as i32 * layout.lane_cells;
        let cx1 = cx0 + layout.lane_cells - 1;
        let head_y = if *holding {
            layout.judge_px_y
        } else {
            layout.judge_px_y
                - ((f64::from(note.time_ms) - args.time_ms) * px_per_ms).round() as i32
        };
        let nc = lane_color(note.column as usize, key_count);

        if let Some(end) = note.end_ms {
            let tail_y =
                layout.judge_px_y - ((f64::from(end) - args.time_ms) * px_per_ms).round() as i32;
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
    let speed_ms = (rows as f64 * 8.0) / px_per_ms;
    canvas.put_text(
        1,
        5,
        &format!("SPEED {:.1}x {:.0}ms", args.scroll_speed, speed_ms),
        GRAY,
    );

    if let Some(j) = args.state.last_judgment {
        let jt = j.label();
        canvas.put_text(
            layout.origin_col + layout.play_cells / 2 - jt.len() as i32 / 2,
            layout.judge_row - 2,
            jt,
            judge_rgb(j),
        );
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

    draw_error_meter(
        canvas,
        args.err_marks,
        args.frame_now,
        layout.origin_col,
        layout.play_cells,
    );

    if args.paused {
        let cx = cols / 2;
        let my = rows / 2 - 2;
        canvas.put_text(cx - 3, my - 2, "PAUSED", WHITE);
        let items = ["Resume", "Retry", "Quit"];
        for (i, item) in items.iter().enumerate() {
            let sel = i == args.pause_sel;
            let line = format!("{} {item}", if sel { ">" } else { " " });
            canvas.put_text(cx - 4, my + i as i32, &line, if sel { GOLD } else { GRAY });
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
        canvas.put_text(rx, ry, &format!("{:<8} {n}", j.label()), judge_rgb(j));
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
