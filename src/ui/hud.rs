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
        Some(Judgment::Perfect) => c.judge_perfect,
        Some(Judgment::Great) => c.judge_great,
        Some(Judgment::Good) => c.judge_good,
        Some(Judgment::Bad) => c.judge_bad,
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
        Span::styled(format!("{} ", state.stats.perfect), c.judge_perfect),
        Span::styled(format!("{} ", state.stats.great), c.judge_great),
        Span::styled(format!("{} ", state.stats.good), c.judge_good),
        Span::styled(format!("{} ", state.stats.bad), c.judge_bad),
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
        c.judge_perfect
    } else {
        c.accent
    };
    frame.render_widget(Paragraph::new(Span::styled(bar, style)), area);
}
