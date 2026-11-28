//! Falling-note playfield — allocation-light buffer paint.
//! Clean dark lanes, solid notes, pink/white 4K accents.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;
use ratatui::Frame;

use crate::beatmap::Note;
use crate::game::GameState;
use crate::theme::Theme;

/// Time for a note to fall from top to receptor. Lower = faster scroll.
pub const APPROACH_MS: i32 = 520;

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
        let col_w = self.theme.component.column_width.max(5);
        let gap = self.theme.component.column_gap;
        let total_w = keys as u16 * col_w + keys.saturating_sub(1) as u16 * gap;
        let start_x = area.x + area.width.saturating_sub(total_w) / 2;
        let height = area.height;
        let receptor_row = height.saturating_sub(1);
        let bg = self.theme.semantic.colors.playfield_bg;
        let lane_a = Color::Rgb(14, 14, 18);
        let lane_b = Color::Rgb(18, 18, 24);
        let divider = self.theme.semantic.colors.column_divider;

        // Side gutters only (lanes painted below).
        fill_rect(buf, area.x, area.y, start_x.saturating_sub(area.x), height, bg);
        let right = start_x + total_w;
        if right < area.x + area.width {
            fill_rect(
                buf,
                right,
                area.y,
                area.x + area.width - right,
                height,
                bg,
            );
        }

        let notes = self.state.visible_notes(self.time_ms, APPROACH_MS);

        for c in 0..keys {
            let x0 = start_x + c as u16 * (col_w + gap);
            let col_color = self.theme.component.column_color(c as u8);
            let key_down = self.state.keys_down.get(c).copied().unwrap_or(false);
            let lane_bg = if c % 2 == 0 { lane_a } else { lane_b };

            fill_rect(buf, x0, area.y, col_w, receptor_row, lane_bg);

            for note in notes.iter().filter(|n| n.column as usize == c) {
                draw_note(
                    buf,
                    note,
                    x0,
                    col_w,
                    area.y,
                    height,
                    receptor_row,
                    self.time_ms,
                    col_color,
                    lane_bg,
                );
            }

            // Hit line just above receptor.
            if receptor_row > 0 {
                let line_bg = Color::Rgb(50, 50, 58);
                fill_rect(buf, x0, area.y + receptor_row - 1, col_w, 1, line_bg);
                paint_row(
                    buf,
                    x0,
                    area.y + receptor_row - 1,
                    col_w,
                    '─',
                    self.theme.component.playfield.judge_line.bg(line_bg),
                );
            }

            let (glyph, style) = if key_down {
                (
                    '▀',
                    Style::default()
                        .fg(Color::Black)
                        .bg(col_color)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                (
                    '▄',
                    Style::default()
                        .fg(col_color)
                        .bg(Color::Rgb(22, 22, 28)),
                )
            };
            paint_row(buf, x0, area.y + receptor_row, col_w, glyph, style);

            if gap > 0 && c + 1 < keys {
                fill_rect(buf, x0 + col_w, area.y, gap, height, divider);
            }
        }

        if let Some(label) = self.countdown {
            let mid_y = area.y + height / 2;
            let start = area.x + area.width.saturating_sub(label.len() as u16) / 2;
            let style = Style::default()
                .fg(Color::White)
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
    receptor_row: u16,
    time_ms: i32,
    col_color: Color,
    _lane_bg: Color,
) {
    let y_head = time_to_row(note.time_ms, time_ms, height);
    // Solid bg fills — no ▓/░ dither (reads as transparent in most terminals).
    let solid = Style::default().fg(col_color).bg(col_color);
    let head = Style::default()
        .fg(Color::Black)
        .bg(col_color)
        .add_modifier(Modifier::BOLD);
    if let Some(end) = note.end_ms {
        let y_tail = time_to_row(end, time_ms, height);
        let top = y_head.min(y_tail);
        let bot = y_head.max(y_tail).min(receptor_row);
        for y in top..=bot {
            let head_y = y_head.min(receptor_row);
            if y == head_y {
                paint_row(buf, x0, area_y + y, col_w, '█', head);
            } else {
                paint_row(buf, x0, area_y + y, col_w, '█', solid);
            }
        }
    } else if y_head < receptor_row {
        paint_row(buf, x0, area_y + y_head, col_w, '█', head);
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

fn time_to_row(note_time: i32, now: i32, height: u16) -> u16 {
    let receptor = height.saturating_sub(1) as i32;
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
