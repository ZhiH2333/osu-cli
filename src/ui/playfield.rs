//! Falling-note playfield — sky/white/gold lane skin, white judge line.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;
use ratatui::Frame;

use crate::beatmap::Note;
use crate::game::GameState;
use crate::theme::Theme;

/// Time for a note to fall from top to receptor. Lower = faster scroll.
pub const APPROACH_MS: i32 = 550;

/// Lane width: `(cols - 4) / key_count`, clamped to 2..=max_w.
fn lane_cells(area_width: u16, key_count: usize, max_w: u16) -> u16 {
    let k = key_count.max(1) as u16;
    ((area_width.saturating_sub(4)) / k).clamp(2, max_w.max(2))
}

pub fn render_playfield(
    frame: &mut Frame,
    area: Rect,
    state: &GameState,
    theme: &Theme,
    time_ms: i32,
    countdown: Option<&str>,
) {
    frame.render_widget(
        PlayfieldWidget {
            state,
            theme,
            time_ms,
            countdown,
        },
        area,
    );
}

struct PlayfieldWidget<'a> {
    state: &'a GameState,
    theme: &'a Theme,
    time_ms: i32,
    countdown: Option<&'a str>,
}

impl Widget for PlayfieldWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width < 4 || area.height < 4 {
            return;
        }

        let keys = self.state.key_count as usize;
        let col_w = lane_cells(area.width, keys, self.theme.component.column_width);
        let gap = self.theme.component.column_gap;
        let total_w = keys as u16 * col_w + keys.saturating_sub(1) as u16 * gap;
        let start_x = area.x + area.width.saturating_sub(total_w) / 2;
        let height = area.height;
        // Leave one row under the judge line for receptor / key feedback.
        let receptor_row = height.saturating_sub(1);
        let judge_row = receptor_row.saturating_sub(1);
        let bg = self.theme.semantic.colors.playfield_bg;
        let white = Color::Rgb(235, 235, 235);

        fill_rect(buf, area.x, area.y, area.width, height, bg);

        let notes = self.state.visible_notes(self.time_ms, APPROACH_MS);
        let key_count = self.state.key_count;

        for c in 0..keys {
            let x0 = start_x + c as u16 * (col_w + gap);
            let lane_color = self.theme.component.lane_color(c as u8, key_count);
            let key_down = self.state.keys_down.get(c).copied().unwrap_or(false);

            for note in notes.iter().filter(|n| n.column as usize == c) {
                draw_note(
                    buf,
                    note,
                    x0,
                    col_w,
                    area.y,
                    height,
                    judge_row,
                    self.time_ms,
                    lane_color,
                );
            }

            // White judge line (full lane width).
            if judge_row > 0 {
                paint_row(
                    buf,
                    x0,
                    area.y + judge_row,
                    col_w,
                    '━',
                    Style::default().fg(white).bg(bg),
                );
            }

            // Receptor: lane-colored bar; pressed fills the cell.
            let (glyph, style) = if key_down {
                (
                    '▀',
                    Style::default()
                        .fg(bg)
                        .bg(lane_color)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                (
                    '▄',
                    Style::default().fg(lane_color).bg(Color::Rgb(28, 34, 40)),
                )
            };
            paint_row(buf, x0, area.y + receptor_row, col_w, glyph, style);
        }

        if let Some(label) = self.countdown {
            let mid_y = area.y + height / 2;
            let start = area.x + area.width.saturating_sub(label.len() as u16) / 2;
            let style = Style::default()
                .fg(white)
                .bg(bg)
                .add_modifier(Modifier::BOLD);
            for (i, ch) in label.chars().enumerate() {
                let mut tmp = [0u8; 4];
                let sym = ch.encode_utf8(&mut tmp);
                if let Some(cell) = buf.cell_mut((start + i as u16, mid_y)) {
                    cell.set_symbol(sym);
                    cell.set_style(style);
                }
            }
        }
    }
}

fn draw_note(
    buf: &mut Buffer,
    note: &Note,
    x0: u16,
    col_w: u16,
    area_y: u16,
    height: u16,
    judge_row: u16,
    time_ms: i32,
    col_color: Color,
) {
    let y_head = time_to_row(note.time_ms, time_ms, height, judge_row);
    // Solid lane-colored blocks (bar skin).
    let solid = Style::default().fg(col_color).bg(col_color);
    let head = Style::default()
        .fg(col_color)
        .bg(col_color)
        .add_modifier(Modifier::BOLD);
    if let Some(end) = note.end_ms {
        let y_tail = time_to_row(end, time_ms, height, judge_row);
        let top = y_head.min(y_tail);
        let bot = y_head.max(y_tail).min(judge_row);
        for y in top..=bot {
            let head_y = y_head.min(judge_row);
            if y == head_y {
                paint_row(buf, x0, area_y + y, col_w, '█', head);
            } else {
                paint_row(buf, x0, area_y + y, col_w, '█', solid);
            }
        }
    } else if y_head < judge_row {
        // Default bar thickness ≈ 2 rows (closer to ~10px at 8px/cell).
        paint_row(buf, x0, area_y + y_head, col_w, '█', head);
        if y_head > 0 {
            paint_row(buf, x0, area_y + y_head - 1, col_w, '█', solid);
        }
    }
}

fn fill_rect(buf: &mut Buffer, x: u16, y: u16, width: u16, height: u16, bg: Color) {
    let style = Style::default().bg(bg);
    for row in 0..height {
        for col in 0..width {
            if let Some(cell) = buf.cell_mut((x + col, y + row)) {
                cell.set_symbol(" ");
                cell.set_style(style);
            }
        }
    }
}

fn paint_row(buf: &mut Buffer, x: u16, y: u16, width: u16, ch: char, style: Style) {
    let mut tmp = [0u8; 4];
    let sym = ch.encode_utf8(&mut tmp);
    for i in 0..width {
        if let Some(cell) = buf.cell_mut((x + i, y)) {
            cell.set_symbol(sym);
            cell.set_style(style);
        }
    }
}

fn time_to_row(note_time: i32, now: i32, height: u16, judge_row: u16) -> u16 {
    let receptor = judge_row.min(height.saturating_sub(1)) as i32;
    let delta = note_time - now;
    if delta >= APPROACH_MS {
        return 0;
    }
    if delta <= 0 {
        return receptor as u16;
    }
    let progress = 1.0 - (delta as f32 / APPROACH_MS as f32);
    let row = (progress * receptor as f32).round() as i32;
    row.clamp(0, receptor) as u16
}
