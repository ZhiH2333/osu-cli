//! HUD — compact score strip.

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
