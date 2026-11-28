//! Falling-note playfield — buffer-direct render for lower frame cost.
//! Visual language mirrors `[RECOMMAND] R Skin` 4K: R/B/B/R column lights,
//! dark lanes, green judgement line.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;
use ratatui::Frame;

use crate::beatmap::Note;
use crate::game::GameState;
use crate::theme::Theme;

const APPROACH_MS: i32 = 1100;

pub fn render_playfield(
    frame: &mut Frame,
    area: Rect,
    state: &GameState,
    theme: &Theme,
    time_ms: i32,
) {
    let widget = PlayfieldWidget {
        state,
        theme,
        time_ms,
    };
    frame.render_widget(widget, area);
}

struct PlayfieldWidget<'a> {
    state: &'a GameState,
    theme: &'a Theme,
    time_ms: i32,
}

impl Widget for PlayfieldWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width < 4 || area.height < 4 {
            return;
        }

        let keys = self.state.key_count as usize;
        let col_w = self.theme.component.column_width.max(5);
        let gap = self.theme.component.column_gap.max(1);
        let total_w = keys as u16 * col_w + keys.saturating_sub(1) as u16 * gap;
        let start_x = area.x + area.width.saturating_sub(total_w) / 2;
        let height = area.height;
        let receptor_row = height.saturating_sub(1);
        let bg = self.theme.semantic.colors.playfield_bg;

        // Fill background once.
        for y in area.y..area.y + height {
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_symbol(" ");
                    cell.set_style(Style::default().bg(bg));
                }
            }
        }

        let notes = self.state.visible_notes(self.time_ms, APPROACH_MS);

        // Draw columns + notes.
        for c in 0..keys {
            let x0 = start_x + c as u16 * (col_w + gap);
            let col_color = self.theme.component.column_color(c as u8);
            let key_down = self.state.keys_down.get(c).copied().unwrap_or(false);

            // Lane body (subtle).
            for y in 0..receptor_row {
                paint_run(
                    buf,
                    x0,
                    area.y + y,
                    col_w,
                    " ",
                    Style::default().bg(Color::Rgb(18, 18, 22)),
                );
            }

            // Notes in this column.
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
                );
            }

            // Judgement / receptor line.
            let receptor_style = if key_down {
                Style::default()
                    .fg(Color::Black)
                    .bg(col_color)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(col_color).bg(Color::Rgb(24, 24, 28))
            };
            let glyph = if key_down { "▀" } else { "▁" };
            paint_run(
                buf,
                x0,
                area.y + receptor_row,
                col_w,
                glyph,
                receptor_style,
            );

            // Column gap
            if c + 1 < keys {
                let gx = x0 + col_w;
                for y in 0..height {
                    if let Some(cell) = buf.cell_mut((gx, area.y + y)) {
                        cell.set_symbol("│");
                        cell.set_style(Style::default().fg(Color::Rgb(30, 30, 36)).bg(bg));
                    }
                }
            }
        }

        // Green hit line hint above receptor (skin ColourBarline).
        if receptor_row > 0 {
            let y = area.y + receptor_row - 1;
            for c in 0..keys {
                let x0 = start_x + c as u16 * (col_w + gap);
                paint_run(
                    buf,
                    x0,
                    y,
                    col_w,
                    "─",
                    self.theme.component.playfield.judge_line,
                );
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
) {
    let y_head = time_to_row(note.time_ms, time_ms, height);
    if let Some(end) = note.end_ms {
        let y_tail = time_to_row(end, time_ms, height);
        let top = y_head.min(y_tail);
        let bot = y_head.max(y_tail).min(receptor_row);
        for y in top..=bot {
            let style = if y == y_head.min(receptor_row) {
                Style::default()
                    .fg(Color::White)
                    .bg(col_color)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(col_color).bg(Color::Rgb(18, 18, 22))
            };
            let glyph = if y == y_head.min(receptor_row) {
                "██"
            } else {
                "▓▓"
            };
            paint_run(buf, x0, area_y + y, col_w, glyph, style);
        }
    } else if y_head < receptor_row {
        paint_run(
            buf,
            x0,
            area_y + y_head,
            col_w,
            "██",
            Style::default()
                .fg(col_color)
                .bg(Color::Rgb(18, 18, 22))
                .add_modifier(Modifier::BOLD),
        );
    }
}

fn paint_run(buf: &mut Buffer, x: u16, y: u16, width: u16, glyph: &str, style: Style) {
    let area = buf.area;
    if y < area.y || y >= area.y + area.height {
        return;
    }
    let content = format!("{glyph:^w$}", w = width as usize);
    for (i, ch) in content.chars().take(width as usize).enumerate() {
        let cx = x + i as u16;
        if cx < area.x || cx >= area.x + area.width {
            continue;
        }
        if let Some(cell) = buf.cell_mut((cx, y)) {
            cell.set_symbol(&ch.to_string());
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
