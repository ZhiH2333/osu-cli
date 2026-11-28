//! HUD rendering for combo / accuracy / last judgment.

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
        .unwrap_or("-");

    let line1 = Line::from(vec![
        Span::styled(
            format!("combo {}  ", state.stats.combo),
            c.accent,
        ),
        Span::styled(
            format!("acc {:.2}%  ", state.stats.accuracy()),
            c.primary,
        ),
        Span::styled(format!("score {}  ", state.stats.score), c.muted),
        Span::styled(format!("t={}ms", time_ms), c.muted),
    ]);
    let line2 = Line::from(vec![
        Span::styled(format!("{judge_label}  "), judge_style),
        Span::styled(
            format!(
                "P{} G{} O{} M{}",
                state.stats.perfect, state.stats.great, state.stats.good, state.stats.miss
            ),
            c.muted,
        ),
    ]);

    frame.render_widget(Paragraph::new(vec![line1, line2]), area);
}
