//! HUD — compact score strip + song progress.

use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::game::{GameState, Judgment};
use crate::theme::Theme;

pub fn render_hud(frame: &mut Frame, area: Rect, state: &GameState, theme: &Theme, _time_ms: i32) {
    let c = &theme.component.hud;
    let judge_style = match state.last_judgment {
        Some(Judgment::Max) => c.judge_max,
        Some(Judgment::Hit300) => c.judge_300,
        Some(Judgment::Hit200) => c.judge_200,
        Some(Judgment::Hit100) => c.judge_100,
        Some(Judgment::Hit50) => c.judge_50,
        Some(Judgment::Miss) => c.judge_miss,
        None => c.muted,
    };
    let judge_label = state
        .last_judgment
        .map(|j| j.label())
        .unwrap_or("READY");

    let line1 = Line::from(vec![
        Span::styled(format!("{:>4}x  ", state.stats.combo), c.accent),
        Span::styled(format!("{:.2}%  ", state.stats.accuracy()), c.primary),
        Span::styled(format!("{:>7}  ", state.stats.score), c.muted),
        Span::styled(judge_label, judge_style),
    ]);
    let line2 = Line::from(vec![
        Span::styled(format!("{} ", state.stats.max), c.judge_max),
        Span::styled(format!("{} ", state.stats.n300), c.judge_300),
        Span::styled(format!("{} ", state.stats.n200), c.judge_200),
        Span::styled(format!("{} ", state.stats.n100), c.judge_100),
        Span::styled(format!("{} ", state.stats.n50), c.judge_50),
        Span::styled(format!("{}", state.stats.miss), c.judge_miss),
    ]);

    frame.render_widget(Paragraph::new(vec![line1, line2]), area);
}

/// Full-width song progress bar (chart time / last object).
pub fn render_progress(frame: &mut Frame, area: Rect, state: &GameState, theme: &Theme, time_ms: i32) {
    let c = &theme.component.hud;
    let end = state.end_ms.max(1) as f32;
    let progress = (time_ms.max(0) as f32 / end).clamp(0.0, 1.0);
    let width = area.width.max(1) as usize;
    let filled = ((progress * width as f32).round() as usize).min(width);
    let empty = width.saturating_sub(filled);

    let bar = format!("{}{}", "━".repeat(filled), "─".repeat(empty));
    let style = if filled == width {
        c.judge_max
    } else {
        c.accent
    };
    frame.render_widget(Paragraph::new(Span::styled(bar, style)), area);
}
