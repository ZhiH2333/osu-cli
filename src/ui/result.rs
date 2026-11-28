//! Result screen after a play.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::DefaultTerminal;

use crate::game::ScoreStats;
use crate::scores::grade_for;
use crate::theme::Theme;

pub fn run_result(
    terminal: &mut DefaultTerminal,
    title: &str,
    stats: &ScoreStats,
    theme: &Theme,
) -> std::io::Result<()> {
    loop {
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(6)])
                .split(frame.area());

            let header = Paragraph::new(Span::styled(title, theme.component.select.title)).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("result"),
            );
            frame.render_widget(header, chunks[0]);

            let grade = grade_for(stats);
            let body = Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("Grade     {grade}"),
                    theme.component.hud.accent,
                )),
                Line::from(Span::styled(
                    format!("Accuracy  {:.2}%", stats.accuracy()),
                    theme.component.hud.primary,
                )),
                Line::from(Span::styled(
                    format!("Score     {}", stats.score),
                    theme.component.hud.primary,
                )),
                Line::from(Span::styled(
                    format!("Max Combo {}", stats.max_combo),
                    theme.component.hud.primary,
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled(format!("MAX {}  ", stats.max), theme.component.hud.judge_max),
                    Span::styled(format!("300 {}  ", stats.n300), theme.component.hud.judge_300),
                    Span::styled(format!("200 {}  ", stats.n200), theme.component.hud.judge_200),
                    Span::styled(format!("100 {}  ", stats.n100), theme.component.hud.judge_100),
                    Span::styled(format!("50 {}  ", stats.n50), theme.component.hud.judge_50),
                    Span::styled(format!("MISS {}", stats.miss), theme.component.hud.judge_miss),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "Press Enter / Esc to continue",
                    theme.component.hud.muted,
                )),
            ])
            .block(Block::default().borders(Borders::ALL));
            frame.render_widget(body, chunks[1]);
        })?;

        if event::poll(std::time::Duration::from_millis(100))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Press
                && matches!(key.code, KeyCode::Enter | KeyCode::Esc)
            {
                return Ok(());
            }
        }
    }
}
