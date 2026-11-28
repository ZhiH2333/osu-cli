//! Lazer-inspired main menu: brand first, then Solo / Settings / Exit.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::DefaultTerminal;

use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainAction {
    Solo,
    CopyLazer,
    Settings,
    Quit,
}

pub fn run_main_menu(terminal: &mut DefaultTerminal, theme: &Theme) -> std::io::Result<MainAction> {
    let mut cursor = 0usize;
    let items = [
        ("Solo", "P"),
        ("Copy Lazer", "L"),
        ("Settings", "O"),
        ("Exit", "Esc"),
    ];

    loop {
        terminal.draw(|frame| {
            let area = frame.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(28),
                    Constraint::Length(3),
                    Constraint::Length(1),
                    Constraint::Length(items.len() as u16 * 2 + 2),
                    Constraint::Min(1),
                    Constraint::Length(2),
                ])
                .split(area);

            let brand = Paragraph::new(Line::from(Span::styled(
                "mania-cli",
                theme.component.select.title,
            )))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::NONE));
            frame.render_widget(brand, chunks[1]);

            let tag = Paragraph::new(Line::from(Span::styled(
                "local osu!mania",
                theme.component.select.muted,
            )))
            .alignment(Alignment::Center);
            frame.render_widget(tag, chunks[2]);

            let lines: Vec<Line> = items
                .iter()
                .enumerate()
                .map(|(i, (label, key))| {
                    let prefix = if i == cursor { "▶ " } else { "  " };
                    let style = if i == cursor {
                        theme.component.select.selected
                    } else {
                        theme.component.select.normal
                    };
                    Line::from(vec![
                        Span::styled(format!("{prefix}{label}"), style),
                        Span::styled(format!("  ({key})"), theme.component.select.muted),
                    ])
                })
                .collect();
            let menu = Paragraph::new(lines)
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::ALL).title("menu"));
            frame.render_widget(menu, chunks[3]);

            let help = Paragraph::new(Span::styled(
                "↑/↓ move  Enter confirm",
                theme.component.select.muted,
            ))
            .alignment(Alignment::Center);
            frame.render_widget(help, chunks[5]);
        })?;

        if !event::poll(std::time::Duration::from_millis(100))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match key.code {
            KeyCode::Esc => return Ok(MainAction::Quit),
            KeyCode::Char('p') | KeyCode::Char('P') => return Ok(MainAction::Solo),
            KeyCode::Char('l') | KeyCode::Char('L') => return Ok(MainAction::CopyLazer),
            KeyCode::Char('o') | KeyCode::Char('O') => return Ok(MainAction::Settings),
            KeyCode::Up => {
                cursor = cursor.saturating_sub(1);
            }
            KeyCode::Down => {
                if cursor + 1 < items.len() {
                    cursor += 1;
                }
            }
            KeyCode::Enter => {
                return Ok(match cursor {
                    0 => MainAction::Solo,
                    1 => MainAction::CopyLazer,
                    2 => MainAction::Settings,
                    _ => MainAction::Quit,
                });
            }
            _ => {}
        }
    }
}

/// Blocking progress screen for Copy Lazer (caller drives work between redraws).
pub fn draw_copy_lazer_status(
    terminal: &mut DefaultTerminal,
    theme: &Theme,
    lines: &[String],
    done: bool,
) -> std::io::Result<()> {
    terminal.draw(|frame| {
        let area = frame.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(5),
                Constraint::Length(2),
            ])
            .split(area);

        let title = Paragraph::new(Line::from(Span::styled(
            "Copy Lazer → library/Lazer",
            theme.component.select.title,
        )))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::BOTTOM));
        frame.render_widget(title, chunks[0]);

        let body: Vec<Line> = lines
            .iter()
            .map(|l| Line::from(Span::styled(l.as_str(), theme.component.select.normal)))
            .collect();
        frame.render_widget(
            Paragraph::new(body).block(Block::default().borders(Borders::ALL).title("status")),
            chunks[1],
        );

        let footer = if done {
            "Enter / Esc  back to menu"
        } else {
            "working…"
        };
        frame.render_widget(
            Paragraph::new(Span::styled(footer, theme.component.select.muted))
                .alignment(Alignment::Center),
            chunks[2],
        );
    })?;
    Ok(())
}

/// Wait for Enter/Esc after a finished Copy Lazer run.
pub fn wait_copy_lazer_dismiss() -> std::io::Result<()> {
    loop {
        if !event::poll(std::time::Duration::from_millis(100))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match key.code {
            KeyCode::Enter | KeyCode::Esc => return Ok(()),
            _ => {}
        }
    }
}
