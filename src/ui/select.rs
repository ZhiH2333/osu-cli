//! Beatmap select list UI with detail panel.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::DefaultTerminal;

use crate::library::{BeatmapEntry, BeatmapSource};
use crate::theme::Theme;

pub enum SelectAction {
    Play(usize),
    /// Return to main menu (when entered from menu).
    Back,
}

pub fn run_select(
    terminal: &mut DefaultTerminal,
    entries: &[BeatmapEntry],
    theme: &Theme,
    filter: &str,
) -> std::io::Result<SelectAction> {
    let mut filtered: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| filter.is_empty() || e.matches_query(filter))
        .map(|(i, _)| i)
        .collect();
    let mut state = ListState::default();
    if !filtered.is_empty() {
        state.select(Some(0));
    }
    let mut query = filter.to_string();

    loop {
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(5),
                    Constraint::Length(7),
                    Constraint::Length(2),
                ])
                .split(frame.area());

            let title = Paragraph::new(Line::from(vec![
                Span::styled("mania-cli", theme.component.select.title),
                Span::styled("  filter: ", theme.component.select.muted),
                Span::styled(&query, theme.component.select.normal),
            ]))
            .block(Block::default().borders(Borders::ALL).title("select"));
            frame.render_widget(title, chunks[0]);

            let items: Vec<ListItem> = filtered
                .iter()
                .map(|&i| {
                    let e = &entries[i];
                    let audio = if e.audio_available() { "" } else { " [no audio]" };
                    let label = format!(
                        "[{}K] {}{}",
                        e.key_count,
                        e.display_name(),
                        audio
                    );
                    ListItem::new(label)
                })
                .collect();
            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title(format!(
                    "{} maps",
                    filtered.len()
                )))
                .highlight_style(theme.component.select.selected);
            frame.render_stateful_widget(list, chunks[1], &mut state);

            let detail = selected_detail(entries, &filtered, state.selected(), theme);
            frame.render_widget(detail, chunks[2]);

            let help = Paragraph::new(Span::styled(
                "↑/↓ move  Enter play  Esc back  type to filter  Backspace erase",
                theme.component.select.muted,
            ));
            frame.render_widget(help, chunks[3]);
        })?;

        if event::poll(std::time::Duration::from_millis(100))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Esc => return Ok(SelectAction::Back),
                KeyCode::Enter => {
                    if let Some(sel) = state.selected() {
                        if let Some(&idx) = filtered.get(sel) {
                            return Ok(SelectAction::Play(idx));
                        }
                    }
                }
                KeyCode::Up => {
                    let i = state.selected().unwrap_or(0);
                    if i > 0 {
                        state.select(Some(i - 1));
                    }
                }
                KeyCode::Down => {
                    let i = state.selected().unwrap_or(0);
                    if i + 1 < filtered.len() {
                        state.select(Some(i + 1));
                    }
                }
                KeyCode::Backspace => {
                    query.pop();
                    filtered = entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| query.is_empty() || e.matches_query(&query))
                        .map(|(i, _)| i)
                        .collect();
                    state.select(if filtered.is_empty() { None } else { Some(0) });
                }
                KeyCode::Char(ch) => {
                    query.push(ch);
                    filtered = entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.matches_query(&query))
                        .map(|(i, _)| i)
                        .collect();
                    state.select(if filtered.is_empty() { None } else { Some(0) });
                }
                _ => {}
            }
        }
    }
}

fn selected_detail(
    entries: &[BeatmapEntry],
    filtered: &[usize],
    selected: Option<usize>,
    theme: &Theme,
) -> Paragraph<'static> {
    let Some(sel) = selected else {
        return Paragraph::new(Span::styled(
            "no selection",
            theme.component.select.muted,
        ))
        .block(Block::default().borders(Borders::ALL).title("detail"));
    };
    let Some(&idx) = filtered.get(sel) else {
        return Paragraph::new(Span::styled(
            "no selection",
            theme.component.select.muted,
        ))
        .block(Block::default().borders(Borders::ALL).title("detail"));
    };
    let e = &entries[idx];
    let source = match e.source {
        BeatmapSource::Library => "Library",
        BeatmapSource::Songs => "Songs",
        BeatmapSource::Lazer => "Lazer",
    };
    let audio = if e.audio_available() {
        "audio:ok"
    } else {
        "audio:missing"
    };
    let lines = vec![
        Line::from(format!("{} - {}", e.artist, e.title)),
        Line::from(format!("[{}]  by {}", e.version, e.creator)),
        Line::from(format!(
            "{}K  OD{:.1}  notes:{}  {}  {}",
            e.key_count, e.overall_difficulty, e.note_count, audio, source
        )),
    ];
    Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title("detail"))
}
