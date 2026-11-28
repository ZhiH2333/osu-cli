//! Lazer-inspired song select: cover + personal records | beatmap list.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;
use ratatui::DefaultTerminal;

use crate::library::{BeatmapEntry, BeatmapSource};
use crate::scores::{map_key_for, ScoreBook};
use crate::theme::Theme;
use crate::ui::cover::CoverWidget;

pub enum SelectAction {
    Play(usize),
    Back,
}

pub fn run_select(
    terminal: &mut DefaultTerminal,
    entries: &[BeatmapEntry],
    theme: &Theme,
    filter: &str,
    scores: &ScoreBook,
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
            let root = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(8), Constraint::Length(2)])
                .split(frame.area());

            let panes = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
                .split(root[0]);

            render_left_panel(frame, panes[0], entries, &filtered, state.selected(), theme, scores);
            render_right_panel(frame, panes[1], entries, &filtered, &mut state, &query, theme);

            let help = Paragraph::new(Span::styled(
                "↑/↓  Enter play  Esc back  type filter  Backspace",
                theme.component.select.muted,
            ));
            frame.render_widget(help, root[1]);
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

fn render_left_panel(
    frame: &mut Frame,
    area: Rect,
    entries: &[BeatmapEntry],
    filtered: &[usize],
    selected: Option<usize>,
    theme: &Theme,
    scores: &ScoreBook,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("detail")
        .border_style(theme.component.select.muted);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(sel) = selected.and_then(|s| filtered.get(s).copied()) else {
        frame.render_widget(
            Paragraph::new(Span::styled("no selection", theme.component.select.muted)),
            inner,
        );
        return;
    };
    let e = &entries[sel];

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(10),
            Constraint::Length(5),
            Constraint::Min(4),
        ])
        .split(inner);

    frame.render_widget(
        CoverWidget {
            path: e.cover_path.as_deref(),
        },
        chunks[0],
    );

    let taps = e.note_count.saturating_sub(e.hold_count);
    let source = match e.source {
        BeatmapSource::Library => "Library",
        BeatmapSource::Songs => "Songs",
        BeatmapSource::Lazer => "Lazer",
    };
    let audio = if e.audio_available() { "ok" } else { "missing" };
    let meta = vec![
        Line::from(Span::styled(
            format!("{} - {}", e.artist, e.title),
            theme.component.select.title,
        )),
        Line::from(Span::styled(
            format!("{}  //  mapped by {}", e.version, e.creator),
            theme.component.select.normal,
        )),
        Line::from(Span::styled(
            format!(
                "{}K  OD{:.1}  SN:{}  LN:{}  audio:{}  {}",
                e.key_count, e.overall_difficulty, taps, e.hold_count, audio, source
            ),
            theme.component.select.muted,
        )),
    ];
    frame.render_widget(Paragraph::new(meta), chunks[1]);

    let key = map_key_for(&e.osu_path);
    let records = scores.records_for(&key);
    let mut lines: Vec<Line> = vec![Line::from(Span::styled(
        "Personal Records",
        Style::default()
            .fg(theme.component.select.title.fg.unwrap_or_default())
            .add_modifier(Modifier::BOLD),
    ))];
    if records.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no clears yet — finish a play to record",
            theme.component.select.muted,
        )));
    } else {
        for (i, r) in records.iter().take(12).enumerate() {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("#{:<3}", i + 1),
                    theme.component.select.muted,
                ),
                Span::styled(
                    format!("{:>3}  ", r.grade),
                    grade_style(theme, &r.grade),
                ),
                Span::styled(
                    format!("{:>8}  ", r.score),
                    theme.component.select.normal,
                ),
                Span::styled(
                    format!("{:>6.2}%  ", r.accuracy),
                    theme.component.select.muted,
                ),
                Span::styled(
                    format!("{}x", r.max_combo),
                    theme.component.select.muted,
                ),
            ]));
        }
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::TOP)
                .title("ranking")
                .border_style(theme.component.select.muted),
        ),
        chunks[2],
    );
}

fn render_right_panel(
    frame: &mut Frame,
    area: Rect,
    entries: &[BeatmapEntry],
    filtered: &[usize],
    state: &mut ListState,
    query: &str,
    theme: &Theme,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    let search = Paragraph::new(Line::from(vec![
        Span::styled("Search  ", theme.component.select.muted),
        Span::styled(query, theme.component.select.normal),
        Span::styled("▌", theme.component.select.title),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title("song select")
            .border_style(theme.component.select.muted),
    );
    frame.render_widget(search, chunks[0]);

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|&i| {
            let e = &entries[i];
            let audio = if e.audio_available() { "" } else { " !" };
            let cover = if e.cover_path.is_some() { "▣" } else { "□" };
            let label = format!(
                "{cover} [{k}K] {artist} - {title} [{ver}]{audio}",
                k = e.key_count,
                artist = e.artist,
                title = e.title,
                ver = e.version,
            );
            ListItem::new(label)
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("{} maps", filtered.len()))
                .border_style(theme.component.select.muted),
        )
        .highlight_style(theme.component.select.selected);
    frame.render_stateful_widget(list, chunks[1], state);
}

fn grade_style(theme: &Theme, grade: &str) -> Style {
    match grade {
        "SS" | "S" => theme.component.hud.judge_perfect,
        "A" => theme.component.hud.judge_great,
        "B" => theme.component.hud.judge_good,
        "C" => theme.component.hud.judge_bad,
        _ => theme.component.hud.judge_miss,
    }
}
