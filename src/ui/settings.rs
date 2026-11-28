//! In-TUI settings: offset, 4K keys, include_lazer.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::DefaultTerminal;

use crate::config::Config;
use crate::theme::Theme;

pub fn run_settings(
    terminal: &mut DefaultTerminal,
    theme: &Theme,
    config: &mut Config,
) -> std::io::Result<()> {
    let mut binding: Option<usize> = None; // which 4K key index is being rebound

    loop {
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(10), Constraint::Length(2)])
                .split(frame.area());

            let keys = format!(
                "{} {} {} {}",
                config.keys_4k[0], config.keys_4k[1], config.keys_4k[2], config.keys_4k[3]
            );
            let bind_hint = match binding {
                Some(i) => format!("press new key for column {}", i + 1),
                None => "1-4 rebind columns".into(),
            };
            let lazer = if config.include_lazer { "on" } else { "off" };
            let body = vec![
                Line::from(Span::styled("Settings", theme.component.select.title)),
                Line::from(""),
                Line::from(format!(
                    "[ [ ] ]  offset_ms: {}   ( [ / ] step ±1, Shift±5 )",
                    config.offset_ms
                )),
                Line::from(format!("[1-4]    4K keys: {keys}   ({bind_hint})")),
                Line::from(format!("[L]      include_lazer: {lazer}")),
                Line::from(format!(
                    "         lazer_dir: {}",
                    config.lazer_dir.display()
                )),
                Line::from(""),
                Line::from("Esc  save & back"),
            ];
            let panel = Paragraph::new(body).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("settings"),
            );
            frame.render_widget(panel, chunks[0]);

            let help = Paragraph::new(Span::styled(
                "changes write to config.json on Esc",
                theme.component.select.muted,
            ));
            frame.render_widget(help, chunks[1]);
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

        if let Some(i) = binding {
            if let KeyCode::Char(ch) = key.code {
                config.keys_4k[i] = ch.to_ascii_lowercase();
                binding = None;
            } else if key.code == KeyCode::Esc {
                binding = None;
            }
            continue;
        }

        match key.code {
            KeyCode::Esc => {
                let _ = config.save();
                return Ok(());
            }
            KeyCode::Char('[') => {
                let step = if key.modifiers.contains(crossterm::event::KeyModifiers::SHIFT) {
                    5
                } else {
                    1
                };
                config.offset_ms -= step;
            }
            KeyCode::Char(']') => {
                let step = if key.modifiers.contains(crossterm::event::KeyModifiers::SHIFT) {
                    5
                } else {
                    1
                };
                config.offset_ms += step;
            }
            KeyCode::Char('1') => binding = Some(0),
            KeyCode::Char('2') => binding = Some(1),
            KeyCode::Char('3') => binding = Some(2),
            KeyCode::Char('4') => binding = Some(3),
            KeyCode::Char('l') | KeyCode::Char('L') => {
                config.include_lazer = !config.include_lazer;
            }
            _ => {}
        }
    }
}
