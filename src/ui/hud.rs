//! HUD — compact score strip inspired by RECOMMAND / lazer result colours.

use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::game::{GameState, Judgment};
use crate::theme::Theme;

pub fn render_hud(frame: &mut Frame, area: Rect, state: &GameState, theme: &Theme, time_ms: i32) {
    let c = &theme.component.hud;
    let judge_style = match state.last_judgment {
        Some(Judgment::Perfect) => c.judge_perfect,
        Some(Judgment::Great) => c.judge_great,
        Some(Judgment::Good) => c.judge_good,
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
        Span::styled(format!("{}  ", state.stats.score), c.muted),
        Span::styled(judge_label, judge_style),
    ]);
    let line2 = Line::from(vec![
        Span::styled("PERFECT ", c.judge_perfect),
        Span::styled(format!("{}  ", state.stats.perfect), c.primary),
        Span::styled("GREAT ", c.judge_great),
        Span::styled(format!("{}  ", state.stats.great), c.primary),
        Span::styled("GOOD ", c.judge_good),
        Span::styled(format!("{}  ", state.stats.good), c.primary),
        Span::styled("MISS ", c.judge_miss),
        Span::styled(format!("{}  ", state.stats.miss), c.primary),
        Span::styled(format!("t={time_ms}ms"), c.muted),
    ]);

    frame.render_widget(Paragraph::new(vec![line1, line2]), area);
}
