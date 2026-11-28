//! Falling-note playfield renderer.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::beatmap::Note;
use crate::game::GameState;
use crate::theme::Theme;

const APPROACH_MS: i32 = 1200;

pub fn render_playfield(
    frame: &mut Frame,
    area: Rect,
    state: &GameState,
    theme: &Theme,
    time_ms: i32,
) {
    let keys = state.key_count as usize;
    let col_w = theme.component.column_width.max(3);
    let gap = theme.component.column_gap.max(1);
    let note_h = theme.component.note_height.max(1);
    let receptor_h = theme.component.receptor_row_height.max(1);
    let height = area
        .height
        .saturating_sub(receptor_h.saturating_sub(1))
        .max(note_h)
        .max(1);
    let total_w = keys as u16 * col_w + keys.saturating_sub(1) as u16 * gap;
    let start_x = area.x + area.width.saturating_sub(total_w) / 2;

    let bg = Paragraph::new("").style(theme.component.playfield.background);
    frame.render_widget(bg, area);

    let notes = state.visible_notes(time_ms, APPROACH_MS);
    let mut lines: Vec<Line> = Vec::with_capacity(height as usize);
    for row in 0..height {
        let mut spans = Vec::new();
        for c in 0..keys {
            if c > 0 {
                let divider = if gap == 1 {
                    "|".to_string()
                } else {
                    format!("{:^width$}", "|", width = gap as usize)
                };
                spans.push(Span::styled(divider, theme.component.playfield.divider));
            }
            let glyph = cell_glyph(
                &notes,
                c as u8,
                row,
                height,
                time_ms,
                state.keys_down.get(c).copied().unwrap_or(false),
            );
            let style = cell_style(theme, glyph);
            spans.push(Span::styled(
                format!("{glyph:^width$}", width = col_w as usize),
                style,
            ));
        }
        lines.push(Line::from(spans));
    }

    let play_area = Rect {
        x: start_x,
        y: area.y,
        width: total_w.min(area.width),
        height,
    };
    frame.render_widget(Paragraph::new(lines), play_area);
}

fn cell_glyph(
    notes: &[&Note],
    column: u8,
    row: u16,
    height: u16,
    time_ms: i32,
    key_down: bool,
) -> char {
    let receptor_row = height.saturating_sub(1);
    if row == receptor_row {
        return if key_down { '=' } else { '_' };
    }

    for note in notes.iter().filter(|n| n.column == column) {
        let y = time_to_row(note.time_ms, time_ms, height);
        if let Some(end) = note.end_ms {
            let y_end = time_to_row(end, time_ms, height);
            let top = y.min(y_end);
            let bot = y.max(y_end).min(receptor_row);
            if row >= top && row <= bot {
                if row == y.min(receptor_row) {
                    return '▼';
                }
                return '│';
            }
        } else if y == row {
            return '■';
        }
    }
    ' '
}

fn cell_style(theme: &Theme, glyph: char) -> Style {
    match glyph {
        '■' => theme.component.note.tap,
        '▼' => theme.component.note.ln_head,
        '│' => theme.component.note.ln_body,
        '=' => theme.component.receptor.active,
        '_' => theme.component.receptor.idle,
        _ => theme.component.playfield.background,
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
